//! Ficha de un punto (`#info-card`) y foto a pantalla completa (`#photo-lightbox`),
//! dibujadas con los valores exactos de la app actual (`05` a `08` de la referencia).

use super::kit::{self, F, Grad, T, rgba, white};
use super::markers::WaypointState;
use super::card3d;
use super::win::{self, rect};
use super::{LayoutRecorder, UiActions, UiState};
use crate::camera::Camera;
use crate::chains::ChainIndex;
use crate::i18n::{I18n, Lang, tr};
use crate::menu::FilterState;
use crate::photos::{PhotoCache, PhotoStatus};
use crate::pois::{PoiDatabase, PoiItem};
use egui::{Color32, CornerRadius, Order, Painter, Rect, Sense, TextEdit, Ui, pos2, vec2};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

pub const TEAL: Color32 = Color32::from_rgb(73, 209, 160);
const BTN: T = T(F::ArialB, 11.5, 0.0);
const LBL: T = T(F::Black, 10.0, 0.8);

/// Segoe UI en un renglón con centro `cy`, igual que lo ubica el navegador.
pub fn seg(p: &Painter, x: f32, cy: f32, s: &str, t: T, c: Color32) -> Rect {
    kit::txl(p, x, cy, s, t, c)
}

pub fn seg_r(p: &Painter, x: f32, cy: f32, s: &str, t: T, c: Color32) -> Rect {
    seg(p, x - t.width(p, s), cy, s, t, c)
}

#[derive(Clone, Copy, PartialEq)]
pub enum S {
    Plain,
    Primary,
    Found,
    Wp,
    WpOn,
}

/// `.ic-btn`
pub fn ibtn(ui: &mut Ui, p: &Painter, r: Rect, label: &str, s: S) -> bool {
    let resp = win::click(ui, r);
    let h = resp.hovered();
    if kit::skin() {
        const INK: Color32 = Color32::from_rgb(22, 27, 38);
        let (bg, fg) = match s {
            _ if h => (Color32::from_rgb(244, 246, 252), INK),
            S::Primary => (super::gta::PINK, INK),
            S::Found => (TEAL, INK),
            S::Wp => (Color32::from_rgb(178, 134, 255), INK),
            S::Plain => (white(0.13), Color32::WHITE),
            S::WpOn => (white(0.13), Color32::from_rgb(255, 170, 180)),
        };
        kit::fill(p, r, 0, bg);
        kit::txc(p, r, label, BTN, fg);
        return resp.clicked();
    }
    let (bg, br, fg) = match s {
        S::Plain => (white(if h { 0.16 } else { 0.08 }), white(0.16), Color32::WHITE),
        S::Primary => (rgba(240, 90, 148, if h { 0.45 } else { 0.28 }), Color32::from_rgb(240, 90, 148), Color32::WHITE),
        S::Found => (
            if h { white(0.16) } else { rgba(16, 185, 129, 0.25) },
            Color32::from_rgb(52, 211, 153), Color32::from_rgb(167, 243, 208),
        ),
        S::Wp => (if h { white(0.16) } else { rgba(180, 92, 255, 0.24) }, Color32::from_rgb(192, 132, 252), Color32::WHITE),
        S::WpOn => (
            if h { white(0.16) } else { rgba(239, 68, 68, 0.22) },
            Color32::from_rgb(248, 113, 113), Color32::from_rgb(254, 202, 202),
        ),
    };
    kit::fill(p, r, 4, bg);
    kit::border(p, r, 4, br);
    kit::txc(p, r, label, BTN, fg);
    resp.clicked()
}

/// `.ic-photo-btn`
fn photo_btn(ui: &mut Ui, p: &Painter, r: Rect, label: &str) -> bool {
    let resp = win::click(ui, r);
    kit::fill(p, r, 3, if resp.hovered() { rgba(240, 90, 148, 0.75) } else { rgba(12, 10, 26, 0.84) });
    kit::border(p, r, 3, white(0.22));
    if label.is_empty() {
        kit::svg(p, "ic_trash", Rect::from_center_size(r.center(), vec2(12.0, 12.0)), Color32::WHITE);
    } else {
        kit::txc(p, r, label, T(F::ArialB, 10.0, 0.0), Color32::WHITE);
    }
    resp.clicked()
}

/// `.miss-pill` / `.vm-pill`. Devuelve el alto que ocupa con su margen.
pub fn pill(p: &Painter, x: f32, y: f32, s: &str, bg: Color32, br: Color32, fg: Color32) -> Rect {
    let t = T(F::Black, 10.0, 0.6);
    let s = s.to_uppercase();
    let r = rect(x, y, t.width(p, &s) + 16.0, 20.5);
    kit::fill(p, r, 3, bg);
    kit::border(p, r, 3, br);
    kit::txc(p, r, &s, t, fg);
    r
}

/// Carteles de una sola línea de la ficha y del cartelito del mapa: perdible y tipo de vehículo.
pub fn item_pills(p: &Painter, x: f32, mut y: f32, item: &PoiItem, lang: Lang, i18n: &I18n, legend: bool) -> f32 {
    if let Some(ch) = item.ch.as_deref().filter(|c| !c.is_empty()) {
        let s = format!("{} · {}", i18n.ui(lang, "ic_missable"), i18n.poi(lang, ch));
        pill(p, x, y, &s, rgba(255, 92, 118, 0.22), rgba(255, 122, 138, 0.65), Color32::from_rgb(255, 208, 216));
        y += 27.5;
    }
    let vm = match (item.c.as_str(), item.vm.as_deref()) {
        ("veh_raros", Some("guarida")) => Some((tr(lang, "Guarida enemiga (zona amarilla)", "Enemy hideout (yellow zone)"), (247, 201, 72, 0.22), (247, 201, 72, 0.7), (254, 240, 138))),
        ("veh_raros", Some("garaje")) => Some((tr(lang, "Oculto en garaje / contenedor", "Hidden in garage / container"), (52, 211, 153, 0.20), (110, 231, 183, 0.65), (167, 243, 208))),
        ("veh_raros", Some("zona")) => Some((tr(lang, "Radio de zona / evento", "Zone / event radius"), (56, 189, 248, 0.20), (125, 211, 252, 0.65), (186, 230, 253))),
        ("veh_raros", Some("mision")) => Some((tr(lang, "Misión / carrera / recompensa", "Mission / race / reward"), (192, 132, 252, 0.22), (216, 180, 254, 0.65), (233, 213, 255))),
        ("pesca_caza", _) if legend && item.sf.as_deref() == Some("legendario") => {
            Some((tr(lang, "Animal legendario de Leonida · hábitat", "Legendary animal of Leonida · habitat"), (251, 191, 36, 0.22), (251, 191, 36, 0.72), (254, 240, 138)))
        }
        _ => None,
    };
    if let Some((s, b, l, f)) = vm {
        pill(p, x, y, s, rgba(b.0, b.1, b.2, b.3), rgba(l.0, l.1, l.2, l.3), Color32::from_rgb(f.0, f.1, f.2));
        y += 27.5;
    }
    y
}

/// Nombre de la categoría que se muestra al lado del pin.
pub fn badge_label(item: &PoiItem, cat_name: &str, lang: Lang, i18n: &I18n) -> String {
    if item.c == "veh_raros" {
        tr(lang, "Vehículo Único", "Unique Vehicle").to_owned()
    } else if item.c == "pesca_caza" && item.sf.as_deref() == Some("legendario") {
        tr(lang, "Animal Legendario", "Legendary Animal").to_owned()
    } else {
        match item.sub.as_deref().filter(|s| !s.is_empty()) {
            Some(s) => i18n.poi(lang, s).to_owned(),
            None => cat_name.to_owned(),
        }
    }
}

pub fn region_label<'a>(item: &'a PoiItem, lang: Lang, i18n: &'a I18n) -> &'a str {
    if item.r.is_empty() { "Leonida" } else { i18n.poi(lang, &item.r) }
}

/// `Math.round`
pub fn js_round(v: f32) -> i64 {
    (v as f64 + 0.5).floor() as i64
}

/// El pin del lugar: con su ícono propio si lo tiene, si no el de su fila.
pub fn draw_item_pin(p: &Painter, ui_state: &UiState, key: &str, item: &PoiItem, r: Rect) {
    let own = item.ic.as_deref().map(|ic| format!("{key}#{ic}")).filter(|k| ui_state.thumb_uvs.contains_key(k));
    draw_pin(p, ui_state, own.as_deref().unwrap_or(key), r);
}

pub fn draw_pin(p: &Painter, ui_state: &UiState, key: &str, r: Rect) {
    if let (Some(tex), Some(&uv)) = (&ui_state.thumb_atlas, ui_state.thumb_uvs.get(key)) {
        p.image(tex.id(), r, uv, Color32::WHITE);
    }
}

pub fn line(p: &Painter, x: f32, y: f32, a: f32) {
    kit::fill(p, rect(x, y, 288.0, 1.0), 0, white(a));
}

/// Fondo, encabezado, borde y sombra de `#info-card`, en los lugares reservados antes del contenido.
pub fn shell(p: &Painter, slot: &[egui::layers::ShapeIdx], all: Rect, head: Rect) {
    if kit::skin() {
        let sh = kit::css_shadow(12, 32, rgba(0, 0, 0, 0.5));
        for (i, clip) in kit::shadow_clips(p.clip_rect(), all, 0.into()).into_iter().enumerate() {
            p.with_clip_rect(clip).set(slot[i], sh.as_shape(all, 0));
        }
        p.set(slot[4], egui::Shape::rect_filled(all, 0, rgba(32, 28, 44, 0.97)));
        p.set(slot[5], egui::Shape::rect_filled(Rect::from_min_max(all.min, pos2(all.max.x, head.max.y)), 0, rgba(44, 37, 57, 1.0)));
        kit::pink_line(p, head.min.x + 13.0, head.max.y - 2.0, head.width() - 26.0);
        return;
    }
    let sh = kit::css_shadow(12, 32, rgba(0, 0, 0, 0.58));
    let top = CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 };
    for (i, clip) in kit::shadow_clips(p.clip_rect(), all, 6.into()).into_iter().enumerate() {
        p.with_clip_rect(clip).set(slot[i], sh.as_shape(all, 6));
    }
    p.set(slot[4], egui::Shape::Vec(vec![egui::Shape::rect_filled(all.shrink(1.0), 5, kit::veil()), egui::Shape::rect_filled(all, 6, rgba(16, 14, 34, 0.94))]));
    p.set(slot[5], egui::Shape::rect_filled(head, top, white(0.06)));
    p.set(slot[6], egui::Shape::rect_filled(Rect::from_min_max(pos2(head.min.x, head.max.y - 1.0), head.max), 0, white(0.10)));
    kit::border(p, all, 6, white(0.16));
}

/// `.ic-close`
pub fn close_x(ui: &mut Ui, p: &Painter, head: Rect, recorder: &mut LayoutRecorder) -> bool {
    let xr = Rect::from_min_size(pos2(head.max.x - 28.5, head.min.y + (head.height() - 1.0) * 0.5 - 9.0), vec2(14.5, 18.0));
    recorder.record("#ic-close", xr);
    let hit = xr.expand2(vec2(6.0, 5.0));
    let r = win::click(ui, hit);
    kit::symbol_in(p, hit, "×", T(F::Arial, 18.0, 0.0), if r.hovered() { Color32::WHITE } else { Color32::from_gray(170) });
    r.clicked()
}

#[allow(clippy::too_many_arguments)]
pub fn show_poi_card_and_lightbox(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    datos_dir: &Path,
    lang: Lang,
    i18n: &I18n,
    pois: &PoiDatabase,
    filters: &FilterState,
    chains: &ChainIndex,
    photo_cache: &mut PhotoCache,
    on_photo_ready: &Arc<dyn Fn() + Send + Sync>,
    found_ids: &HashSet<String>,
    selected_poi: Option<usize>,
    waypoint: Option<&WaypointState>,
    live_pos: Option<(f32, f32)>,
    camera: &Camera,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let sel = selected_poi.and_then(|i| pois.items.get(i).map(|it| (i, it)));
    if let Some((idx, item)) = sel {
        egui::Area::new(egui::Id::new("right_poi_card"))
            .fixed_pos(pos2((screen.width() - 342.0).max(360.0).round(), 76.0))
            .order(Order::Middle)
            .constrain(false)
            .show(ctx, |ui| {
                card(
                    ui, ui_state, datos_dir, lang, i18n, pois, filters, chains, photo_cache, on_photo_ready,
                    found_ids, idx, item, waypoint, live_pos, camera, recorder, actions,
                );
            });
    }

    // ---- Foto a pantalla completa ----
    let Some(img) = ui_state.lightbox_photo.clone() else { return };
    let close = egui::Area::new(egui::Id::new("photo_lightbox"))
        .fixed_pos(screen.min)
        .order(Order::Tooltip)
        .constrain(false)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, Sense::click()).on_hover_cursor(egui::CursorIcon::ZoomOut);
            let p = ui.painter().clone();
            kit::backdrop(&p, screen, 0.86);
            let cb = on_photo_ready.clone();
            if let PhotoStatus::Ready(tex, sz) = photo_cache.get_or_request(&img, move || cb()) {
                let (iw, ih) = (sz[0].max(1) as f32, sz[1].max(1) as f32);
                let k = ((screen.width() * 0.92).min(1100.0) / iw).min(screen.height() * 0.82 / ih).min(1.0);
                let (w, h) = (iw * k, ih * k);
                let r = rect((screen.width() - w) * 0.5, (screen.height() - h - 29.0) * 0.5, w, h);
                kit::shadow(&p, r, 7, 24, 64, rgba(0, 0, 0, 0.8));
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                kit::image_rect(&p, r, 7, tex.id(), uv, Color32::WHITE);
                kit::border(&p, r, 7, white(0.22));
                if let Some((_, it)) = sel {
                    let tail = if it.img.as_deref() != Some(img.as_str()) {
                        tr(lang, " (Mi captura)", " (My screenshot)")
                    } else if img.starts_with("cartas/") {
                        ""
                    } else if img.starts_with("web_") {
                        tr(lang, " (Foto de una guía)", " (Photo from a guide)")
                    } else {
                        tr(lang, " (Referencia del juego)", " (In-game reference)")
                    };
                    let cap = format!("{} · {}{tail}", i18n.poi(lang, &it.n), region_label(it, lang, i18n));
                    let c = rect(0.0, r.max.y + 10.0, screen.width(), 18.0);
                    kit::txc(&p, c, &cap, T(F::Bold, 13.0, 0.0), Color32::WHITE);
                }
            }
            resp.clicked()
        })
        .inner;
    if close {
        ui_state.lightbox_photo = None;
    }
}

#[allow(clippy::too_many_arguments)]
fn card(
    ui: &mut Ui,
    ui_state: &mut UiState,
    datos_dir: &Path,
    lang: Lang,
    i18n: &I18n,
    pois: &PoiDatabase,
    filters: &FilterState,
    chains: &ChainIndex,
    photo_cache: &mut PhotoCache,
    on_photo_ready: &Arc<dyn Fn() + Send + Sync>,
    found_ids: &HashSet<String>,
    idx: usize,
    item: &PoiItem,
    waypoint: Option<&WaypointState>,
    live_pos: Option<(f32, f32)>,
    camera: &Camera,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let screen = ui.ctx().screen_rect();
    let ctx = ui.ctx().clone();
    let cat = pois.cat_index.get(&item.c).map(|&ci| &pois.categories[ci]);
    let (raw_cat, raw_guide) = cat.map_or((item.c.as_str(), ""), |c| (c.name.as_str(), c.guide.as_str()));
    let is_found = found_ids.contains(&item.id);
    let missable = item.ch.as_deref().is_some_and(|s| !s.is_empty());
    let nav = chains.step_nav(pois, idx);

    let left = (screen.width() - 342.0).max(360.0).round();
    let top = 76.0;
    let max_h = (screen.height() - 140.0).clamp(280.0, 680.0);
    let p = ui.painter().clone();
    let slot: Vec<_> = (0..7).map(|_| p.add(egui::Shape::Noop)).collect();

    // ---- .ic-head ----
    let title = i18n.poi(lang, &item.n).to_uppercase();
    let (tt, lh) = kit::sk((T(F::Black, 13.5, 0.54), 16.875), (T(F::G700, 21.0, 0.3), 23.0));
    let title_g = kit::para_galley(&p, 265.5, lh, &[(title, tt, Color32::WHITE)]);
    let rows = title_g.rows.len() as f32;
    let head_h = (lh * rows).max(18.0) + 21.0;
    let head = Rect::from_min_size(pos2(left + 1.0, top + 1.0), vec2(316.0, head_h.round()));
    let mid = head.min.y + (head_h - 1.0) * 0.5;
    let x = head.min.x + 14.0;
    let title_r = Rect::from_min_size(
        pos2(x, mid - lh * rows * 0.5),
        vec2(if rows > 1.0 { 265.5 } else { title_g.size().x }, lh * rows),
    );
    recorder.record("#ic-title", title_r);
    p.galley(pos2(x, title_r.min.y - 0.8), title_g, Color32::WHITE);
    if close_x(ui, &p, head, recorder) {
        actions.close_poi = true;
    }

    // ---- .ic-body ----
    let key = egui::Id::new("poi_card_h");
    let (last_id, last_h): (usize, f32) = ui.data(|d| d.get_temp(key)).unwrap_or((usize::MAX, 0.0));
    let body_top = head.max.y;
    let room = max_h - head.height() - 2.0;
    let body_h = if last_id == idx && last_h > 0.0 { last_h.min(room) } else { room };
    let body = Rect::from_min_size(pos2(head.min.x, body_top), vec2(316.0, body_h));
    ui.data_mut(|d| d.insert_temp(egui::Id::new("poi_card_bottom"), body.max.y));
    let off = win::scroll(ui, &format!("poi_{idx}"), body, if last_id == idx { last_h } else { 0.0 });
    let old_clip = ui.clip_rect();
    ui.set_clip_rect(body);
    let p = ui.painter().clone();
    let mut y = body_top + 11.0 - off;

    // .ic-cat-row
    {
        let bt = T(F::Bold, 10.5, 0.42);
        let dt = T(F::Semi, 11.0, 0.0);
        let badge = badge_label(item, i18n.cat_name(lang, &item.c, raw_cat), lang, i18n).to_uppercase();
        let reg = region_label(item, lang, i18n);
        let (mut bw, mut dw) = (31.0 + bt.width(&p, &badge), dt.width(&p, &reg));
        let over = bw + dw + 6.0 - 288.0;
        if over > 0.0 {
            let k = over / (bw + dw);
            bw -= bw * k;
            dw -= dw * k;
        }
        let bg = kit::para_galley(&p, bw - 31.0, 15.225, &[(badge.clone(), bt, Color32::WHITE)]);
        let dg = kit::para_galley(&p, dw, 15.95, &[(reg.to_owned(), dt, kit::sk(TEAL, super::gta::PINK))]);
        let (bh, dh) = (bg.rows.len() as f32 * 15.225, dg.rows.len() as f32 * 15.95);
        let h = bh.max(dh).max(26.0);
        let cy = y + h * 0.5;
        let row_key = filters.row_of(item).map_or(item.c.as_str(), |r| r.key.as_str());
        draw_item_pin(&p, ui_state, row_key, item, Rect::from_min_size(pos2(x, (cy - 13.0).round()), vec2(26.0, 26.0)));
        if bg.rows.len() == 1 {
            seg(&p, x + 31.0, cy, &badge, bt, Color32::WHITE);
        } else {
            p.galley(pos2(x + 31.0, cy - bh * 0.5 - 0.6), bg, Color32::WHITE);
        }
        if dg.rows.len() == 1 {
            seg_r(&p, x + 288.0, cy, &reg, dt, kit::sk(TEAL, super::gta::PINK));
        } else {
            p.galley(pos2(x + 288.0 - dw, cy - dh * 0.5 - 0.6), dg, Color32::WHITE);
        }
        y += h + 8.0;
    }

    // .ic-chain
    if let Some((pos, total, _, _, list)) = &nav {
        let r = rect(x, y, 288.0, 49.4);
        kit::fill(&p, r, 10, rgba(143, 184, 255, 0.09));
        kit::border(&p, r, 10, rgba(143, 184, 255, 0.28));
        let cy = y + 18.7;
        let step = format!("{} {pos} {} {total}", i18n.ui(lang, "ic_step_of"), i18n.ui(lang, "ic_of"));
        seg(&p, x + 12.0, cy, &step, T(F::Black, 12.0, 0.0), Color32::WHITE);
        let done = list.iter().filter(|&&i| found_ids.contains(&pois.items[i].id)).count();
        let word = if done == 1 { tr(lang, "hecho", "done") } else { tr(lang, "hechos", "done") };
        seg_r(&p, x + 276.0, cy, &format!("{done} {word}"), T(F::Sans, 11.0, 0.0), rgba(232, 224, 255, 0.7));
        let n = list.len().max(1) as f32;
        let sw = ((264.0 - 4.0 * (n - 1.0)) / n).max(1.0);
        for (i, &pi) in list.iter().enumerate() {
            let s = Rect::from_min_size(pos2(x + 12.0 + i as f32 * (sw + 4.0), (y + 34.3).round()), vec2(sw, 5.0));
            if pi == idx {
                p.rect_stroke(s, 3, egui::Stroke::new(1.5_f32, Color32::WHITE), egui::StrokeKind::Outside);
            }
            let ok = found_ids.contains(&pois.items[pi].id);
            kit::fill(&p, s, 2, if ok { Color32::from_rgb(73, 226, 168) } else { white(0.16) });
        }
        y += 57.4;
    }

    y = item_pills(&p, x, y, item, lang, i18n, true);

    // .ic-code-banner
    if let Some(code) = item.code.as_deref().filter(|c| !c.is_empty()) {
        let r = rect(x, y, 288.0, 59.0);
        kit::grad(&p, r, 6, &[Grad::Linear(90.0, &[(0.0, (16, 185, 129, 0.22)), (1.0, (52, 211, 153, 0.10))])]);
        kit::border(&p, r, 6, rgba(52, 211, 153, 0.58));
        seg(&p, x + 12.0, y + 15.6, &i18n.ui(lang, "ic_code_lbl").to_uppercase(), T(F::Black, 9.5, 0.95), Color32::from_rgb(134, 239, 172));
        kit::txl(&p, x + 12.0, y + 37.5, code, T(F::MonoB, 18.0, 2.52), Color32::WHITE);
        let copied = ui_state.copied_poi_id.as_deref() == Some(&item.id);
        let s = if copied { format!("✓ {}", i18n.ui(lang, "ic_copied")) } else { i18n.ui(lang, "ic_copy").to_owned() };
        let t = T(F::ArialBlk, 11.0, 0.0);
        let w = (t.width(&p, &s) + 22.0).round();
        let b = rect(x + 276.0 - w, r.center().y - 13.5, w, 27.0);
        recorder.record("#ic-copy-code", b);
        let resp = win::click(ui, b);
        kit::fill(&p, b, 5, rgba(16, 185, 129, if resp.hovered() { 0.45 } else { 0.25 }));
        kit::border(&p, b, 5, rgba(52, 211, 153, 0.55));
        kit::txc(&p, b, &s, t, if resp.hovered() { Color32::WHITE } else { Color32::from_rgb(209, 250, 229) });
        if resp.clicked() {
            ctx.copy_text(code.to_owned());
            ui_state.copied_poi_id = Some(item.id.clone());
            let m = format!("{} {code} {}", tr(lang, "Clave", "Code"), tr(lang, "copiada", "copied"));
            ui_state.toast = Some((m, false, std::time::Instant::now() + std::time::Duration::from_millis(2600)));
        }
        y += 60.9;
    }

    // .ic-desc
    let mut gap: f32 = 0.0;
    let desc = i18n.poi(lang, &item.d);
    if !desc.is_empty() {
        let r = kit::para(&p, pos2(x, y - 1.0), 288.0, 18.85, &[(desc.to_owned(), T(F::Sans, 13.0, 0.04), rgba(240, 242, 255, 0.9))]);
        y += 18.85 * (r.height() / 18.85).round();
        gap = 9.0;
    }

    // .ic-gtavi-rows
    if item.tier.is_some() || !item.inc.is_empty() {
        y += gap.max(2.0);
        line(&p, x, y, 0.14);
        y += 8.0;
        let lt = T(F::Bold, 11.0, 0.88);
        let lc = rgba(215, 222, 245, 0.78);
        if let Some(tier) = &item.tier {
            seg(&p, x, y + 8.0, i18n.ui(lang, "ic_inventory"), lt, lc);
            seg_r(&p, x + 288.0, y + 8.0, &i18n.poi(lang, tier).to_uppercase(), T(F::Black, 11.0, 0.66), Color32::WHITE);
            y += 15.95;
        }
        if !item.inc.is_empty() {
            if item.tier.is_some() {
                line(&p, x, y + 6.0, 0.10);
                y += 13.0;
            }
            seg(&p, x, y + 8.5, i18n.ui(lang, "ic_includes"), lt, lc);
            let mut ix = x + 288.0 - (item.inc.len() as f32 * 23.0 - 6.0);
            for f in &item.inc {
                let r = Rect::from_min_size(pos2(ix, (y + 0.3).round()), vec2(17.0, 17.0));
                kit::white_png(&p, &datos_dir.join("icons").join(f), r);
                ix += 23.0;
            }
            y += 17.0;
        }
        gap = 10.0;
    }

    // .ic-how
    let hint = i18n.poi(lang, &item.h);
    let how = if hint.is_empty() { i18n.poi(lang, raw_guide) } else { hint };
    if !how.is_empty() {
        y += gap;
        let local = cat.is_some_and(|c| c.group == "locales");
        let label = if missable {
            format!("{} ({})", i18n.ui(lang, "ic_how_missable"), i18n.poi(lang, item.ch.as_deref().unwrap_or("")))
        } else if matches!(item.c.as_str(), "veh_raros" | "armas_unicas" | "cajas_fuertes" | "pistas") {
            tr(lang, "Cómo conseguirlo", "How to get it").to_owned()
        } else {
            i18n.ui(lang, if local { "ic_how_here" } else { "ic_how_do" }).to_owned()
        };
        let (bg, bar, lc, tc) = if missable {
            (rgba(255, 107, 129, 0.13), Color32::from_rgb(255, 107, 129), Color32::from_rgb(255, 143, 163), Color32::from_rgb(255, 228, 232))
        } else {
            (rgba(73, 209, 160, 0.10), TEAL, TEAL, Color32::from_rgb(226, 250, 240))
        };
        let sk = egui::Id::new(("spoiler", idx));
        let hidden = item.spo != 0 && !is_found && !ui.data(|d| d.get_temp::<bool>(sk)).unwrap_or(false);
        let g = kit::para_galley(&p, 265.0, 17.4, &[(how.to_owned(), T(F::Sans, 12.0, 0.0), tc)]);
        let inner = if hidden { 32.0 } else { 17.4 * g.rows.len() as f32 };
        let r = rect(x, y, 288.0, 33.5 + inner);
        kit::fill(&p, r, 4, bg);
        kit::fill(&p, Rect::from_min_size(r.min, vec2(3.0, r.height())), CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, bar);
        seg(&p, x + 13.0, y + 15.2, &label.to_uppercase(), T(F::Black, 10.0, 1.0), lc);
        if hidden {
            let b = rect(x + 13.0, y + 29.5, 265.0, 28.0);
            if ibtn(ui, &p, b, tr(lang, "Mostrar (tiene spoilers)", "Show (has spoilers)"), S::Plain) {
                ui.data_mut(|d| d.insert_temp(sk, true));
            }
        } else {
            p.galley(pos2(x + 13.0, y + 25.2), g, tc);
        }
        y += 33.5 + inner;
        gap = 10.0;
    }

    // .ic-actions
    y += gap.max(8.0);
    {
        let here = waypoint.is_some_and(|w| (w.x - item.x).hypot(w.y - item.y) < 18.0);
        let a = format!("✓ {}", i18n.ui(lang, if is_found { "ic_found" } else { "ic_mark_found" }));
        let b = if here {
            tr(lang, "✕ Quitar destino", "✕ Clear waypoint").to_owned()
        } else {
            format!("⌖ {}", i18n.ui(lang, "ic_set_wp"))
        };
        let (wa, wb) = ((BTN.width(&p, &a) + 22.0).max(96.0), (BTN.width(&p, &b) + 22.0).max(96.0));
        let w1 = (wa + (282.0 - wa - wb) * 0.5).round() + if is_found { 0.0 } else { 1.0 };
        let r1 = rect(x, y, w1, 31.0);
        let r2 = Rect::from_min_max(pos2(r1.max.x + 6.0, r1.min.y), pos2(x + 288.0, r1.max.y));
        let r3 = rect(x, y + 37.0, 288.0, 28.0);
        recorder.record("#ic-toggle-found", r1);
        recorder.record("#ic-set-wp", r2);
        recorder.record("#ic-zoom-3d", r3);
        if ibtn(ui, &p, r1, &a, if is_found { S::Found } else { S::Primary }) {
            actions.toggle_found_poi = Some(idx);
        }
        if ibtn(ui, &p, r2, &b, if here { S::WpOn } else { S::Wp }) {
            if here { actions.clear_waypoint = true } else { actions.set_waypoint = Some((item.x, item.y)) }
        }
        if ibtn(ui, &p, r3, i18n.ui(lang, "ic_view_3d"), S::Plain) {
            actions.fly_to_poi = Some(idx);
        }
        y += 65.0;
    }

    // .ic-portal-nav
    if let Some((_, _, prev, next, _)) = &nav {
        y += 8.0;
        line(&p, x, y, 0.10);
        y += 9.0;
        let n = prev.is_some() as usize + next.is_some() as usize;
        let w = if n == 2 { 141.0 } else { 288.0 };
        let word = i18n.ui(lang, "ic_step_of");
        let mut bx = x;
        for (target, id, back) in [(prev, "#ic-prev-step", true), (next, "#ic-next-step", false)] {
            let Some(t) = *target else { continue };
            let s = pois.items[t].step.unwrap_or(1);
            let label = if back { format!("← {word} {s}") } else { format!("{word} {s} →") };
            let r = rect(bx, y, w, 28.0);
            recorder.record(id, r);
            if ibtn(ui, &p, r, &label, if back { S::Plain } else { S::Primary }) {
                actions.select_poi = Some(t);
                actions.fly_to_poi = Some(t);
            }
            bx += w + 6.0;
        }
        y += 28.0;
    }

    // .ic-user-box
    y += 9.0;
    line(&p, x, y, 0.12);
    y += 10.0;
    let mine = photo_cache.has_user_photo(&item.id);
    let off_key = egui::Id::new(("photo_official", idx));
    let official = item.img.is_some() && (!mine || ui.data(|d| d.get_temp::<bool>(off_key)).unwrap_or(false));
    {
        let s = i18n.ui(lang, if item.img.is_some() { "ic_ref_user_title" } else { "ic_photo_note_title" });
        seg(&p, x, y + 9.5, &s.to_uppercase(), LBL, rgba(205, 214, 245, 0.72));
        let b = if mine {
            tr(lang, "↻ Cambiar captura", "↻ Change photo")
        } else if item.img.is_some() {
            tr(lang, "+ Mi captura", "+ My photo")
        } else {
            i18n.ui(lang, "ic_attach")
        };
        let w = (T(F::ArialB, 10.0, 0.0).width(&p, b) + 16.0).round();
        let r = rect(x + 288.0 - w, y, w, 19.0);
        recorder.record("#ic-add-photo", r);
        if photo_btn(ui, &p, r, b) {
            actions.attach_poi_photo = Some(item.id.clone());
        }
        y += 26.0;
    }

    // .ic-photo-zone
    let image = if official { item.img.clone() } else if mine { Some(crate::photos::user_photo_key(&item.id)) } else { None };
    if official && card3d::is_card(item) {
        let zone = rect(x, y, 288.0, 268.0);
        recorder.record("#ic-photo-zone", zone);
        recorder.record("#ic-photo-preview", zone.shrink(1.0));
        kit::fill(&p, zone, 5, Color32::from_rgb(18, 16, 31));
        kit::border(&p, zone, 5, white(0.18));
        if card3d::show(ui, &p, ui_state, on_photo_ready, idx, item, is_found, zone, 244.0, card3d::Slot::Map) {
            ui_state.card_big = Some(idx);
        }
        if mine {
            let b = rect(zone.min.x + 7.0, zone.min.y + 7.0, 74.0, 19.0);
            if photo_btn(ui, &p, b, tr(lang, "Mi captura", "My photo")) {
                ui.data_mut(|d| d.insert_temp(off_key, false));
            }
        }
        y += 277.0;
    } else if let Some(img) = image {
        let is_card = official && img.starts_with("cartas/");
        let cb = on_photo_ready.clone();
        let status = photo_cache.get_or_request(&img, move || cb());
        let mut h = if is_card { 202.0 } else { 143.0 };
        if let PhotoStatus::Ready(_, sz) = &status {
            h = 286.0 * sz[1].max(1) as f32 / sz[0].max(1) as f32;
            if !is_card {
                h = h.min(168.0);
            }
        }
        let zone = rect(x, y, 288.0, h + 2.0);
        let r = zone.shrink(1.0);
        recorder.record("#ic-photo-zone", zone);
        recorder.record("#ic-photo-preview", r);
        kit::fill(&p, zone, 5, if is_card { Color32::from_rgb(18, 16, 31) } else { Color32::from_rgb(20, 18, 36) });
        let resp = ui.allocate_rect(r, Sense::click()).on_hover_cursor(egui::CursorIcon::ZoomIn);
        match status {
            PhotoStatus::Ready(tex, sz) => {
                let a = sz[0].max(1) as f32 / sz[1].max(1) as f32;
                let b = r.width() / r.height();
                // object-fit: cover
                let (mx, my) = if a > b { ((1.0 - b / a) * 0.5, 0.0) } else { (0.0, (1.0 - a / b) * 0.5) };
                let uv = Rect::from_min_max(pos2(mx, my), pos2(1.0 - mx, 1.0 - my));
                kit::image_rect(&p, r, 4, tex.id(), uv, Color32::WHITE);
                if resp.clicked() {
                    ui_state.lightbox_photo = Some(img.clone());
                }
            }
            PhotoStatus::Loading => {
                kit::txc(&p, r, tr(lang, "Cargando foto...", "Loading photo..."), T(F::Sans, 11.0, 0.0), white(0.5));
            }
            PhotoStatus::Missing => {}
        }
        kit::border(&p, zone, 5, white(0.18));
        if !is_card {
            let s = if !official {
                tr(lang, "Mi captura in-game", "My in-game screenshot")
            } else if img.starts_with("mod_") {
                tr(lang, "Así se ve en el juego", "What it looks like in game")
            } else if img.starts_with("web_") {
                tr(lang, "Foto de una guía", "Photo from a guide")
            } else {
                tr(lang, "Referencia del juego", "In-game reference")
            };
            let t = T(F::Black, 9.5, 0.38);
            // En las de guías va arriba: abajo suele estar la firma del autor
            let ty = if official && img.starts_with("web_") { r.min.y + 6.0 } else { r.max.y - 25.8 };
            let tag = rect(r.min.x + 6.0, ty, t.width(&p, s) + 16.0, 19.8);
            kit::fill(&p, tag, 3, rgba(12, 10, 26, 0.84));
            let (br, fg) = if official {
                (rgba(73, 209, 160, 0.55), Color32::from_rgb(156, 245, 213))
            } else {
                (white(0.2), Color32::from_rgb(219, 234, 254))
            };
            kit::border(&p, tag, 3, br);
            kit::txc(&p, tag, s, t, fg);
        }
        if mine && item.img.is_some() {
            let t = T(F::ArialBlk, 9.5, 0.0);
            let mut tx = r.min.x + 6.0;
            for (s, on) in [(tr(lang, "Mi captura", "My photo"), !official), (tr(lang, "Referencia", "Reference"), official)] {
                let b = rect(tx, r.min.y + 6.0, t.width(&p, s) + 16.0, 19.0);
                let hit = win::click(ui, b);
                kit::fill(&p, b, 3, if on { rgba(240, 90, 148, 0.88) } else { rgba(12, 10, 26, 0.82) });
                kit::border(&p, b, 3, if on { Color32::from_rgb(255, 157, 195) } else { white(0.22) });
                kit::txc(&p, b, s, t, if on { Color32::WHITE } else { rgba(230, 236, 255, 0.82) });
                if hit.clicked() && !on {
                    ui.data_mut(|d| d.insert_temp(off_key, !official));
                }
                tx = b.max.x + 3.0;
            }
        }
        if !official && photo_btn(ui, &p, rect(r.max.x - 34.0, r.min.y + 6.0, 28.0, 20.0), "") {
            actions.delete_poi_photo = Some(item.id.clone());
        }
        y += h + 9.0;
    } else {
        let c = rgba(210, 218, 246, 0.72);
        let hint = tr(
            lang,
            "Adjuntá una captura o pegala con **Ctrl+V** para recordar qué buscar acá.",
            "Attach a screenshot or paste with **Ctrl+V** to remember what to look for here.",
        );
        let g = kit::para_galley(&p, 266.0, 14.3, &kit::rich(hint, (T(F::Sans, 11.0, 0.0), c), (T(F::Bold, 11.0, 0.0), c)));
        let h = 18.0 + 14.3 * g.rows.len() as f32;
        let r = rect(x, y, 288.0, h);
        recorder.record("#ic-photo-zone", r);
        kit::fill(&p, r, 5, white(0.035));
        kit::dashed(&p, r, 5.0, white(0.22));
        p.galley(pos2(x + 11.0, y + 9.3), g, c);
        y += h + 7.0;
    }

    // .ic-note-input
    {
        let nt = T(F::Sans, 11.5, 0.0);
        let note = ui_state.poi_notes_draft.entry(item.id.clone()).or_default();
        let lines = kit::para_galley(&p, 270.0, 15.3, &[(note.clone(), nt, Color32::WHITE)]).rows.len() as f32;
        let h = (14.0 + 15.3 * lines).clamp(44.0, 100.0);
        let r = rect(x, y, 288.0, h);
        recorder.record("#ic-note-input", r);
        kit::fill(&p, r, 4, white(0.05));
        let inner = Rect::from_min_max(r.min + vec2(9.0, 7.0), r.max - vec2(9.0, 5.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        child.set_clip_rect(inner.expand(2.0).intersect(body));
        let hint = egui::RichText::new(i18n.ui(lang, "ic_note_hint")).font(nt.0.id(nt.1)).color(rgba(200, 210, 240, 0.42));
        let resp = child.add(
            TextEdit::multiline(note)
                .frame(false)
                .margin(egui::Margin::ZERO)
                .hint_text(hint)
                .desired_width(270.0)
                .desired_rows(2)
                .text_color(Color32::from_rgb(238, 242, 255))
                .font(nt.0.id(nt.1)),
        );
        kit::border(&p, r, 4, if resp.has_focus() { TEAL } else { white(0.14) });
        if resp.changed() {
            actions.note_changed = Some((item.id.clone(), note.clone()));
        }
        y += h + 9.0;
    }

    // .ic-meta
    {
        line(&p, x, y, 0.08);
        let t = T(F::Semi, 11.0, 0.1);
        let c = rgba(190, 202, 235, 0.72);
        let (tx, ty) = live_pos.unwrap_or((camera.target.x, -camera.target.z));
        let m = (item.x - tx).hypot(item.y - ty);
        let dist = if m >= 1000.0 { format!("{:.2} km", m / 1000.0) } else { format!("{m:.0} m") };
        let cy = y + 16.0;
        let a = seg(&p, x, cy, &format!("X: {} · Y: {} · Z: {}", js_round(item.x), js_round(item.y), js_round(item.z)), t, c);
        let b = seg_r(&p, x + 288.0, cy, &dist, t, c);
        for (id, r) in [("#ic-coords-txt", a), ("#ic-dist-txt", b)] {
            recorder.record(id, Rect::from_min_size(pos2(r.min.x, cy - 8.0), vec2(r.width(), 15.95)));
        }
        y += 23.9 + 11.0;
    }

    // Fondo, ahora que se sabe el alto
    let content = y + off - body_top;
    ui.set_clip_rect(old_clip);
    if last_id != idx || (last_h - content).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(key, (idx, content)));
        ctx.request_repaint();
    }
    let h = content.min(room);
    recorder.record("#ic-body", Rect::from_min_size(body.min, vec2(316.0, h)));
    let all = Rect::from_min_max(pos2(left, top), pos2(left + 318.0, (body_top + h + 1.0).round()));
    recorder.record("#info-card", all);
    let p = ui.painter().clone();
    shell(&p, &slot, all, head);
    ui.allocate_rect(all, Sense::hover());
}
