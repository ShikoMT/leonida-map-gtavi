//! Step-based chains (Vice City Portal + 12 step-by-step mysteries).
//! Ported directly from `referencia/app_pc/src/chains.rs` with Latin-American Spanish names.

use crate::menu::{FilterState, pin_fill_rgb_for_item};
use crate::pois::{PoiDatabase, PoiItem};
use glam::Vec3;
use std::collections::HashMap;

/// Ordered list of the 12 step-by-step mysteries (`sf` key, icon filename, Spanish-Latino name, English name).
pub const MYSTERY_LIST: &[(&str, &str, &str, &str)] = &[
    ("turistas", "blip_secret.png", "Turistas desaparecidos", "Missing tourists"),
    ("aliens", "blip_ufo.png", "Abducción alienígena", "Alien abduction"),
    ("karen", "blip_wanted.png", "Karen, la asesina", "Killer Karen"),
    ("skunk_ape", "blip_hunting.png", "El mono zorrillo", "Skunk Ape"),
    ("cabana", "blip_cabin.png", "Cabaña del lago Tallaloko", "Lake Tallaloko cabin"),
    ("barco", "blip_ghost_ship.png", "Barco fantasma", "Ghost ship"),
    ("gliding_man", "blip_lighthouse.png", "El hombre que planea", "The Gliding Man"),
    ("llorona", "blip_car.png", "La Llorona y el auto embrujado", "La Llorona & the haunted car"),
    ("final_flush", "blip_restaurant.png", "La última jalada", "The Final Flush"),
    ("infierno", "blip_skull.png", "Círculos del Infierno", "Circles of Hell"),
    ("hyde", "blip_hunting.png", "La cacería de la isla Hyde", "The Hyde Island Hunt"),
    ("capri", "blip_pentagram.png", "El pentagrama de Capri", "The Capri Pentagram"),
];

/// Computes the chain key for a step-based POI.
/// A POI without `step` is NOT part of a step chain and returns `None`.
pub fn chain_key(item: &PoiItem) -> Option<String> {
    item.step?;
    if item.c == "portal" {
        Some("portal".to_string())
    } else {
        let sf = item.sf.as_deref().unwrap_or("");
        if sf.is_empty() {
            Some(item.c.clone())
        } else {
            Some(format!("{}::{}", item.c, sf))
        }
    }
}

pub struct ChainIndex {
    /// chain_key -> ordered list of POI indices into `PoiDatabase::items`, sorted by `step`.
    pub chains: HashMap<String, Vec<usize>>,
}

impl ChainIndex {
    pub fn build(pois: &PoiDatabase) -> Self {
        let mut chains: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, item) in pois.items.iter().enumerate() {
            if let Some(key) = chain_key(item) {
                chains.entry(key).or_default().push(idx);
            }
        }
        for list in chains.values_mut() {
            list.sort_by(|&a, &b| {
                let sa = pois.items[a].step.unwrap_or(u32::MAX);
                let sb = pois.items[b].step.unwrap_or(u32::MAX);
                sa.cmp(&sb).then_with(|| pois.items[a].id.cmp(&pois.items[b].id))
            });
        }
        Self { chains }
    }

    pub fn chain_of(&self, item: &PoiItem) -> Option<&[usize]> {
        let key = chain_key(item)?;
        let list = self.chains.get(&key)?;
        if list.len() > 1 {
            Some(list.as_slice())
        } else {
            None
        }
    }

    /// Returns `(position_1based, total, prev_poi_idx, next_poi_idx, full_list)` if `poi_idx` belongs to a multi-step chain.
    pub fn step_nav(
        &self,
        pois: &PoiDatabase,
        poi_idx: usize,
    ) -> Option<(usize, usize, Option<usize>, Option<usize>, &[usize])> {
        let item = pois.items.get(poi_idx)?;
        let list = self.chain_of(item)?;
        let pos = list.iter().position(|&i| i == poi_idx)?;
        let prev = if pos > 0 { Some(list[pos - 1]) } else { None };
        let next = if pos + 1 < list.len() {
            Some(list[pos + 1])
        } else {
            None
        };
        Some((pos + 1, list.len(), prev, next, list))
    }

    pub fn is_chain_on(&self, pois: &PoiDatabase, filters: &FilterState, list: &[usize]) -> bool {
        if list.len() <= 1 {
            return false;
        }
        let first = &pois.items[list[0]];
        if !filters.enabled_cats.contains(&first.c) {
            return false;
        }
        if let Some(key) = chain_key(first) {
            if filters.off_sf.contains(&key) {
                return false;
            }
        }
        true
    }

    /// Portal line is drawn whenever Portal is on; mystery lines when that mystery is selected.
    pub fn visible_line_chains(
        &self,
        pois: &PoiDatabase,
        filters: &FilterState,
        selected_poi: Option<usize>,
    ) -> Vec<(&str, &[usize], [f32; 3])> {
        let sel_key = selected_poi
            .and_then(|i| pois.items.get(i))
            .and_then(chain_key);

        let mut out = Vec::new();
        for (key, list) in &self.chains {
            if !self.is_chain_on(pois, filters, list) {
                continue;
            }
            let first = &pois.items[list[0]];
            let show = first.c == "portal" || sel_key.as_deref() == Some(key.as_str());
            if show {
                let cat_fb = pois
                    .cat_index
                    .get(&first.c)
                    .map(|&ci| pois.categories[ci].color.as_str());
                let color = pin_fill_rgb_for_item(first, cat_fb);
                out.push((key.as_str(), list.as_slice(), color));
            }
        }
        out
    }

    /// Builds screen-space-extruded dashed line segments connecting ordered chain waypoints.
    pub fn build_dashed_line_verts(
        pois: &PoiDatabase,
        list: &[usize],
        dash_len: f32,
        gap_len: f32,
    ) -> Vec<crate::world_data::ScreenLineVert> {
        let mut verts = Vec::new();
        if list.len() < 2 {
            return verts;
        }
        let period = (dash_len + gap_len).max(1.0);

        for pair in list.windows(2) {
            let a_it = &pois.items[pair[0]];
            let b_it = &pois.items[pair[1]];
            let a = Vec3::new(a_it.x, a_it.z.max(6.0) + 18.0, -a_it.y);
            let b = Vec3::new(b_it.x, b_it.z.max(6.0) + 18.0, -b_it.y);
            let total_len = Vec3::new(b.x - a.x, 0.0, b.z - a.z).length();
            if total_len < 1.0 {
                continue;
            }
            let mut d = 0.0_f32;
            while d < total_len {
                let d_end = (d + dash_len).min(total_len);
                let p0 = a.lerp(b, d / total_len).to_array();
                let p1 = a.lerp(b, d_end / total_len).to_array();
                verts.push(crate::world_data::ScreenLineVert { p0, p1, side_t: [-1.0, 0.0] });
                verts.push(crate::world_data::ScreenLineVert { p0, p1, side_t: [1.0, 0.0] });
                verts.push(crate::world_data::ScreenLineVert { p0, p1, side_t: [1.0, 1.0] });
                verts.push(crate::world_data::ScreenLineVert { p0, p1, side_t: [-1.0, 0.0] });
                verts.push(crate::world_data::ScreenLineVert { p0, p1, side_t: [1.0, 1.0] });
                verts.push(crate::world_data::ScreenLineVert { p0, p1, side_t: [-1.0, 1.0] });
                d += period;
            }
        }
        verts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn make_item(id: &str, c: &str, sf: Option<&str>, step: Option<u32>) -> PoiItem {
        PoiItem {
            id: id.into(),
            c: c.into(),
            sf: sf.map(str::to_string),
            n: id.into(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            r: String::new(),
            d: String::new(),
            h: String::new(),
            ic: None,
            sub: None,
            alias: vec![],
            img: None,
            code: None,
            ch: None,
            step,
            vm: None,
            gz: None,
            spo: 0,
            tier: None,
            inc: vec![],
            ty: None,
        }
    }

    #[test]
    fn steps_are_ordered_and_items_without_step_are_excluded() {
        let db = PoiDatabase {
            groups: vec![],
            categories: vec![],
            items: vec![
                make_item("karen_3", "misterios", Some("karen"), Some(3)),
                make_item("karen_1", "misterios", Some("karen"), Some(1)),
                make_item("karen_nostep", "misterios", Some("karen"), None),
                make_item("karen_2", "misterios", Some("karen"), Some(2)),
                make_item("portal_2", "portal", None, Some(2)),
                make_item("portal_1", "portal", None, Some(1)),
            ],
            cat_index: HashMap::new(),
            cat_colors_rgb: vec![],
            enabled: vec![],
        };

        let idx = ChainIndex::build(&db);
        assert!(chain_key(&db.items[2]).is_none());
        assert!(idx.chain_of(&db.items[2]).is_none());

        let karen = idx.chains.get("misterios::karen").unwrap();
        let karen_ids: Vec<&str> = karen.iter().map(|&i| db.items[i].id.as_str()).collect();
        assert_eq!(karen_ids, vec!["karen_1", "karen_2", "karen_3"]);

        let (pos, total, prev, next, _) = idx.step_nav(&db, 3).unwrap();
        assert_eq!((pos, total, prev, next), (2, 3, Some(1), Some(0)));

        let portal = idx.chains.get("portal").unwrap();
        let portal_ids: Vec<&str> = portal.iter().map(|&i| db.items[i].id.as_str()).collect();
        assert_eq!(portal_ids, vec!["portal_1", "portal_2"]);
    }
}
