//! Filter panel: the wall that slides in from the left, in both styles. What it holds is in `gta::side_panel`.

use super::kit::{self, F, Grad, T, rgba, white};
use super::layout_record::LayoutRecorder;
use super::{MobileUiState, UiActions};
use crate::assets::AssetStore;
use crate::i18n::I18n;
use crate::icons::{IconAtlas, PinShape};
use crate::menu::FilterState;
use crate::pois::PoiDatabase;
use egui::{Color32, CornerRadius, Order, Painter, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// Width of the panel: on a tablet, the one of the PC app.
pub fn width(screen: egui::Vec2) -> f32 {
    if super::is_tablet(screen) { 388.0 } else { 330.0 }
}

/// Draws a POI pin matching exact map shape (`Square` without tail, `Round`, `Octagon`, `Loose`)
/// and color inside the filter drawer or POI card.
pub fn draw_pin_icon(
    p: &Painter,
    atlas: &IconAtlas,
    atlas_tex: Option<egui::TextureId>,
    icon_name: &str,
    shape: PinShape,
    rgb: [f32; 3],
    r: Rect,
    alpha: f32,
) {
    let a_u8 = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    let fill_col = Color32::from_rgba_unmultiplied(
        (rgb[0] * 255.0).round() as u8,
        (rgb[1] * 255.0).round() as u8,
        (rgb[2] * 255.0).round() as u8,
        a_u8,
    );
    let dark_outline = Color32::from_rgba_unmultiplied(12, 10, 26, a_u8);
    let c = r.center();
    let rad = r.width().min(r.height()) * 0.5;

    match shape {
        PinShape::Square => {
            let box_r = Rect::from_center_size(c, vec2(rad * 1.88, rad * 1.88));
            p.rect_filled(box_r, CornerRadius::same(4), fill_col);
            p.rect_stroke(box_r, CornerRadius::same(4), Stroke::new(1.5, dark_outline), StrokeKind::Inside);
        }
        PinShape::Round => {
            p.circle_filled(c, rad * 0.94, fill_col);
            p.circle_stroke(c, rad * 0.94, Stroke::new(1.5, dark_outline));
        }
        PinShape::Octagon => {
            let rr = rad * 0.96;
            let k = rr * 0.414;
            let pts = vec![
                c + vec2(-k, -rr),
                c + vec2(k, -rr),
                c + vec2(rr, -k),
                c + vec2(rr, k),
                c + vec2(k, rr),
                c + vec2(-k, rr),
                c + vec2(-rr, k),
                c + vec2(-rr, -k),
            ];
            p.add(egui::Shape::convex_polygon(
                pts,
                fill_col,
                Stroke::new(1.5, dark_outline),
            ));
        }
        PinShape::Loose => {}
    }

    if let (Some(tex_id), Some(entry)) = (atlas_tex, atlas.map.get(icon_name)) {
        let slot = if shape == PinShape::Loose {
            entry.outlined_slot
        } else {
            entry.slot
        };
        let col_i = slot % atlas.cols;
        let row_i = slot / atlas.cols;
        let u0 = col_i as f32 / atlas.cols as f32;
        let v0 = row_i as f32 / atlas.rows as f32;
        let u1 = (col_i + 1) as f32 / atlas.cols as f32;
        let v1 = (row_i + 1) as f32 / atlas.rows as f32;
        let uv = Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));
        let ico_sz = if shape == PinShape::Loose {
            rad * 1.95
        } else {
            rad * 1.32
        };
        let ico_r = Rect::from_center_size(c, vec2(ico_sz, ico_sz));
        let tint = if shape == PinShape::Loose {
            // The map shader tints every loose icon, silhouette or not
            fill_col
        } else if entry.is_silhouette {
            Color32::from_rgba_unmultiplied(15, 13, 28, a_u8)
        } else {
            Color32::from_white_alpha(a_u8)
        };
        p.image(tex_id, ico_r, uv, tint);
    }
}

fn rgb_panel() -> Color32 {
    Color32::from_rgb(13, 11, 28)
}

/// Violet to pink of the GTA pages (Brief, Progress).
const GTA_PINK: &[(f32, kit::C4)] = &[(0.0, (103, 63, 109, 1.0)), (0.5, (158, 82, 140, 1.0)), (1.0, (228, 108, 166, 1.0))];

/// Opens Settings > Your PC, where the phone is linked.
pub fn pc_button(ui: &mut egui::Ui, dp: &Painter, r: Rect, label: &str, clip: Rect, drag: bool, actions: &mut UiActions) {
    // Rounded in both styles (owner's request)
    kit::skinned(false, || {
        kit::fill(dp, r, 8, rgba(73, 209, 160, 0.14));
        kit::border(dp, r, 8, rgba(73, 209, 160, 0.50));
    });
    let t = T(F::M700, 11.5, 0.0);
    let w = if label.is_empty() { 0.0 } else { t.width(dp, label) + 6.0 };
    let x = r.center().x - (w + 14.0) * 0.5;
    kit::svg(dp, "t_pc", Rect::from_min_size(pos2(x, r.center().y - 7.0), vec2(14.0, 14.0)), Color32::WHITE);
    kit::txl(dp, x + 20.0, r.center().y, label, t, Color32::WHITE);
    if super::gta::tap(ui, r.expand2(vec2(2.0, 4.0)), clip, drag).0 {
        actions.pc_sync = true;
    }
}

/// Changes between the classic and the GTA style, with the colours of the one it goes to.
pub fn style_button(ui: &mut egui::Ui, dp: &Painter, r: Rect, label: &str, clip: Rect, drag: bool, actions: &mut UiActions) {
    let stops = if kit::skin() { kit::PRI } else { GTA_PINK };
    kit::skinned(false, || {
        kit::grad(dp, r, 8, &[Grad::Linear(100.0, stops)]);
        kit::border(dp, r, 8, white(0.30));
    });
    kit::txc(dp, r, label, T(F::M800, 11.5, 0.0), Color32::WHITE);
    if super::gta::tap(ui, r.expand2(vec2(2.0, 4.0)), clip, drag).0 {
        actions.toggle_gta = true;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_filter_drawer(
    ctx: &egui::Context,
    ui_state: &mut MobileUiState,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    atlas: &IconAtlas,
    atlas_tex: Option<egui::TextureId>,
    assets: &AssetStore,
    i18n: &I18n,
    safe: Rect,
    now_s: f64,
    drawer_drag_dp: f32,
    rec: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let anim = ui_state.drawer_anim;
    if anim <= 0.005 {
        return;
    }

    let screen = ctx.screen_rect();
    let tablet = super::is_tablet(screen.size());
    // Beside the map or over it
    let landscape = safe.width() >= safe.height() || tablet;
    let drawer_w = (safe.width() - 20.0).min(width(screen.size())).max(260.0);
    // The top band stays in sight, with the panel below
    let head = ui_state.topbar_h(screen.size());
    let under = Rect::from_min_max(pos2(screen.min.x, safe.min.y + head), screen.max);
    let slide_x = (1.0 - anim) * -(drawer_w + safe.min.x + 16.0) + drawer_drag_dp.min(0.0);
    let drawer_r = Rect::from_min_size(
        pos2((safe.min.x + slide_x).round(), safe.min.y + head),
        vec2(drawer_w, safe.height() - head),
    );
    ui_state.hit_rects.drawer = Some(drawer_r);
    ui_state.hit_rects.drawer_width_dp = drawer_w;

    egui::Area::new(egui::Id::new("mobile_filter_drawer"))
        .fixed_pos(under.min)
        .order(Order::Foreground)
        .constrain(false)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            // Landscape: docked beside the map, which stays bright and usable. Portrait: over it, dimmed
            if !landscape {
            let scrim_alpha = 0.52 * anim * (1.0 + drawer_drag_dp.min(0.0) / drawer_w).clamp(0.0, 1.0);
            kit::fill(&p, under, 0, rgba(6, 5, 16, scrim_alpha));
            rec.record("#mob-drawer-backdrop", under);
            }

            // Click outside drawer closes it
            let outside_r = Rect::from_min_max(pos2(drawer_r.max.x.max(0.0), under.min.y), screen.max);
            if !landscape && outside_r.width() > 2.0 && ui.allocate_rect(outside_r, Sense::click()).clicked() {
                actions.close_drawer = true;
            }

            // Drawer container
            // The background reaches the screen edges (camera strip), so it does not float
            let wall_y = under.min.y;
            let wall = Rect::from_min_max(pos2(drawer_r.min.x - safe.min.x - 2.0, wall_y), pos2(drawer_r.max.x, screen.max.y + 2.0));
            // The shadow must not darken the top row
            let below = p.with_clip_rect(under);
            kit::shadow(&below, wall, 0, 0, 24, rgba(0, 0, 0, 0.50));
            kit::fill(&p, wall, 0, if ui_state.gta.on { Color32::from_rgb(32, 32, 44) } else { rgb_panel() });
            p.line_segment([wall.right_top(), wall.right_bottom()], Stroke::new(1.0, white(0.13)));
            rec.record("#filter-drawer", drawer_r);

            let dp = p.with_clip_rect(drawer_r);
            let free = drawer_drag_dp.abs() < 2.0 && !ui_state.active_modal.is_open();
            super::gta::side_panel(ui, &dp, ui_state, pois, filters, atlas, atlas_tex, assets, i18n, drawer_r, now_s, free, actions);
        });
}
