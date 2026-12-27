use egui::Rect;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct RecordedRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Default, Clone)]
pub struct LayoutRecorder {
    pub active: bool,
    pub items: BTreeMap<String, RecordedRect>,
}

impl LayoutRecorder {
    pub fn begin_frame(&mut self, active: bool) {
        self.active = active;
        self.items.clear();
    }

    pub fn record(&mut self, id: &str, rect: Rect) {
        if !self.active {
            return;
        }
        self.items.insert(
            id.to_string(),
            RecordedRect {
                x: rect.min.x.round(),
                y: rect.min.y.round(),
                w: rect.width().round(),
                h: rect.height().round(),
            },
        );
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let is_json = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("json"))
            .unwrap_or(false);
        if is_json {
            let text = serde_json::to_string_pretty(&self.items).map_err(|e| e.to_string())?;
            std::fs::write(path, text).map_err(|e| e.to_string())
        } else {
            let mut out = String::new();
            for (id, r) in &self.items {
                out.push_str(&format!(
                    "{id} {},{},{},{}\n",
                    r.x as i32, r.y as i32, r.w as i32, r.h as i32
                ));
            }
            std::fs::write(path, out).map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn parse_boxes(text: &str) -> (HashMap<String, [i32; 4]>, Vec<[i32; 4]>, Vec<[i32; 4]>) {
        let mut map = HashMap::new();
        let mut group_heads = Vec::new();
        let mut fd_cats = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            let mut parts = trimmed.split_whitespace();
            let Some(key) = parts.next() else { continue };
            if !key.starts_with('#') && !key.starts_with('.') {
                continue;
            }
            let Some(coords) = parts.next() else { continue };
            let nums: Vec<i32> = coords
                .split(',')
                .filter_map(|s| s.parse::<i32>().ok())
                .collect();
            if nums.len() == 4 {
                let rect = [nums[0], nums[1], nums[2], nums[3]];
                if key == ".fd-group-head" {
                    group_heads.push(rect);
                } else if key == ".fd-cat" {
                    fd_cats.push(rect);
                }
                map.entry(key.to_string()).or_insert(rect);
            }
        }
        (map, group_heads, fd_cats)
    }

    #[test]
    // El clasico ya no copia la barra ni el panel de la app anterior (pedido del usuario)
    #[ignore = "la referencia es el diseño anterior del estilo clásico"]
    fn recorded_positions_match_reference_within_3px() {
        let pairs = [
            (
                "referencia/app_actual/pantallas/01_general.txt",
                "resultados/orden_3/01_general_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/02_capas.txt",
                "resultados/orden_3/02_capas_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/03_misterios.txt",
                "resultados/orden_3/03_misterios_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/04_buscador.txt",
                "resultados/orden_3/04_buscador_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/05_ficha_foto.txt",
                "resultados/orden_3/05_ficha_foto_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/06_ficha_clave.txt",
                "resultados/orden_3/06_ficha_clave_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/07_ficha_misterio.txt",
                "resultados/orden_3/07_ficha_misterio_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/08_ficha_carta.txt",
                "resultados/orden_3/08_ficha_carta_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/09_marcador.txt",
                "resultados/orden_3/09_marcador_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/10_jugar.txt",
                "resultados/orden_3/10_jugar_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/11_condado_menu.txt",
                "resultados/orden_3/11_condado_menu_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/12_mods_juego.txt",
                "resultados/orden_3/12_mods_juego_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/13_mods_mapa.txt",
                "resultados/orden_3/13_mods_mapa_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/14_mods_telefono.txt",
                "resultados/orden_3/14_mods_telefono_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/15_configurar_jugar.txt",
                "resultados/orden_3/15_configurar_jugar_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/16_config_idioma.txt",
                "resultados/orden_3/16_config_idioma_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/17_config_actualizaciones.txt",
                "resultados/orden_3/17_config_actualizaciones_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/18_config_celular.txt",
                "resultados/orden_3/18_config_celular_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/19_config_en.txt",
                "resultados/orden_3/19_config_en_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/20_general_en.txt",
                "resultados/orden_3/20_general_en_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/21_ayuda_funciones.txt",
                "resultados/orden_3/21_ayuda_funciones_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/22_ayuda_atajos.txt",
                "resultados/orden_3/22_ayuda_atajos_pos.txt",
            ),
            (
                "referencia/app_actual/pantallas/23_ventana_1100x700.txt",
                "resultados/orden_3/23_ventana_1100x700_pos.txt",
            ),
        ];

        let mut checked = 0usize;
        let mut failures = Vec::new();
        for (ref_p, our_p) in pairs {
            if !Path::new(our_p).exists() {
                failures.push(format!("FALTA archivo de posiciones: {our_p}"));
                continue;
            }
            let (ref_map, ref_groups, ref_cats) =
                parse_boxes(&std::fs::read_to_string(ref_p).unwrap());
            let (our_map, _, _) = parse_boxes(&std::fs::read_to_string(our_p).unwrap());
            for (k, b) in &ref_map {
                if !k.starts_with('#') {
                    // Check recorded class selectors when present in our_map
                    if let Some(a) = our_map.get(k) {
                        checked += 1;
                        let max_diff = (a[0] - b[0])
                            .abs()
                            .max((a[1] - b[1]).abs())
                            .max((a[2] - b[2]).abs())
                            .max((a[3] - b[3]).abs());
                        if max_diff > 3 {
                            failures.push(format!(
                                "{our_p} {k}: ours={a:?} ref={b:?} diff={max_diff}px"
                            ));
                        }
                    }
                    continue;
                }
                let Some(a) = our_map.get(k) else {
                    failures.push(format!("{our_p} FALTA medir {k} (ref={b:?})"));
                    continue;
                };
                checked += 1;
                let max_diff = (a[0] - b[0])
                    .abs()
                    .max((a[1] - b[1]).abs())
                    .max((a[2] - b[2]).abs())
                    .max((a[3] - b[3]).abs());
                if max_diff > 3 {
                    failures.push(format!(
                        "{our_p} {k}: ours={a:?} ref={b:?} diff={max_diff}px"
                    ));
                }
            }

            // The county menu has no `#ids`: without this the screen passed with nothing measured.
            if ref_p.ends_with("11_condado_menu.txt") {
                for key in [".county-menu", ".county-menu-inner"] {
                    if !our_map.contains_key(key) {
                        failures.push(format!("{our_p} FALTA medir {key}"));
                    }
                }
            }

            // Also verify visible filter group headers (.fd-group-head[i]) and category rows (.fd-cat[i])
            if ref_p.ends_with("01_general.txt") || ref_p.ends_with("20_general_en.txt") {
                for (gi, b) in ref_groups.iter().take(2).enumerate() {
                    let key = format!(".fd-group-head[{gi}]");
                    let Some(a) = our_map.get(&key) else {
                        failures.push(format!("{our_p} FALTA medir {key} (ref={b:?})"));
                        continue;
                    };
                    checked += 1;
                    let max_diff = (a[0] - b[0])
                        .abs()
                        .max((a[1] - b[1]).abs())
                        .max((a[2] - b[2]).abs())
                        .max((a[3] - b[3]).abs());
                    if max_diff > 3 {
                        failures.push(format!(
                            "{our_p} {key}: ours={a:?} ref={b:?} diff={max_diff}px"
                        ));
                    }
                }
                for (ci, b) in ref_cats.iter().take(11).enumerate() {
                    let key = format!(".fd-cat[{ci}]");
                    let Some(a) = our_map.get(&key) else {
                        failures.push(format!("{our_p} FALTA medir {key} (ref={b:?})"));
                        continue;
                    };
                    checked += 1;
                    let max_diff = (a[0] - b[0])
                        .abs()
                        .max((a[1] - b[1]).abs())
                        .max((a[2] - b[2]).abs())
                        .max((a[3] - b[3]).abs());
                    if max_diff > 3 {
                        failures.push(format!(
                            "{our_p} {key}: ours={a:?} ref={b:?} diff={max_diff}px"
                        ));
                    }
                }
            }
        }
        assert!(
            failures.is_empty(),
            "Diferencias > 3 px en posiciones ({} verificadas):\n{}",
            checked,
            failures.join("\n")
        );
    }
}
