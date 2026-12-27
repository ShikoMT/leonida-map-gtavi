use super::kit::{self, F, Grad, T};
use super::{
    BG_PANEL, BORDER_VIOLET, LayoutRecorder, TEXT_PRIMARY, TEXT_SECONDARY, UiActions,
    UiState, font_bold,
};
use crate::camera::Camera;
use crate::chains::ChainIndex;
use crate::i18n::{I18n, Lang};
use crate::menu::FilterState;
use crate::pois::PoiDatabase;
use crate::world_data::{LabelKind, MapLabel};
use egui::epaint::ClippedShape;
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, LayerId, Margin, Order, Rect, RichText, Sense,
    Shape, Stroke, Vec2, pos2, vec2,
};
use std::collections::HashSet;

/// Place names (`.map-label`), drawn by the renderer between the map and the points.
pub fn draw_map_labels(
    ctx: &egui::Context,
    labels: &[MapLabel],
    lang: Lang,
    camera: &Camera,
    day: f32,
) -> Vec<ClippedShape> {
    let dist = camera.distance;
    let screen = ctx.screen_rect();
    let ppp = ctx.pixels_per_point().max(0.5);
    let measure = ctx.layer_painter(LayerId::background());
    let mut out: Vec<Shape> = Vec::new();

    for l in labels {
        if dist < l.min_d * 0.7 || dist > l.max_d * 1.25 {
            continue;
        }
        let fade_in = ((dist - l.min_d * 0.7) / (l.min_d * 0.35 + 1.0)).clamp(0.0, 1.0);
        let fade_out = ((l.max_d * 1.25 - dist) / (l.max_d * 0.3 + 1.0)).clamp(0.0, 1.0);
        let op = fade_in.min(fade_out);
        if op < 0.02 {
            continue;
        }
        let Some(sp) = camera.world_to_screen(l.world_pos) else {
            continue;
        };
        let c = pos2((sp.x / ppp).round(), (sp.y / ppp).round());
        if !screen.expand2(vec2(screen.width() * 0.08, screen.height() * 0.08)).contains(c) {
            continue;
        }

        // Exact values of the `.lbl-*` rules: font, size, letter-spacing, upper case, colour, alpha
        let by_day = |d: [u8; 3], n: [u8; 3]| if day >= 0.5 { d } else { n };
        let (t, upper, rgb, alpha) = match l.kind {
            LabelKind::State => (T(F::Semi, 30.0, 12.6), true, [242, 245, 255], 0.78),
            LabelKind::County => (T(F::Black, 17.0, 2.38), true, [250, 250, 255], 0.92),
            LabelKind::Subregion => (T(F::Bold, 13.0, 1.3), true, [220, 232, 245], 0.72),
            LabelKind::Ocean => (T(F::Italic, 14.0, 1.12), false, by_day([220, 242, 255], [208, 216, 255]), 0.85),
            LabelKind::Water => (T(F::Italic, 12.0, 0.48), false, by_day([216, 244, 255], [196, 210, 255]), 0.90),
            LabelKind::City => (T(F::Bold, 18.0, 0.72), false, [255, 255, 255], 0.96),
            LabelKind::Town => (T(F::Bold, 14.0, 0.42), false, [240, 244, 255], 0.92),
            LabelKind::District => (T(F::Semi, 12.0, 0.36), false, [118, 235, 192], 0.92),
            LabelKind::Poi => (T(F::Semi, 11.0, 0.22), false, [215, 224, 245], 0.85),
        };
        let name = if lang.is_en() { &l.name_en } else { &l.name };
        let name = if upper { name.to_uppercase() } else { name.clone() };
        let col = kit::rgba(rgb[0], rgb[1], rgb[2], alpha * op);
        let g = t.galley(&measure, &name, col);
        let at = (c - g.size() * 0.5).round();
        kit::text_glow(&mut out, &g, at, 4.0, kit::rgba(8, 8, 22, 0.95 * op));
        kit::text_glow(&mut out, &g, at, 10.0, kit::rgba(8, 8, 22, 0.5 * op));
        out.push(Shape::galley(at, g, col));
    }
    out.into_iter()
        .map(|shape| ClippedShape { clip_rect: screen, shape })
        .collect()
}

/// Draws crisp dark `#161822` step numbers directly centered on Portal / active mystery pins.
#[allow(clippy::too_many_arguments)]
pub fn draw_step_badges(
    ctx: &egui::Context,
    pois: &PoiDatabase,
    filters: &FilterState,
    chains: &ChainIndex,
    found_ids: &HashSet<String>,
    hide_found: bool,
    selected_poi: Option<usize>,
    camera: &Camera,
) {
    let painter = ctx.layer_painter(LayerId::new(
        Order::Background,
        egui::Id::new("step_badges"),
    ));
    let screen = ctx.screen_rect();
    let ppp = ctx.pixels_per_point().max(0.5);
    let zoomed_out = camera.distance > 6200.0;

    let active_chains = chains.visible_line_chains(pois, filters, selected_poi);
    for (_, list, _rgb) in active_chains {
        for &poi_idx in list {
            let item = &pois.items[poi_idx];
            let Some(step_num) = item.step else {
                continue;
            };
            let is_sel = selected_poi == Some(poi_idx);
            let is_found = found_ids.contains(&item.id);
            if hide_found && is_found && !is_sel {
                continue;
            }
            let Some(sp) = camera.world_to_screen(item.world_pos()) else {
                continue;
            };
            let sx = (sp.x / ppp).round();
            let sy = (sp.y / ppp).round();
            if sx < screen.min.x - 30.0
                || sx > screen.max.x + 30.0
                || sy < screen.min.y - 30.0
                || sy > screen.max.y + 30.0
            {
                continue;
            }

            let base_sz: f32 = if zoomed_out { 20.0 } else { 25.0 };
            let sz: f32 = if is_sel { base_sz + 5.0 } else { base_sz };
            let font_px = (sz * 0.45).round().max(9.0);
            let ink_alpha = if is_found && !is_sel { 160 } else { 255 };
            let fg_col = crate::ui::rgba_srgb(0x16, 0x18, 0x22, ink_alpha);

            kit::text(
                &painter,
                pos2(sx, sy),
                Align2::CENTER_CENTER,
                format!("{step_num}"),
                FontId::new(font_px, font_bold()),
                fg_col,
            );
        }
    }
}

fn status_dot(p: &egui::Painter, c: egui::Pos2, r: f32, col: Color32) {
    let b = Rect::from_center_size(c, vec2(r * 2.0, r * 2.0));
    kit::shadow(p, b, r as u8, 0, 6, col.gamma_multiply(0.8));
    p.circle_filled(c, r, col);
}

/// Sunset gradient of the Play button.
fn play_bg(p: &egui::Painter, r: Rect, open: bool) {
    let (dy, blur, a, op) = if open { (10, 26, 0.55, 1.0) } else { (6, 18, 0.30, 0.82) };
    kit::shadow(p, r, 11, dy, blur, kit::rgba(228, 101, 131, a * op));
    kit::grad(
        p,
        r,
        11,
        &[Grad::Linear(
            100.0,
            &[
                (0.0, (253, 180, 109, op)),
                (0.22, (243, 149, 117, op)),
                (0.5, (228, 101, 131, op)),
                (0.8, (147, 80, 145, op)),
                (1.0, (89, 65, 155, op)),
            ],
        )],
    );
}

fn play_icon(p: &egui::Painter, c: egui::Pos2, op: f32) {
    let r = Rect::from_center_size(c, vec2(15.0, 15.0));
    kit::svg(p, "play", r.translate(vec2(0.0, 1.0)), kit::rgba(60, 20, 70, 0.45 * op));
    kit::svg(p, "play", r, kit::white(op));
}

/// Bottom-left Game Dock (`#game-dock` 16, H-56, 40, 40; expands on hover to 6, H-90, 188, 84)
pub fn show_bottom_left_dock(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let h = screen.height();

    // Centrado con los íconos de la barra izquierda
    let dock_rect = Rect::from_min_size(pos2(super::gta::ICON_X - 20.0, (h - 56.0).round()), vec2(40.0, 40.0));
    let x0 = dock_rect.min.x;
    let expanded_rect = Rect::from_min_size(pos2(x0 - 10.0, (h - 90.0).round()), vec2(188.0, 84.0));
    recorder.record("#game-dock", dock_rect);

    let pointer = ctx.input(|i| i.pointer.hover_pos());
    let hovered = if ui_state.game_dock_expanded || ui_state.pin_game_dock_for_capture {
        ui_state.pin_game_dock_for_capture
            || pointer.map(|p| expanded_rect.contains(p)).unwrap_or(false)
    } else {
        pointer.map(|p| dock_rect.contains(p)).unwrap_or(false)
    };
    ui_state.game_dock_expanded = hovered;

    egui::Area::new(egui::Id::new("game_dock_area"))
        .fixed_pos(if hovered {
            expanded_rect.min
        } else {
            dock_rect.min
        })
        .order(Order::Foreground)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            if hovered {
                recorder.record(".gd-panel", expanded_rect);
                kit::shadow(&p, expanded_rect, 14, 10, 30, kit::rgba(0, 0, 0, 0.45));
                p.rect_filled(
                    expanded_rect,
                    CornerRadius::same(14),
                    kit::rgba(16, 10, 34, 0.94),
                );
                p.rect_stroke(
                    expanded_rect,
                    CornerRadius::same(14),
                    Stroke::new(1.0_f32, kit::white(0.10)),
                    egui::StrokeKind::Inside,
                );

                // Status pill (16, H-80, 140, 17) matching 10_jugar.txt
                let st_r = Rect::from_min_size(pos2(x0, (h - 80.0).round()), vec2(140.0, 17.0));
                recorder.record("#gd-status", st_r);
                let st_resp = ui.allocate_rect(st_r, Sense::click());
                let (dot, ink) = if ui_state.mod_ready {
                    (Color32::from_rgb(52, 211, 153), Color32::from_rgb(167, 243, 208))
                } else {
                    (Color32::from_rgb(255, 207, 86), Color32::from_rgb(253, 230, 138))
                };
                status_dot(&p, pos2(x0 + 7.5, st_r.center().y), 3.5, dot);
                let st_txt_r = Rect::from_min_size(
                    pos2(x0 + 19.0, (h - 78.0).round()),
                    vec2(117.0, 13.0),
                );
                recorder.record("#gd-st", st_txt_r);
                let st_t = T(F::M800, 10.5, 1.05);
                kit::txl(&p, x0 + 19.0, st_r.center().y, &ui_state.mod_status_label, st_t, ink);
                if st_resp.clicked() {
                    actions.open_game_mods_modal = true;
                }

                // Expanded JUGAR button (16, H-56, 122, 40)
                let play_r = Rect::from_min_size(pos2(x0, (h - 56.0).round()), vec2(122.0, 40.0));
                recorder.record("#gd-play", play_r);
                let play_resp = ui.allocate_rect(play_r, Sense::click());
                play_bg(&p, play_r, true);
                let play_t = T(F::M900, 13.0, 1.3);
                let play_lbl = i18n.ui(lang, "dock_play");
                let lx = play_r.center().x - (15.0 + 8.0 + play_t.width(&p, play_lbl) - 1.3) * 0.5;
                play_icon(&p, pos2(lx + 7.5, play_r.center().y), 1.0);
                let play_txt_r = Rect::from_min_size(
                    pos2(x0 + 46.0, (h - 44.0).round()),
                    vec2(54.0, 16.0),
                );
                recorder.record("#gd-play-txt", play_txt_r);
                kit::txl(&p, lx + 23.0, play_r.center().y + 1.0, play_lbl, play_t, kit::rgba(60, 20, 70, 0.45));
                kit::txl(&p, lx + 23.0, play_r.center().y, play_lbl, play_t, Color32::WHITE);
                if play_resp.clicked() {
                    actions.launch_game = true;
                }

                // Gear button (144, H-56, 40, 40)
                let cfg_r = Rect::from_min_size(pos2(x0 + 128.0, (h - 56.0).round()), vec2(40.0, 40.0));
                recorder.record("#gd-cfg", cfg_r);
                let cfg_resp = ui.allocate_rect(cfg_r, Sense::click());
                let hov = cfg_resp.hovered();
                kit::fill(&p, cfg_r, 11, kit::white(if hov { 0.12 } else { 0.06 }));
                kit::border(&p, cfg_r, 11, kit::white(0.14));
                let gear = Rect::from_center_size(cfg_r.center(), vec2(18.0, 18.0));
                kit::svg(&p, "gear2", gear, kit::white(if hov { 1.0 } else { 0.8 }));
                if cfg_resp.clicked() {
                    actions.open_game_mods_modal = true;
                }
            } else {
                recorder.record("#gd-play", dock_rect);
                let play_resp = ui.allocate_rect(dock_rect, Sense::click());
                play_bg(&p, dock_rect, false);
                play_icon(&p, dock_rect.center() + vec2(0.5, 0.0), 0.9);
                if !ui_state.mod_ready {
                    p.circle_filled(pos2(x0 + 34.0, dock_rect.min.y + 2.0), 5.0, Color32::from_rgb(255, 207, 86));
                }
                if play_resp.clicked() {
                    actions.launch_game = true;
                }
            }
        });

}

fn street_sign_font(gta: bool) -> T {
    if gta { T(F::G700, 17.0, 0.4) } else { T(F::Bold, 12.0, 0.24) }
}

pub fn street_sign_size(p: &egui::Painter, street: &str, gta: bool) -> egui::Vec2 {
    vec2((street_sign_font(gta).width(p, street) + 27.0).round(), 27.0)
}

/// Cartel verde de ruta con el nombre en un solo renglón. `min` es la esquina de arriba a la izquierda.
pub fn street_sign(p: &egui::Painter, min: egui::Pos2, street: &str, gta: bool) {
    let r = Rect::from_min_size(pos2(min.x.round(), min.y.round()), street_sign_size(p, street, gta));
    kit::skinned(false, || {
        kit::shadow(p, r, 4, 3, 12, kit::rgba(0, 0, 0, 0.55));
        kit::grad(p, r, 4, &[Grad::Linear(180.0, &[(0.0, (33, 133, 84, 1.0)), (1.0, (25, 107, 66, 1.0))])]);
    });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.5_f32, kit::white(0.72)), egui::StrokeKind::Inside);
    kit::txc(p, r, street, street_sign_font(gta), Color32::WHITE);
}

/// Pastilla con el estado del servidor para el celular, debajo de los controles.
fn host_pill(ui: &mut egui::Ui, right: f32, cy: f32, on: bool, phone: bool, lang: Lang, recorder: &mut LayoutRecorder) -> bool {
    let txt = match (on, lang.is_en()) {
        (true, false) if phone => "TELÉFONO CONECTADO",
        (true, true) if phone => "PHONE CONNECTED",
        (true, false) => "SERVIDOR ACTIVO",
        (true, true) => "SERVER ON",
        (false, false) => "SERVIDOR DESCONECTADO",
        (false, true) => "SERVER OFF",
    };
    let p = ui.painter().clone();
    let t = T(F::ArialB, 11.5, 1.15);
    let w = (t.width(&p, txt) + 36.0).round();
    let r = Rect::from_min_size(pos2((right - w).round(), cy - 11.0), vec2(w, 22.0));
    recorder.record("#host-pill", r);
    let resp = ui.allocate_rect(r, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let (dot, ink, line) = if on {
        (Color32::from_rgb(73, 226, 168), Color32::from_rgb(127, 240, 200), kit::rgba(73, 226, 168, 0.55))
    } else {
        (Color32::from_rgb(130, 142, 162), kit::rgba(232, 224, 255, 0.78), kit::white(0.22))
    };
    let bg = if on { (12, 26, 28) } else { (20, 20, 30) };
    p.rect_filled(r, 11.0, kit::rgba(bg.0, bg.1, bg.2, if resp.hovered() { 0.95 } else { 0.82 }));
    p.rect_stroke(r, 11.0, Stroke::new(1.0_f32, line), egui::StrokeKind::Inside);
    p.circle_filled(pos2(r.min.x + 13.0, cy), 4.0, dot);
    kit::txl(&p, r.min.x + 24.0, cy, txt, t, if resp.hovered() { Color32::WHITE } else { ink });
    resp.clicked()
}

/// Bottom-right controls matching 01_general.txt & 23_ventana_1100x700.txt to the pixel:
/// `#bottom-right` at (W-227, H-201, 203, 179).
#[allow(clippy::too_many_arguments)]
pub fn show_bottom_right_controls(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    camera: &Camera,
    card_open: bool,
    loaded_chunks: usize,
    total_chunks: usize,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let w = screen.width();
    let h = screen.height();

    let br_rect = Rect::from_min_size(
        pos2((w - 227.0).round(), (h - 201.0).round()),
        vec2(203.0, 179.0),
    );
    recorder.record("#bottom-right", br_rect);

    let is_3d = camera.pitch > 0.14;
    // Zoomed out there is no 3D view: the button is dimmed, like in the current app
    let view_dim = camera.distance >= crate::camera::TILT_START_DIST;
    let view_txt = if is_3d && !view_dim {
        i18n.ui(lang, "act_view_2d")
    } else {
        i18n.ui(lang, "act_view_3d")
    };

    let gta = ui_state.gta.on;
    let lift = if gta { 42.0 } else { 26.0 };
    let mut open_host = false;
    egui::Area::new(egui::Id::new("bottom_right_hud"))
        .fixed_pos(br_rect.min - vec2(0.0, lift))
        .order(Order::Middle)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            let right_edge = (w - 24.0).round();

            let mut action_row = |id: &str, txt_id: Option<&str>, y: f32, label: &str, cap: &str, op: f32| -> egui::Response {
                let lbl_t = kit::sk(T(F::ArialB, 12.0, 1.08), T(F::G700, 17.0, 0.4));
                let cap_t = T(F::ArialBlk, 11.0, 0.0);
                let cap_w = (cap_t.width(&p, cap) + 12.0).max(22.0);
                let lbl_w = lbl_t.width(&p, label);
                let total = lbl_w + 9.0 + cap_w + 12.0;
                let r = Rect::from_min_size(pos2(right_edge - total, y), vec2(total, 28.0));
                recorder.record(id, r);
                let resp = ui.allocate_rect(r, Sense::click());
                if resp.hovered() {
                    kit::fill(&p, r, 4, kit::white(0.12 * op));
                }
                let cap_r = Rect::from_min_size(pos2(r.max.x - cap_w - 6.0, r.min.y + 3.0), vec2(cap_w, 22.0));
                kit::skinned(false, || {
                    kit::shadow(&p, cap_r, 3, 2, 5, kit::rgba(0, 0, 0, 0.45 * op));
                    kit::fill(&p, cap_r, 3, kit::rgba(245, 246, 252, 0.92 * op));
                });
                kit::txc(&p, cap_r, cap, cap_t, kit::rgba(20, 18, 42, op));
                let ink = kit::rgba(245, 246, 252, op);
                let sh = kit::rgba(0, 0, 0, 0.6 * op * op);
                let slot = kit::txl_glow(&p, r.min.x + 6.0, r.center().y, label, lbl_t, ink, 4.0, sh);
                if let Some(tid) = txt_id {
                    recorder.record(tid, slot);
                }
                resp
            };

            let y0 = (h - 201.0 - lift).round();
            if !card_open {
                if action_row("#act-center", None, y0, i18n.ui(lang, "act_center"), "C", 1.0).clicked() {
                    actions.center_camera = true;
                }
                if action_row("#act-view", Some("#act-view-txt"), y0 + 35.0, view_txt, i18n.ui(lang, "act_space"), if view_dim { 0.42 } else { 1.0 }).clicked() {
                    actions.toggle_2d_3d = true;
                }
                if action_row("#act-marker", None, y0 + 70.0, i18n.ui(lang, "act_marker"), "M", 1.0)
                    .clicked()
                {
                    actions.open_add_marker = true;
                }
                if action_row("#act-waypoint", None, y0 + 105.0, i18n.ui(lang, "act_waypoint"), "F", 1.0)
                    .clicked()
                {
                    actions.set_waypoint = Some((camera.target.x, -camera.target.z));
                }
            }

            let (dot_col, live_txt) = if loaded_chunks < total_chunks {
                (
                    Color32::from_rgb(255, 207, 86),
                    format!(
                        "{} {loaded_chunks}/{total_chunks}",
                        if lang.is_en() { "LOADING" } else { "CARGANDO" }
                    ),
                )
            } else if ui_state.live_connected {
                (
                    Color32::from_rgb(73, 226, 168),
                    ui_state.live_status_text.clone(),
                )
            } else {
                (
                    Color32::from_rgb(100, 116, 139),
                    i18n.ui(lang, "live_waiting").to_string(),
                )
            };
            // Todo termina en la misma línea que las teclas de arriba
            let right = right_edge - 6.0;
            open_host = host_pill(ui, right, (h - 72.0).round(), ui_state.host_running, ui_state.host_phone.is_some(), lang, recorder);

            let live_t = T(F::ArialB, 11.5, 1.15);
            let live_w = live_t.width(&p, &live_txt);
            let live_r = Rect::from_min_size(pos2(right - live_w - 18.0, (h - 55.0).round()), vec2(live_w + 18.0, 16.0));
            recorder.record("#live-pill", live_r);
            let live_resp = ui.allocate_rect(live_r, Sense::click());
            let cy = live_r.center().y;
            if ui_state.live_connected {
                status_dot(&p, pos2(live_r.min.x + 6.0, cy), 4.0, dot_col);
            } else {
                p.circle_filled(pos2(live_r.min.x + 6.0, cy), 4.0, dot_col);
            }
            let ink = if live_resp.hovered() {
                Color32::WHITE
            } else if ui_state.live_connected {
                Color32::from_rgb(127, 240, 200)
            } else {
                kit::rgba(232, 224, 255, 0.72)
            };
            let live_txt_r = kit::txl_glow(&p, live_r.min.x + 18.0, cy, &live_txt, live_t, ink, 5.0, kit::rgba(0, 0, 0, 0.55));
            recorder.record("#live-txt", live_txt_r);
            if live_resp.clicked() && ui_state.live_connected {
                actions.center_on_player = true;
            }

            // Coords bar (W-227, H-37, 203, 15) + version v2.0.0 alongside coordinates
            let coords_r = Rect::from_min_size(
                pos2((w - 227.0).round(), (h - 37.0).round()),
                vec2(203.0, 15.0),
            );
            recorder.record("#coords-bar", coords_r);
            let mode = if is_3d { "3D" } else { "2D" };
            let coords_txt = format!(
                "X: {:.0} · Y: {:.0} · {:.0} m · {} · {}",
                camera.target.x,
                -camera.target.z,
                camera.distance,
                mode,
                super::modals::APP_VERSION
            );
            let t = T(F::Semi, 11.0, 0.0);
            let x = right - t.width(&p, &coords_txt);
            let sh = kit::rgba(0, 0, 0, 0.55);
            kit::txl_glow(&p, x, coords_r.center().y, &coords_txt, t, kit::rgba(232, 224, 255, 0.75), 4.0, sh);
        });
    if open_host {
        ui_state.show_settings_modal = true;
        ui_state.settings_tab = super::SettingsTab::Host;
    }
}

/// Draws the live GTA VI player directional arrow and optional trail polyline.
pub fn draw_player_and_trail(
    ctx: &egui::Context,
    player: &crate::live::PlayerVisual,
    live_connected: bool,
    show_trail: bool,
    camera: &Camera,
) {
    if !player.active {
        return;
    }
    let painter = ctx.layer_painter(LayerId::new(
        Order::Background,
        egui::Id::new("live_player_layer"),
    ));
    let ppp = ctx.pixels_per_point().max(0.5);
    let screen = ctx.screen_rect();

    // Trail polyline
    if show_trail && player.trail.len() >= 2 {
        let mut pts = Vec::with_capacity(player.trail.len());
        for &[tx, ty, tz] in &player.trail {
            if let Some(sp) = camera.world_to_screen(glam::Vec3::new(tx, tz.max(0.0), -ty)) {
                pts.push(pos2(sp.x / ppp, sp.y / ppp));
            }
        }
        if pts.len() >= 2 {
            painter.add(egui::Shape::line(
                pts.clone(),
                Stroke::new(4.5_f32, crate::ui::rgba_srgb(73, 226, 168, 55)),
            ));
            painter.add(egui::Shape::line(
                pts,
                Stroke::new(2.0_f32, crate::ui::rgba_srgb(73, 226, 168, 210)),
            ));
        }
    }

    // Player directional arrow
    let Some(sp) = camera.world_to_screen(glam::Vec3::new(
        player.disp_x,
        player.disp_z.max(0.0),
        -player.disp_y,
    )) else {
        return;
    };
    let c = pos2(sp.x / ppp, sp.y / ppp);
    if !screen.expand(40.0).contains(c) {
        return;
    }

    // El rumbo se mide sobre el mapa: así apunta bien aunque esté girado o inclinado
    let (s, k) = player.disp_heading_deg.to_radians().sin_cos();
    let ahead = camera.world_to_screen(glam::Vec3::new(
        player.disp_x + s * camera.distance * 0.02,
        player.disp_z.max(0.0),
        -player.disp_y - k * camera.distance * 0.02,
    ));
    let dir = ahead.map_or(egui::Vec2::ZERO, |a| pos2(a.x / ppp, a.y / ppp) - c);
    player_badge(&painter, c, if dir.length() > 0.01 { dir.angle() + std::f32::consts::FRAC_PI_2 } else { 0.0 }, 1.0, live_connected);
}

/// Marca del jugador como en el juego: círculo oscuro con la flecha blanca.
/// `angle` es el giro hacia la derecha desde arriba.
pub fn player_badge(p: &egui::Painter, c: egui::Pos2, angle: f32, k: f32, live: bool) {
    p.circle_filled(c, 16.5 * k, kit::rgba(0, 0, 0, 0.22));
    p.circle_filled(c, 15.0 * k, Color32::from_rgb(28, 28, 34));
    p.circle_stroke(c, 14.6 * k, Stroke::new(1.2 * k, kit::white(0.22)));
    let ink = if live { Color32::WHITE } else { Color32::from_gray(150) };
    let rot = egui::emath::Rot2::from_angle(angle);
    let at = |x: f32, y: f32| c + rot * vec2(x * k, y * k);
    let (tip, notch) = (at(0.0, -8.6), at(0.0, 3.6));
    for side in [-1.0, 1.0] {
        p.add(egui::Shape::convex_polygon(vec![tip, at(6.6 * side, 6.6), notch], ink, Stroke::NONE));
    }
    p.line_segment([tip + rot * vec2(0.0, 2.0 * k), notch - rot * vec2(0.0, 1.0 * k)], Stroke::new(1.4 * k, ink));
}

/// Bottom-center proximity radar alert (< 220 m to an unfound secret) with Found & GPS actions.
pub fn show_radar_banner(
    ctx: &egui::Context,
    alert: Option<&crate::live::RadarAlert>,
    lang: Lang,
    i18n: &I18n,
    pois: &PoiDatabase,
    actions: &mut UiActions,
) {
    let Some(a) = alert else {
        return;
    };
    let Some(item) = pois.items.get(a.poi_idx) else {
        return;
    };
    let disp_name = i18n.poi(lang, &item.n);
    let dist_txt = format!("{:.0} m", a.dist_m.round());
    let screen = ctx.screen_rect();

    // El área mide lo mismo que el cartel: si empezara en la esquina, taparía los clics del menú
    let p = ctx.layer_painter(LayerId::background());
    let btn_t = T(F::ArialB, 11.0, 0.0);
    let name_t = T(F::Black, 12.5, 0.0);
    let labels = [i18n.ui(lang, "ic_found"), "GPS", "×"];
    let widths = labels.map(|l| (btn_t.width(&p, l) + 18.0).round());
    let acts_w: f32 = widths.iter().sum::<f32>() + 8.0;
    let max_w = (screen.width() - 360.0).clamp(320.0, 520.0);
    let name_max = max_w - 24.0 - acts_w - 10.0;
    let name = name_t.fit(&p, disp_name, name_max);
    let w = (24.0 + name_t.width(&p, &name) + 10.0 + acts_w).max(320.0).round();
    let r = Rect::from_min_size(
        pos2((screen.center().x - w * 0.5).round(), screen.max.y - 18.0 - 50.0),
        vec2(w, 50.0),
    );
    egui::Area::new(egui::Id::new("proximity_radar_banner"))
        .fixed_pos(r.min)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            ui.allocate_rect(r, Sense::hover());
            kit::shadow(&p, r, 7, 12, 34, kit::rgba(0, 0, 0, 0.62));
            kit::shadow(&p, r, 7, 0, 18, kit::rgba(73, 209, 160, 0.18));
            kit::fill(&p, r, 7, kit::rgba(13, 11, 28, 0.95));
            kit::border(&p, r, 7, kit::rgba(73, 209, 160, 0.65));
            let top = if lang.is_en() { "NEARBY" } else { "CERCA" };
            let top_t = T(F::Black, 9.5, 0.855);
            let green = Color32::from_rgb(110, 231, 183);
            kit::txl(&p, r.min.x + 12.0, r.min.y + 16.0, &format!("{top}  {dist_txt}"), top_t, green);
            kit::txl(&p, r.min.x + 12.0, r.min.y + 33.0, &name, name_t, Color32::WHITE);

            let mut x = r.max.x - 12.0 - acts_w;
            for (i, (label, bw)) in labels.into_iter().zip(widths).enumerate() {
                let b = Rect::from_center_size(pos2(x + bw * 0.5, r.center().y), vec2(bw, 25.0));
                x += bw + 4.0;
                let resp = ui.allocate_rect(b, Sense::click());
                let (bg, edge, ink) = match i {
                    0 => (kit::rgba(52, 211, 153, 0.22), Color32::from_rgb(52, 211, 153), Color32::from_rgb(167, 243, 208)),
                    1 => (kit::rgba(180, 92, 255, 0.24), Color32::from_rgb(192, 132, 252), Color32::WHITE),
                    _ => (kit::white(0.08), kit::white(0.16), Color32::WHITE),
                };
                kit::fill(&p, b, 4, if resp.hovered() { kit::white(0.18) } else { bg });
                kit::border(&p, b, 4, edge);
                if i == 2 {
                    kit::symbol(&p, b.center(), label, btn_t, ink);
                } else {
                    kit::txc(&p, b, label, btn_t, ink);
                }
                if resp.clicked() {
                    match i {
                        0 => actions.toggle_found_poi = Some(a.poi_idx),
                        1 => actions.set_waypoint = Some((item.x, item.y)),
                        _ => actions.dismiss_radar = true,
                    }
                }
            }
        });
}

/// Optional FPS meter (toggled inside Configuration modal, never a top-bar button).
/// Con el aviso de cercanía a la vista sube, para no quedar encima.
pub fn show_fps_meter(ctx: &egui::Context, ui_state: &UiState, over_banner: bool) {
    if !ui_state.show_fps_meter {
        return;
    }
    let (fps, ms, worst) = ui_state.fps_values;
    egui::Area::new(egui::Id::new("fps_meter"))
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, if over_banner { -76.0 } else { -12.0 }))
        .order(Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(BG_PANEL)
                .stroke(Stroke::new(1.0_f32, BORDER_VIOLET))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{fps:.0} FPS"))
                                .size(13.0)
                                .family(font_bold())
                                .color(if ui_state.fps_resting {
                                    TEXT_SECONDARY
                                } else {
                                    TEXT_PRIMARY
                                }),
                        );
                        let mut detail = format!("{ms:.1} ms | peor {worst:.1} ms");
                        if let Some(hz) = ui_state.monitor_hz {
                            detail.push_str(&format!(" | pantalla {hz:.0} Hz"));
                        }
                        if ui_state.fps_resting {
                            detail.push_str(" | quieto");
                        }
                        ui.label(RichText::new(detail).size(11.5).color(TEXT_SECONDARY));
                    });
                });
        });
}
