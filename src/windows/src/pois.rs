use crate::icons::PinShape;
use glam::Vec3;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct PoiGroup {
    pub id: String,
    pub name: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct PoiSubfilter {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub count: usize,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct PoiCategory {
    pub id: String,
    pub group: String,
    pub name: String,
    pub color: String,
    pub icon: String,
    #[serde(rename = "defaultOn", alias = "def", default)]
    pub default_on: bool,
    #[serde(default)]
    pub trackable: bool,
    #[serde(default)]
    pub count: usize,
    #[serde(default)]
    pub guide: String,
    #[serde(default)]
    pub subfilters: Vec<PoiSubfilter>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct PoiItem {
    pub id: String,
    pub c: String,
    #[serde(default)]
    pub sf: Option<String>,
    pub n: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    #[serde(default)]
    pub r: String,
    #[serde(default)]
    pub d: String,
    #[serde(default)]
    pub h: String,
    #[serde(default)]
    pub ic: Option<String>,
    #[serde(default)]
    pub sub: Option<String>,
    #[serde(default)]
    pub alias: Vec<String>,
    #[serde(default)]
    pub img: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub ch: Option<String>,
    #[serde(default)]
    pub step: Option<u32>,
    #[serde(default)]
    pub vm: Option<String>,
    /// 1 = la pista cuenta parte de la historia y se muestra recién al pedirla
    #[serde(default)]
    pub spo: u8,
    #[serde(default)]
    pub gz: Option<f32>,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub inc: Vec<String>,
    /// Tipo de arma o de vehículo, para filtrar en Progreso
    #[serde(default)]
    pub ty: Option<String>,
}

impl PoiItem {
    /// Converts GTA VI game coordinates `(x, y, z)` to map 3D coordinates `(x, z, -y)`.
    pub fn world_pos(&self) -> Vec3 {
        // Lift slightly above terrain/roof so pin anchor sits cleanly visible
        Vec3::new(self.x, self.z + 8.0, -self.y)
    }
}

/// Tamaño de los íconos según la altura: (común, categoría numerosa, paso del Portal).
/// De lejos se achican, pero menos cuando hay pocos a la vista.
pub fn icon_sizes(dist: f32, visible: u32) -> [f32; 3] {
    let few = 1.0 - ((visible as f32 - 150.0) / 1050.0).clamp(0.0, 1.0);
    let mix = |many: f32, few_sz: f32| (many + (few_sz - many) * few).round();
    if dist > 6200.0 {
        [mix(17.0, 23.0), mix(11.0, 21.0), 23.0]
    } else if dist > 2600.0 {
        [mix(21.0, 25.0), mix(17.0, 23.0), 25.0]
    } else {
        [25.0; 3]
    }
}

#[derive(Debug, Deserialize)]
struct PoiFile {
    #[serde(default)]
    groups: Vec<PoiGroup>,
    categories: Vec<PoiCategory>,
    items: Vec<PoiItem>,
}

#[allow(dead_code)]
pub struct PoiDatabase {
    pub groups: Vec<PoiGroup>,
    pub categories: Vec<PoiCategory>,
    pub items: Vec<PoiItem>,
    pub cat_index: HashMap<String, usize>,
    pub cat_colors_rgb: Vec<[f32; 3]>,
    pub enabled: Vec<bool>,
}

impl PoiDatabase {
    /// Fotos de los lugares que lleva la app del teléfono del juego (los que se siguen), sin repetir.
    pub fn phone_photos(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self
            .items
            .iter()
            .filter(|i| self.cat_index.get(&i.c).is_some_and(|&c| self.categories[c].trackable))
            .filter_map(|i| i.img.as_deref())
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let path = data_dir.join("pois.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
        let raw: PoiFile = serde_json::from_str(&text)
            .map_err(|e| format!("Error parseando {}: {e}", path.display()))?;

        let mut cat_index = HashMap::with_capacity(raw.categories.len());
        let mut cat_colors_rgb = Vec::with_capacity(raw.categories.len());
        let mut enabled = Vec::with_capacity(raw.categories.len());

        for (i, cat) in raw.categories.iter().enumerate() {
            cat_index.insert(cat.id.clone(), i);
            cat_colors_rgb.push(parse_hex_rgb(&cat.color));
            enabled.push(cat.default_on);
        }

        // Clean up any emoji characters from category/subfilter labels (UI rule: no emojis)
        let mut categories = raw.categories;
        for cat in &mut categories {
            cat.name = strip_emojis(&cat.name);
            cat.guide = strip_emojis(&cat.guide);
            for sf in &mut cat.subfilters {
                sf.label = strip_emojis(&sf.label);
            }
        }

        let mut items = raw.items;
        for item in &mut items {
            item.n = strip_emojis(&item.n);
            item.r = strip_emojis(&item.r);
            item.d = strip_emojis(&item.d);
            item.h = strip_emojis(&item.h);
            if let Some(sub) = &mut item.sub {
                *sub = strip_emojis(sub);
            }
        }

        Ok(Self {
            groups: raw.groups,
            categories,
            items,
            cat_index,
            cat_colors_rgb,
            enabled,
        })
    }

    #[allow(dead_code)]
    pub fn shape_for_cat(cat_id: &str) -> PinShape {
        match cat_id {
            "misiones" | "perdibles" => PinShape::Round,
            "guaridas" => PinShape::Octagon,
            "saltos"
            | "vuelo"
            | "saltos_base"
            | "arcades"
            | "cartas"
            | "doblones"
            | "listas"
            | "libros"
            | "revistas"
            | "estilo"
            | "relojes"
            | "flamencos"
            | "ahol"
            | "pistas"
            | "submarino"
            | "secretos"
            | "atms"
            | "cajas_fuertes"
            | "scoop_contenedor"
            | "scoop_cajon"
            | "veh_raros"
            | "armas_unicas" => PinShape::Loose,
            _ => PinShape::Square,
        }
    }

    pub fn collect_icon_names(&self, extra: &[String]) -> Vec<String> {
        let mut set = HashSet::new();
        let mut list = Vec::new();
        for cat in &self.categories {
            if !cat.icon.is_empty() && set.insert(cat.icon.clone()) {
                list.push(cat.icon.clone());
            }
        }
        for item in &self.items {
            if let Some(ic) = &item.ic {
                if !ic.is_empty() && set.insert(ic.clone()) {
                    list.push(ic.clone());
                }
            }
        }
        for name in extra {
            if !name.is_empty() && set.insert(name.clone()) {
                list.push(name.clone());
            }
        }
        list.sort();
        list
    }

    #[allow(dead_code)]
    pub fn enable_all(&mut self, value: bool) {
        for flag in &mut self.enabled {
            *flag = value;
        }
    }

    #[allow(dead_code)]
    pub fn enabled_count(&self) -> usize {
        self.items
            .iter()
            .filter(|it| {
                self.cat_index
                    .get(&it.c)
                    .map(|&idx| self.enabled[idx])
                    .unwrap_or(false)
            })
            .count()
    }
}

pub fn parse_hex_rgb(hex: &str) -> [f32; 3] {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
        }
    }
    [0.95, 0.25, 0.62]
}

/// Strips emoji and symbol pictographs so the UI stays strictly emoji-free.
pub fn strip_emojis(input: &str) -> String {
    let filtered: String = input
        .chars()
        .filter(|&ch| {
            let cp = ch as u32;
            // Remove variation selectors, ZWJ, and emoji/pictograph Unicode blocks
            !(cp == 0x200D
                || cp == 0xFE0E
                || cp == 0xFE0F
                || (0x2600..=0x27BF).contains(&cp)
                || (0x1F000..=0x1FAFF).contains(&cp))
        })
        .collect();
    // Collapse accidental leading/double spaces left after stripping
    let mut out = String::with_capacity(filtered.len());
    let mut prev_space = false;
    for ch in filtered.trim().chars() {
        let is_sp = ch == ' ';
        if is_sp && prev_space {
            continue;
        }
        out.push(ch);
        prev_space = is_sp;
    }
    out
}
