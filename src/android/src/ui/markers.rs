//! Custom user markers, cyan picked-location beacon, pink destination beacon,
//! elevated POI vertical tethers, and mobile Marker Editor modal (`11_marcador.jpg`).
//! Ported from `referencia/app_pc/src/ui/markers.rs`.

use super::kit::{self, F, Grad, T, rgba, white};
use crate::camera::Camera;
use crate::i18n::{I18n, Lang};
use crate::menu::FilterState;
use crate::pois::PoiDatabase;
use egui::{Color32, LayerId, Order, Pos2, Rect, Sense, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::Instant;

pub const MARKER_COLORS: [&str; 5] = ["#f05a94", "#ffcf56", "#49e2a8", "#5cc8ff", "#ff8a4c"];
pub const WP_RGB: (u8, u8, u8) = (255, 84, 164);
pub const PICK_RGB: (u8, u8, u8) = (64, 208, 255);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomMarker {
    pub name: String,
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_marker_color")]
    pub c: String,
}

fn default_marker_color() -> String {
    MARKER_COLORS[0].to_string()
}

#[derive(Debug, Clone)]
pub struct MarkerEditorState {
    pub x: f32,
    pub y: f32,
    pub idx: Option<usize>,
    pub is_wp: bool,
    pub name: String,
    pub color: String,
    pub editing_name: bool,
}

#[derive(Debug, Clone)]
pub struct LocationInfoState {
    pub x: f32,
    pub y: f32,
    pub neighborhood: String,
    pub street: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WaypointState {
    pub x: f32,
    pub y: f32,
    pub label: String,
}

pub fn parse_marker_hex(hex: &str) -> Color32 {
    let h = hex.trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(240, 90, 148)
}

pub fn load_markers_from_value(val: &serde_json::Value) -> Vec<CustomMarker> {
    // One by one: a wrong marker does not take the others with it
    val.as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| serde_json::from_value(m.clone()).ok())
        .collect()
}

pub fn markers_to_value(markers: &[CustomMarker]) -> serde_json::Value {
    serde_json::to_value(markers).unwrap_or(serde_json::Value::Array(Vec::new()))
}

/// The player as in the game: dark circle with the white arrow (grey if the game stopped answering).
pub fn draw_player(ctx: &egui::Context, player: &crate::lan::PlayerVisual, live: bool, camera: &Camera) {
    let ppp = ctx.pixels_per_point().max(1.0);
    let at = |dx: f32, dy: f32| {
        let w = glam::Vec3::new(player.x + dx, player.z.max(0.0), -(player.y + dy));
        camera.world_to_screen(w).map(|s| pos2(s.x / ppp, s.y / ppp))
    };
    let Some(c) = at(0.0, 0.0).filter(|c| ctx.screen_rect().expand(40.0).contains(*c)) else {
        return;
    };
    // Measured over the map, so it points well even when it is turned or tilted
    let (s, k) = player.heading.to_radians().sin_cos();
    let ahead = camera.distance * 0.02;
    let dir = at(s * ahead, k * ahead).map_or(egui::Vec2::ZERO, |a| a - c);
    let angle = if dir.length() > 0.01 { dir.angle() + std::f32::consts::FRAC_PI_2 } else { 0.0 };

    let p = ctx.layer_painter(LayerId::new(Order::Background, egui::Id::new("live_player")));
    p.circle_filled(c, 18.0, kit::rgba(0, 0, 0, 0.22));
    p.circle_filled(c, 16.5, Color32::from_rgb(28, 28, 34));
    p.circle_stroke(c, 16.0, Stroke::new(1.2, kit::white(0.22)));
    let ink = if live { Color32::WHITE } else { Color32::from_gray(150) };
    let rot = egui::emath::Rot2::from_angle(angle);
    let q = |x: f32, y: f32| c + rot * vec2(x, y);
    let (tip, notch) = (q(0.0, -9.4), q(0.0, 4.0));
    for side in [-1.0, 1.0] {
        p.add(egui::Shape::convex_polygon(vec![tip, q(7.2 * side, 7.2), notch], ink, Stroke::NONE));
    }
    p.line_segment([q(0.0, -7.2), q(0.0, 2.9)], Stroke::new(1.5, ink));
}

/// Draws vertical dashed tether lines + ground footprint dots for elevated POIs
/// (BASE jumps & aerial stunts where `gz < z`) when viewing in 3D.
#[allow(clippy::too_many_arguments)]
pub fn draw_elevated_poi_tethers(
    ctx: &egui::Context,
    pois: &PoiDatabase,
    filters: &FilterState,
    found_ids: &HashSet<String>,
    hide_found: bool,
    selected_poi: Option<usize>,
    camera: &Camera,
) {
    if camera.pitch <= 0.08 {
        return;
    }
    let painter = ctx.layer_painter(LayerId::new(
        Order::Background,
        egui::Id::new("elevated_poi_tethers"),
    ));
    let screen = ctx.screen_rect();
    let ppp = ctx.pixels_per_point().max(1.0);

    for (idx, item) in pois.items.iter().enumerate() {
        let Some(gz) = item.gz else { continue };
        if item.z - gz < 5.0 || !filters.is_item_visible(item) {
            continue;
        }
        let is_sel = selected_poi == Some(idx);
        let is_found = found_ids.contains(&item.id);
        if hide_found && is_found && !is_sel {
            continue;
        }
        let top_w = item.world_pos();
        let bot_w = glam::Vec3::new(item.x, gz + 1.5, -item.y);
        let (Some(sp_top), Some(sp_bot)) =
            (camera.world_to_screen(top_w), camera.world_to_screen(bot_w))
        else {
            continue;
        };
        let p0 = pos2(sp_top.x / ppp, sp_top.y / ppp);
        let p1 = pos2(sp_bot.x / ppp, sp_bot.y / ppp);
        if !screen.expand(40.0).contains(p0) && !screen.expand(40.0).contains(p1) {
            continue;
        }
        let diff = p1 - p0;
        let len = diff.length();
        if len < 4.0 {
            continue;
        }

        let cat_col = pois
            .cat_index
            .get(&item.c)
            .and_then(|&ci| pois.categories.get(ci))
            .map(|c| c.color.as_str());
        let rgb = crate::menu::pin_fill_rgb_for_item(item, cat_col);
        let alpha = if is_sel { 235 } else if is_found { 110 } else { 195 };
        let col = kit::rgba_srgb(
            (rgb[0] * 255.0).round() as u8,
            (rgb[1] * 255.0).round() as u8,
            (rgb[2] * 255.0).round() as u8,
            alpha,
        );
        let dir = diff / len;
        let mut t = 0.0_f32;
        let stroke = Stroke::new(if is_sel { 2.0_f32 } else { 1.4_f32 }, col);
        while t < len {
            let t_end = (t + 5.0).min(len);
            painter.line_segment([p0 + dir * t, p0 + dir * t_end], stroke);
            t += 9.0;
        }
        painter.circle_filled(p1, if is_sel { 3.5 } else { 2.5 }, col);
    }
}

/// Step number centered on the pins of the Portal and of the open mystery (their icon is hidden).
#[allow(clippy::too_many_arguments)]
pub fn draw_step_numbers(
    ctx: &egui::Context,
    pois: &PoiDatabase,
    filters: &FilterState,
    chains: &crate::chains::ChainIndex,
    found_ids: &HashSet<String>,
    hide_found: bool,
    selected_poi: Option<usize>,
    camera: &Camera,
) {
    let painter = ctx.layer_painter(LayerId::new(Order::Background, egui::Id::new("step_numbers")));
    let screen = ctx.screen_rect().expand(20.0);
    let ppp = ctx.pixels_per_point().max(1.0);
    let base = if camera.distance > 6200.0 { 23.0_f32 } else { 25.0 } * camera.far_scale(ppp).max(0.62);
    let base = (base * 2.0).round() * 0.5; // few distinct font sizes
    for (_, list, _) in chains.visible_line_chains(pois, filters, selected_poi) {
        for &i in list {
            let item = &pois.items[i];
            let Some(step) = item.step else { continue };
            let sel = selected_poi == Some(i);
            let found = found_ids.contains(&item.id);
            if (hide_found && found && !sel) || !filters.is_item_visible(item) {
                continue;
            }
            let Some(sp) = camera.world_to_screen(item.world_pos()) else {
                continue;
            };
            let at = pos2(sp.x / ppp, sp.y / ppp);
            if !screen.contains(at) {
                continue;
            }
            let sz = if sel { base * 1.2 } else { base };
            let ink = rgba(0x16, 0x18, 0x22, if found && !sel { 0.62 } else { 1.0 });
            kit::tx(&painter, at, egui::Align2::CENTER_CENTER, &step.to_string(), T(F::M800, sz * 0.46, 0.0), ink);
        }
    }
}

/// Draws custom user markers, cyan temporary location pin, and pink destination beacon.
/// Returns `(clicked_marker_idx, clicked_waypoint, beacon_animating)`.
#[allow(clippy::too_many_arguments)]
pub fn draw_markers_and_beacons(
    ctx: &egui::Context,
    lang: Lang,
    i18n: &I18n,
    markers: &[CustomMarker],
    waypoint: Option<&WaypointState>,
    picked_loc: Option<(f32, f32)>,
    temp_pin_anim: &mut Option<(f32, f32, Instant)>,
    camera: &Camera,
    blocked_rects: &[Rect],
) -> (Option<usize>, bool, bool) {
    let screen = ctx.screen_rect();
    let ppp = ctx.pixels_per_point().max(1.0);
    let mut clicked_marker = None;
    let mut clicked_wp = false;
    let mut anim = false;

    let picked = picked_loc
        .filter(|&(x, y)| !waypoint.is_some_and(|w| (w.x - x).hypot(w.y - y) < 18.0));
    let mut temp_grow = 1.0_f32;
    match (picked, *temp_pin_anim) {
        (Some((x, y)), Some((a, b, t))) if (a - x).abs() < 0.1 && (b - y).abs() < 0.1 => {
            let k = (t.elapsed().as_secs_f32() / 0.24).min(1.0);
            temp_grow = 1.0 - (1.0 - k).powi(3);
            if k < 1.0 {
                anim = true;
            }
        }
        (Some((x, y)), _) => {
            *temp_pin_anim = Some((x, y, Instant::now()));
            temp_grow = 0.0;
            anim = true;
        }
        (None, _) => {
            *temp_pin_anim = None;
        }
    }

    egui::Area::new(egui::Id::new("mobile_markers_layer"))
        .fixed_pos(pos2(0.0, 0.0))
        .order(Order::Background)
        .show(ctx, |ui| {
            let bp = ui.painter().with_clip_rect(screen);
            if let Some(wp) = waypoint {
                draw_beacon(&bp, camera, wp.x, wp.y, WP_RGB, 1.0);
            }
            if let Some((x, y)) = picked {
                draw_beacon(&bp, camera, x, y, PICK_RGB, temp_grow);
            }

            let visible = |x: f32, y: f32| {
                let sp = camera.world_to_screen(glam::Vec3::new(x, 12.0, -y))?;
                let at = pos2((sp.x / ppp).round(), (sp.y / ppp).round());
                (screen.expand(40.0).contains(at) && !blocked_rects.iter().any(|r| r.contains(at)))
                    .then_some(at)
            };

            for (idx, m) in markers.iter().enumerate() {
                if let Some(at) = visible(m.x, m.y) {
                    if draw_pin_marker(ui, at.x, at.y, &m.name, parse_marker_hex(&m.c)) {
                        clicked_marker = Some(idx);
                    }
                }
            }
            if let Some(at) = waypoint.and_then(|w| visible(w.x, w.y)) {
                if draw_pin_marker(
                    ui,
                    at.x,
                    at.y,
                    i18n.ui(lang, "mk_wp_tag"),
                    Color32::from_rgb(WP_RGB.0, WP_RGB.1, WP_RGB.2),
                ) {
                    clicked_wp = true;
                }
            }
            if let Some(at) = picked.and_then(|(x, y)| visible(x, y)) {
                let p = ui.painter().clone();
                let c = at + vec2(0.0, -9.0 - 16.0 * (1.0 - temp_grow));
                kit::shadow(
                    &p,
                    Rect::from_center_size(c + vec2(1.4, 0.0), vec2(18.0, 18.0)),
                    9,
                    1,
                    8,
                    rgba(0, 0, 0, 0.7),
                );
                p.add(drop_shape(c, 9.0, Color32::WHITE));
                p.add(drop_shape(
                    c,
                    7.0,
                    Color32::from_rgb(PICK_RGB.0, PICK_RGB.1, PICK_RGB.2),
                ));
                p.circle_filled(c, 2.6, Color32::WHITE);
            }
        });

    (clicked_marker, clicked_wp, anim)
}

/// Vertical light beam + pulsing ground ring (static when idle so 0 idle redraws are preserved!).
pub fn draw_beacon(
    p: &egui::Painter,
    camera: &Camera,
    x: f32,
    y: f32,
    (r, g, b): (u8, u8, u8),
    grow: f32,
) -> bool {
    let ctx = p.ctx();
    let ppp = ctx.pixels_per_point().max(1.0);
    let at = |x: f32, h: f32, y: f32| {
        camera
            .world_to_screen(glam::Vec3::new(x, h, -y))
            .map(|s| pos2(s.x / ppp, s.y / ppp))
    };
    let Some(base) = at(x, 2.0, y) else {
        return false;
    };
    let screen = ctx.screen_rect();
    let eye = camera.eye_position();
    let away = (eye - glam::Vec3::new(x, 2.0, -y)).length().max(1.0);
    let px_per_m = camera.viewport.y
        / ppp
        / (2.0 * (crate::camera::FOV_Y_DEG.to_radians() * 0.5).tan() * away);
    let top = at(x, 450.0_f32.min(eye.y * 0.7) * grow, y);
    let sc = (camera.distance / 1400.0).max(0.6);
    let seen = screen.expand(80.0).contains(base)
        || top.is_some_and(|t| screen.expand(20.0).contains(t));
    if !seen {
        return false;
    }

    let ring = |r0: f32, r1: f32, a: f32| {
        let mut m = egui::Mesh::default();
        const N: u32 = 36;
        for i in 0..=N {
            let t = std::f32::consts::TAU * i as f32 / N as f32;
            for rad in [r0, r1] {
                let Some(q) = at(x + t.cos() * rad, 2.0, y + t.sin() * rad) else {
                    return;
                };
                m.colored_vertex(q, rgba(r, g, b, a));
            }
            if i > 0 {
                let k = i * 2;
                m.add_triangle(k - 2, k - 1, k);
                m.add_triangle(k - 1, k + 1, k);
            }
        }
        p.add(m);
    };
    ring(14.0 * sc * grow, 24.0 * sc * grow, 0.88 * grow);
    ring(34.0 * sc * grow, 37.5 * sc * grow, 0.28 * grow);

    if let Some(top) = top {
        let d = top - base;
        if d.length() > 2.0 {
            let n = vec2(-d.y, d.x) / d.length();
            for (half, a) in [
                ((3.5 * px_per_m).max(2.6), 0.42),
                ((1.2 * px_per_m).max(0.9), 0.60),
            ] {
                let mut m = egui::Mesh::default();
                for (q, a) in [(base, a), (base + d * 0.55, a * 0.62), (top, 0.0)] {
                    m.colored_vertex(q - n * half, rgba(r, g, b, a * grow));
                    m.colored_vertex(q + n * half, rgba(r, g, b, a * grow));
                }
                for k in [0, 2] {
                    m.add_triangle(k, k + 1, k + 2);
                    m.add_triangle(k + 1, k + 3, k + 2);
                }
                p.add(m);
            }
        }
    }
    true
}

fn drop_shape(c: Pos2, r: f32, col: Color32) -> egui::Shape {
    let mut pts = vec![c + vec2(0.0, r * std::f32::consts::SQRT_2)];
    for i in 0..=24 {
        let a = (135.0 + i as f32 * 11.25).to_radians();
        pts.push(c + vec2(a.cos(), a.sin()) * r);
    }
    egui::Shape::convex_polygon(pts, col, Stroke::NONE)
}

fn draw_pin_marker(ui: &mut egui::Ui, x: f32, y: f32, name: &str, col: Color32) -> bool {
    let p = ui.painter().clone();
    let t = T(F::M600, 11.0, 0.0);
    let w = (t.width(&p, name) + 16.0).round();
    let lbl = Rect::from_min_size(pos2((x - w * 0.5).round(), y - 43.0), vec2(w, 21.0));
    let hit = kit::touch_rect(lbl.union(Rect::from_center_size(pos2(x, y - 9.0), vec2(22.0, 28.0))));
    let resp = ui.allocate_rect(hit, Sense::click());
    kit::fill(&p, lbl, 4, rgba(14, 12, 30, 0.92));
    kit::border(&p, lbl, 4, white(0.20));
    kit::txc(&p, lbl, name, t, Color32::WHITE);
    let c = pos2(x, y - 9.0);
    kit::shadow(
        &p,
        Rect::from_center_size(c + vec2(1.4, 0.0), vec2(18.0, 18.0)),
        9,
        1,
        8,
        rgba(0, 0, 0, 0.7),
    );
    p.add(drop_shape(c, 9.0, Color32::WHITE));
    p.add(drop_shape(c, 7.0, col));
    resp.clicked()
}

pub struct MarkerEditorResult {
    pub close: bool,
    pub focus_name_keyboard: bool,
    pub save: Option<(Option<usize>, CustomMarker)>,
    pub delete: Option<usize>,
    pub set_waypoint: Option<(f32, f32)>,
    pub clear_waypoint: bool,
    pub card_rect: Rect,
}

/// Mobile Marker Editor modal matching `referencia/pantallas/11_marcador.jpg`.
pub fn show_mobile_marker_editor(
    ctx: &egui::Context,
    ed: &mut MarkerEditorState,
    lang: Lang,
    i18n: &I18n,
    waypoint: Option<&WaypointState>,
    ime_height_dp: f32,
) -> MarkerEditorResult {
    let screen = ctx.screen_rect();
    let card_w = (screen.width() - 32.0).min(276.0);
    let card_h = if ed.is_wp { 114.0 } else { 196.0 };
    let avail_h = (screen.height() - ime_height_dp).max(card_h + 24.0);
    let r = Rect::from_center_size(
        pos2(screen.center().x, (avail_h * 0.5).max(card_h * 0.5 + 16.0)).round(),
        vec2(card_w, card_h),
    );

    let is_wp_here = waypoint.is_some_and(|wp| (wp.x - ed.x).hypot(wp.y - ed.y) < 18.0);
    let title = i18n.ui(
        lang,
        if ed.is_wp {
            "mk_wp"
        } else if ed.idx.is_some() {
            "mk_edit"
        } else {
            "mk_new"
        },
    );

    let mut out = MarkerEditorResult {
        close: false,
        focus_name_keyboard: false,
        save: None,
        delete: None,
        set_waypoint: None,
        clear_waypoint: false,
        card_rect: r,
    };

    egui::Area::new(egui::Id::new("mobile_marker_editor"))
        .fixed_pos(screen.min)
        .order(Order::Tooltip)
        .constrain(false)
        .show(ctx, |ui| {
            let bg = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter().clone();
            kit::backdrop(&p, screen, 0.42);

            kit::shadow(&p, r, 14, 18, 44, rgba(0, 0, 0, 0.58));
            kit::fill(&p, r, 14, rgba(18, 12, 38, 0.97));
            kit::border(&p, r, 14, white(0.14));

            let x = r.min.x + 15.0;
            let y = r.min.y + 15.0;
            let inner_w = r.width() - 30.0;

            kit::txl(&p, x, y + 9.0, title, T(F::M800, 14.0, 0.0), Color32::WHITE);
            let xy = format!("X: {} · Y: {}", ed.x.round() as i32, ed.y.round() as i32);
            kit::txl(&p, x, y + 27.0, &xy, T(F::M600, 11.0, 0.0), kit::MUTED);

            let close_r = Rect::from_min_size(pos2(r.max.x - 41.0, y - 2.0), vec2(28.0, 28.0));
            kit::symbol(&p, close_r.center(), "✕", T(F::M600, 14.0, 0.0), white(0.7));
            if ui.allocate_rect(kit::touch_rect(close_r), Sense::click()).clicked() {
                out.close = true;
            }

            let mut row_y = y + 45.0;
            if !ed.is_wp {
                let ir = Rect::from_min_size(pos2(x, row_y), vec2(inner_w, 38.0));
                kit::fill(&p, ir, 9, white(0.06));
                kit::border(
                    &p,
                    ir,
                    9,
                    if ed.editing_name {
                        kit::ACCENT_PINK
                    } else {
                        white(0.16)
                    },
                );
                let disp = if ed.name.is_empty() {
                    i18n.ui(lang, "mk_default_name")
                } else {
                    ed.name.as_str()
                };
                let t = T(F::M600, 13.0, 0.0);
                kit::txl(
                    &p,
                    ir.min.x + 12.0,
                    ir.center().y,
                    &t.fit(&p, disp, ir.width() - 24.0),
                    t,
                    if ed.name.is_empty() { white(0.45) } else { Color32::WHITE },
                );
                if ui.allocate_rect(kit::touch_rect(ir), Sense::click()).clicked() {
                    ed.editing_name = true;
                    out.focus_name_keyboard = true;
                }

                // 5 color swatches
                let sw_y = row_y + 50.0;
                for (i, hex) in MARKER_COLORS.iter().enumerate() {
                    let c = pos2(x + 14.0 + i as f32 * 34.0, sw_y + 10.0);
                    if ed.color == *hex {
                        p.circle_filled(c, 13.5, Color32::WHITE);
                        p.circle_filled(c, 11.5, Color32::from_rgb(18, 12, 38));
                    }
                    p.circle_filled(c, 10.0, parse_marker_hex(hex));
                    let hit = Rect::from_center_size(c, vec2(32.0, 36.0));
                    if ui.allocate_rect(hit, Sense::click()).clicked() {
                        ed.color = (*hex).to_string();
                    }
                }
                row_y += 84.0;
            }

            // Action buttons row
            let bt = T(F::M700, 12.0, 0.0);
            let wp_lbl = i18n.ui(lang, if is_wp_here { "loc_clear_wp" } else { "loc_set_wp" });
            let has_del = ed.idx.is_some() && !ed.is_wp;
            if !ed.is_wp {
                let gap = 8.0;
                let (add_w, wp_w, del_w) = if has_del {
                    let dw = 58.0;
                    let rem = inner_w - dw - gap * 2.0;
                    (rem * 0.48, rem * 0.52, dw)
                } else {
                    let half = (inner_w - gap) * 0.5;
                    (half, half, 0.0)
                };
                let add_r = Rect::from_min_size(pos2(x, row_y), vec2(add_w, 36.0));
                kit::grad(
                    &p,
                    add_r,
                    9,
                    &[Grad::Linear(135.0, kit::PINK_VIOLET)],
                );
                let add_lbl = i18n.ui(lang, if ed.idx.is_some() { "mk_save" } else { "mk_add" });
                kit::txc(&p, add_r, add_lbl, bt, Color32::WHITE);
                if ui.allocate_rect(kit::touch_rect(add_r), Sense::click()).clicked() {
                    let nm = ed.name.trim();
                    let mk = CustomMarker {
                        name: if nm.is_empty() {
                            i18n.ui(lang, "mk_default_name").to_string()
                        } else {
                            nm.chars().take(60).collect()
                        },
                        x: ed.x,
                        y: ed.y,
                        c: ed.color.clone(),
                    };
                    out.save = Some((ed.idx, mk));
                    out.close = true;
                }

                let wp_r = Rect::from_min_size(pos2(add_r.max.x + gap, row_y), vec2(wp_w, 36.0));
                kit::fill(&p, wp_r, 9, white(0.07));
                kit::border(&p, wp_r, 9, white(0.16));
                kit::txc(&p, wp_r, wp_lbl, bt, Color32::WHITE);
                if ui.allocate_rect(kit::touch_rect(wp_r), Sense::click()).clicked() {
                    if is_wp_here {
                        out.clear_waypoint = true;
                    } else {
                        out.set_waypoint = Some((ed.x, ed.y));
                    }
                    out.close = true;
                }

                if has_del {
                    let del_r = Rect::from_min_size(pos2(wp_r.max.x + gap, row_y), vec2(del_w, 36.0));
                    kit::fill(&p, del_r, 9, rgba(251, 113, 133, 0.14));
                    kit::border(&p, del_r, 9, rgba(251, 113, 133, 0.40));
                    kit::txc(
                        &p,
                        del_r,
                        i18n.ui(lang, "ic_delete"),
                        T(F::M700, 11.0, 0.0),
                        Color32::from_rgb(255, 164, 180),
                    );
                    if ui.allocate_rect(kit::touch_rect(del_r), Sense::click()).clicked() {
                        out.delete = ed.idx;
                        out.close = true;
                    }
                }
            } else {
                let wp_r = Rect::from_min_size(pos2(x, row_y), vec2(inner_w, 36.0));
                kit::fill(&p, wp_r, 9, rgba(251, 113, 133, 0.16));
                kit::border(&p, wp_r, 9, rgba(251, 113, 133, 0.45));
                kit::txc(&p, wp_r, wp_lbl, bt, Color32::WHITE);
                if ui.allocate_rect(kit::touch_rect(wp_r), Sense::click()).clicked() {
                    out.clear_waypoint = true;
                    out.close = true;
                }
            }

            if bg.clicked() && bg.interact_pointer_pos().is_some_and(|q| !r.contains(q)) {
                out.close = true;
            }
        });

    out
}
