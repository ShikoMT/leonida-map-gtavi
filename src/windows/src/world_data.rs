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
    let raw: Vec<RawLabel> = serde_json::from_str(&text)
        .map_err(|e| format!("Error parseando {}: {e}", path.display()))?;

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
        let raw: RawStreets = serde_json::from_str(&text)
            .map_err(|e| format!("Error parseando {}: {e}", path.display()))?;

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
    /// Contorno cerrado de cada condado: [x, y, z]. Los vecinos comparten los mismos puntos.
    #[serde(default)]
    pub outlines: HashMap<String, Vec<[f32; 3]>>,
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

/// Tramo de límite. `s`: metros recorridos hasta sus dos puntas, para que el punteado siga en las curvas.
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BorderVert {
    pub p0: [f32; 3],
    pub p1: [f32; 3],
    pub side_t: [f32; 2],
    pub s: [f32; 2],
}

/// Límites listos para dibujar: todos juntos y después cada condado solo.
pub struct BorderLines {
    pub verts: Vec<BorderVert>,
    pub all: std::ops::Range<u32>,
    pub one: HashMap<String, std::ops::Range<u32>>,
}

fn inside(x: f32, y: f32, poly: &[[f32; 3]]) -> bool {
    let mut r = false;
    let mut b = poly[poly.len() - 1];
    for &a in poly {
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            r = !r;
        }
        b = a;
    }
    r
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
    fn outline(&self, id: &str) -> Option<&[[f32; 3]]> {
        self.outlines.get(id).map(|o| o.as_slice()).filter(|o| o.len() > 2)
    }

    /// Condado que tiene el punto adentro de su contorno (en el mar, ninguno).
    pub fn inside_at(&self, x: f32, y: f32) -> Option<&str> {
        self.counties.iter().find(|c| self.outline(&c.id).is_some_and(|o| inside(x, y, o))).map(|c| c.id.as_str())
    }

    /// Condado (posición en `counties`) del punto. Afuera de todos los contornos, el de la zona
    /// más cercana.
    pub fn index_at(&self, x: f32, y: f32) -> Option<usize> {
        if let Some(i) = self.counties.iter().position(|c| self.outline(&c.id).is_some_and(|o| inside(x, y, o))) {
            return Some(i);
        }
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
        serde_json::from_str(&text)
            .map_err(|e| format!("Error parseando {}: {e}", path.display()))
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
        for p in self.outline(id).into_iter().flatten() {
            (x0, x1) = (x0.min(p[0]), x1.max(p[0]));
            (z0, z1) = (z0.min(-p[1]), z1.max(-p[1]));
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

    /// Máscara de cada condado: cuánto de cada celda queda adentro del contorno. El sombreador
    /// oscurece lo de afuera, por eso el cuadrado se estira mucho más allá del mapa.
    pub fn build_area_fields(&self) -> Vec<CountyField> {
        const CELL: f32 = 16.0;
        const SUB: usize = 4;
        const FAR: f32 = 120_000.0;
        let mut out = Vec::new();
        for c in &self.counties {
            let Some(o) = self.outline(&c.id) else { continue };
            let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
            for p in o {
                for i in 0..2 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
            // Un marco vacío: el borde de la textura se repite hacia afuera
            let (x0, y1) = (lo[0] - 3.0 * CELL, hi[1] + 3.0 * CELL);
            let w = ((hi[0] - x0) / CELL).ceil() as usize + 3;
            let h = ((y1 - lo[1]) / CELL).ceil() as usize + 3;
            let mut sum = vec![0u16; w * h];
            let step = CELL / SUB as f32;
            let mut cross: Vec<f32> = Vec::new();
            for sy in 0..h * SUB {
                let y = y1 - (sy as f32 + 0.5) * step;
                cross.clear();
                let mut b = o[o.len() - 1];
                for &a in o {
                    if (a[1] > y) != (b[1] > y) {
                        cross.push((b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]);
                    }
                    b = a;
                }
                cross.sort_by(f32::total_cmp);
                for pair in cross.chunks_exact(2) {
                    let from = ((pair[0] - x0) / step - 0.5).ceil().max(0.0) as usize;
                    let to = (((pair[1] - x0) / step - 0.5).ceil().max(0.0) as usize).min(w * SUB);
                    for sx in from..to {
                        sum[sy / SUB * w + sx / SUB] += 1;
                    }
                }
            }
            let full = (SUB * SUB) as u32;
            let alpha = sum.into_iter().map(|v| (v as u32 * 255 / full) as u8).collect();
            let (wf, hf) = (w as f32 * CELL, h as f32 * CELL);
            let at = |x: f32, y: f32| [x, 3.0, -y, (x - x0) / wf, (y1 - y) / hf];
            let (a, b, c2, d) = (at(-FAR, FAR), at(-FAR, -FAR), at(FAR, -FAR), at(FAR, FAR));
            out.push(CountyField { id: c.id.clone(), quad_verts: [a, b, c2, a, c2, d], width: w as u32, height: h as u32, alpha });
        }
        out
    }

    /// Límites de ancho y punteado parejos en pantalla. En la vista de todos, el borde que comparten
    /// dos condados va una sola vez.
    pub fn build_border_lines(&self) -> BorderLines {
        let mut verts = Vec::new();
        let mut line = |pts: &[[f32; 3]], closed: bool, skip: &dyn Fn(f32, f32) -> bool| {
            let from = verts.len() as u32;
            let mut s = 0.0;
            for i in 0..pts.len() - !closed as usize {
                let (p, q) = (pts[i], pts[(i + 1) % pts.len()]);
                let a = Vec3::new(p[0], p[2].max(6.0) + 12.0, -p[1]);
                let b = Vec3::new(q[0], q[2].max(6.0) + 12.0, -q[1]);
                let l = (b - a).length();
                if l < 0.5 || skip((p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5) {
                    s += l;
                    continue;
                }
                for side_t in [[-1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]] {
                    verts.push(BorderVert { p0: a.to_array(), p1: b.to_array(), side_t, s: [s, s + l] });
                }
                s += l;
            }
            from..verts.len() as u32
        };
        let shapes: Vec<(&str, &[[f32; 3]])> = self.counties.iter().filter_map(|c| Some((c.id.as_str(), self.outline(&c.id)?))).collect();
        // Datos viejos, sin contornos: las líneas sueltas
        if shapes.is_empty() {
            for b in self.borders.iter().filter(|b| b.pts.len() > 1) {
                line(&b.pts, false, &|_, _| false);
            }
            let all = 0..verts.len() as u32;
            return BorderLines { verts, all, one: HashMap::new() };
        }
        let mut end = 0;
        for (i, (_, o)) in shapes.iter().enumerate() {
            end = line(o, true, &|x, y| shapes[..i].iter().any(|(_, t)| on_outline(x, y, t))).end;
        }
        let one = shapes.iter().map(|(id, o)| (id.to_string(), line(o, true, &|_, _| false))).collect();
        BorderLines { verts, all: 0..end, one }
    }
}

/// El punto cae sobre el contorno (a menos de 3 m).
fn on_outline(x: f32, y: f32, o: &[[f32; 3]]) -> bool {
    let p = glam::Vec2::new(x, y);
    (0..o.len()).any(|i| {
        let (a, b) = (o[i], o[(i + 1) % o.len()]);
        let (a, b) = (glam::Vec2::new(a[0], a[1]), glam::Vec2::new(b[0], b[1]));
        let d = b - a;
        let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        (a + d * t).distance_squared(p) < 9.0
    })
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
        let fields = counties.build_area_fields();
        assert_eq!(fields.len(), counties.counties.len());
        assert!(fields.iter().all(|f| !f.alpha.is_empty()));

        let lines = counties.build_border_lines();
        assert_eq!(lines.one.len(), counties.counties.len());
        assert!(lines.all.len() > 0 && lines.verts.len() % 6 == 0);
        // Lo compartido va una vez: todos juntos tienen menos tramos que la suma de cada uno
        assert!(lines.all.len() < lines.one.values().map(|r| r.len()).sum::<usize>());
        // Con datos sin contornos quedan las líneas sueltas
        let old = CountyData { outlines: HashMap::new(), ..counties.clone() }.build_border_lines();
        assert!(old.one.is_empty() && old.all.len() > 0);

        assert!(counties.inside_at(-90000.0, 0.0).is_none(), "en el mar no hay condado");
        for (id, x, y) in [("leonard", -1179.0, 3741.0), ("vicedale", 1586.0, 1879.0)] {
            assert_eq!(counties.inside_at(x, y), Some(id));
        }
        // Adentro de cada condado y en ninguno más
        for (x, y, id) in [(1500.0, -1500.0, "vicedale"), (-6300.0, 3600.0, "kelly"), (-1500.0, 5000.0, "leonard"), (-3500.0, 7600.0, "lummox"), (-7100.0, -7000.0, "mariana")] {
            let i = counties.index_at(x, y).unwrap();
            assert_eq!(counties.counties[i].id, id);
            assert_eq!(counties.outlines.values().filter(|o| inside(x, y, o)).count(), 1);
        }
        // La máscara es del condado: su centro lleno y el marco vacío
        for f in &fields {
            assert!(f.alpha.contains(&255));
            assert!(f.alpha[..f.width as usize].iter().all(|v| *v == 0));
        }
    }
}
