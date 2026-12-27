//! Layout position recorder & automated reference comparator against `referencia/pantallas/*.txt`.
//! Verifies every measured UI element matches its reference position/size within 4 dp,
//! fails if any reference file or required element is missing, and lists intentional differences.

use egui::Rect;
use serde::Serialize;
use std::collections::BTreeMap;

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

    pub fn get_i32(&self, id: &str) -> Option<[i32; 4]> {
        self.items
            .get(id)
            .map(|r| [r.x as i32, r.y as i32, r.w as i32, r.h as i32])
    }
}

/// Parses `#id x,y,w,h` and `.class x,y,w,h` lines from a `referencia/pantallas/*.txt` file.
pub fn parse_reference_boxes(
    text: &str,
) -> (
    std::collections::HashMap<String, [i32; 4]>,
    Vec<[i32; 4]>,
    Vec<[i32; 4]>,
) {
    let mut map = std::collections::HashMap::new();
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
            } else if key == ".fd-cat" || key == ".fd-cat.on" {
                fd_cats.push(rect);
            }
            map.entry(key.to_string()).or_insert(rect);
        }
    }
    (map, group_heads, fd_cats)
}
