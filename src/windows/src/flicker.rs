use crate::camera::Camera;
use crate::renderer::Renderer;
use crate::world_data::LayerVisibility;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct FlickerSpot {
    pub x: f32,
    pub y: f32,
    pub cuanto: f32,
    pub cerca_de: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FlickerList {
    pub terreno: Vec<FlickerSpot>,
    pub edificios: Vec<FlickerSpot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotMeasurement {
    pub tipo: String,
    pub nombre: String,
    pub x: f32,
    pub y: f32,
    pub dist_m: f32,
    pub pixeles_parpadean: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhaseSummary {
    pub total_lugares_probados: usize,
    pub total_vistas: usize,
    pub total_pixeles_parpadean: u64,
    pub terreno_pixeles: u64,
    pub edificios_pixeles: u64,
    pub casa_jason_100m: u64,
    pub casa_jason_300m: u64,
    pub mount_hailes_300m: u64,
    pub mount_hailes_1000m: u64,
    pub mount_hailes_3000m: u64,
    pub top_lugares: Vec<SpotMeasurement>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FlickerReport {
    pub resolucion_prueba: [u32; 2],
    pub cuadros_por_vista: u32,
    pub antes: Option<PhaseSummary>,
    pub despues: Option<PhaseSummary>,
    pub reduccion_pct: Option<f64>,
    pub reduccion_terreno_pct: Option<f64>,
    pub reduccion_edificios_pct: Option<f64>,
    pub reduccion_casa_jason_pct: Option<f64>,
}

/// Counts pixels that exhibit true surface z-fighting flicker across the 8-frame micro-shifted sequence:
/// the pixel alternates between two distinct competing colors (`>= 32` L1, `A -> B -> A -> B`) AND
/// has at least one adjacent flickering neighbor in its 3x3 neighborhood, isolating real coplanar
/// surface patches from lone 1-pixel sub-pixel silhouette/lane aliasing specks.
pub fn count_flicker_pixels(frames_rgba: &[Vec<u8>], w: u32, h: u32) -> u64 {
    if frames_rgba.len() < 4 {
        return 0;
    }
    let n_frames = frames_rgba.len();
    let n_px = (w * h) as usize;
    let mut mask = vec![false; n_px];

    for p in 0..n_px {
        let off = p * 4;
        let col = |f: usize| -> [i32; 3] {
            [
                frames_rgba[f][off] as i32,
                frames_rgba[f][off + 1] as i32,
                frames_rgba[f][off + 2] as i32,
            ]
        };
        let l1 = |u: [i32; 3], v: [i32; 3]| -> i32 {
            (u[0] - v[0]).abs() + (u[1] - v[1]).abs() + (u[2] - v[2]).abs()
        };

        'search: for i in 0..(n_frames - 3) {
            let ca = col(i);
            let cb = col(i + 1);
            if l1(ca, cb) < 32 {
                continue;
            }
            for j in (i + 2)..(n_frames - 1) {
                let cj = col(j);
                if l1(ca, cj) <= 20 && l1(cb, cj) >= 28 {
                    for k in (j + 1)..n_frames {
                        let ck = col(k);
                        if l1(cb, ck) <= 20 && l1(ca, ck) >= 28 {
                            mask[p] = true;
                            break 'search;
                        }
                    }
                }
            }
        }
    }

    let wi = w as isize;
    let hi = h as isize;
    let mut flicker = 0u64;
    for y in 0..hi {
        for x in 0..wi {
            let p = (y * wi + x) as usize;
            if !mask[p] {
                continue;
            }
            let mut has_nb = false;
            'nb: for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0 && nx < wi && ny >= 0 && ny < hi && mask[(ny * wi + nx) as usize] {
                        has_nb = true;
                        break 'nb;
                    }
                }
            }
            if has_nb {
                flicker += 1;
            }
        }
    }
    flicker
}

/// Runs the full `--parpadeo` evaluation against `herramientas/lugares_que_parpadean.json`
/// plus Jason's house (`-2350, -5537`) and Mount Hailes Club (`-1039, 5389`).
pub fn run_flicker_suite(
    renderer: &mut Renderer,
    phase: &str,
    captures_dir: Option<&Path>,
    report_path: &Path,
) -> Result<(), String> {
    let list_text = std::fs::read_to_string("herramientas/lugares_que_parpadean.json")
        .map_err(|e| format!("No se pudo leer herramientas/lugares_que_parpadean.json: {e}"))?;
    let list: FlickerList = serde_json::from_str(&list_text)
        .map_err(|e| format!("Error parseando lugares_que_parpadean.json: {e}"))?;

    let w = 480u32;
    let h = 270u32;
    let mut cam = Camera::new(w, h);
    let layers = LayerVisibility {
        buildings: true,
        roads: true,
        labels: false,
        borders: false,
    };
    let day = 1.0_f32; // Daylight exposes terrain & building z-fighting most clearly
    let dusk = 0.0_f32;

    // Helper: render 8 micro-shifted frames (< 0.5 px shift between consecutive frames) at (x_game, y_game, dist)
    let mut eval_view = |x_game: f32, y_game: f32, dist: f32| -> Result<u64, String> {
        let mut frames = Vec::with_capacity(8);
        let base_target = Vec3::new(x_game, 10.0, -y_game);
        let base_yaw = 0.42_f32;
        // Polar angle from +Y: ~0.55 rad (~31.5 deg from vertical) shows walls, roofs, and terrain
        // cleanly focused on the tested spot rather than grazing the far 15 km horizon.
        let base_pitch = 0.55_f32;
        for k in 0..8 {
            let fk = (k as f32) * 0.000045;
            let fp = (k as f32) * 0.000015;
            cam.set_exact(base_target, dist, base_yaw + fk, base_pitch + fp);
            let rgba = renderer.render_map_offscreen_rgba(w, h, &cam, day, dusk, layers, false)?;
            frames.push(rgba);
        }
        Ok(count_flicker_pixels(&frames, w, h))
    };

    let mut total_px = 0u64;
    let mut terrain_px = 0u64;
    let mut bld_px = 0u64;
    let mut dist300_px = 0u64;
    let mut dist1000_px = 0u64;
    let mut dist3000_px = 0u64;
    let mut total_views = 0usize;
    let mut per_spot: Vec<SpotMeasurement> = Vec::new();

    println!(
        "Midendo parpadeo ({phase}): {} terreno + {} edificios + casos principales...",
        list.terreno.len(),
        list.edificios.len()
    );

    // 1. All 20 terrain spots at 300, 1000, 3000 m
    for spot in &list.terreno {
        for &dist in &[300.0_f32, 1000.0, 3000.0] {
            let c = eval_view(spot.x, spot.y, dist)?;
            total_px += c;
            terrain_px += c;
            if dist < 500.0 {
                dist300_px += c;
            } else if dist < 1500.0 {
                dist1000_px += c;
            } else {
                dist3000_px += c;
            }
            total_views += 1;
            per_spot.push(SpotMeasurement {
                tipo: "terreno".into(),
                nombre: spot.cerca_de.clone(),
                x: spot.x,
                y: spot.y,
                dist_m: dist,
                pixeles_parpadean: c,
            });
        }
    }

    // 2. All building spots from lugares_que_parpadean.json at 300, 1000, 3000 m
    for spot in &list.edificios {
        for &dist in &[300.0_f32, 1000.0, 3000.0] {
            let c = eval_view(spot.x, spot.y, dist)?;
            total_px += c;
            bld_px += c;
            if dist < 500.0 {
                dist300_px += c;
            } else if dist < 1500.0 {
                dist1000_px += c;
            } else {
                dist3000_px += c;
            }
            total_views += 1;
            per_spot.push(SpotMeasurement {
                tipo: "edificios".into(),
                nombre: spot.cerca_de.clone(),
                x: spot.x,
                y: spot.y,
                dist_m: dist,
                pixeles_parpadean: c,
            });
        }
    }

    // 3. Dedicated measurements: Jason's house (-2350, -5537) at 100m & 300m,
    //    and Mount Hailes Club (-1039, 5389) at 300m, 1000m, 3000m
    let jason_100 = eval_view(-2350.0, -5537.0, 100.0)?;
    let jason_300 = eval_view(-2350.0, -5537.0, 300.0)?;
    let mh_300 = eval_view(-1039.0, 5389.0, 300.0)?;
    let mh_1000 = eval_view(-1039.0, 5389.0, 1000.0)?;
    let mh_3000 = eval_view(-1039.0, 5389.0, 3000.0)?;

    per_spot.sort_by(|a, b| b.pixeles_parpadean.cmp(&a.pixeles_parpadean));
    per_spot.truncate(20);

    let summary = PhaseSummary {
        total_lugares_probados: list.terreno.len() + list.edificios.len(),
        total_vistas: total_views,
        total_pixeles_parpadean: total_px,
        terreno_pixeles: terrain_px,
        edificios_pixeles: bld_px,
        casa_jason_100m: jason_100,
        casa_jason_300m: jason_300,
        mount_hailes_300m: mh_300,
        mount_hailes_1000m: mh_1000,
        mount_hailes_3000m: mh_3000,
        top_lugares: per_spot,
    };

    println!(
        "PARPADEO [{phase}]: total={total_px} px (terreno={terrain_px}, edificios={bld_px} | 300m={dist300_px}, 1000m={dist1000_px}, 3000m={dist3000_px}) | Casa Jason 100m={jason_100}, 300m={jason_300} | Mount Hailes 300m={mh_300}, 1000m={mh_1000}, 3000m={mh_3000}"
    );

    // Optional visual captures (1280x720) of Mount Hailes, Jason's house, and top 5 largest spots
    if let Some(dir) = captures_dir {
        let _ = std::fs::create_dir_all(dir);
        let cw = 1280u32;
        let ch = 720u32;
        let mut cap_cam = Camera::new(cw, ch);
        let shots: [(&str, f32, f32, f32); 10] = [
            ("mount_hailes_300m", -1039.0, 5389.0, 300.0),
            ("mount_hailes_1000m", -1039.0, 5389.0, 1000.0),
            ("casa_jason_100m", -2350.0, -5537.0, 100.0),
            ("casa_jason_300m", -2350.0, -5537.0, 300.0),
            ("top1_ocean_beach", 1960.0, -320.0, 300.0),
            ("top2_big_pine", -5240.0, -1160.0, 300.0),
            ("top3_oldby_island", 2000.0, 1560.0, 300.0),
            ("top4_ambrosia", -2960.0, 4720.0, 300.0),
            ("top5_rio_leith", -320.0, 3720.0, 300.0),
            ("leaf_links_1000m", 600.0, 2400.0, 1000.0),
        ];
        for (name, gx, gy, dist) in shots {
            cap_cam.set_exact(Vec3::new(gx, 10.0, -gy), dist, 0.42, 0.62);
            let rgba =
                renderer.render_map_offscreen_rgba(cw, ch, &cap_cam, day, dusk, layers, true)?;
            let out_p = dir.join(format!("{name}_{phase}.png"));
            image::save_buffer(&out_p, &rgba, cw, ch, image::ColorType::Rgba8)
                .map_err(|e| format!("Error guardando {}: {e}", out_p.display()))?;
        }
        println!("Capturas de parpadeo ({phase}) guardadas en {}", dir.display());
    }

    // Merge into resultados/parpadeo.json
    let mut report: FlickerReport = if report_path.exists() {
        std::fs::read_to_string(report_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        FlickerReport::default()
    };
    report.resolucion_prueba = [w, h];
    report.cuadros_por_vista = 8;
    if phase == "antes" {
        report.antes = Some(summary);
    } else {
        report.despues = Some(summary);
    }
    if let (Some(a), Some(d)) = (&report.antes, &report.despues) {
        let pct = |before: u64, after: u64| -> f64 {
            if before == 0 {
                100.0
            } else {
                ((before as f64 - after as f64) / before as f64) * 100.0
            }
        };
        report.reduccion_pct = Some(pct(a.total_pixeles_parpadean, d.total_pixeles_parpadean));
        report.reduccion_terreno_pct = Some(pct(a.terreno_pixeles, d.terreno_pixeles));
        report.reduccion_edificios_pct = Some(pct(a.edificios_pixeles, d.edificios_pixeles));
        report.reduccion_casa_jason_pct = Some(pct(
            a.casa_jason_100m + a.casa_jason_300m,
            d.casa_jason_100m + d.casa_jason_300m,
        ));
    }

    if let Some(parent) = report_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    std::fs::write(report_path, json).map_err(|e| e.to_string())?;
    println!("Reporte de parpadeo guardado en {}", report_path.display());
    Ok(())
}
