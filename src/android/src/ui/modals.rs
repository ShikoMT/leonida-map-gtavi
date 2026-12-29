//! Mobile modals & popovers:
//! - `#lm-layers` (`05_capas.txt`)
//! - `#settings-modal` (`12_config_idioma`, `13_config_actualizaciones`, `14_config_pc`, `16_conexion_pc`, `18_general_horizontal`, `20_config_en`)
//! - `#help-modal` (`15_guia.txt`: Funciones + 7 Gestos cards with SVGs)
//! - Reset Progress confirmation modal
//! - Import Progress confirmation modal (shows exact found/markers/notes counts before applying)
//! - Full-screen Photo Lightbox modal
//! - County Places dropdown popover

use crate::update::Step;
use super::trophy_card::Style;
use super::kit::{self, F, Grad, T, rgba, white};
use super::layout_record::LayoutRecorder;
use super::{ActiveModal, MobileUiState, UiActions};
use crate::i18n::{I18n, Lang, tr};
use crate::photos_mobile::{MobilePhotoCache, PhotoStatus};
use crate::scroll::show_vertical_clipped;
use crate::world_data::LayerVisibility;
use egui::{Color32, CornerRadius, Order, Rect, Sense, Stroke, pos2, vec2};


/// Landscape window size: wide and centred, with the tabs in a side column.
pub(super) fn centred(safe: Rect, r: Rect) -> Rect {
    Rect::from_min_size((safe.center() - r.size() * 0.5).round(), r.size())
}

pub(super) fn side_window(safe: Rect, max_h: f32) -> Rect {
    let size = vec2((safe.width() - 32.0).min(760.0), (safe.height() - 20.0).min(max_h));
    let c = safe.center();
    Rect::from_min_size(pos2((c.x - size.x * 0.5).round(), (c.y - size.y * 0.5).round()), size)
}

/// Landscape frame: logo, title and tabs stacked on the left, close button on the right.
/// The content keeps the full height. Returns (content viewport, tapped tab, closed).
pub(super) fn side_frame(
    ui: &mut egui::Ui,
    p: &egui::Painter,
    r: Rect,
    title: &str,
    sub: &str,
    tabs: &[(&'static str, &str, &str)],
    tab: usize,
    pill_pos: f32,
    rec: &mut LayoutRecorder,
) -> (Rect, Option<usize>, bool) {
    const SIDE_W: f32 = 194.0;
    kit::modal_sheet(p, r, CornerRadius::same(20));
    let side = Rect::from_min_size(r.min, vec2(SIDE_W, r.height()));
    kit::fill(p, side.shrink(1.0), CornerRadius { nw: 19, ne: 0, se: 0, sw: 19 }, rgba(0, 0, 0, 0.20));
    p.line_segment([side.right_top() + vec2(0.0, 1.0), side.right_bottom() - vec2(0.0, 1.0)], Stroke::new(1.0, white(0.09)));

    kit::logo(p, Rect::from_min_size(r.min + vec2(16.0, 18.0), vec2(28.0, 36.0)));
    let tw = SIDE_W - 54.0 - 10.0;
    let tt = T(F::M900, 15.0, 0.0);
    kit::txl(p, r.min.x + 54.0, r.min.y + 29.0, &tt.fit(p, title, tw), tt, Color32::WHITE);
    let st = T(F::M600, 10.5, 0.0);
    kit::txl(p, r.min.x + 54.0, r.min.y + 46.0, &st.fit(p, sub, tw), st, kit::MUTED);

    // Settings has four tabs above its Ko-fi button: a bit tighter
    let (top, pitch, tab_h) = if tabs.len() == 4 { (66.0, 43.0, 39.0) } else { (74.0, 50.0, 44.0) };
    let tab_r = |i: f32| Rect::from_min_size(pos2(r.min.x + 12.0, r.min.y + top + i * pitch), vec2(SIDE_W - 24.0, tab_h));
    kit::grad(p, tab_r(pill_pos.clamp(0.0, tabs.len() as f32 - 1.0)), 10, &[Grad::Linear(100.0, kit::PILL)]);
    let mut tapped = None;
    for (i, (id, ico, lbl)) in tabs.iter().enumerate() {
        let b = tab_r(i as f32);
        rec.record(id, b);
        let col = if i == tab { Color32::WHITE } else { white(0.66) };
        kit::svg(p, ico, Rect::from_center_size(pos2(b.min.x + 22.0, b.center().y), vec2(17.0, 17.0)), col);
        kit::txl(p, b.min.x + 40.0, b.center().y, lbl, T(F::M700, 12.5, 0.0), col);
        if ui.allocate_rect(b, Sense::click()).clicked() {
            tapped = Some(i);
        }
    }

    let close_r = Rect::from_min_size(pos2(r.max.x - 48.0, r.min.y + 12.0), vec2(36.0, 36.0));
    kit::fill(p, close_r, 18, white(0.07));
    kit::symbol(p, close_r.center(), "✕", T(F::M600, 15.0, 0.0), white(0.75));
    let closed = ui.allocate_rect(kit::touch_rect(close_r), Sense::click()).clicked();

    let body = Rect::from_min_max(pos2(side.max.x + 1.0, r.min.y + 1.0), pos2(r.max.x - 48.0, r.max.y - 1.0));
    (body, tapped, closed)
}

/// Draws `#settings-modal` matching `12_config_idioma`, `13_config_actualizaciones`, `14_config_pc`,
/// `18_general_horizontal`, and `20_config_en`.
pub fn show_settings_modal(
    ctx: &egui::Context,
    ui_state: &mut MobileUiState,
    tab: usize,
    layers: &mut LayerVisibility,
    i18n: &I18n,
    safe: Rect,
    now_s: f64,
    rec: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let lang = ui_state.lang;
    let tablet = super::is_tablet(screen.size());
    let landscape = safe.width() >= safe.height() && !tablet;
    let anim = ui_state.modal_anim;

    let (modal_w, modal_h) = if landscape {
        (0.0, 0.0) // see side_window
    } else {
        let h: f32 = match tab {
            1 => 470.0,
            2 => 575.0,
            3 => 544.0,
            _ => 632.0,
        };
        (if tablet { 560.0 } else { safe.width() }, h.min(safe.height() - 24.0))
    };

    let base_r = Rect::from_min_size(
        pos2(
            (safe.center().x - modal_w * 0.5).round(),
            (safe.max.y - modal_h).round(),
        ),
        vec2(modal_w, modal_h),
    );
    let base_r = if landscape { side_window(safe, 322.0) } else if tablet { centred(safe, base_r) } else { base_r };
    let r = base_r.translate(vec2(0.0, (1.0 - anim) * (base_r.height() + 24.0) + ui_state.modal_drag));
    ui_state.hit_rects.modal = Some(r);

    egui::Area::new(egui::Id::new("mobile_settings_modal"))
        .fixed_pos(screen.min)
        .order(Order::Foreground)
        .constrain(false)
        .show(ctx, |ui| {
            let bg = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter().clone();
            // Lighter on the Map tab, to see the layers change behind the window
            kit::backdrop(&p, screen, if tab == 1 { 0.18 } else { 0.55 } * anim);
            rec.record("#settings-modal-bg", screen);

            rec.record("#settings-modal", r);
            let body_vp = if landscape {
                let tabs = [
                    ("#set-tab-btn-lang", "gear", i18n.ui(lang, "set_tab_lang")),
                    ("#set-tab-btn-map", "layers", tr(lang, "Mapa", "Map")),
                    ("#set-tab-btn-host", "t_pc", tr(lang, "Tu PC", "Your PC")),
                    ("#set-tab-btn-upd", "t_sync", i18n.ui(lang, "set_tab_upd")),
                ];
                let sub = tr(lang, "Mapa Interactivo", "Interactive Map");
                let (body, tapped, closed) =
                    side_frame(ui, &p, r, i18n.ui(lang, "set_title"), sub, &tabs, tab, ui_state.settings_pill_pos, rec);
                if let Some(i) = tapped {
                    ui_state.active_modal = ActiveModal::Settings(i);
                    ui_state.modal_scroll.scroll_to(0.0);
                }
                if closed {
                    ui_state.active_modal = ActiveModal::None;
                }
                let kofi_r = Rect::from_min_size(pos2(r.min.x + 12.0, r.max.y - 74.0), vec2(170.0, 38.0));
                kit::fill(&p, kofi_r, 19, rgba(255, 94, 91, 0.12));
                kit::border(&p, kofi_r, 19, rgba(255, 120, 110, 0.45));
                kit::icon_label(&p, kofi_r, "kofi", 18.0, 7.0, i18n.ui(lang, "set_kofi_btn"), T(F::M700, 12.0, 0.0), Color32::from_rgb(255, 209, 204));
                if ui.allocate_rect(kit::touch_rect(kofi_r), Sense::click()).clicked() {
                    actions.open_url = Some("https://ko-fi.com/leonidamap".to_string());
                }
                let sub_r = Rect::from_min_max(pos2(kofi_r.min.x, kofi_r.max.y + 6.0), pos2(kofi_r.max.x, r.max.y - 10.0));
                kit::txc(&p, sub_r, i18n.ui(lang, "set_kofi_sub"), T(F::M600, 10.0, 0.0), kit::MUTED);
                body
            } else {
            let low = if tablet { 24 } else { 0 };
            let rad = CornerRadius { nw: 24, ne: 24, se: low, sw: low };
            kit::modal_sheet(&p, r, rad);

            // Header (.lm-head: 77dp)
            let head_r = Rect::from_min_size(pos2(r.min.x + 1.0, r.min.y + 1.0), vec2(r.width() - 2.0, 77.0));
            if !tablet {
                kit::grab_handle(&p, r);
            }
            kit::logo(&p, Rect::from_min_size(pos2(r.min.x + 21.0, r.min.y + 25.0), vec2(30.0, 39.0)));
            let title_r = kit::txl(&p, r.min.x + 63.0, r.min.y + 37.0, i18n.ui(lang, "set_title"), T(F::M900, 17.0, 0.0), Color32::WHITE);
            rec.record("#set-title", title_r);
            kit::txl(&p, r.min.x + 63.0, r.min.y + 56.0, i18n.ui(lang, "set_sub"), T(F::M600, 11.5, 0.0), kit::MUTED);

            let close_r = Rect::from_min_size(pos2(r.max.x - 57.0, r.min.y + 26.0), vec2(38.0, 38.0));
            rec.record("#set-close", close_r);
            kit::fill(&p, close_r, 19, white(0.07));
            kit::symbol(&p, close_r.center(), "✕", T(F::M600, 16.0, 0.0), white(0.75));
            if ui.allocate_rect(kit::touch_rect(close_r), Sense::click()).clicked() {
                ui_state.active_modal = ActiveModal::None;
            }

            // Segmented tabs (.set-tabs.lm-seg: 44dp)
            let seg_r = Rect::from_min_size(pos2(r.min.x + 17.0, head_r.max.y), vec2(r.width() - 34.0, 44.0));
            kit::fill(&p, seg_r, 11, rgba(0, 0, 0, 0.28));
            let tab_defs = [
                ("#set-tab-btn-lang", "gear", i18n.ui(lang, "set_tab_lang")),
                ("#set-tab-btn-map", "layers", tr(lang, "Mapa", "Map")),
                ("#set-tab-btn-host", "t_pc", tr(lang, "Tu PC", "Your PC")),
                ("#set-tab-btn-upd", "t_sync", i18n.ui(lang, "set_tab_upd")),
            ];
            // Each tab takes what its name needs and the spare width is shared equally
            let room = seg_r.width() - 8.0 - 12.0;
            let names = |t: T| tab_defs.iter().map(|d| t.width(&p, d.2)).sum::<f32>();
            let full = T(F::M700, 12.5, 0.0);
            let tab_t = T(F::M700, 12.5 * ((room - 4.0 * 26.0) / names(full)).min(1.0), 0.0);
            let spare = (room - names(tab_t) - 4.0 * 20.0) / 4.0;
            let mut tab_x = seg_r.min.x + 4.0;
            let tab_rects = tab_defs.map(|d| {
                let b = Rect::from_min_size(pos2(tab_x, seg_r.min.y + 4.0), vec2(tab_t.width(&p, d.2) + 20.0 + spare, 36.0));
                tab_x = b.max.x + 4.0;
                b
            });
            // Sliding pill
            let t_pos = ui_state.settings_pill_pos.clamp(0.0, 3.0);
            let i0 = (t_pos.floor() as usize).min(3);
            let i1 = (t_pos.ceil() as usize).min(3);
            let f = t_pos - i0 as f32;
            let pill_min_x = tab_rects[i0].min.x + (tab_rects[i1].min.x - tab_rects[i0].min.x) * f;
            let pill_w = tab_rects[i0].width() + (tab_rects[i1].width() - tab_rects[i0].width()) * f;
            let pill_r = Rect::from_min_size(pos2(pill_min_x, seg_r.min.y + 4.0), vec2(pill_w, 36.0));
            kit::grad(&p, pill_r, 8, &[Grad::Linear(100.0, kit::PILL)]);

            for (idx, (id_s, ico, lbl)) in tab_defs.into_iter().enumerate() {
                let tr_r = tab_rects[idx];
                rec.record(id_s, tr_r);
                let col = if tab == idx { Color32::WHITE } else { white(0.62) };
                kit::icon_label(&p, tr_r, ico, 15.0, 5.0, lbl, tab_t, col);
                if idx == 3 && ui_state.updates.available().is_some() {
                    p.circle_filled(tr_r.right_top() + vec2(-7.0, 7.0), 4.0, Color32::from_rgb(251, 191, 36));
                }
                if ui.allocate_rect(tr_r, Sense::click()).clicked() {
                    ui_state.active_modal = ActiveModal::Settings(idx);
                    ui_state.modal_scroll.scroll_to(0.0);
                }
            }
            // Footer (.lm-foot: 63dp)
            let foot_r = Rect::from_min_size(pos2(r.min.x + 1.0, r.max.y - 63.0), vec2(r.width() - 2.0, 63.0));
            kit::fill(&p, foot_r, CornerRadius { nw: 0, ne: 0, se: low, sw: low }, rgba(0, 0, 0, 0.15));
            p.line_segment([foot_r.min, pos2(foot_r.max.x, foot_r.min.y)], Stroke::new(1.0, white(0.09)));
            let kofi_lbl = i18n.ui(lang, "set_kofi_btn");
            let kofi_t = T(F::M700, 12.5, 0.0);
            let kofi_w = (kofi_t.width(&p, kofi_lbl) + 55.0).max(173.0);
            let kofi_r = Rect::from_min_size(pos2(r.min.x + 17.0, foot_r.min.y + 13.0), vec2(kofi_w, 38.0));
            rec.record("#set-kofi-btn", kofi_r);
            kit::fill(&p, kofi_r, 19, rgba(255, 94, 91, 0.12));
            kit::border(&p, kofi_r, 19, rgba(255, 120, 110, 0.45));
            kit::icon_label(&p, kofi_r, "kofi", 20.0, 8.0, kofi_lbl, kofi_t, Color32::from_rgb(255, 209, 204));
            if ui.allocate_rect(kit::touch_rect(kofi_r), Sense::click()).clicked() {
                actions.open_url = Some("https://ko-fi.com/leonidamap".to_string());
            }
            let kofi_sub_r = kit::txr(&p, r.max.x - 17.0, foot_r.center().y, i18n.ui(lang, "set_kofi_sub"), T(F::M600, 11.0, 0.0), kit::MUTED);
            rec.record("#set-kofi-sub", kofi_sub_r);

            // Body (.set-body, scrollable in landscape!)
            Rect::from_min_max(pos2(r.min.x + 1.0, seg_r.max.y), pos2(r.max.x - 1.0, foot_r.min.y))
            };
            let mut open_news = false;
            show_vertical_clipped(
                ui,
                "settings_body_scroll",
                body_vp,
                &mut ui_state.modal_scroll,
                now_s,
                true,
                |cui, dragged| {
                    let cp = cui.painter().clone();
                    let left = body_vp.min.x + 16.0;
                    let w = body_vp.width() - 32.0;
                    let mut y = cui.min_rect().min.y + 16.0;

                    match tab {
                        0 => {
                            // General tab
                            let desc_r = kit::para(&cp, pos2(left, y), w, 19.0, &[(i18n.ui(lang, "set_lang_desc").to_string(), T(F::M600, 13.0, 0.0), kit::MUTED)]);
                            rec.record("#set-lang-desc", desc_r);
                            y = desc_r.max.y + 14.0;

                            // Language: a row that unfolds the list, so there is room for more
                            let n = if ui_state.lang_menu { Lang::ALL.len() } else { 0 };
                            let lr = Rect::from_min_size(pos2(left, y), vec2(w, 54.0 + n as f32 * 48.0));
                            kit::fill(&cp, lr, 12, white(0.04));
                            kit::border(&cp, lr, 12, if n > 0 { rgba(255, 120, 190, 0.55) } else { white(0.09) });
                            let head = Rect::from_min_size(lr.min, vec2(w, 54.0));
                            rec.record("#set-lang", head);
                            kit::svg(&cp, "t_globe", Rect::from_center_size(pos2(head.min.x + 25.0, head.center().y), vec2(18.0, 18.0)), white(0.85));
                            kit::txl(&cp, head.min.x + 46.0, head.center().y, tr(lang, "Idioma", "Language"), T(F::M700, 13.0, 0.0), Color32::WHITE);
                            kit::txr(&cp, head.max.x - 36.0, head.center().y, lang.name(), T(F::M700, 13.0, 0.0), white(0.80));
                            super::gta::chevron(&cp, pos2(head.max.x - 20.0, head.center().y), 5.0, if n > 0 { -1.0 } else { 1.0 }, 1.8, white(0.75));
                            if !dragged && cui.allocate_rect(head.intersect(body_vp), Sense::click()).clicked() {
                                ui_state.lang_menu = n == 0;
                            }
                            for (i, l) in Lang::ALL.into_iter().take(n).enumerate() {
                                let b = Rect::from_min_size(pos2(left + 6.0, head.max.y + i as f32 * 48.0), vec2(w - 12.0, 42.0));
                                let on = l == lang;
                                kit::fill(&cp, b, 9, if on { rgba(255, 79, 154, 0.18) } else { white(0.05) });
                                kit::txl(&cp, b.min.x + 14.0, b.center().y, l.name(), T(F::M700, 13.5, 0.0), if on { Color32::WHITE } else { white(0.80) });
                                if on {
                                    kit::check_mark(&cp, pos2(b.max.x - 20.0, b.center().y), 0.9, Stroke::new(2.0, kit::ACCENT_PINK));
                                }
                                if !dragged && cui.allocate_rect(b.intersect(body_vp), Sense::click()).clicked() {
                                    ui_state.lang_menu = false;
                                    if !on {
                                        actions.set_lang = Some(l);
                                    }
                                }
                            }
                            y = lr.max.y + 8.0;

                            y += 10.0;
                            kit::txl(&cp, left, y + 7.0, &i18n.ui(lang, "set_when_opening").to_uppercase(), T(F::M800, 11.0, 0.5), kit::MUTED);
                            y += 22.0;
                            let row_h = if lang.is_en() || landscape { 61.0 } else { 80.0 };
                            let sr = Rect::from_min_size(pos2(left, y), vec2(w, row_h));
                            kit::fill(&cp, sr, 12, white(0.04));
                            kit::border(&cp, sr, 12, white(0.09));
                            kit::txl(&cp, sr.min.x + 15.0, sr.min.y + 21.0, i18n.ui(lang, "set_splash_title"), T(F::M700, 13.0, 0.0), Color32::WHITE);
                            kit::para(&cp, pos2(sr.min.x + 15.0, sr.min.y + 32.0), w - 88.0, 16.0, &[(i18n.ui(lang, "set_splash_sub").to_string(), T(F::M600, 11.5, 0.0), kit::MUTED)]);
                            let tog_r = Rect::from_min_size(pos2(sr.max.x - 61.0, sr.center().y - 13.0), vec2(46.0, 26.0));
                            rec.record("#set-splash-toggle", tog_r);
                            kit::toggle(&cp, tog_r, ui_state.splash_enabled);
                            if !dragged && cui.allocate_rect(sr.intersect(body_vp), Sense::click()).clicked() {
                                actions.toggle_splash = true;
                            }
                            y = sr.max.y + 18.0;

                            // Look of the app: classic or like the game's own menu
                            kit::txl(&cp, left, y + 7.0, tr(lang, "ESTILO", "STYLE"), T(F::M800, 11.0, 0.5), kit::MUTED);
                            y += 22.0;
                            let sw = ((w - 10.0) * 0.5).floor();
                            for (i, name) in [tr(lang, "Clásico", "Classic"), "GTA"].into_iter().enumerate() {
                                let on = ui_state.gta.on == (i == 1);
                                let b = Rect::from_min_size(pos2(left + i as f32 * (sw + 10.0), y), vec2(sw, 48.0));
                                kit::fill(&cp, b, 12, if on { rgba(255, 79, 154, 0.18) } else { white(0.04) });
                                kit::border(&cp, b, 12, if on { rgba(255, 120, 190, 0.70) } else { white(0.09) });
                                kit::txc(&cp, b, name, T(F::M800, 14.0, 0.0), if on { Color32::WHITE } else { white(0.75) });
                                if !dragged && cui.allocate_rect(b.intersect(body_vp), Sense::click()).clicked() && !on {
                                    actions.toggle_gta = true;
                                }
                            }
                            y += 66.0;

                            // Card of the trophies: on or off, and which console it looks like
                            kit::txl(&cp, left, y + 7.0, tr(lang, "TROFEOS", "TROPHIES"), T(F::M800, 11.0, 0.5), kit::MUTED);
                            y += 22.0;
                            let sub = tr(lang, "Salta cuando llega un trofeo nuevo al sincronizar con la PC", "Pops up when a new trophy arrives while syncing with the PC");
                            let sub_g = kit::para_galley(&cp, w - 88.0, 16.0, &[(sub.to_owned(), T(F::M600, 11.5, 0.0), kit::MUTED)]);
                            let cr = Rect::from_min_size(pos2(left, y), vec2(w, 46.0 + sub_g.size().y));
                            kit::fill(&cp, cr, 12, white(0.04));
                            kit::border(&cp, cr, 12, white(0.09));
                            kit::txl(&cp, cr.min.x + 15.0, cr.min.y + 21.0, tr(lang, "Tarjeta de trofeo", "Trophy card"), T(F::M700, 13.0, 0.0), Color32::WHITE);
                            cp.galley(pos2(cr.min.x + 15.0, cr.min.y + 32.0), sub_g, Color32::WHITE);
                            let c = &mut ui_state.trophy_cards;
                            kit::toggle(&cp, Rect::from_min_size(pos2(cr.max.x - 61.0, cr.center().y - 13.0), vec2(46.0, 26.0)), c.on);
                            if !dragged && cui.allocate_rect(cr.intersect(body_vp), Sense::click()).clicked() {
                                c.on = !c.on;
                                if c.on {
                                    c.show_sample();
                                } else {
                                    c.drop_samples();
                                }
                                actions.settings_changed = true;
                            }
                            y = cr.max.y + 10.0;
                            let sw = ((w - 20.0) / 3.0).floor();
                            for (i, st) in Style::ALL.into_iter().enumerate() {
                                let on = c.on && c.style == st;
                                let b = Rect::from_min_size(pos2(left + i as f32 * (sw + 10.0), y), vec2(sw, 46.0));
                                kit::fill(&cp, b, 12, if on { rgba(255, 79, 154, 0.18) } else { white(0.04) });
                                kit::border(&cp, b, 12, if on { rgba(255, 120, 190, 0.70) } else { white(0.09) });
                                kit::txc(&cp, b, st.name(), T(F::M800, 13.5, 0.0), if on { Color32::WHITE } else { white(0.75) });
                                if !dragged && cui.allocate_rect(b.intersect(body_vp), Sense::click()).clicked() {
                                    (c.style, c.on) = (st, true);
                                    c.show_sample();
                                    actions.settings_changed = true;
                                }
                            }
                            y += 58.0;
                        }
                        3 => {
                            // Updates tab
                            kit::txl(&cp, left, y + 7.0, tr(lang, "ACTUALIZACIONES", "UPDATES"), T(F::M800, 11.0, 0.5), kit::MUTED);
                            y += 26.0;
                            let box_r = Rect::from_min_size(pos2(left, y), vec2(w, 79.0));
                            rec.record("#sm-status-box", box_r);
                            kit::fill(&cp, box_r, 12, white(0.04));
                            kit::border(&cp, box_r, 12, white(0.09));
                            let upd = ui_state.updates.clone();
                            let new = upd.available().map(str::to_owned);
                            let latest = match (&upd.step, &new) {
                                (Step::Checking, _) => tr(lang, "Buscando…", "Checking…").to_string(),
                                (_, Some(v)) => format!("v{v}"),
                                _ if upd.offline => tr(lang, "Sin conexión", "Offline").to_string(),
                                _ if upd.latest.is_some() => tr(lang, "Al día", "Up to date").to_string(),
                                _ => tr(lang, "Sin comprobar", "Not checked").to_string(),
                            };
                            let kvs = [
                                (tr(lang, "Tu versión", "Your version"), concat!("v", env!("CARGO_PKG_VERSION"))),
                                (tr(lang, "Última versión", "Latest version"), latest.as_str()),
                            ];
                            for (i, (k, v)) in kvs.into_iter().enumerate() {
                                let ry = box_r.min.y + 1.0 + i as f32 * 39.0;
                                if i > 0 {
                                    cp.line_segment([pos2(box_r.min.x + 1.0, ry), pos2(box_r.max.x - 1.0, ry)], Stroke::new(1.0, white(0.09)));
                                }
                                kit::txl(&cp, box_r.min.x + 15.0, ry + 19.5, k, T(F::M600, 12.5, 0.0), white(0.90));
                                kit::txr(&cp, box_r.max.x - 15.0, ry + 19.5, v, T(F::M700, 12.0, 0.0), Color32::WHITE);
                            }
                            y = box_r.max.y + 12.0;
                            let log_txt = tr(
                                lang,
                                "La app baja la versión nueva y Android te pide confirmar. Al terminar, volvé a abrirla: tu progreso queda como está.",
                                "The app downloads the new version and Android asks you to confirm. When it finishes, open it again: your progress stays as it is.",
                            );
                            let lr = kit::para(&cp, pos2(left, y), w, 17.0, &[(log_txt.to_string(), T(F::M600, 12.0, 0.0), kit::MUTED)]);
                            rec.record("#sm-log", lr);
                            y = lr.max.y + 12.0;
                            let chk_r = Rect::from_min_size(pos2(left, y), vec2(w, 46.0));
                            rec.record("#sm-check", chk_r);
                            let label = match (&upd.step, &new) {
                                (Step::Downloading(p), _) => format!("{} {p} %", tr(lang, "Descargando…", "Downloading…")),
                                (Step::Checking, _) => tr(lang, "Buscando…", "Checking…").to_string(),
                                (_, Some(v)) => format!("{} v{v}", tr(lang, "Actualizar a la", "Update to")),
                                _ => tr(lang, "Buscar actualizaciones", "Check for updates").to_string(),
                            };
                            if let Step::Downloading(pct) = upd.step {
                                kit::fill(&cp, chk_r, 12, white(0.07));
                                let done = Rect::from_min_size(chk_r.min, vec2((w * f32::from(pct) / 100.0).max(24.0), 46.0));
                                kit::grad(&cp, done, 12, &[Grad::Linear(100.0, kit::PRI)]);
                                kit::border(&cp, chk_r, 12, white(0.14));
                            } else {
                                kit::grad(&cp, chk_r, 12, &[Grad::Linear(100.0, kit::PRI)]);
                            }
                            kit::txc(&cp, chk_r, &label, T(F::M700, 13.5, 0.0), Color32::WHITE);
                            if !dragged && cui.allocate_rect(chk_r.intersect(body_vp), Sense::click()).clicked() && upd.step == Step::Idle {
                                if new.is_some() {
                                    actions.install_update = true;
                                } else {
                                    actions.check_update = true;
                                }
                            }
                            let news_r = Rect::from_min_size(pos2(left, chk_r.max.y + 12.0), vec2(w, 46.0));
                            rec.record("#sm-news", news_r);
                            kit::fill(&cp, news_r, 12, white(0.07));
                            kit::border(&cp, news_r, 12, white(0.14));
                            kit::txc(&cp, news_r, tr(lang, "Ver novedades", "What's new"), T(F::M700, 13.5, 0.0), Color32::WHITE);
                            if !dragged && cui.allocate_rect(news_r.intersect(body_vp), Sense::click()).clicked() {
                                open_news = true;
                            }
                            y = news_r.max.y + 12.0;
                        }
                        1 => {
                            // Map tab: what is drawn on the map
                            kit::txl(&cp, left, y + 7.0, i18n.ui(lang, "layers_title"), T(F::M800, 11.0, 0.5), kit::MUTED);
                            y += 24.0;
                            let rows = [
                                ("l_bld", "layer_buildings", &mut layers.buildings),
                                ("l_road", "layer_roads", &mut layers.roads),
                                ("l_text", "layer_labels", &mut layers.labels),
                                ("l_border", "layer_borders", &mut layers.borders),
                            ];
                            for (i, (ico, key, val)) in rows.into_iter().enumerate() {
                                let row = Rect::from_min_size(pos2(left, y), vec2(w, 50.0));
                                rec.record(&format!(".lm-lay[{i}]"), row);
                                kit::fill(&cp, row, 12, white(0.04));
                                kit::border(&cp, row, 12, white(0.09));
                                kit::svg(&cp, ico, Rect::from_center_size(pos2(row.min.x + 24.0, row.center().y), vec2(19.0, 19.0)), white(0.85));
                                kit::txl(&cp, row.min.x + 46.0, row.center().y, i18n.ui(lang, key), T(F::M700, 13.0, 0.0), Color32::WHITE);
                                kit::toggle(&cp, Rect::from_center_size(pos2(row.max.x - 38.0, row.center().y), vec2(46.0, 26.0)), *val);
                                if !dragged && cui.allocate_rect(row.intersect(body_vp), Sense::click()).clicked() {
                                    *val = !*val;
                                    actions.layers_changed = true;
                                }
                                y += 57.0;
                            }
                            y += 5.0;
                        }
                        _ => {
                            // Your PC: address, search, progress and live GPS
                            kit::txl(&cp, left, y + 7.0, tr(lang, "GPS EN VIVO Y SYNC CON TU PC (WI-FI)", "LIVE GPS & SYNC WITH YOUR PC (WI-FI)"), T(F::M800, 11.0, 0.5), kit::MUTED);
                            y += 26.0;

                            let busy = ui_state.pc.busy;
                            let mut button = |rec: &mut LayoutRecorder, id: &'static str, r: Rect, lbl: &str| {
                                rec.record(id, r);
                                kit::fill(&cp, r, 12, white(0.06));
                                kit::border(&cp, r, 12, white(0.16));
                                kit::txc(&cp, r, lbl, T(F::M700, 13.0, 0.0), white(if busy { 0.40 } else { 1.0 }));
                                !dragged && cui.allocate_rect(r.intersect(body_vp), Sense::click()).clicked() && !busy
                            };
                            let half_w = if landscape { ((w - 10.0) * 0.5).floor() } else { w };
                            let ping_r = Rect::from_min_size(pos2(left + w - 74.0, y), vec2(74.0, 46.0));
                            if button(rec, "#sm-ping", ping_r, tr(lang, "Probar", "Test")) {
                                actions.pc_test = true;
                            }
                            let disc_r = Rect::from_min_size(pos2(left, y + 58.0), vec2(half_w, 46.0));
                            let disc_lbl = if landscape { tr(lang, "Buscar mi PC en el Wi-Fi", "Find my PC on Wi-Fi") } else { tr(lang, "Buscar PC automáticamente en mi Wi-Fi", "Find PC automatically on my Wi-Fi") };
                            if button(rec, "#sm-discover", disc_r, disc_lbl) {
                                actions.pc_search = true;
                            }
                            let sync_r = if landscape { disc_r.translate(vec2(half_w + 10.0, 0.0)) } else { disc_r.translate(vec2(0.0, 58.0)) };
                            let sync_lbl = if landscape { tr(lang, "Sincronizar progreso", "Sync progress") } else { tr(lang, "Sincronizar progreso PC ↔ Teléfono", "Sync progress PC ↔ Phone") };
                            if button(rec, "#sm-sync-prog", sync_r, sync_lbl) {
                                actions.pc_sync = true;
                            }

                            let url_r = Rect::from_min_size(pos2(left, y), vec2(w - 82.0, 46.0));
                            rec.record("#sm-url", url_r);
                            let typing = ui_state.ime_target == Some(super::ImeTarget::PcAddress);
                            kit::fill(&cp, url_r, 12, rgba(0, 0, 0, 0.30));
                            kit::border(&cp, url_r, 12, if typing { kit::ACCENT_PINK } else { white(0.09) });
                            let txt = &ui_state.pc.address;
                            let ut = T(F::M600, 13.5, 0.0);
                            let (shown, ink) = if txt.is_empty() && !typing {
                                (tr(lang, "Dirección, ej. 192.168.1.5", "Address, e.g. 192.168.1.5"), white(0.40))
                            } else {
                                (txt.as_str(), Color32::WHITE)
                            };
                            let shown = ut.fit(&cp, shown, url_r.width() - 28.0);
                            kit::txl(&cp, url_r.min.x + 14.0, url_r.center().y, &shown, ut, ink);
                            if typing {
                                let x = url_r.min.x + 15.0 + ut.width(&cp, &shown);
                                cp.line_segment([pos2(x, url_r.center().y - 9.0), pos2(x, url_r.center().y + 9.0)], Stroke::new(1.5, kit::ACCENT_PINK));
                            }
                            if !dragged && cui.allocate_rect(url_r.intersect(body_vp), Sense::click()).clicked() {
                                actions.focus_pc_address = true;
                            }
                            y = sync_r.max.y + 12.0;

                            // What happened last, or what to do on the PC
                            let (dot, lines) = ui_state.pc.status_lines(lang);
                            let st = T(F::M600, 11.5, 0.0);
                            cp.circle_filled(pos2(left + 7.0, y + 8.0), 4.0, dot);
                            for (i, l) in lines.iter().enumerate() {
                                kit::txl(&cp, left + 20.0, y + 8.0 + i as f32 * 16.0, &st.fit(&cp, l, w - 22.0), st, white(0.78));
                            }
                            y += 42.0;

                            let gps_r = Rect::from_min_size(pos2(left, y), vec2(w, 52.0));
                            kit::fill(&cp, gps_r, 12, white(0.04));
                            kit::border(&cp, gps_r, 12, white(0.09));
                            kit::txl(&cp, gps_r.min.x + 15.0, gps_r.center().y, tr(lang, "GPS en vivo de GTA VI por Wi-Fi", "Live GTA VI GPS over Wi-Fi"), T(F::M600, 13.0, 0.0), Color32::from_rgb(238, 242, 255));
                            let gps_chk = Rect::from_min_size(pos2(gps_r.max.x - 38.0, gps_r.center().y - 10.0), vec2(20.0, 20.0));
                            rec.record("#sm-live-wifi", gps_chk);
                            if ui_state.pc.live_on {
                                kit::fill(&cp, gps_chk, 4, kit::ACCENT_PINK);
                                kit::check_mark(&cp, gps_chk.center(), 0.9, Stroke::new(2.0, Color32::WHITE));
                            } else {
                                kit::fill(&cp, gps_chk, 4, white(0.10));
                                kit::border(&cp, gps_chk, 4, white(0.26));
                            }
                            if !dragged && cui.allocate_rect(gps_r.intersect(body_vp), Sense::click()).clicked() && !busy {
                                actions.pc_toggle_live = true;
                            }
                            y += 64.0;

                            // Ultra-Fluid mode toggle (REAL working preference!)
                            let perf_r = Rect::from_min_size(pos2(left, y), vec2(w, 52.0));
                            kit::fill(&cp, perf_r, 12, white(0.04));
                            kit::border(&cp, perf_r, 12, white(0.09));
                            let pf_t = T(F::M600, 12.5, 0.0);
                            let pf_lbl = tr(lang, "Modo Ultra-Fluido (ahorra batería)", "Ultra-Fluid Mode (saves battery)");
                            kit::txl(&cp, perf_r.min.x + 15.0, perf_r.center().y, &pf_t.fit(&cp, pf_lbl, w - 64.0), pf_t, Color32::from_rgb(238, 242, 255));
                            let perf_chk = Rect::from_min_size(pos2(perf_r.max.x - 38.0, perf_r.center().y - 10.0), vec2(20.0, 20.0));
                            rec.record("#sm-perf-mode", perf_chk);
                            if ui_state.perf_mode {
                                kit::fill(&cp, perf_chk, 4, kit::ACCENT_PINK);
                                kit::check_mark(&cp, perf_chk.center(), 0.9, Stroke::new(2.0, Color32::WHITE));
                            } else {
                                kit::fill(&cp, perf_chk, 4, white(0.10));
                                kit::border(&cp, perf_chk, 4, white(0.26));
                            }
                            if !dragged && cui.allocate_rect(perf_r.intersect(body_vp), Sense::click()).clicked() {
                                actions.toggle_perf_mode = true;
                            }
                            y = perf_r.max.y + 12.0;
                        }
                    }
                    {
                        // Not `allocate_space`: it starts below the last button and nearly doubled the height
                        let top = cui.min_rect().min;
                        cui.expand_to_include_rect(Rect::from_min_max(top, pos2(body_vp.max.x, y)));
                    }
                },
            );

            if open_news {
                ui_state.active_modal = ActiveModal::News;
                ui_state.modal_scroll.scroll_to(0.0);
            }
            if bg.clicked() && bg.interact_pointer_pos().is_some_and(|q| !r.contains(q)) {
                ui_state.active_modal = ActiveModal::None;
            }
        });
}

/// Draws `#help-modal` matching `15_guia.txt` (Funciones + 7 Gestos cards with SVGs).
pub fn show_help_modal(
    ctx: &egui::Context,
    ui_state: &mut MobileUiState,
    tab: usize,
    i18n: &I18n,
    safe: Rect,
    now_s: f64,
    rec: &mut LayoutRecorder,
) {
    let screen = ctx.screen_rect();
    let lang = ui_state.lang;
    let tablet = super::is_tablet(screen.size());
    let landscape = safe.width() >= safe.height() && !tablet;
    let anim = ui_state.modal_anim;

    let (modal_w, modal_h) = if landscape {
        (0.0, 0.0) // see side_window
    } else {
        (if tablet { 560.0 } else { safe.width() }, 717.0_f32.min(safe.height() - 24.0))
    };
    let base_r = Rect::from_min_size(
        pos2((safe.center().x - modal_w * 0.5).round(), (safe.max.y - modal_h).round()),
        vec2(modal_w, modal_h),
    );
    let base_r = if landscape { side_window(safe, 384.0) } else if tablet { centred(safe, base_r) } else { base_r };
    let r = base_r.translate(vec2(0.0, (1.0 - anim) * (base_r.height() + 24.0) + ui_state.modal_drag));
    ui_state.hit_rects.modal = Some(r);

    egui::Area::new(egui::Id::new("mobile_help_modal"))
        .fixed_pos(screen.min)
        .order(Order::Foreground)
        .constrain(false)
        .show(ctx, |ui| {
            let bg = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter().clone();
            kit::backdrop(&p, screen, 0.55 * anim);
            rec.record("#help-modal-bg", screen);

            rec.record("#help-modal", r);
            let body_vp = if landscape {
                let tabs = [
                    ("#help-tab-feats", "t_star", i18n.ui(lang, "help_tab_feats")),
                    ("#help-tab-gest", "t_hand", tr(lang, "Gestos", "Gestures")),
                ];
                let sub = tr(lang, "Guía rápida", "Quick guide");
                let (body, tapped, closed) =
                    side_frame(ui, &p, r, tr(lang, "Ayuda", "Help"), sub, &tabs, tab, ui_state.help_pill_pos, rec);
                if let Some(i) = tapped {
                    ui_state.active_modal = ActiveModal::Help(i);
                    ui_state.modal_scroll.scroll_to(0.0);
                }
                if closed {
                    ui_state.active_modal = ActiveModal::None;
                }
                body
            } else {
            let low = if tablet { 24 } else { 0 };
            let rad = CornerRadius { nw: 24, ne: 24, se: low, sw: low };
            kit::modal_sheet(&p, r, rad);

            let head_r = Rect::from_min_size(pos2(r.min.x + 1.0, r.min.y + 1.0), vec2(r.width() - 2.0, 77.0));
            if !tablet {
                kit::grab_handle(&p, r);
            }
            kit::logo(&p, Rect::from_min_size(pos2(r.min.x + 21.0, r.min.y + 25.0), vec2(30.0, 39.0)));
            kit::txl(&p, r.min.x + 63.0, r.min.y + 37.0, i18n.ui(lang, "help_title"), T(F::M900, 17.0, 0.0), Color32::WHITE);
            kit::txl(&p, r.min.x + 63.0, r.min.y + 56.0, i18n.ui(lang, "help_sub"), T(F::M600, 11.5, 0.0), kit::MUTED);

            let close_r = Rect::from_min_size(pos2(r.max.x - 57.0, r.min.y + 26.0), vec2(38.0, 38.0));
            rec.record("#hm-close", close_r);
            kit::fill(&p, close_r, 19, white(0.07));
            kit::symbol(&p, close_r.center(), "✕", T(F::M600, 16.0, 0.0), white(0.75));
            if ui.allocate_rect(kit::touch_rect(close_r), Sense::click()).clicked() {
                ui_state.active_modal = ActiveModal::None;
            }

            let seg_r = Rect::from_min_size(pos2(r.min.x + 17.0, head_r.max.y), vec2(r.width() - 34.0, 44.0));
            rec.record("#lm-help-seg", seg_r);
            kit::fill(&p, seg_r, 11, rgba(0, 0, 0, 0.28));
            let hw = ((seg_r.width() - 12.0) * 0.5).floor();
            let tr0 = Rect::from_min_size(pos2(seg_r.min.x + 4.0, seg_r.min.y + 4.0), vec2(hw, 36.0));
            let tr1 = Rect::from_min_size(pos2(tr0.max.x + 4.0, seg_r.min.y + 4.0), vec2(seg_r.width() - 12.0 - hw, 36.0));

            let f = ui_state.help_pill_pos.clamp(0.0, 1.0);
            let px = tr0.min.x + (tr1.min.x - tr0.min.x) * f;
            kit::grad(&p, Rect::from_min_size(pos2(px, tr0.min.y), vec2(hw, 36.0)), 8, &[Grad::Linear(100.0, kit::PILL)]);

            kit::icon_label(&p, tr0, "t_star", 16.0, 6.0, i18n.ui(lang, "help_tab_feats"), T(F::M700, 12.5, 0.0), if tab == 0 { Color32::WHITE } else { white(0.62) });
            kit::icon_label(&p, tr1, "t_hand", 16.0, 6.0, tr(lang, "Gestos", "Gestures"), T(F::M700, 12.5, 0.0), if tab == 1 { Color32::WHITE } else { white(0.62) });
            if ui.allocate_rect(tr0, Sense::click()).clicked() {
                ui_state.active_modal = ActiveModal::Help(0);
                ui_state.modal_scroll.scroll_to(0.0);
            }
            if ui.allocate_rect(tr1, Sense::click()).clicked() {
                ui_state.active_modal = ActiveModal::Help(1);
                ui_state.modal_scroll.scroll_to(0.0);
            }

            Rect::from_min_max(pos2(r.min.x + 1.0, seg_r.max.y), pos2(r.max.x - 1.0, r.max.y - 1.0))
            };
            show_vertical_clipped(
                ui,
                "help_body_scroll",
                body_vp,
                &mut ui_state.modal_scroll,
                now_s,
                true,
                |cui, _| {
                    let cp = cui.painter().clone();
                    let left = body_vp.min.x + 16.0;
                    let w = body_vp.width() - 32.0;
                    let mut y = cui.min_rect().min.y + 16.0;

                    if tab == 0 {
                        let feats = [
                            (
                                "c_map",
                                tr(lang, "Explorar Leonida en 2D y 3D", "Explore Leonida in 2D & 3D"),
                                tr(lang, "Tocá los condados arriba para saltar rápido, alterná día/noche en el reloj y activá o apagá capas del mapa.", "Tap counties at the top to jump fast, toggle day/night on the clock, and switch map layers on or off."),
                            ),
                            (
                                "c_target",
                                tr(lang, "Secretos, cartas 3D y progreso", "Secrets, 3D cards & progress"),
                                tr(lang, "Abrí Filtros para seguir el Portal de Vice City, los 12 misterios paso a paso y girar cartas coleccionables en 3D.", "Open Filters to follow the Vice City Portal, 12 step-by-step mysteries, and spin collectible cards in 3D."),
                            ),
                            (
                                "c_pad",
                                tr(lang, "Marcadores y rutas por calles", "Markers & street routes"),
                                tr(lang, "Mantené apretado en cualquier punto del mapa para crear un marcador propio o fijar un destino con ruta rosa por calles.", "Long-press anywhere on the map to create a custom marker or set a destination with a pink street route."),
                            ),
                            (
                                "c_bulb",
                                tr(lang, "Tus fotos, notas y respaldo", "Your photos, notes & backup"),
                                tr(lang, "Guardá capturas y recordatorios en cada ficha, y respaldá todo con Exportar / Importar progreso en JSON.", "Save screenshots and personal notes on any card, and back everything up with JSON Export / Import."),
                            ),
                        ];
                        let (card_h, step) = if landscape { (80.0, 88.0) } else { (96.0, 106.0) };
                        for (ico, title, desc) in feats {
                            let cr = Rect::from_min_size(pos2(left, y), vec2(w, card_h));
                            kit::fill(&cp, cr, 14, white(0.04));
                            kit::border(&cp, cr, 14, white(0.09));
                            let ir = Rect::from_min_size(pos2(cr.min.x + 14.0, cr.min.y + 18.0), vec2(38.0, 38.0));
                            kit::grad(&cp, ir, 10, &[Grad::Linear(135.0, &[(0.0, (255, 79, 154, 0.22)), (1.0, (168, 85, 247, 0.22))])]);
                            kit::svg(&cp, ico, ir.shrink(9.0), Color32::WHITE);
                            kit::txl(&cp, ir.max.x + 12.0, cr.min.y + 24.0, title, T(F::M800, 13.0, 0.0), Color32::WHITE);
                            kit::para(&cp, pos2(ir.max.x + 12.0, cr.min.y + 37.0), w - 78.0, 16.0, &[(desc.to_string(), T(F::M600, 11.5, 0.0), kit::MUTED)]);
                            y += step;
                        }
                    } else {
                        // 7 Gesture cards matching 15_guia.txt!
                        let gap = 9.0;
                        let col_w = ((w - gap) * 0.5).floor();
                        let grid_cards = [
                            ("gest_move", tr(lang, "Mover el mapa", "Move the map"), tr(lang, "Arrastrá con un dedo", "Drag with one finger"), 145.0),
                            ("gest_pinch", tr(lang, "Zoom, y pasa solo de 2D a 3D", "Zoom, auto-switches 2D to 3D"), tr(lang, "Pellizcá con dos dedos", "Pinch with two fingers"), 145.0),
                            ("gest_rotate", tr(lang, "Girar e inclinar en 3D", "Rotate & tilt in 3D"), tr(lang, "Girá dos dedos, o subilos y bajalos juntos", "Twist two fingers, or slide both up or down"), 144.0),
                            ("gest_open_filters", tr(lang, "Abrir los filtros", "Open filters"), tr(lang, "Deslizá desde el borde izquierdo", "Swipe from the left edge"), 144.0),
                            ("gest_close_filters", tr(lang, "Cerrar los filtros", "Close filters"), tr(lang, "Deslizá a la izquierda sobre el panel", "Swipe left on the drawer"), 160.0),
                            ("gest_close_sheet", tr(lang, "Cerrar tarjetas, fotos y ventanas", "Close cards, photos & modals"), tr(lang, "Deslizá hacia abajo o tocá afuera", "Swipe down or tap outside"), 160.0),
                        ];
                        // Landscape: picture beside the text, so the seven gestures fit at once
                        for pair in 0..3 {
                            if landscape {
                                for side in 0..2 {
                                    let (ico, title, sub, _) = grid_cards[pair * 2 + side];
                                    let cr = Rect::from_min_size(pos2(left + side as f32 * (col_w + gap), y), vec2(col_w, 82.0));
                                    kit::fill(&cp, cr, 14, white(0.04));
                                    kit::border(&cp, cr, 14, white(0.09));
                                    let pic_r = Rect::from_min_size(cr.min + vec2(11.0, 14.0), vec2(54.0, 54.0));
                                    kit::fill(&cp, pic_r, 10, rgba(0, 0, 0, 0.28));
                                    kit::svg(&cp, ico, pic_r.shrink(5.0), Color32::WHITE);
                                    let tx = pic_r.max.x + 10.0;
                                    let tw = cr.max.x - 8.0 - tx;
                                    let t = kit::para(&cp, pos2(tx, cr.min.y + 9.0), tw, 16.0, &[(title.to_string(), T(F::M800, 12.0, 0.0), Color32::WHITE)]);
                                    kit::para(&cp, pos2(tx, t.max.y + 2.0), tw, 15.0, &[(sub.to_string(), T(F::M600, 11.0, 0.0), kit::MUTED)]);
                                }
                                y += 89.0;
                                continue;
                            }
                            let row_h = grid_cards[pair * 2].3;
                            for side in 0..2 {
                                let (ico, title, sub, _) = grid_cards[pair * 2 + side];
                                let cx = left + side as f32 * (col_w + gap);
                                let cr = Rect::from_min_size(pos2(cx, y), vec2(col_w, row_h));
                                kit::fill(&cp, cr, 14, white(0.04));
                                kit::border(&cp, cr, 14, white(0.09));
                                let pic_r = Rect::from_min_size(pos2(cr.min.x + 13.0, cr.min.y + 13.0), vec2(col_w - 26.0, 58.0));
                                kit::fill(&cp, pic_r, 10, rgba(0, 0, 0, 0.28));
                                kit::svg(&cp, ico, Rect::from_center_size(pic_r.center(), vec2(48.0, 48.0)), Color32::WHITE);
                                let tr_t = kit::para(&cp, pos2(cr.min.x + 13.0, pic_r.max.y + 10.0), col_w - 26.0, 16.0, &[(title.to_string(), T(F::M800, 12.2, 0.0), Color32::WHITE)]);
                                kit::para(&cp, pos2(cr.min.x + 13.0, tr_t.max.y + 4.0), col_w - 26.0, 15.0, &[(sub.to_string(), T(F::M600, 11.0, 0.0), kit::MUTED)]);
                            }
                            y += row_h + 10.0;
                        }
                        // Wide bottom cards: double tap and the Android Back button
                        for (ico, title, sub) in [
                            ("gest_double", tr(lang, "Volver al mapa completo", "Back to the whole map"), tr(lang, "Tocá dos veces seguidas el mapa", "Double-tap the map")),
                            ("gest_back", tr(lang, "Volver o cerrar lo que está abierto", "Go back or close what is open"), tr(lang, "Botón Atrás de Android", "Android Back button")),
                        ] {
                        let wide_r = Rect::from_min_size(pos2(left, y), vec2(w, 84.0));
                        kit::fill(&cp, wide_r, 14, white(0.04));
                        kit::border(&cp, wide_r, 14, white(0.09));
                        let pic_r = Rect::from_min_size(pos2(wide_r.min.x + 13.0, wide_r.min.y + 13.0), vec2(58.0, 58.0));
                        kit::fill(&cp, pic_r, 10, rgba(0, 0, 0, 0.28));
                        kit::svg(&cp, ico, Rect::from_center_size(pic_r.center(), vec2(48.0, 48.0)), Color32::WHITE);
                        kit::txl(&cp, pic_r.max.x + 12.0, wide_r.min.y + 33.0, title, T(F::M800, 12.5, 0.0), Color32::WHITE);
                        kit::txl(&cp, pic_r.max.x + 12.0, wide_r.min.y + 52.0, sub, T(F::M600, 11.3, 0.0), kit::MUTED);
                        y = wide_r.max.y + 10.0;
                        }
                        y += 6.0;
                    }
                    {
                        // Not `allocate_space`: it starts below the last button and nearly doubled the height
                        let top = cui.min_rect().min;
                        cui.expand_to_include_rect(Rect::from_min_max(top, pos2(body_vp.max.x, y)));
                    }
                },
            );

            if bg.clicked() && bg.interact_pointer_pos().is_some_and(|q| !r.contains(q)) {
                ui_state.active_modal = ActiveModal::None;
            }
        });
}

/// Reset Progress confirmation modal.
pub fn show_reset_confirm_modal(
    ctx: &egui::Context,
    ui_state: &mut MobileUiState,
    i18n: &I18n,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let lang = ui_state.lang;
    let cw = (screen.width() - 40.0).min(320.0);
    let r = Rect::from_center_size(screen.center().round(), vec2(cw, 174.0)).translate(vec2(0.0, ui_state.modal_drag));
    ui_state.hit_rects.modal = Some(r);

    egui::Area::new(egui::Id::new("mobile_reset_modal"))
        .fixed_pos(screen.min)
        .order(Order::Tooltip)
        .constrain(false)
        .show(ctx, |ui| {
            let bg = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter().clone();
            kit::backdrop(&p, screen, 0.62);
            kit::modal_sheet(&p, r, CornerRadius::same(16));

            kit::txl(&p, r.min.x + 18.0, r.min.y + 26.0, i18n.ui(lang, "reset_title"), T(F::M800, 15.0, 0.0), Color32::WHITE);
            kit::para(&p, pos2(r.min.x + 18.0, r.min.y + 46.0), cw - 36.0, 18.0, &[(i18n.ui(lang, "reset_body").to_string(), T(F::M600, 12.5, 0.0), kit::MUTED)]);

            let bw = (cw - 44.0) * 0.5;
            let cancel_r = Rect::from_min_size(pos2(r.min.x + 18.0, r.max.y - 54.0), vec2(bw, 38.0));
            let ok_r = Rect::from_min_size(pos2(cancel_r.max.x + 8.0, r.max.y - 54.0), vec2(bw, 38.0));
            kit::fill(&p, cancel_r, 9, white(0.08));
            kit::border(&p, cancel_r, 9, white(0.16));
            kit::txc(&p, cancel_r, i18n.ui(lang, "btn_cancel"), T(F::M700, 12.5, 0.0), Color32::WHITE);
            kit::fill(&p, ok_r, 9, rgba(251, 113, 133, 0.28));
            kit::border(&p, ok_r, 9, Color32::from_rgb(251, 113, 133));
            kit::txc(&p, ok_r, i18n.ui(lang, "btn_confirm_reset"), T(F::M700, 12.5, 0.0), Color32::WHITE);

            if ui.allocate_rect(kit::touch_rect(cancel_r), Sense::click()).clicked() {
                ui_state.active_modal = ActiveModal::None;
            } else if ui.allocate_rect(kit::touch_rect(ok_r), Sense::click()).clicked() {
                actions.confirm_reset_progress = true;
                ui_state.active_modal = ActiveModal::None;
            } else if bg.clicked() && bg.interact_pointer_pos().is_some_and(|q| !r.contains(q)) {
                ui_state.active_modal = ActiveModal::None;
            }
        });
}

/// Import Progress confirmation modal showing exact item/marker/note counts before replacing.
pub fn show_import_confirm_modal(
    ctx: &egui::Context,
    ui_state: &mut MobileUiState,
    prog: &crate::progress::UserProgress,
    i18n: &I18n,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let lang = ui_state.lang;
    let cw = (screen.width() - 40.0).min(336.0);
    let r = Rect::from_center_size(screen.center().round(), vec2(cw, 204.0)).translate(vec2(0.0, ui_state.modal_drag));
    ui_state.hit_rects.modal = Some(r);

    let found_n = prog.found.len();
    let mk_n = prog.markers.as_array().map(|a| a.len()).unwrap_or(0);
    let note_n = prog.notes.as_object().map(|o| o.len()).unwrap_or(0);
    let body = if lang.is_en() {
        format!("This file contains {found_n} found items, {mk_n} custom markers, and {note_n} personal notes. Replace your current progress?")
    } else {
        format!("Este archivo tiene {found_n} encontrados, {mk_n} marcadores propios y {note_n} notas. ¿Querés aplicarlo ahora?")
    };

    egui::Area::new(egui::Id::new("mobile_import_modal"))
        .fixed_pos(screen.min)
        .order(Order::Tooltip)
        .constrain(false)
        .show(ctx, |ui| {
            let bg = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter().clone();
            kit::backdrop(&p, screen, 0.62);
            kit::modal_sheet(&p, r, CornerRadius::same(16));

            kit::txl(&p, r.min.x + 18.0, r.min.y + 28.0, tr(lang, "Importar progreso", "Import progress"), T(F::M800, 15.0, 0.0), Color32::WHITE);
            kit::para(&p, pos2(r.min.x + 18.0, r.min.y + 52.0), cw - 36.0, 18.5, &[(body, T(F::M600, 12.5, 0.0), kit::MUTED)]);

            let bw = (cw - 44.0) * 0.5;
            let cancel_r = Rect::from_min_size(pos2(r.min.x + 18.0, r.max.y - 54.0), vec2(bw, 38.0));
            let ok_r = Rect::from_min_size(pos2(cancel_r.max.x + 8.0, r.max.y - 54.0), vec2(bw, 38.0));
            kit::fill(&p, cancel_r, 9, white(0.08));
            kit::border(&p, cancel_r, 9, white(0.16));
            kit::txc(&p, cancel_r, i18n.ui(lang, "btn_cancel"), T(F::M700, 12.5, 0.0), Color32::WHITE);
            kit::grad(&p, ok_r, 9, &[Grad::Linear(100.0, kit::PRI)]);
            kit::txc(&p, ok_r, tr(lang, "Sí, importar", "Yes, import"), T(F::M700, 12.5, 0.0), Color32::WHITE);

            if ui.allocate_rect(kit::touch_rect(cancel_r), Sense::click()).clicked() {
                ui_state.active_modal = ActiveModal::None;
            } else if ui.allocate_rect(kit::touch_rect(ok_r), Sense::click()).clicked() {
                actions.confirm_import_progress = Some(prog.clone());
                ui_state.active_modal = ActiveModal::None;
            } else if bg.clicked() && bg.interact_pointer_pos().is_some_and(|q| !r.contains(q)) {
                ui_state.active_modal = ActiveModal::None;
            }
        });
}

/// Full-screen photo lightbox modal (tap anywhere to close).
pub fn show_photo_lightbox(
    ctx: &egui::Context,
    ui_state: &mut MobileUiState,
    key: &str,
    photos: &mut MobilePhotoCache,
    wake: impl Fn() + Send + Sync + Clone + 'static,
) {
    let screen = ctx.screen_rect();
    let lang = ui_state.lang;
    ui_state.hit_rects.modal = Some(screen);

    egui::Area::new(egui::Id::new("mobile_photo_lightbox"))
        .fixed_pos(screen.min)
        .order(Order::Tooltip)
        .constrain(false)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter().clone();
            kit::backdrop(&p, screen, 0.88 * (1.0 - ui_state.modal_drag / 500.0).clamp(0.3, 1.0));

            let status = if let Some(pid) = key.strip_prefix("user:") {
                photos.get_or_request_user(pid, move || wake())
            } else {
                photos.get_or_request(key, move || wake())
            };
            if let PhotoStatus::Ready(tex, dims) = status {
                let max_w = screen.width() - 28.0;
                let max_h = screen.height() - 120.0;
                let aspect = dims[0] as f32 / dims[1].max(1) as f32;
                let (w, h) = if max_w / max_h > aspect {
                    (max_h * aspect, max_h)
                } else {
                    (max_w, max_w / aspect)
                };
                let ir = Rect::from_center_size(screen.center() + vec2(0.0, ui_state.modal_drag), vec2(w, h));
                kit::image_rect(&p, ir, 8, tex.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                kit::border(&p, ir, 8, white(0.18));
            }
            kit::txc(
                &p,
                Rect::from_center_size(pos2(screen.center().x, screen.max.y - 36.0), vec2(260.0, 22.0)),
                tr(lang, "Tocá para cerrar", "Tap to close"),
                T(F::M600, 12.0, 0.0),
                white(0.70),
            );
            if resp.clicked() {
                ui_state.active_modal = ActiveModal::None;
            }
        });
}

