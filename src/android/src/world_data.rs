use glam::Vec3;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

// ---- 1. ZONAS / LABELS (labels_es.json) ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelKind {
    State,
    County,
    Subregion,
    Ocean,
    Water,
    City,
    Town,
    District,
    Poi,
}

#[derive(Debug, Clone)]
pub struct MapLabel {
    pub name: String,
    pub name_en: String,
    pub world_pos: Vec3,
    pub kind: LabelKind,
    pub min_d: f32,
    pub max_d: f32,
    pub priority: u8,
    /// Lugar en el archivo: el buscador los muestra en ese orden
    pub order: usize,
}

#[derive(Deserialize)]
struct RawLabel {
    name: String,
    #[serde(default)]
    en: Option<String>,
    x: f32,
    y: f32,
    #[serde(default)]
    z: f32,
    #[serde(default)]
    tier: u64,
}

fn classify_label(tier: u64) -> (LabelKind, f32, f32, u8) {
    match tier {
        2249220043 => (LabelKind::State, 5500.0, 40000.0, 100),
        3638264472 => (LabelKind::County, 3200.0, 28000.0, 90),
        384947247 => (LabelKind::Subregion, 2200.0, 11000.0, 75),
        4257604266 => (LabelKind::Ocean, 2500.0, 40000.0, 85),
        838826452 => (LabelKind::Water, 900.0, 12000.0, 65),
        600431977 => (LabelKind::Water, 300.0, 6500.0, 50),
        4085683193 | 321686053 => (LabelKind::City, 800.0, 14000.0, 82),
        4150491568 => (LabelKind::Town, 500.0, 9500.0, 70),
        585780812 => (LabelKind::District, 250.0, 5500.0, 55),
        2113677618 | 3515824377 => (LabelKind::District, 180.0, 4200.0, 45),
        _ => (LabelKind::Poi, 120.0, 3200.0, 30),
    }
}

pub fn load_labels(data_dir: &Path) -> Result<Vec<MapLabel>, String> {
    let path = data_dir.join("labels_es.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
    load_labels_from_str(&text)
}

pub fn load_labels_from_str(text: &str) -> Result<Vec<MapLabel>, String> {
    let raw: Vec<RawLabel> = serde_json::from_str(text)
        .map_err(|e| format!("Error parseando labels_es.json: {e}"))?;

    let mut labels: Vec<MapLabel> = raw
        .into_iter()
        .map(|l| {
            let (kind, min_d, max_d, priority) = classify_label(l.tier);
            let name_en = l
                .en
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| l.name.clone());
            MapLabel {
                name: l.name,
                name_en,
                world_pos: Vec3::new(l.x, l.z.max(5.0) + 18.0, -l.y),
                kind,
                min_d,
                max_d,
                priority,
                order: 0,
            }
        })
        .collect();

    for (i, l) in labels.iter_mut().enumerate() {
        l.order = i;
    }
    // Sort highest priority first so collision checks always keep important names stable
    labels.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.name.cmp(&b.name)));
    Ok(labels)
}

// ---- 2. CALLES (streets.json) ----

const STREET_CELL: f32 = 256.0;

#[derive(Debug, Clone, Copy)]
struct StreetSeg {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    name_idx: usize,
}

#[derive(Deserialize)]
struct RawStreets {
    names: Vec<String>,
    segs: Vec<Vec<f32>>,
}

pub struct StreetIndex {
    names: Vec<String>,
    lookup_pos: Vec<Option<(f32, f32)>>,
    grid: HashMap<(i32, i32), Vec<StreetSeg>>,
}

impl StreetIndex {
    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let path = data_dir.join("streets.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
        Self::load_from_str(&text)
    }

    pub fn load_from_str(text: &str) -> Result<Self, String> {
        let raw: RawStreets = serde_json::from_str(text)
            .map_err(|e| format!("Error parseando streets.json: {e}"))?;

        let mut lookup_pos: Vec<Option<(f32, f32)>> = vec![None; raw.names.len()];
        let mut grid: HashMap<(i32, i32), Vec<StreetSeg>> = HashMap::with_capacity(4096);
        for s in raw.segs {
            if s.len() < 5 {
                continue;
            }
            let (x1, y1, x2, y2, name_idx) = (s[0], s[1], s[2], s[3], s[4] as usize);
            if name_idx < lookup_pos.len() && lookup_pos[name_idx].is_none() {
                lookup_pos[name_idx] = Some(((x1 + x2) * 0.5, (y1 + y2) * 0.5));
            }
            let seg = StreetSeg {
                x1,
                y1,
                x2,
                y2,
                name_idx,
            };
            let gx0 = (x1.min(x2) / STREET_CELL).floor() as i32;
            let gx1 = (x1.max(x2) / STREET_CELL).floor() as i32;
            let gy0 = (y1.min(y2) / STREET_CELL).floor() as i32;
            let gy1 = (y1.max(y2) / STREET_CELL).floor() as i32;
            for gx in gx0..=gx1 {
                for gy in gy0..=gy1 {
                    grid.entry((gx, gy)).or_default().push(seg);
                }
            }
        }
        Ok(Self {
            names: raw.names,
            lookup_pos,
            grid,
        })
    }

    /// Returns streets whose name contains lowercase `query` (up to `limit`) with `(name, gx, gy)`.
    pub fn search(&self, query_lower: &str, limit: usize) -> Vec<(&str, f32, f32)> {
        let mut out = Vec::new();
        for (i, name) in self.names.iter().enumerate() {
            if out.len() >= limit {
                break;
            }
            if name.to_lowercase().contains(query_lower) {
                if let Some((x, y)) = self.lookup_pos.get(i).copied().flatten() {
                    out.push((name.as_str(), x, y));
                }
            }
        }
        out
    }

    /// Finds the nearest street name to GTA VI coordinates `(wx, wy)` within `max_dist` meters.
    pub fn nearest(&self, wx: f32, wy: f32, max_dist: f32) -> Option<&str> {
        let gx = (wx / STREET_CELL).floor() as i32;
        let gy = (wy / STREET_CELL).floor() as i32;
        let mut best_d2 = max_dist * max_dist;
        let mut best_idx: Option<usize> = None;

        for dx in -1..=1 {
            for dy in -1..=1 {
                let Some(bucket) = self.grid.get(&(gx + dx, gy + dy)) else {
                    continue;
                };
                for s in bucket {
                    let vx = s.x2 - s.x1;
                    let vy = s.y2 - s.y1;
                    let len2 = vx * vx + vy * vy;
                    let t = if len2 > 0.0 {
                        (((wx - s.x1) * vx + (wy - s.y1) * vy) / len2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let px = s.x1 + t * vx;
                    let py = s.y1 + t * vy;
                    let d2 = (wx - px) * (wx - px) + (wy - py) * (wy - py);
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_idx = Some(s.name_idx);
                    }
                }
            }
        }
        best_idx.and_then(|i| self.names.get(i).map(|s| s.as_str()))
    }
}

/// Finds the nearest local map zone/neighborhood label to GTA VI coordinates `(gx, gy)`.
pub fn nearest_neighborhood<'a>(labels: &'a [MapLabel], gx: f32, gy: f32) -> &'a str {
    let mut best: Option<(&str, f32)> = None;
    for l in labels {
        if matches!(l.kind, LabelKind::State | LabelKind::Ocean) {
            continue;
        }
        let dx = l.world_pos.x - gx;
        let dy = (-l.world_pos.z) - gy;
        let d2 = dx * dx + dy * dy;
        // Prefer local districts/cities over huge county labels when close
        let weight = match l.kind {
            LabelKind::District | LabelKind::Town | LabelKind::City | LabelKind::Poi => 1.0,
            LabelKind::Subregion | LabelKind::Water => 1.5,
            LabelKind::County => 3.5,
            _ => 10.0,
        };
        let score = d2 * weight;
        if best.map(|(_, s)| score < s).unwrap_or(true) {
            best = Some((l.name.as_str(), score));
        }
    }
    best.map(|(n, _)| n).unwrap_or("Leonida")
}

// ---- 3. CONDADOS Y LÍMITES (county_borders.json) ----

#[derive(Debug, Clone, Deserialize)]
pub struct CountyView {
    pub x: f32,
    pub y: f32,
    pub d: f32,
    #[allow(dead_code)]
    pub pitch: f32,
    #[allow(dead_code)]
    pub yaw: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CountyPlace {
    pub name: String,
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_place_d")]
    pub d: f32,
    #[serde(default)]
    pub tag: String,
}

fn default_place_d() -> f32 {
    1800.0
}

#[derive(Debug, Clone, Deserialize)]
pub struct CountyInfo {
    pub id: String,
    pub short: String,
    pub name: String,
    pub view: CountyView,
    #[serde(default)]
    pub places: Vec<CountyPlace>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CountyBorder {
    #[allow(dead_code)]
    pub id: String,
    pub pts: Vec<[f32; 3]>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CountyAreas {
    pub cell: f32,
    pub x0: f32,
    pub y1: f32,
    pub runs: HashMap<String, Vec<i32>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CountyData {
    pub borders: Vec<CountyBorder>,
    pub counties: Vec<CountyInfo>,
    pub areas: CountyAreas,
}

/// Smoothly blurred occupancy mask for one county, rendered as a single UV-mapped quad
/// with bilinear filtering + smoothstep in `overlay.wgsl` so edges have zero staircase steps.
pub struct CountyField {
    pub id: String,
    pub quad_verts: [[f32; 5]; 6], // [x, y, z, u, v]
    pub width: u32,
    pub height: u32,
    pub alpha: Vec<u8>,
}

/// Vertex for constant screen-width dashed border segments extruded in `overlay.wgsl`.
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ScreenLineVert {
    pub p0: [f32; 3],
    pub p1: [f32; 3],
    pub side_t: [f32; 2], // x = -1 or +1 perpendicular side, y = 0 (at p0) or 1 (at p1)
}

impl CountyData {
    /// Condado (posición en `counties`) del punto. Las zonas no cubren calles ni agua,
    /// así que se toma la más cercana.
    pub fn index_at(&self, x: f32, y: f32) -> Option<usize> {
        let a = &self.areas;
        let (col, row) = (((x - a.x0) / a.cell).floor() as i32, ((a.y1 - y) / a.cell).floor() as i32);
        let mut best = (i32::MAX, None);
        for (i, c) in self.counties.iter().enumerate() {
            for r in a.runs.get(&c.id).into_iter().flat_map(|r| r.chunks_exact(3)) {
                let dc = (r[1] - col).max(col - r[2]).max(0);
                let d = (r[0] - row).pow(2) + dc.pow(2);
                if d < best.0 {
                    best = (d, Some(i));
                }
            }
        }
        best.1
    }

    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let path = data_dir.join("county_borders.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
        Self::load_from_str(&text)
    }

    pub fn load_from_str(text: &str) -> Result<Self, String> {
        serde_json::from_str(text)
            .map_err(|e| format!("Error parseando county_borders.json: {e}"))
    }

    /// Flat 2D framing (target, distance) that shows the whole county in the part of the
    /// screen left free by the side panel (`left_px`) and the top bar (`top_px`).
    pub fn frame_2d(
        &self,
        id: &str,
        viewport: glam::Vec2,
        left_px: f32,
        top_px: f32,
        fov_y: f32,
    ) -> Option<(Vec3, f32)> {
        let runs = self.areas.runs.get(id)?;
        let a = &self.areas;
        let (mut x0, mut x1) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut z0, mut z1) = (f32::INFINITY, f32::NEG_INFINITY);
        for r in runs.chunks_exact(3) {
            x0 = x0.min(a.x0 + r[1] as f32 * a.cell);
            x1 = x1.max(a.x0 + (r[2] + 1) as f32 * a.cell);
            z0 = z0.min(-(a.y1 - r[0] as f32 * a.cell));
            z1 = z1.max(-(a.y1 - (r[0] + 1) as f32 * a.cell));
        }
        if x0 >= x1 || z0 >= z1 {
            return None;
        }
        let free_w = (viewport.x - left_px).max(viewport.x * 0.3).max(1.0);
        let free_h = (viewport.y - top_px).max(viewport.y * 0.3).max(1.0);
        // World meters per pixel, with a 12% margin around the county
        let mpp = ((x1 - x0) / free_w).max((z1 - z0) / free_h) * 1.12;
        let dist = mpp * viewport.y / (2.0 * (fov_y * 0.5).tan());
        let target = Vec3::new(
            (x0 + x1) * 0.5 - (viewport.x - free_w) * 0.5 * mpp,
            0.0,
            (z0 + z1) * 0.5 - (viewport.y - free_h) * 0.5 * mpp,
        );
        Some((target, dist))
    }

    /// Builds a smooth, anti-aliased occupancy texture (`R8Unorm`) + single quad per county
    /// so county hover/selection shading has organic, staircase-free boundaries at any zoom.
    pub fn build_smooth_area_fields(&self) -> Vec<CountyField> {
        let c = self.areas.cell;
        let x_orig = self.areas.x0;
        let y_orig = self.areas.y1;
        let y_h = 3.0_f32;
        const PAD: i32 = 4;

        let mut out = Vec::with_capacity(self.areas.runs.len());
        for (id, runs) in &self.areas.runs {
            if runs.len() < 3 {
                continue;
            }
            let (mut r_min, mut r_max) = (i32::MAX, i32::MIN);
            let (mut c_min, mut c_max) = (i32::MAX, i32::MIN);
            for ch in runs.chunks_exact(3) {
                r_min = r_min.min(ch[0]);
                r_max = r_max.max(ch[0]);
                c_min = c_min.min(ch[1]);
                c_max = c_max.max(ch[2]);
            }
            if r_min > r_max || c_min > c_max {
                continue;
            }
            let r0 = r_min - PAD;
            let c0 = c_min - PAD;
            let w = (c_max - c_min + 1 + 2 * PAD) as usize;
            let h = (r_max - r_min + 1 + 2 * PAD) as usize;
            let mut buf = vec![0.0_f32; w * h];
            for ch in runs.chunks_exact(3) {
                let row = (ch[0] - r0) as usize;
                let ca = (ch[1] - c0) as usize;
                let cb = (ch[2] - c0) as usize;
                let base = row * w;
                for col in ca..=cb {
                    buf[base + col] = 1.0;
                }
            }

            // 3 passes of separable [1, 2, 1]/4 Gaussian blur turns blocky grid cells into
            // a smooth continuous signed-like field; smoothstep(0.42, 0.58) in the shader
            // recovers a crisp, smooth contour with zero staircase steps.
            let mut tmp = vec![0.0_f32; w * h];
            for _ in 0..3 {
                // Horizontal pass
                for y in 0..h {
                    let row = y * w;
                    for x in 1..(w - 1) {
                        tmp[row + x] =
                            0.25 * buf[row + x - 1] + 0.5 * buf[row + x] + 0.25 * buf[row + x + 1];
                    }
                }
                // Vertical pass
                for y in 1..(h - 1) {
                    let row = y * w;
                    for x in 0..w {
                        buf[row + x] =
                            0.25 * tmp[row - w + x] + 0.5 * tmp[row + x] + 0.25 * tmp[row + w + x];
                    }
                }
            }

            let alpha: Vec<u8> = buf
                .into_iter()
                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                .collect();

            let wx0 = x_orig + c0 as f32 * c;
            let wx1 = x_orig + (c0 + w as i32) as f32 * c;
            let wz0 = -(y_orig - r0 as f32 * c);
            let wz1 = -(y_orig - (r0 + h as i32) as f32 * c);

            let quad_verts = [
                [wx0, y_h, wz0, 0.0, 0.0],
                [wx0, y_h, wz1, 0.0, 1.0],
                [wx1, y_h, wz1, 1.0, 1.0],
                [wx0, y_h, wz0, 0.0, 0.0],
                [wx1, y_h, wz1, 1.0, 1.0],
                [wx1, y_h, wz0, 1.0, 0.0],
            ];
            out.push(CountyField {
                id: id.clone(),
                quad_verts,
                width: w as u32,
                height: h as u32,
                alpha,
            });
        }
        out
    }

    /// Builds screen-space-extruded dashed border vertices so county borders keep a uniform
    /// pixel thickness regardless of zoom distance.
    pub fn build_border_line_verts(&self) -> Vec<ScreenLineVert> {
        let mut verts = Vec::new();
        for border in &self.borders {
            let pts = &border.pts;
            if pts.len() < 2 {
                continue;
            }
            for i in 0..pts.len() - 1 {
                let a = Vec3::new(pts[i][0], pts[i][2].max(6.0) + 12.0, -pts[i][1]);
                let b = Vec3::new(pts[i + 1][0], pts[i + 1][2].max(6.0) + 12.0, -pts[i + 1][1]);
                if (b - a).length_squared() < 1.0 {
                    continue;
                }
                // Sub-segment dash: 66% drawn, 34% gap
                let p0 = a.to_array();
                let p1 = a.lerp(b, 0.66).to_array();
                verts.push(ScreenLineVert { p0, p1, side_t: [-1.0, 0.0] });
                verts.push(ScreenLineVert { p0, p1, side_t: [1.0, 0.0] });
                verts.push(ScreenLineVert { p0, p1, side_t: [1.0, 1.0] });
                verts.push(ScreenLineVert { p0, p1, side_t: [-1.0, 0.0] });
                verts.push(ScreenLineVert { p0, p1, side_t: [1.0, 1.0] });
                verts.push(ScreenLineVert { p0, p1, side_t: [-1.0, 1.0] });
            }
        }
        verts
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LayerVisibility {
    pub buildings: bool,
    pub roads: bool,
    pub labels: bool,
    pub borders: bool,
}

impl Default for LayerVisibility {
    fn default() -> Self {
        Self {
            buildings: true,
            roads: true,
            labels: true,
            borders: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn streets_search_and_county_smooth_fields_work() {
        let streets = StreetIndex::load(Path::new("datos")).expect("streets load");
        let hits = streets.search("vice", 10);
        assert!(!hits.is_empty(), "Expected street matches for 'vice'");

        let counties = CountyData::load(Path::new("datos")).expect("counties load");
        let fields = counties.build_smooth_area_fields();
        assert_eq!(fields.len(), counties.counties.len());
        assert!(fields.iter().all(|f| !f.alpha.is_empty()));

        let border_verts = counties.build_border_line_verts();
        assert!(!border_verts.is_empty());
        assert_eq!(border_verts.len() % 6, 0);
    }
}
