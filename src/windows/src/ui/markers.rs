use super::kit::{self, F, Grad, T, rgba, white};
use super::{LayoutRecorder, UiActions, UiState, poi_card, win};
use crate::camera::Camera;
use crate::i18n::{I18n, Lang};
use crate::menu::FilterState;
use crate::pois::PoiDatabase;
use egui::{Color32, Key, LayerId, Order, Rect, Sense, Stroke, TextEdit, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MARKER_COLORS: [&str; 5] = ["#f05a94", "#ffcf56", "#49e2a8", "#5cc8ff", "#ff8a4c"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomMarker {
    pub name: String,
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_marker_color")]
    pub c: String,
}

pub fn load_markers_from_value(val: &serde_json::Value) -> Vec<CustomMarker> {
    // One by one: a wrong marker does not take the others with it
    val.as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| serde_json::from_value(m.clone()).ok())
        .collect()
}

impl CustomMarker {
    /// The same marker, coming from the other device.
    pub fn same_place(&self, o: &Self) -> bool {
        self.name == o.name && (self.x - o.x).abs() < 0.5 && (self.y - o.y).abs() < 0.5
    }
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
    pub focus_input: bool,
    /// When opened via `--abrir-marcador`, anchors at exact reference coords for layout test.
    pub pinned_center: bool,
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

/// Draws vertical dashed tether lines + ground footprint dots for elevated POIs
/// (BASE jumps & aerial points where `gz` is below `z`) when viewing in 3D.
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
    let ppp = ctx.pixels_per_point().max(0.5);

    for (idx, item) in pois.items.iter().enumerate() {
        let Some(gz) = item.gz else {
            continue;
        };
        if item.z - gz < 5.0 {
            continue;
        }
        if !filters.is_item_visible(item) {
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
        let alpha = if is_sel {
            235
        } else if is_found {
            110
        } else {
            195
        };
        let col = crate::ui::rgba_srgb(
            (rgb[0] * 255.0).round() as u8,
            (rgb[1] * 255.0).round() as u8,
            (rgb[2] * 255.0).round() as u8,
            alpha,
        );
        let dir = diff / len;
        let dash = 5.0_f32;
        let gap = 4.0_f32;
        let mut t = 0.0_f32;
        let stroke = Stroke::new(if is_sel { 2.0_f32 } else { 1.4_f32 }, col);
        while t < len {
            let t_end = (t + dash).min(len);
            painter.line_segment([p0 + dir * t, p0 + dir * t_end], stroke);
            t += dash + gap;
        }
        painter.circle_filled(p1, if is_sel { 3.5 } else { 2.5 }, col);
        painter.circle_stroke(
            p1,
            if is_sel { 6.0 } else { 4.2 },
            Stroke::new(1.0_f32, crate::ui::rgba_srgb(255, 255, 255, alpha / 2)),
        );
    }
}

/// Renders custom user markers and active GPS waypoint beacon on the map.
#[allow(clippy::too_many_arguments)]
pub fn draw_markers_and_waypoint(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    markers: &[CustomMarker],
    waypoint: Option<&WaypointState>,
    camera: &Camera,
    blocked_rects: &[Rect],
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    recorder.record("#markers-layer", screen);
    if !ui_state.show_markers {
        return;
    }

    let ppp = ctx.pixels_per_point().max(0.5);

    // Destino en rosa y punto recién elegido en celeste, con el mismo haz
    let picked = ui_state
        .location_info
        .as_ref()
        .map(|l| (l.x, l.y))
        .or_else(|| ui_state.marker_editor.as_ref().filter(|e| !e.is_wp && e.idx.is_none()).map(|e| (e.x, e.y)))
        .filter(|&(x, y)| !waypoint.is_some_and(|w| (w.x - x).hypot(w.y - y) < 18.0));
    let mut temp_grow = 1.0;
    match (picked, ui_state.temp_pin) {
        (Some((x, y)), Some((a, b, t))) if a == x && b == y => {
            let k = (t.elapsed().as_secs_f32() / 0.28).min(1.0);
            temp_grow = 1.0 - (1.0 - k).powi(3);
            if k < 1.0 {
                ctx.request_repaint();
            }
        }
        (Some((x, y)), _) => {
            ui_state.temp_pin = Some((x, y, std::time::Instant::now()));
            temp_grow = 0.0;
            ctx.request_repaint();
        }
        (None, _) => ui_state.temp_pin = None,
    }

    // Draw clickable marker pins & labels
    egui::Area::new(egui::Id::new("markers_layer_pins"))
        .fixed_pos(pos2(0.0, 0.0))
        .order(Order::Background)
        .show(ctx, |ui| {
            // Primero los haces, así el pin queda por encima del anillo
            let bp = ui.painter().with_clip_rect(screen);
            if let Some(wp) = waypoint {
                ui_state.decor_active |= draw_beacon(&bp, camera, wp.x, wp.y, WP_RGB, 1.0);
            }
            if let Some((x, y)) = picked {
                ui_state.decor_active |= draw_beacon(&bp, camera, x, y, PICK_RGB, temp_grow);
            }
            let visible = |x: f32, y: f32| {
                let sp = camera.world_to_screen(glam::Vec3::new(x, 12.0, -y))?;
                let at = pos2((sp.x / ppp).round(), (sp.y / ppp).round());
                (screen.expand(40.0).contains(at) && !blocked_rects.iter().any(|r| r.contains(at))).then_some(at)
            };
            for (idx, m) in markers.iter().enumerate() {
                if let Some(at) = visible(m.x, m.y) {
                    if draw_pin_marker(ui, at.x, at.y, &m.name, parse_marker_hex(&m.c)) {
                        actions.open_edit_marker = Some(idx);
                    }
                }
            }
            if let Some(at) = waypoint.and_then(|w| visible(w.x, w.y)) {
                if draw_pin_marker(ui, at.x, at.y, i18n.ui(lang, "mk_wp_tag"), Color32::from_rgb(WP_RGB.0, WP_RGB.1, WP_RGB.2)) {
                    actions.open_edit_waypoint = true;
                }
            }
            // El editor ya marca el lugar con su punta: ahí alcanza con el haz
            if let Some(at) = picked.filter(|_| ui_state.marker_editor.is_none()).and_then(|(x, y)| visible(x, y)) {
                let p = ui.painter().clone();
                let c = at + vec2(0.0, -9.0 - 16.0 * (1.0 - temp_grow));
                kit::shadow(&p, Rect::from_center_size(c + vec2(1.4, 0.0), vec2(18.0, 18.0)), 9, 1, 8, rgba(0, 0, 0, 0.7));
                p.add(drop_shape(c, 9.0, Color32::WHITE));
                p.add(drop_shape(c, 7.0, Color32::from_rgb(PICK_RGB.0, PICK_RGB.1, PICK_RGB.2)));
                p.circle_filled(c, 2.6, Color32::WHITE);
            }
        });
}

const WP_RGB: (u8, u8, u8) = (255, 84, 164);
const PICK_RGB: (u8, u8, u8) = (64, 208, 255);

/// Haz vertical y anillo en el piso que late, como en la app web: anillo de 14 a 24 m por
/// `max(0.6, distancia / 1400) * (1 + 0.12 * sin(ms * 0.005))` y haz de 450 m de alto.
/// Devuelve si quedó a la vista. `grow` va de 0 a 1 mientras aparece.
fn draw_beacon(p: &egui::Painter, camera: &Camera, x: f32, y: f32, (r, g, b): (u8, u8, u8), grow: f32) -> bool {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let ms = START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32() * 1000.0;
    let ctx = p.ctx();
    let ppp = ctx.pixels_per_point().max(0.5);
    let at = |x: f32, h: f32, y: f32| camera.world_to_screen(glam::Vec3::new(x, h, -y)).map(|s| pos2(s.x / ppp, s.y / ppp));
    let Some(base) = at(x, 2.0, y) else { return false };
    let screen = ctx.screen_rect();
    let eye = camera.eye_position();
    let away = (eye - glam::Vec3::new(x, 2.0, -y)).length().max(1.0);
    let px_per_m = camera.viewport.y / ppp / (2.0 * (crate::camera::FOV_Y_DEG.to_radians() * 0.5).tan() * away);
    // Con la cámara baja, la punta quedaría detrás: se acorta
    let top = at(x, 450.0_f32.min(eye.y * 0.7) * grow, y);
    let sc = (camera.distance / 1400.0).max(0.6) * (1.0 + 0.12 * (ms * 0.005).sin());
    let seen = screen.expand(80.0).contains(base) || top.is_some_and(|t| screen.expand(20.0).contains(t));
    if !seen {
        return false;
    }

    let ring = |r0: f32, r1: f32, a: f32| {
        let mut m = egui::Mesh::default();
        const N: u32 = 48;
        for i in 0..=N {
            let t = std::f32::consts::TAU * i as f32 / N as f32;
            for rad in [r0, r1] {
                let Some(q) = at(x + t.cos() * rad, 2.0, y + t.sin() * rad) else { return };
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
    ring(14.0 * sc * grow, 24.0 * sc * grow, 0.9 * grow);
    // Onda que sale del anillo y se apaga
    let wave = (ms / 1800.0).fract();
    let w = 24.0 * (camera.distance / 1400.0).max(0.6) * (1.0 + wave * 1.3) * grow;
    ring(w, w * 1.07, 0.45 * (1.0 - wave) * grow);

    if let Some(top) = top {
        let d = top - base;
        if d.length() > 2.0 {
            let n = vec2(-d.y, d.x) / d.length();
            for (half, a) in [((3.5 * px_per_m).max(2.6), 0.42), ((1.2 * px_per_m).max(0.9), 0.60)] {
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

/// Gota de `.pin-dot` (círculo con una punta hacia abajo).
fn drop_shape(c: egui::Pos2, r: f32, col: Color32) -> egui::Shape {
    let mut pts = vec![c + vec2(0.0, r * std::f32::consts::SQRT_2)];
    for i in 0..=27 {
        let a = (135.0 + i as f32 * 10.0).to_radians();
        pts.push(c + vec2(a.cos(), a.sin()) * r);
    }
    egui::Shape::convex_polygon(pts, col, Stroke::NONE)
}

/// `.pin-marker`: cartel con el nombre y la gota. Devuelve si se hizo clic.
fn draw_pin_marker(ui: &mut egui::Ui, x: f32, y: f32, name: &str, col: Color32) -> bool {
    let p = ui.painter().clone();
    let t = T(F::Semi, 11.0, 0.0);
    let w = (t.width(&p, name) + 16.0).round();
    let lbl = Rect::from_min_size(pos2((x - w * 0.5).round(), y - 43.0), vec2(w, 21.0));
    let hit = lbl.union(Rect::from_center_size(pos2(x, y - 9.0), vec2(20.0, 26.0)));
    let resp = ui.allocate_rect(hit, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    kit::fill(&p, lbl, 3, rgba(14, 12, 30, 0.9));
    kit::border(&p, lbl, 3, white(0.2));
    kit::txc(&p, lbl, name, t, Color32::WHITE);
    let c = pos2(x, y - 9.0);
    kit::shadow(&p, Rect::from_center_size(c + vec2(1.4, 0.0), vec2(18.0, 18.0)), 9, 1, 8, rgba(0, 0, 0, 0.7));
    p.add(drop_shape(c, 9.0, Color32::WHITE));
    p.add(drop_shape(c, 7.0, col));
    resp.clicked()
}

/// `.lm-mk`: lugar del globo del editor (arriba del punto, o abajo si no entra).
pub fn marker_editor_rect(ctx: &egui::Context, ed: &MarkerEditorState, camera: &Camera) -> Rect {
    editor_place(ctx, ed, camera).0
}

/// Caja, x de la punta y si va por debajo del punto.
fn editor_place(ctx: &egui::Context, ed: &MarkerEditorState, camera: &Camera) -> (Rect, f32, bool) {
    let (w, h) = (ctx.screen_rect().width(), ctx.screen_rect().height());
    let ppp = ctx.pixels_per_point().max(0.5);
    let size = vec2(264.0, if ed.is_wp { 107.0 } else { 188.0 });
    if ed.pinned_center {
        let at = pos2(((w - size.x) * 0.5).round(), ((h - 450.0) * 0.5 + 28.0).round());
        return (Rect::from_min_size(at, size), w * 0.5, false);
    }
    let lift = if ed.is_wp || ed.idx.is_some() { 12.0 } else { 0.0 };
    let Some(sp) = camera.world_to_screen(glam::Vec3::new(ed.x, lift, -ed.y)) else {
        let r = Rect::from_center_size(pos2(w * 0.5, h * 0.5).round(), size);
        return (r, r.center().x, false);
    };
    let (sx, sy) = (sp.x / ppp, sp.y / ppp);
    let dx = (136.0 - sx).max((w - 136.0 - sx).min(0.0)).clamp(-122.0, 122.0);
    let below = sy < 290.0;
    let y = if below { sy + 9.0 } else { sy - 9.0 - size.y };
    (Rect::from_min_size(pos2((sx + dx - 132.0).round(), y.round()), size), sx.round(), below)
}

/// Editor de marcadores (`.lm-mk`).
#[allow(clippy::too_many_arguments)]
pub fn show_marker_editor(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    waypoint: Option<&WaypointState>,
    camera: &Camera,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let Some(mut ed) = ui_state.marker_editor.clone() else {
        return;
    };
    let (r, tip, below) = editor_place(ctx, &ed, camera);
    let is_wp_here = waypoint.is_some_and(|wp| (wp.x - ed.x).hypot(wp.y - ed.y) < 18.0);
    let title = i18n.ui(lang, if ed.is_wp { "mk_wp" } else if ed.idx.is_some() { "mk_edit" } else { "mk_new" });
    let mut close_now = false;
    let mut save_now = false;

    egui::Area::new(egui::Id::new("marker_editor_balloon"))
        .fixed_pos(r.min)
        .order(Order::Foreground)
        .constrain(false)
        .show(ctx, |ui| {
            ui.allocate_rect(r, Sense::click());
            let p = ui.painter().clone();
            let bg = rgba(18, 12, 38, 0.96);
            let bg = kit::sk(bg, rgba(32, 28, 44, 0.97));
            if kit::skin() {
                kit::shadow(&p, r, 0, 12, 30, rgba(0, 0, 0, 0.5));
                kit::fill(&p, r, 0, bg);
            } else {
                kit::shadow(&p, r, 14, 18, 44, rgba(0, 0, 0, 0.55));
                kit::fill(&p, r, 14, bg);
                kit::border(&p, r, 14, white(0.13));
            }
            // La punta (cuadrado de 11 px girado, sólo la mitad que asoma)
            let (e, d) = if below { (r.min.y, -7.8_f32) } else { (r.max.y, 7.8) };
            let s = d.signum();
            p.add(egui::Shape::convex_polygon(
                vec![pos2(tip - 7.8, e - s), pos2(tip, e - s + d), pos2(tip + 7.8, e - s)],
                bg, Stroke::NONE,
            ));
            let line = Stroke::new(1.0_f32, white(kit::sk(0.13, 0.0)));
            p.line_segment([pos2(tip - 7.3, e - s * 0.5), pos2(tip, e + d - s * 1.5)], line);
            p.line_segment([pos2(tip, e + d - s * 1.5), pos2(tip + 7.3, e - s * 0.5)], line);

            let (x, y) = (r.min.x + 15.0, r.min.y + 15.0);
            if kit::skin() {
                kit::txl(&p, x, y + 8.0, &title.to_uppercase(), T(F::G700, 20.0, 0.3), Color32::WHITE);
            } else {
                kit::txl(&p, x, y + 8.0, title, T(F::M800, 13.5, 0.0), Color32::WHITE);
            }
            let xy = format!("X: {} · Y: {}", poi_card::js_round(ed.x), poi_card::js_round(ed.y));
            win::sys(&p, x, y + 25.5, &xy, F::V600, 11.0, rgba(232, 224, 255, 0.66));
            let xr = win::rect(r.max.x - 41.0, y, 26.0, 26.0);
            let xh = win::click(ui, xr);
            if xh.hovered() {
                kit::fill(&p, xr, 8, white(0.1));
            }
            kit::symbol_in(&p, xr, "✕", T(F::M600, 13.0, 0.0), if xh.hovered() { Color32::WHITE } else { white(0.6) });
            close_now |= xh.clicked();

            let mut row = y + 43.0;
            if !ed.is_wp {
                let ir = win::rect(x, row, 234.0, 37.0);
                let id = egui::Id::new("marker_name_input");
                let focus = ui.memory(|m| m.has_focus(id)) || ed.focus_input;
                if focus {
                    p.rect_stroke(ir, kit::sk(9, 0), Stroke::new(3.0_f32, rgba(255, 79, 154, 0.18)), egui::StrokeKind::Outside);
                }
                kit::fill(&p, ir, 9, white(0.06));
                kit::border(&p, ir, 9, if focus { Color32::from_rgb(255, 79, 154) } else { white(0.14) });
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(ir.shrink2(vec2(12.0, 1.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let te = child.add(
                    TextEdit::singleline(&mut ed.name)
                        .id(id)
                        .frame(false)
                        .margin(egui::Margin::ZERO)
                        .char_limit(60)
                        .desired_width(210.0)
                        .text_color(Color32::WHITE)
                        .font(F::V600.id(13.0)),
                );
                if ed.focus_input {
                    te.request_focus();
                    ed.focus_input = false;
                }
                if (te.has_focus() || te.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter)) {
                    save_now = true;
                }
                for (i, hex) in MARKER_COLORS.iter().enumerate() {
                    let c = win::rect(x + 2.0 + i as f32 * 29.0, row + 48.0, 20.0, 20.0);
                    if win::click(ui, c).clicked() {
                        ed.color = (*hex).to_string();
                    }
                    if ed.color == *hex {
                        p.circle_filled(c.center(), 14.0, Color32::WHITE);
                        p.circle_filled(c.center(), 12.0, kit::sk(Color32::from_rgb(18, 12, 38), Color32::from_rgb(32, 28, 44)));
                    }
                    p.circle_filled(c.center(), 10.0, parse_marker_hex(hex));
                }
                row += 81.0;
            }

            let t = T(F::M700, 11.5, 0.0);
            let wp_lbl = i18n.ui(lang, if is_wp_here { "loc_clear_wp" } else { "loc_set_wp" });
            let del = i18n.ui(lang, "ic_delete");
            let del_w = if ed.idx.is_some() && !ed.is_wp { (t.width(&p, del) + 18.0).round() } else { 0.0 };
            let total = 234.0 - if del_w > 0.0 { del_w + 7.0 } else { 0.0 };
            let mut bx = x;
            let mut wp_w = total;
            if !ed.is_wp {
                let half = (total - 7.0 - 34.0) * 0.5;
                wp_w = (half + 18.0).max(t.width(&p, wp_lbl) + 18.0).round();
                let b = win::rect(x, row, total - 7.0 - wp_w, 34.0);
                let resp = win::click(ui, b);
                let label = i18n.ui(lang, if ed.idx.is_some() { "mk_save" } else { "mk_add" });
                if kit::skin() {
                    kit::fill(&p, b, 0, if resp.hovered() { Color32::from_rgb(244, 246, 252) } else { super::gta::PINK });
                    kit::txc(&p, b, label, t, Color32::from_rgb(22, 27, 38));
                } else {
                    kit::grad(&p, b, 9, &[Grad::Linear(135.0, &[(0.0, (255, 79, 154, 1.0)), (1.0, (168, 85, 247, 1.0))])]);
                    if resp.hovered() {
                        kit::fill(&p, b, 9, white(0.08));
                    }
                    kit::txc(&p, b, label, t, Color32::WHITE);
                }
                save_now |= resp.clicked();
                bx = b.max.x + 7.0;
            }
            let plain = |ui: &mut egui::Ui, b: Rect, s: &str, c: Color32| {
                let resp = win::click(ui, b);
                let on = kit::skin() && resp.hovered();
                kit::fill(&p, b, 9, if on { Color32::from_rgb(244, 246, 252) } else { white(kit::sk(if resp.hovered() { 0.14 } else { 0.07 }, 0.13)) });
                kit::border(&p, b, 9, white(kit::sk(0.14, 0.0)));
                kit::txc(&p, b, s, t, if on { Color32::from_rgb(22, 27, 38) } else { c });
                resp.clicked()
            };
            if plain(ui, win::rect(bx, row, wp_w, 34.0), wp_lbl, Color32::WHITE) {
                if let Some(i) = ed.idx {
                    actions.save_marker = Some((Some(i), marker_of(&ed)));
                }
                if is_wp_here {
                    actions.clear_waypoint = true;
                } else {
                    actions.set_waypoint = Some((ed.x, ed.y));
                }
                close_now = true;
            }
            if del_w > 0.0 {
                let b = win::rect(x + 234.0 - del_w, row, del_w, 34.0);
                if plain(ui, b, del, Color32::from_rgb(255, 157, 180)) {
                    actions.delete_marker = ed.idx;
                    close_now = true;
                }
            }
        });

    recorder.record(".lm-mk", r);
    if save_now {
        actions.save_marker = Some((ed.idx, marker_of(&ed)));
        close_now = true;
    }
    ui_state.marker_editor = if close_now { None } else { Some(ed) };
}

fn marker_of(ed: &MarkerEditorState) -> CustomMarker {
    let nm = ed.name.trim();
    CustomMarker {
        name: if nm.is_empty() { "Marcador".to_owned() } else { nm.chars().take(60).collect() },
        x: ed.x,
        y: ed.y,
        c: ed.color.clone(),
    }
}

/// Ficha del lugar tocado en el mapa, con el mismo aspecto que la de un punto.
#[allow(clippy::too_many_arguments)]
pub fn show_location_info_card(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    live_pos: Option<(f32, f32)>,
    camera: &Camera,
    waypoint: Option<&WaypointState>,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let Some(loc) = ui_state.location_info.clone() else {
        return;
    };
    let left = (ctx.screen_rect().width() - 342.0).max(360.0).round();
    let (px, py) = live_pos.unwrap_or((camera.target.x, -camera.target.z));
    let dist = (loc.x - px).hypot(loc.y - py);
    let dist = if dist >= 1000.0 { format!("{:.2} km", dist / 1000.0) } else { format!("{dist:.0} m") };
    let here = waypoint.is_some_and(|wp| (wp.x - loc.x).hypot(wp.y - loc.y) < 18.0);
    let title = loc.street.as_deref().unwrap_or(loc.neighborhood.as_str()).to_uppercase();
    let street_h = if loc.street.is_some() { 25.4 } else { 0.0 };
    let all = win::rect(left, 76.0, 318.0, 41.0 + 11.0 + 24.0 + street_h + 31.0 + 9.0 + 24.0 + 11.0);

    let close = egui::Area::new(egui::Id::new("location_info_card"))
        .fixed_pos(all.min)
        .order(Order::Middle)
        .constrain(false)
        .show(ctx, |ui| {
            ui.allocate_rect(all, Sense::click());
            let p = ui.painter().clone();
            let head = Rect::from_min_size(all.min + vec2(1.0, 1.0), vec2(316.0, 39.0));
            let slots: Vec<_> = (0..7).map(|_| p.add(egui::Shape::Noop)).collect();
            poi_card::shell(&p, &slots, all, head);
            let x = head.min.x + 14.0;
            let t = kit::sk(T(F::Black, 13.5, 0.54), T(F::G700, 21.0, 0.3));
            poi_card::seg(&p, x, head.min.y + 19.0, &t.fit(&p, &title, 262.0), t, Color32::WHITE);
            let mut close = poi_card::close_x(ui, &p, head, recorder);
            let mut y = head.max.y + 11.0;
            poi_card::seg(&p, x, y + 8.0, i18n.ui(lang, "loc_subtitle"), T(F::Black, 10.0, 0.8), rgba(205, 214, 245, 0.72));
            let dt = T(F::Semi, 11.0, 0.0);
            poi_card::seg_r(&p, x + 288.0, y + 8.0, i18n.poi(lang, &loc.neighborhood), dt, kit::sk(poi_card::TEAL, super::gta::PINK));
            y += 24.0;
            if let Some(st) = &loc.street {
                let t = T(F::Sans, 13.0, 0.0);
                let s = format!("{} {st}", i18n.ui(lang, "loc_street"));
                poi_card::seg(&p, x, y + 8.7, &t.fit(&p, &s, 288.0), t, rgba(240, 242, 255, 0.9));
                y += street_h;
            }
            if poi_card::ibtn(ui, &p, win::rect(x, y, 141.0, 31.0), i18n.ui(lang, "loc_add_marker"), poi_card::S::Primary) {
                actions.open_add_marker_at = Some((loc.x, loc.y));
                close = true;
            }
            let (s, k) = if here { ("loc_clear_wp", poi_card::S::WpOn) } else { ("loc_set_wp", poi_card::S::Wp) };
            if poi_card::ibtn(ui, &p, win::rect(x + 147.0, y, 141.0, 31.0), i18n.ui(lang, s), k) {
                if here {
                    actions.clear_waypoint = true;
                } else {
                    actions.set_waypoint = Some((loc.x, loc.y));
                }
            }
            y += 40.0;
            poi_card::line(&p, x, y, 0.08);
            let c = rgba(190, 202, 235, 0.72);
            poi_card::seg(&p, x, y + 16.0, &format!("X: {} · Y: {}", poi_card::js_round(loc.x), poi_card::js_round(loc.y)), dt, c);
            poi_card::seg_r(&p, x + 288.0, y + 16.0, &dist, dt, c);
            close
        })
        .inner;
    recorder.record("#info-card", all);
    if close {
        ui_state.location_info = None;
    }
}

/// `#poi-tooltip`: tarjeta que aparece al pasar el mouse por un punto.
#[allow(clippy::too_many_arguments)]
pub fn show_poi_hover_tooltip(
    ctx: &egui::Context,
    ui_state: &UiState,
    datos_dir: &std::path::Path,
    lang: Lang,
    i18n: &I18n,
    pois: &PoiDatabase,
    filters: &FilterState,
    photo_cache: &crate::photos::PhotoCache,
    found_ids: &HashSet<String>,
    live_pos: Option<(f32, f32)>,
    camera: &Camera,
    hovered_poi: Option<usize>,
) {
    let Some(item) = hovered_poi.and_then(|i| pois.items.get(i)) else {
        return;
    };
    let ppp = ctx.pixels_per_point().max(0.5);
    let Some(sp) = camera.world_to_screen(item.world_pos()) else {
        return;
    };
    let (sx, sy) = (sp.x / ppp, sp.y / ppp);
    let screen = ctx.screen_rect();
    let cat = pois.cat_index.get(&item.c).map(|&ci| &pois.categories[ci]);
    let (px, py) = live_pos.unwrap_or((camera.target.x, -camera.target.z));
    let d = (item.x - px).hypot(item.y - py);
    let dist = if d >= 1000.0 { format!("{:.1} km", d / 1000.0) } else { format!("{d:.0} m") };

    egui::Area::new(egui::Id::new("poi_hover_tooltip"))
        .fixed_pos(screen.min)
        .order(Order::Tooltip)
        .interactable(false)
        .constrain(false)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            // Alto de cada parte antes de dibujar: la tarjeta se ubica según su alto
            let dt = T(F::Bold, 10.5, 0.0);
            let nt = kit::sk(T(F::Black, 13.5, 0.54), T(F::G700, 18.0, 0.3));
            let nl = kit::sk(16.2, 20.0);
            let name_w = 240.0 - dt.width(&p, &dist);
            let name = kit::para_galley(&p, name_w, nl, &[(i18n.poi(lang, &item.n).to_uppercase(), nt, Color32::WHITE)]);
            let name_h = name.rows.len() as f32 * nl;
            let pills = item.ch.is_some() as u8 as f32 + (item.c == "veh_raros" && item.vm.is_some()) as u8 as f32;
            let raw = if item.d.is_empty() { cat.map_or("", |c| c.guide.as_str()) } else { item.d.as_str() };
            let dc = rgba(235, 238, 255, 0.86);
            let ds = T(F::Sans, 12.0, 0.0);
            let mut text = i18n.poi(lang, raw).to_owned();
            let mut desc = kit::para_galley(&p, 248.0, 16.8, &[(text.clone(), ds, dc)]);
            if desc.rows.len() > 3 {
                let keep: usize = desc.rows[..3].iter().map(|r| r.char_count_including_newline()).sum();
                text = text.chars().take(keep).collect();
                loop {
                    let cut = format!("{}…", text.trim_end());
                    desc = kit::para_galley(&p, 248.0, 16.8, &[(cut, ds, dc)]);
                    if desc.rows.len() <= 3 || text.pop().is_none() {
                        break;
                    }
                }
            }
            let desc_h = if raw.is_empty() { 0.0 } else { 5.0 + desc.rows.len() as f32 * 16.8 };
            let (tier, inc) = (item.tier.is_some(), !item.inc.is_empty());
            let rows_h = if tier || inc {
                16.0 + if tier { 14.0 } else { 0.0 } + if inc { 17.0 } else { 0.0 } + if tier && inc { 11.0 } else { 0.0 }
            } else {
                0.0
            };
            let h = 12.0 + name_h + pills * 27.5 + desc_h + rows_h + 14.0 + 20.0 + 11.0;
            let mut tx = sx + 22.0;
            if tx + 276.0 > screen.width() - 16.0 {
                tx = sx - 298.0;
            }
            let ty = (sy - h * 0.45).max(64.0).min(screen.height() - h - 16.0);
            let r = win::rect(tx.max(16.0).round(), ty.round(), 276.0, h);
            if kit::skin() {
                kit::skin_window(&p, r);
                kit::pink_line(&p, r.min.x, r.min.y, r.width());
            } else {
                kit::shadow(&p, r, 4, 12, 30, rgba(0, 0, 0, 0.72));
                kit::fill(&p, r, 4, rgba(16, 15, 30, 0.92));
                kit::border(&p, r, 4, white(0.18));
            }

            let x = r.min.x + 14.0;
            let right = x + 248.0;
            let mut y = r.min.y + 12.0;
            let line = |y: f32, a: f32| kit::fill(&p, win::rect(x, y, 248.0, 1.0), 0, white(a));
            let last_w = name.rows.last().map_or(0.0, |r| r.rect.width());
            let mut ex = x + last_w + 5.0;
            for (on, icon) in [
                (photo_cache.has_user_photo(&item.id), "ic_photo"),
                (ui_state.poi_notes_draft.get(&item.id).is_some_and(|n| !n.trim().is_empty()), "ic_note"),
            ] {
                if on && ex + 14.0 < x + name_w {
                    kit::svg(&p, icon, Rect::from_center_size(pos2(ex + 7.0, y + name_h - 8.0), vec2(14.0, 14.0)), Color32::WHITE);
                    ex += 18.0;
                }
            }
            p.galley(pos2(x, y - 0.6), name, Color32::WHITE);
            poi_card::seg_r(&p, right, y + 8.0, &dist, dt, rgba(210, 220, 248, 0.78));
            y += name_h;
            if pills > 0.0 {
                y = poi_card::item_pills(&p, x, y + 5.0, item, lang, i18n, false) - 5.0;
            }
            if desc_h > 0.0 {
                p.galley(pos2(x, y + 4.6), desc, dc);
                y += desc_h;
            }
            if rows_h > 0.0 {
                line(y + 8.0, 0.16);
                y += 16.0;
                let t = T(F::Bold, 10.5, 0.84);
                let c = rgba(215, 222, 245, 0.78);
                if let Some(tier) = &item.tier {
                    poi_card::seg(&p, x, y + 7.0, i18n.ui(lang, "ic_inventory"), t, c);
                    poi_card::seg_r(&p, right, y + 7.0, &i18n.poi(lang, tier).to_uppercase(), T(F::Black, 10.5, 0.84), Color32::WHITE);
                    y += 14.0;
                }
                if inc {
                    if tier {
                        line(y + 5.0, 0.10);
                        y += 11.0;
                    }
                    poi_card::seg(&p, x, y + 8.5, i18n.ui(lang, "ic_includes"), t, c);
                    let mut ix = right - (item.inc.len() as f32 * 23.0 - 6.0);
                    for f in &item.inc {
                        kit::white_png(&p, &datos_dir.join("icons").join(f), win::rect(ix, y, 17.0, 17.0));
                        ix += 23.0;
                    }
                    y += 17.0;
                }
            }
            line(y + 7.0, 0.12);
            y += 14.0;
            let key = filters.row_of(item).map_or(item.c.as_str(), |r| r.key.as_str());
            poi_card::draw_item_pin(&p, ui_state, key, item, win::rect(x, y, 20.0, 20.0));
            let sc = rgba(215, 222, 245, 0.85);
            let sub = match item.sub.as_deref().filter(|s| !s.is_empty()) {
                Some(s) => i18n.poi(lang, s),
                None => i18n.cat_name(lang, &item.c, cat.map_or(item.c.as_str(), |c| c.name.as_str())),
            };
            poi_card::seg(&p, x + 26.0, y + 10.0, sub, T(F::Semi, 10.5, 0.0), sc);
            if found_ids.contains(&item.id) {
                let s = format!("✓ {}", i18n.ui(lang, "ic_found"));
                poi_card::seg_r(&p, right, y + 10.0, &s, T(F::Black, 10.5, 0.0), Color32::from_rgb(73, 226, 168));
            }
        });
}

/// `#wp-toast`: aviso corto arriba, en el centro.
pub fn show_toast(ctx: &egui::Context, ui_state: &mut UiState) {
    let Some((ref text, is_err, expires_at)) = ui_state.toast else {
        return;
    };
    if std::time::Instant::now() >= expires_at {
        ui_state.toast = None;
        return;
    }
    let (br, fg, dot) = if is_err {
        (rgba(248, 113, 113, 0.75), Color32::from_rgb(254, 202, 202), Color32::from_rgb(248, 113, 113))
    } else {
        (rgba(73, 226, 168, 0.72), Color32::from_rgb(209, 250, 229), Color32::from_rgb(73, 226, 168))
    };
    let p = ctx.layer_painter(LayerId::new(Order::Tooltip, egui::Id::new("lm_toast")));
    let t = T(F::Black, 12.0, 0.48);
    let screen = ctx.screen_rect();
    let text = t.fit(&p, text, screen.width() - 120.0);
    let w = (t.width(&p, &text) + 50.0).round();
    let r = win::rect((screen.width() - w) * 0.5, 66.0, w, 34.0);
    let fg = if ui_state.gta.on { Color32::WHITE } else { fg };
    if ui_state.gta.on {
        kit::skin_window(&p, r);
        kit::fill(&p, Rect::from_min_size(r.min, vec2(4.0, r.height())), 0, if is_err { dot } else { super::gta::PINK });
    } else {
        kit::shadow(&p, r, 17, 10, 28, rgba(0, 0, 0, 0.65));
        kit::fill(&p, r, 17, rgba(15, 14, 30, 0.94));
        kit::border(&p, r, 17, br);
    }
    let c = pos2(r.min.x + 21.0, r.center().y);
    if !is_err {
        kit::shadow(&p, Rect::from_center_size(c, vec2(8.0, 8.0)), 4, 0, 8, dot);
    }
    p.circle_filled(c, 4.0, dot);
    poi_card::seg(&p, r.min.x + 33.0, r.center().y, &text, t, fg);
}
