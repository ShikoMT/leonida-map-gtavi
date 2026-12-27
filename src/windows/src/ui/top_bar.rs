use super::kit::{self, F, T};
use super::{
    ACCENT_PINK, LayoutRecorder, TEXT_MUTED, UiActions, UiState, icons_vec,
};
use crate::i18n::{I18n, Lang, tr};
use crate::menu::FilterState;
use crate::pois::PoiDatabase;
use crate::world_data::{LabelKind, MapLabel, StreetIndex};
use egui::{
    Color32, CornerRadius, Frame, Key, Margin, Order, Rect, RichText, ScrollArea, Sense, Stroke,
    TextEdit, pos2, vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodMode {
    Auto,
    Day,
    Night,
}

/// Returns local system time `(hour, minute)` without extra dependencies.
pub fn local_hm() -> (u32, u32) {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            year: u16,
            month: u16,
            dow: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            ms: u16,
        }
        unsafe extern "system" {
            fn GetLocalTime(st: *mut SystemTime);
        }
        let mut st = SystemTime {
            year: 0,
            month: 0,
            dow: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            ms: 0,
        };
        unsafe { GetLocalTime(&mut st) };
        (st.hour as u32, st.minute as u32)
    }
    #[cfg(not(windows))]
    {
        (12, 0)
    }
}

fn win_icon(p: &egui::Painter, name: &str, r: Rect, hov: bool) {
    let col = if hov { Color32::WHITE } else { kit::white(0.86) };
    kit::svg(p, name, Rect::from_center_size(r.center(), vec2(10.0, 10.0)), col);
}

#[allow(clippy::too_many_arguments)]
pub fn show_top_bar(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    labels: &[MapLabel],
    streets: &StreetIndex,
    is_maximized: bool,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let w = screen.width();

    let topbar_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, 58.0));
    let drag_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, 46.0));
    recorder.record("#topbar", topbar_rect);
    recorder.record("#lm-drag", drag_rect);

    // Topbar subtle dark gradient strip + drag handle
    egui::Area::new(egui::Id::new("topbar_bg"))
        .fixed_pos(pos2(0.0, 0.0))
        .order(Order::Middle)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            super::gta::band_bg(&p, w, ui_state.gta.page_open());

            // Drag zone covering topbar except interactive controls (evaluated behind controls)
            let drag_resp = ui.allocate_rect(drag_rect, Sense::click_and_drag());
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                actions.drag_window = true;
            }
            if drag_resp.double_clicked_by(egui::PointerButton::Primary) {
                actions.toggle_maximize = true;
            }
        });

    let search_w = if w <= 1250.0 { 170.0 } else if w <= 1500.0 { 220.0 } else { 280.0 };
    // Lupa: al tocarla se abre la caja a su izquierda, y al tocarla otra vez se cierra
    let lens = Rect::from_min_size(pos2((w - 156.0 - 38.0).round(), 10.0), vec2(38.0, 38.0));
    recorder.record("#search-btn", lens);
    ui_state.search_open |= !ui_state.search_query.is_empty();
    let room = lens.width() + if ui_state.search_open { search_w + 6.0 } else { 0.0 };
    super::gta::band(ctx, ui_state, lang, i18n, room, recorder, actions);

    egui::Area::new(egui::Id::new("top_search_btn")).fixed_pos(lens.min).constrain(false).order(Order::Foreground).show(ctx, |ui| {
        let resp = ui.allocate_rect(lens, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let p = ui.painter().clone();
        let col = if ui_state.search_open { super::gta::PINK } else if resp.hovered() { Color32::WHITE } else { kit::white(0.86) };
        kit::svg(&p, "search", Rect::from_center_size(lens.center(), vec2(19.0, 19.0)), col);
        if resp.clicked() {
            ui_state.search_open = !ui_state.search_open;
            ui_state.search_focus = ui_state.search_open;
            ui_state.search_query.clear();
        }
        resp.on_hover_text(tr(lang, "Buscar", "Search"));
    });
    if !ui_state.search_open {
        window_controls(ctx, w, is_maximized, recorder, actions);
        return;
    }

    let search_x = lens.min.x - 4.0 - search_w;
    let search_rect = Rect::from_min_size(pos2(search_x, 12.0), vec2(search_w, 34.0));
    recorder.record("#search", search_rect);

    egui::Area::new(egui::Id::new("top_search_box"))
        .fixed_pos(search_rect.min)
        .constrain(false)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            let (rad, bg) = if ui_state.gta.on { (3, kit::white(0.09)) } else { (17, kit::rgba(18, 16, 40, 0.85)) };
            kit::fill(&p, search_rect, rad, bg);
            let cy = search_rect.center().y;
            let x0 = search_rect.min.x + 15.0;
            let input_rect = Rect::from_min_max(
                pos2(x0, search_rect.min.y + 5.0),
                pos2(search_rect.max.x - if ui_state.search_query.is_empty() { 14.0 } else { 26.0 }, search_rect.max.y - 5.0),
            );
            let font = T(F::Arial, 14.5, 0.0);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(input_rect));
            child.set_clip_rect(input_rect.intersect(child.clip_rect()));
            let mut te = TextEdit::singleline(&mut ui_state.search_query)
                .desired_width(input_rect.width())
                .margin(egui::Margin::ZERO)
                .vertical_align(egui::Align::Center)
                .min_size(input_rect.size())
                .text_color(Color32::WHITE)
                .font(font.0.id(font.1))
                .frame(false);
            te = te.id_salt("search_box");
            let te_resp = child.add(te);
            // Recién abierta, egui la dibuja una vez sin aceptar el teclado: se insiste hasta que lo tenga
            let opening = ui_state.search_focus;
            if te_resp.has_focus() {
                ui_state.search_focus = false;
            } else if opening {
                te_resp.request_focus();
                ui.ctx().request_repaint();
            }
            // Al tocar otra parte sin haber escrito nada, se cierra (la lupa se ocupa de su propio clic)
            let on_lens = ui.input(|i| i.pointer.interact_pos().is_some_and(|q| lens.contains(q)));
            if !opening && te_resp.lost_focus() && ui_state.search_query.is_empty() && !on_lens {
                ui_state.search_open = false;
            }
            let edge = if te_resp.has_focus() { ACCENT_PINK } else { kit::white(0.16) };
            kit::border(&p, search_rect, rad, edge);

            if ui_state.search_query.is_empty() {
                let hint = p.with_clip_rect(input_rect);
                kit::txl(&hint, x0, cy, i18n.ui(lang, "search_placeholder"), font, kit::rgba(220, 225, 245, 0.48));
            } else {
                let clr_rect = Rect::from_center_size(pos2(search_rect.max.x - 15.0, cy), vec2(18.0, 20.0));
                let clr = ui.allocate_rect(clr_rect, Sense::click());
                let col = if clr.hovered() { Color32::WHITE } else { kit::white(0.6) };
                kit::symbol(&p, clr_rect.center(), "×", T(F::Arial, 16.0, 0.0), col);
                if clr.clicked() {
                    ui_state.search_query.clear();
                }
            }
        });

    // Search results dropdown at (search_x, 52, search_w, max 290)
    // Matches referencia/app_actual/index.html lines 7258-7322: zones + POIs (incl. codes/desc/hints) + streets + keyboard nav
    enum SearchHit<'a> {
        Zone(&'a str, glam::Vec3, f32),
        Poi(usize, String),
        Street(&'a str, glam::Vec3),
    }

    let q = ui_state.search_query.trim().to_lowercase();
    if q.len() >= 2 {
        let mut hits: Vec<SearchHit<'_>> = Vec::with_capacity(24);
        let mut zones: Vec<_> = labels.iter().collect();
        zones.sort_by_key(|l| l.order);
        for l in zones {
            if l.name.to_lowercase().contains(&q) || l.name_en.to_lowercase().contains(&q) {
                let d = if l.kind == LabelKind::County { 5000.0 } else { 1200.0 };
                hits.push(SearchHit::Zone(if lang.is_en() { &l.name_en } else { &l.name }, l.world_pos, d));
            }
        }
        for (idx, item) in pois.items.iter().enumerate() {
            if hits.len() >= 24 {
                break;
            }
            // Match reference: ATM and un-coded safes descriptions list nearby venues, skip them in search
            let search_desc = if item.c == "atms"
                || (item.c == "cajas_fuertes" && item.code.as_deref().unwrap_or("").is_empty())
            {
                ""
            } else {
                item.d.as_str()
            };
            let has = |s: &str| !s.is_empty() && (s.to_lowercase().contains(&q) || i18n.poi(lang, s).to_lowercase().contains(&q));
            let matched = has(&item.n)
                // El nombre en ingles sirve siempre: es el que usan casi todas las guias.
                || i18n.poi(Lang::En, &item.n).to_lowercase().contains(&q)
                || item
                    .code
                    .as_deref()
                    .map(|c| c.to_lowercase().contains(&q))
                    .unwrap_or(false)
                || has(search_desc)
                || has(&item.h)
                || (item.c == "portal" && item.r.to_lowercase().contains(&q));
            if matched {
                let tag = if let Some(code) = item.code.as_deref().filter(|s| !s.is_empty()) {
                    code.to_string()
                } else {
                    pois.cat_index
                        .get(&item.c)
                        .map(|&ci| i18n.cat_name(lang, &item.c, &pois.categories[ci].name))
                        .unwrap_or(&item.c)
                        .split_whitespace()
                        .next()
                        .unwrap_or(&item.c)
                        .to_uppercase()
                };
                hits.push(SearchHit::Poi(idx, tag));
            }
        }
        if hits.len() < 30 {
            for (sname, sx, sy) in streets.search(&q, 30 - hits.len()) {
                hits.push(SearchHit::Street(sname, glam::Vec3::new(sx, 0.0, -sy)));
            }
        }
        hits.truncate(16);

        if !hits.is_empty() {
            if ui_state.search_selected_idx >= hits.len() {
                ui_state.search_selected_idx = 0;
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
                ui_state.search_selected_idx = (ui_state.search_selected_idx + 1) % hits.len();
            } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
                ui_state.search_selected_idx = if ui_state.search_selected_idx == 0 {
                    hits.len() - 1
                } else {
                    ui_state.search_selected_idx - 1
                };
            }
        } else {
            ui_state.search_selected_idx = 0;
        }

        let mut activate_idx: Option<usize> = None;
        if !hits.is_empty() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            activate_idx = Some(ui_state.search_selected_idx);
        }
        let gta = ui_state.gta.on;
        let res_pos = pos2(search_x, 52.0);
        egui::Area::new(egui::Id::new("search_results_drop"))
            .fixed_pos(res_pos)
            .order(Order::Tooltip)
            .show(ctx, |ui| {
                let bg = ui.painter().add(egui::Shape::Noop);
                let frame_resp = Frame::new()
                    .fill(if gta { kit::rgba(38, 33, 49, 0.98) } else { kit::rgba(14, 13, 32, 0.96) })
                    .stroke(Stroke::new(
                        1.0_f32,
                        kit::white(if gta { 0.0 } else { 0.16 }),
                    ))
                    .corner_radius(CornerRadius::same(if gta { 0 } else { 14 }))
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_width(search_w - 2.0);
                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                        ui.visuals_mut().clip_rect_margin = 0.0;
                        ScrollArea::vertical().max_height(288.0).show(ui, |ui| {
                            if hits.is_empty() {
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    ui.label(
                                        RichText::new(i18n.ui(lang, "search_no_results"))
                                            .size(12.5)
                                            .color(TEXT_MUTED),
                                    );
                                });
                                ui.add_space(10.0);
                            }
                            for (hi, hit) in hits.iter().enumerate() {
                                let (name, tag) = match hit {
                                    SearchHit::Zone(name, _, _) => (i18n.poi(lang, name), i18n.ui(lang, "search_tag_zone")),
                                    SearchHit::Street(name, _) => (*name, i18n.ui(lang, "search_tag_street")),
                                    SearchHit::Poi(idx, tag) => (i18n.poi(lang, &pois.items[*idx].n), tag.as_str()),
                                };
                                let tag_t = T(F::Sans, 10.0, 0.8);
                                let tag_w = tag_t.width(ui.painter(), tag);
                                let ink = Color32::from_rgb(244, 245, 251);
                                let g = kit::para_galley(ui.painter(), search_w - 26.0 - tag_w, 17.0, &[(name.to_owned(), T(F::Sans, 13.0, 0.0), ink)]);
                                let lines = g.rows.len() as f32;
                                let (r, resp) = ui.allocate_exact_size(vec2(search_w - 2.0, 17.0 + 17.0 * lines), Sense::click());
                                let p = ui.painter().clone();
                                if resp.hovered() {
                                    ui_state.search_selected_idx = hi;
                                }
                                if resp.hovered() || (hi > 0 && ui_state.search_selected_idx == hi) {
                                    let c = |on: bool| if on && !gta { 13 } else { 0 };
                                    let last = hi + 1 == hits.len();
                                    let rad = CornerRadius { nw: c(hi == 0), ne: c(hi == 0), sw: c(last), se: c(last) };
                                    kit::fill(&p, r, rad, kit::rgba(240, 90, 148, 0.22));
                                }
                                kit::fill(&p, Rect::from_min_max(pos2(r.min.x, r.max.y - 1.0), r.max), 0, kit::white(0.05));
                                p.galley(pos2(r.min.x + 12.0, r.min.y + 7.4), g, ink);
                                kit::txr(&p, r.max.x - 12.0, r.center().y - 0.5, tag, tag_t, kit::rgba(230, 232, 248, 0.68));
                                if resp.clicked() {
                                    activate_idx = Some(hi);
                                }
                            }
                        });
                    })
                    .response;
                let sh = egui::epaint::Shadow { offset: [0, 10], blur: 30, spread: 0, color: kit::rgba(0, 0, 0, 0.55) };
                ui.painter().set(bg, sh.as_shape(frame_resp.rect, CornerRadius::same(if gta { 0 } else { 14 })));
                recorder.record("#search-results", frame_resp.rect);
            });

        if let Some(hi) = activate_idx {
            if let Some(hit) = hits.get(hi) {
                match hit {
                    SearchHit::Zone(_, wp, dist) => {
                        actions.fly_to_world = Some((*wp, *dist));
                    }
                    SearchHit::Street(_, wp) => {
                        actions.fly_to_world = Some((*wp, 650.0));
                    }
                    SearchHit::Poi(idx, _) => {
                        let item = &pois.items[*idx];
                        filters.show_poi(item);
                        actions.pois_changed = true;
                        actions.select_poi = Some(*idx);
                        actions.fly_to_poi = Some(*idx);
                    }
                }
                ui_state.search_query.clear();
                ui_state.search_open = false;
                ui_state.search_selected_idx = 0;
            }
        }
    }

    window_controls(ctx, w, is_maximized, recorder, actions);
}

/// Minimizar, agrandar y cerrar: ocupan todo el alto de la barra.
fn window_controls(ctx: &egui::Context, w: f32, is_maximized: bool, recorder: &mut LayoutRecorder, actions: &mut UiActions) {
    let wc_x = (w - 138.0).round();
    let wc_h = 58.0;
    let wc_rect = Rect::from_min_size(pos2(wc_x, 0.0), vec2(138.0, wc_h));
    let min_rect = Rect::from_min_size(pos2(wc_x, 0.0), vec2(46.0, wc_h));
    let max_rect = Rect::from_min_size(pos2(wc_x + 46.0, 0.0), vec2(46.0, wc_h));
    let cls_rect = Rect::from_min_size(pos2(wc_x + 92.0, 0.0), vec2(46.0, wc_h));
    recorder.record("#lm-wc", wc_rect);
    recorder.record("#lm-wc-min", min_rect);
    recorder.record("#lm-wc-max", max_rect);
    recorder.record("#lm-wc-close", cls_rect);

    egui::Area::new(egui::Id::new("top_win_controls"))
        .fixed_pos(wc_rect.min)
        // Sin esto egui la corre a la izquierda en el primer cuadro y queda tapando la lupa
        .constrain(false)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            let r_min = ui.allocate_rect(min_rect, Sense::click());
            if r_min.hovered() {
                p.rect_filled(min_rect, 0.0, kit::white(0.10));
            }
            win_icon(&p, "win_min", min_rect, r_min.hovered());
            if r_min.clicked() {
                actions.minimize_window = true;
            }

            let r_max = ui.allocate_rect(max_rect, Sense::click());
            if r_max.hovered() {
                p.rect_filled(max_rect, 0.0, kit::white(0.10));
            }
            if is_maximized {
                icons_vec::draw_win_max(&p, max_rect.center(), true, kit::white(0.86));
            } else {
                win_icon(&p, "win_max", max_rect, r_max.hovered());
            }
            if r_max.clicked() {
                actions.toggle_maximize = true;
            }

            let r_cls = ui.allocate_rect(cls_rect, Sense::click());
            if r_cls.hovered() {
                p.rect_filled(cls_rect, 0.0, Color32::from_rgb(232, 17, 35));
            }
            win_icon(&p, "win_close", cls_rect, r_cls.hovered());
            if r_cls.clicked() {
                actions.close_window = true;
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput};
    use std::path::Path;

    /// La lupa abre y cierra la búsqueda, recibe el teclado, elige un resultado y se cierra al tocar afuera.
    #[test]
    fn lens_opens_types_and_closes() {
        let dir = Path::new("datos");
        let (pois, i18n) = (PoiDatabase::load(dir).unwrap(), I18n::load(dir));
        let (labels, streets) = (crate::world_data::load_labels(dir).unwrap(), StreetIndex::load(dir).unwrap());
        let mut filters = FilterState::new(&pois);
        for gta in [false, true] {
            let ctx = egui::Context::default();
            super::super::init_style_and_fonts(&ctx);
            let mut s = UiState::default();
            s.set_gta(gta);
            let mut time = 0.0;
            let mut frame = |s: &mut UiState, events: Vec<Event>| {
                time += 0.05;
                let raw = RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 900.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                };
                let (mut flew, mut rec) = (false, LayoutRecorder::default());
                let _ = ctx.run(raw, |ctx| {
                    let mut a = UiActions::default();
                    kit::classic_look(!gta, || {
                        show_top_bar(ctx, s, Lang::Es, &i18n, &pois, &mut filters, &labels, &streets, false, &mut rec, &mut a)
                    });
                    flew |= a.fly_to_world.is_some() || a.fly_to_poi.is_some();
                });
                flew
            };
            let mut tap = |s: &mut UiState, x: f32, y: f32| {
                let pos = pos2(x, y);
                let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
                let mut flew = false;
                for ev in [vec![Event::PointerMoved(pos)], vec![], vec![press(true)], vec![press(false)], vec![], vec![]] {
                    flew |= frame(s, ev);
                }
                (flew, s.search_open)
            };
            let lens = (1425.0, 29.0);
            assert_eq!(tap(&mut s, 800.0, 400.0), (false, false));
            assert_eq!(tap(&mut s, lens.0, lens.1), (false, true), "la lupa abre (gta: {gta})");
            assert_eq!(tap(&mut s, lens.0, lens.1), (false, false), "la lupa cierra (gta: {gta})");
            assert_eq!(tap(&mut s, lens.0, lens.1), (false, true));
            assert_eq!(tap(&mut s, 800.0, 400.0), (false, false), "tocar afuera cierra (gta: {gta})");
            assert_eq!(tap(&mut s, lens.0, lens.1), (false, true));
            // Sin tocar la caja ya se puede escribir
            frame(&mut s, vec![Event::Text("mot".into())]);
            frame(&mut s, vec![Event::Text("el".into())]);
            assert_eq!(s.search_query, "motel");
            frame(&mut s, vec![]);
            let mut tap = |s: &mut UiState, x: f32, y: f32| {
                let pos = pos2(x, y);
                let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
                [vec![Event::PointerMoved(pos)], vec![], vec![press(true)], vec![press(false)]].into_iter().fold(false, |f, ev| f | frame(s, ev))
            };
            assert!(tap(&mut s, 1250.0, 70.0), "el primer resultado lleva al lugar");
            assert!(!s.search_open && s.search_query.is_empty());
        }
    }
}
