//! POI detail card & Location Info card (`#info-card`).
//! - Portrait: bottom sheet `8, h-419, w-16, 411` matching `07`..`10` reference layouts with down-swipe close.
//! - Landscape: right-docked panel (Part B.7) so it NEVER overlaps the top search bar!
//! - Supports 3D collectible cards, official + private user photos, personal notes via Android IME,
//!   copyable codes, inventory/includes icons, spoiler-protected hints, and Portal/Mystery step navigation.

use super::card3d;
use super::drawer::draw_pin_icon;
use super::kit::{self, F, Grad, T, rgba, white};
use super::layout_record::LayoutRecorder;
use super::markers::WaypointState;
use super::{ActiveModal, ImeTarget, MobileUiState, UiActions};
use crate::assets::AssetStore;
use crate::chains::ChainIndex;
use crate::i18n::{I18n, Lang, tr};
use crate::icons::IconAtlas;
use crate::menu::{self, FilterState};
use crate::photos_mobile::{MobilePhotoCache, PhotoStatus};
use crate::pois::PoiDatabase;
use crate::scroll::show_vertical_clipped;
use egui::{Color32, CornerRadius, Order, Rect, Sense, Stroke, pos2, vec2};
use std::collections::{HashMap, HashSet};

#[allow(clippy::too_many_arguments)]
pub fn show_info_card(
    ctx: &egui::Context,
    ui_state: &mut MobileUiState,
    pois: &PoiDatabase,
    filters: &FilterState,
    chains: &ChainIndex,
    atlas: &IconAtlas,
    atlas_tex: Option<egui::TextureId>,
    assets: &AssetStore,
    found_ids: &HashSet<String>,
    notes: &HashMap<String, String>,
    waypoint: Option<&WaypointState>,
    photos: &mut MobilePhotoCache,
    i18n: &I18n,
    safe: Rect,
    topbar_h: f32,
    ime_h_dp: f32,
    now_s: f64,
    sheet_drag_dp: f32,
    rec: &mut LayoutRecorder,
    actions: &mut UiActions,
    wake_photo: impl Fn() + Send + Sync + Clone + 'static,
) {
    let has_poi = ui_state.selected_poi.is_some();
    let has_loc = ui_state.location_info.is_some();
    let anim = ui_state.sheet_anim;
    if (!has_poi && !has_loc) || anim <= 0.005 {
        return;
    }

    let screen = ctx.screen_rect();
    let tablet = super::is_tablet(screen.size());
    // On a tablet it always goes on the right, as tall as its content
    let landscape = safe.width() >= safe.height() || tablet;
    let lang = ui_state.lang;

    // Portrait: exact reference `8, h-419, w-16, 411` (shifted by safe area + keyboard when editing note).
    // Landscape: docked right panel so it never covers search bar (Part B.7).
    let base_r = if landscape {
        let cw = (safe.width() * 0.40).clamp(300.0, if tablet { 400.0 } else { 380.0 });
        let top = safe.min.y + topbar_h + 8.0;
        let bot = (safe.max.y - 8.0 - ime_h_dp).max(top + 180.0);
        // A plain location has two lines and two buttons: no need for the full height
        let bot = if !has_poi {
            bot.min(top + 168.0)
        } else if tablet && ui_state.sheet_need > 0.0 {
            bot.min(top + 43.0 + ui_state.sheet_need)
        } else {
            bot
        };
        Rect::from_min_max(
            pos2((safe.max.x - 8.0 - cw).round(), top.round()),
            pos2((safe.max.x - 8.0).round(), bot.round()),
        )
    } else {
        let cw = safe.width() - 16.0;
        let ch = if has_poi {
            411.0_f32.min(safe.height() - topbar_h - 24.0)
        } else {
            168.0
        };
        let bot = (safe.max.y - 8.0 - ime_h_dp).max(safe.min.y + ch + 16.0);
        Rect::from_min_size(pos2((safe.min.x + 8.0).round(), (bot - ch).round()), vec2(cw, ch))
    };

    let slide_offset = if landscape {
        vec2((1.0 - anim) * (base_r.width() + 24.0), sheet_drag_dp.max(0.0))
    } else {
        vec2(0.0, (1.0 - anim) * (base_r.height() + 24.0) + sheet_drag_dp.max(0.0))
    };
    let card_r = base_r.translate(slide_offset);

    ui_state.hit_rects.sheet = Some(card_r);
    ui_state.hit_rects.sheet_height_dp = card_r.height();
    ui_state.hit_rects.sheet_handle = Some(Rect::from_min_size(card_r.min, vec2(card_r.width(), 44.0)));
    ui_state.hit_rects.sheet_scroll_at_top = ui_state.sheet_scroll.is_at_top();

    // Labels created after the card (coming back from a page) must not cover it
    ctx.move_to_top(egui::LayerId::new(Order::Middle, egui::Id::new("mobile_info_card")));
    egui::Area::new(egui::Id::new("mobile_info_card"))
        .fixed_pos(card_r.min)
        .order(Order::Middle)
        .constrain(false)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            if kit::skin() {
                kit::skin_window(&p, card_r);
            } else {
                kit::shadow(&p, card_r, 14, 12, 34, rgba(0, 0, 0, 0.56));
                kit::fill(&p, card_r, 14, rgba(13, 11, 28, 0.96));
                kit::border(&p, card_r, 14, white(0.16));
            }
            rec.record("#info-card", card_r);

            // ---- Location Info Card (tap on empty map) ----
            if let (None, Some(loc)) = (ui_state.selected_poi, ui_state.location_info.clone()) {
                let head_r = Rect::from_min_size(pos2(card_r.min.x + 1.0, card_r.min.y + 1.0), vec2(card_r.width() - 2.0, 41.0));
                kit::fill(&p, head_r, CornerRadius { nw: 13, ne: 13, se: 0, sw: 0 }, white(0.06));
                let title = if loc.neighborhood.is_empty() { "Leonida" } else { &loc.neighborhood };
                kit::txl(&p, card_r.min.x + 14.0, head_r.center().y, &title.to_uppercase(), T(F::M800, 13.5, 0.55), Color32::WHITE);
                let close_r = Rect::from_min_size(pos2(card_r.max.x - 29.0, card_r.min.y + 15.0), vec2(15.0, 18.0));
                kit::symbol(&p, close_r.center(), "×", T(F::M600, 18.0, 0.0), Color32::from_rgb(170, 170, 170));
                if ui.allocate_rect(kit::touch_rect(close_r), Sense::click()).clicked() {
                    actions.close_sheet = true;
                }

                let mut y = head_r.max.y + 12.0;
                kit::txl(&p, card_r.min.x + 14.0, y + 7.0, i18n.ui(lang, "loc_subtitle"), T(F::M800, 10.0, 0.5), kit::ACCENT_TEAL);
                y += 20.0;
                let xy_txt = format!("X: {} · Y: {}", loc.x.round() as i32, loc.y.round() as i32);
                kit::txl(&p, card_r.min.x + 14.0, y + 8.0, &xy_txt, T(F::M600, 12.0, 0.0), white(0.88));
                if let Some(st) = &loc.street {
                    let st_txt = format!("{} {st}", i18n.ui(lang, "loc_street"));
                    kit::txr(&p, card_r.max.x - 14.0, y + 8.0, &st_txt, T(F::M700, 11.5, 0.0), Color32::from_rgb(156, 245, 213));
                }
                y += 30.0;

                let gap = 8.0;
                let bw = (card_r.width() - 28.0 - gap) * 0.5;
                let mk_r = Rect::from_min_size(pos2(card_r.min.x + 14.0, y), vec2(bw, 38.0));
                kit::fill(&p, mk_r, 6, rgba(240, 90, 148, 0.24));
                kit::border(&p, mk_r, 6, kit::ACCENT_PINK);
                kit::txc(&p, mk_r, i18n.ui(lang, "loc_add_marker"), T(F::M700, 12.0, 0.0), Color32::WHITE);
                if ui.allocate_rect(kit::touch_rect(mk_r), Sense::click()).clicked() {
                    actions.open_marker_editor_at = Some((loc.x, loc.y));
                }

                let is_wp = waypoint.is_some_and(|w| (w.x - loc.x).hypot(w.y - loc.y) < 18.0);
                let wp_r = Rect::from_min_size(pos2(mk_r.max.x + gap, y), vec2(bw, 38.0));
                kit::fill(&p, wp_r, 6, rgba(180, 92, 255, 0.24));
                kit::border(&p, wp_r, 6, Color32::from_rgb(192, 132, 252));
                kit::txc(
                    &p,
                    wp_r,
                    i18n.ui(lang, if is_wp { "loc_clear_wp" } else { "loc_set_wp" }),
                    T(F::M700, 12.0, 0.0),
                    Color32::WHITE,
                );
                if ui.allocate_rect(kit::touch_rect(wp_r), Sense::click()).clicked() {
                    if is_wp {
                        actions.clear_waypoint = true;
                    } else {
                        actions.set_waypoint = Some((loc.x, loc.y, title.to_string()));
                    }
                }
                return;
            }

            // ---- POI Card ----
            let Some(poi_idx) = ui_state.selected_poi else {
                return;
            };
            let Some(item) = pois.items.get(poi_idx) else {
                return;
            };
            let cat = pois.cat_index.get(&item.c).and_then(|&ci| pois.categories.get(ci));
            let is_found = found_ids.contains(&item.id);

            // Header (.ic-head: 41dp)
            let head_r = Rect::from_min_size(pos2(card_r.min.x + 1.0, card_r.min.y + 1.0), vec2(card_r.width() - 2.0, 41.0));
            kit::fill(&p, head_r, CornerRadius { nw: 13, ne: 13, se: 0, sw: 0 }, white(0.06));
            p.line_segment(
                [pos2(head_r.min.x, head_r.max.y), pos2(head_r.max.x, head_r.max.y)],
                Stroke::new(1.0, white(0.09)),
            );
            if !landscape {
                kit::grab_handle(&p, card_r);
            }
            let title_str = i18n.poi(lang, &item.n);
            let title_up = title_str.to_uppercase();
            let t_title = T(F::M800, 13.5, 0.55);
            let title_r = kit::txl(
                &p,
                card_r.min.x + 14.0,
                head_r.center().y,
                &t_title.fit(&p, &title_up, card_r.width() - 56.0),
                t_title,
                Color32::WHITE,
            );
            rec.record("#ic-title", title_r);

            let close_r = Rect::from_min_size(pos2(card_r.max.x - 29.0, card_r.min.y + 15.0), vec2(15.0, 18.0));
            rec.record("#ic-close", close_r);
            kit::symbol(&p, close_r.center(), "×", T(F::M600, 18.0, 0.0), Color32::from_rgb(170, 170, 170));
            if ui.allocate_rect(kit::touch_rect(close_r), Sense::click()).clicked() {
                actions.close_sheet = true;
            }

            // Scrollable body (#ic-body)
            let body_vp = Rect::from_min_max(
                pos2(card_r.min.x + 1.0, head_r.max.y),
                pos2(card_r.max.x - 1.0, card_r.max.y - 1.0),
            );
            rec.record("#ic-body", body_vp);

            let allow_scroll = sheet_drag_dp.abs() < 2.0 && !ui_state.card_pose.grab;
            let poi_id = item.id.clone();
            let mut need = 0.0;

            show_vertical_clipped(
                ui,
                "poi_card_scroll",
                body_vp,
                &mut ui_state.sheet_scroll,
                now_s,
                allow_scroll,
                |cui, dragged| {
                    let cp = cui.painter().clone();
                    let left = body_vp.min.x + 13.0;
                    let w = body_vp.width() - 26.0;
                    let mut y = cui.min_rect().min.y + 9.0;

                    // 1) Category badge + District row
                    let pin_r = Rect::from_min_size(pos2(left, y), vec2(26.0, 26.0));
                    let shape = filters.shape_of(item);
                    let icon_name = filters.icon_of(item, cat);
                    let rgb = menu::pin_fill_rgb_for_item(item, cat.map(|c| c.color.as_str()));
                    draw_pin_icon(&cp, atlas, atlas_tex, icon_name, shape, rgb, pin_r, 1.0);

                    let cat_lbl = if let Some(sub) = item.sub.as_deref().filter(|s| !s.is_empty()) {
                        i18n.poi(lang, sub)
                    } else if let Some(c) = cat {
                        i18n.cat_name(lang, &c.id, &c.name)
                    } else {
                        item.c.as_str()
                    };
                    let dist_str = i18n.poi(lang, &item.r);
                    let dist_t = T(F::M600, 11.0, 0.0);
                    let dist_w = if dist_str.is_empty() { 0.0 } else { dist_t.width(&cp, dist_str).min(w * 0.42) + 8.0 };
                    let cat_up = cat_lbl.to_uppercase();
                    let badge_t = T(F::M700, 10.5, 0.2);
                    kit::txl(
                        &cp,
                        pin_r.max.x + 8.0,
                        pin_r.center().y,
                        &badge_t.fit(&cp, &cat_up, (w - 34.0 - dist_w).max(40.0)),
                        badge_t,
                        Color32::WHITE,
                    );
                    if !dist_str.is_empty() {
                        kit::txr(
                            &cp,
                            left + w,
                            pin_r.center().y,
                            &dist_t.fit(&cp, dist_str, dist_w),
                            dist_t,
                            kit::ACCENT_TEAL,
                        );
                    }
                    y += 34.0;

                    // 2) Step chain progress (.ic-chain) if applicable
                    let step_nav = chains.step_nav(pois, poi_idx);
                    if let Some((pos, total, _, _, list)) = step_nav {
                        let done_cnt = list.iter().filter(|&&i| found_ids.contains(&pois.items[i].id)).count();
                        let cr = Rect::from_min_size(pos2(left, y), vec2(w, 49.0));
                        kit::fill(&cp, cr, 10, rgba(143, 184, 255, 0.09));
                        kit::border(&cp, cr, 10, rgba(143, 184, 255, 0.28));
                        let step_lbl = format!("{} {pos} {} {total}", i18n.ui(lang, "ic_step_of"), i18n.ui(lang, "ic_of"));
                        kit::txl(&cp, cr.min.x + 12.0, cr.min.y + 18.0, &step_lbl, T(F::M800, 12.0, 0.0), Color32::WHITE);
                        let done_lbl = format!("{done_cnt} {}", i18n.ui(lang, "ic_done"));
                        kit::txr(&cp, cr.max.x - 12.0, cr.min.y + 18.0, &done_lbl, T(F::M600, 11.0, 0.0), rgba(232, 224, 255, 0.70));

                        let seg_gap = 4.0;
                        let bar_w = cr.width() - 24.0;
                        let seg_w = ((bar_w - seg_gap * (total.saturating_sub(1)) as f32) / total.max(1) as f32).max(4.0);
                        for (si, &s_idx) in list.iter().enumerate() {
                            let sx = cr.min.x + 12.0 + si as f32 * (seg_w + seg_gap);
                            let sr = Rect::from_min_size(pos2(sx, cr.min.y + 34.0), vec2(seg_w, 5.0));
                            let s_done = found_ids.contains(&pois.items[s_idx].id);
                            let s_cur = s_idx == poi_idx;
                            let col = if s_done {
                                kit::ACCENT_TEAL
                            } else {
                                white(0.16)
                            };
                            kit::fill(&cp, sr, 3, col);
                            if s_cur {
                                kit::border(&cp, sr.expand(1.0), 4, white(0.85));
                            }
                        }
                        y = cr.max.y + 12.0;
                    }

                    // 3) 3D Collectible Card OR Official/User Photo + Note box
                    if card3d::is_card(item) {
                        let zone = Rect::from_min_size(pos2(left, y), vec2(w, 214.0));
                        kit::fill(&cp, zone, 10, rgba(255, 255, 255, 0.03));
                        kit::border(&cp, zone, 10, white(0.10));
                        let (clicked, anim_card) = card3d::show_card_3d(
                            cui,
                            &cp,
                            &mut ui_state.card_pose,
                            photos,
                            poi_idx,
                            item,
                            is_found,
                            // Leaves the bottom strip free for the hint
                            Rect::from_min_max(zone.min, zone.max - vec2(0.0, 18.0)),
                            178.0,
                            false,
                            "card_sheet",
                            wake_photo.clone(),
                        );
                        if anim_card {
                            actions.request_redraw = true;
                        }
                        if clicked && !dragged {
                            ui_state.active_modal = ActiveModal::BigCard3D(poi_idx);
                        }
                        let hint = tr(lang, "Arrastrá para girar · Tocá para agrandar", "Drag to spin · Tap to zoom");
                        kit::txc(&cp, Rect::from_min_size(pos2(left, zone.max.y - 18.0), vec2(w, 16.0)), hint, T(F::M600, 10.0, 0.0), white(0.55));
                        y = zone.max.y + 12.0;
                    } else if step_nav.is_none() || item.img.is_some() || photos.has_user_photo(&poi_id) {
                        let has_user = photos.has_user_photo(&poi_id);
                        let has_official = item.img.as_deref().is_some_and(|s| !s.is_empty());
                        let box_top = y;
                        let head_txt = i18n.ui(lang, if has_official || has_user { "ic_ref_user_title" } else { "ic_photo_note_title" });
                        kit::txl(&cp, left, y + 10.0, head_txt, T(F::M800, 10.0, 0.3), rgba(205, 214, 245, 0.72));

                        // "+ Mi captura" / "Adjuntar" / "Cambiar" button
                        let add_lbl = i18n.ui(lang, if has_user { "ic_change" } else if has_official { "ic_add_capture" } else { "ic_attach" });
                        let add_t = T(F::M700, 10.0, 0.0);
                        let add_w = (add_t.width(&cp, add_lbl) + 16.0).max(57.0);
                        let add_r = Rect::from_min_size(pos2(left + w - add_w, y), vec2(add_w, 20.0));
                        rec.record("#ic-add-photo", add_r);
                        kit::fill(&cp, add_r, 3, rgba(12, 10, 26, 0.84));
                        kit::border(&cp, add_r, 3, white(0.22));
                        kit::txc(&cp, add_r, add_lbl, add_t, Color32::WHITE);
                        if !dragged && cui.allocate_rect(kit::touch_rect(add_r).intersect(body_vp), Sense::click()).clicked() {
                            actions.pick_user_photo_for_poi = Some(poi_id.clone());
                        }
                        if has_user {
                            let del_lbl = i18n.ui(lang, "ic_delete");
                            let del_w = (add_t.width(&cp, del_lbl) + 14.0).max(46.0);
                            let del_r = Rect::from_min_size(pos2(add_r.min.x - 6.0 - del_w, y), vec2(del_w, 20.0));
                            kit::fill(&cp, del_r, 3, rgba(251, 113, 133, 0.16));
                            kit::border(&cp, del_r, 3, rgba(251, 113, 133, 0.45));
                            kit::txc(&cp, del_r, del_lbl, add_t, Color32::from_rgb(255, 164, 180));
                            if !dragged && cui.allocate_rect(kit::touch_rect(del_r).intersect(body_vp), Sense::click()).clicked() {
                                actions.delete_user_photo_for_poi = Some(poi_id.clone());
                            }
                        }
                        y += 26.0;

                        // Photo preview or attach prompt (#ic-photo-zone)
                        if has_user || has_official {
                            let pz_r = Rect::from_min_size(pos2(left, y), vec2(w, 140.0));
                            rec.record("#ic-photo-zone", pz_r);
                            kit::fill(&cp, pz_r, 5, Color32::from_rgb(20, 18, 36));
                            kit::border(&cp, pz_r, 5, white(0.18));

                            let wk = wake_photo.clone();
                            let status = if has_user {
                                photos.get_or_request_user(&poi_id, move || wk())
                            } else if let Some(rel) = item.img.as_deref() {
                                photos.get_or_request(rel, move || wk())
                            } else {
                                PhotoStatus::Missing
                            };
                            match status {
                                PhotoStatus::Ready(tex, dims) => {
                                    let inner = pz_r.shrink(1.0);
                                    let img_aspect = dims[0] as f32 / dims[1].max(1) as f32;
                                    let box_aspect = inner.width() / inner.height().max(1.0);
                                    let uv = if img_aspect > box_aspect {
                                        let keep = box_aspect / img_aspect;
                                        let pad = (1.0 - keep) * 0.5;
                                        Rect::from_min_max(pos2(pad, 0.0), pos2(1.0 - pad, 1.0))
                                    } else {
                                        let keep = img_aspect / box_aspect;
                                        let pad = (1.0 - keep) * 0.5;
                                        Rect::from_min_max(pos2(0.0, pad), pos2(1.0, 1.0 - pad))
                                    };
                                    kit::image_rect(&cp, inner, 4, tex.id(), uv, Color32::WHITE);
                                }
                                PhotoStatus::Loading => {
                                    kit::txc(&cp, pz_r, tr(lang, "Cargando foto...", "Loading photo..."), T(F::M600, 11.0, 0.0), white(0.55));
                                }
                                PhotoStatus::Missing => {
                                    kit::txc(&cp, pz_r, tr(lang, "Sin vista previa", "No preview"), T(F::M600, 11.0, 0.0), white(0.45));
                                }
                            }
                            let look = !has_user && item.img.as_deref().is_some_and(|m| m.starts_with("mod_"));
                            let tag_txt = if look { tr(lang, "Así se ve en el juego", "What it looks like in game") } else { i18n.ui(lang, if has_user { "ic_your_capture" } else { "ic_game_ref" }) };
                            let tag_t = T(F::M800, 9.5, 0.2);
                            let tag_w = tag_t.width(&cp, tag_txt) + 14.0;
                            let tag_r = Rect::from_min_size(pos2(pz_r.min.x + 7.0, pz_r.max.y - 26.0), vec2(tag_w, 20.0));
                            kit::fill(&cp, tag_r, 3, rgba(12, 10, 26, 0.84));
                            kit::border(&cp, tag_r, 3, rgba(73, 209, 160, 0.55));
                            kit::txc(&cp, tag_r, tag_txt, tag_t, Color32::from_rgb(156, 245, 213));

                            if !dragged && cui.allocate_rect(pz_r.intersect(body_vp), Sense::click()).clicked() {
                                let key = if has_user {
                                    format!("user:{poi_id}")
                                } else {
                                    item.img.clone().unwrap_or_default()
                                };
                                if !key.is_empty() {
                                    ui_state.active_modal = ActiveModal::PhotoLightbox(key);
                                }
                            }
                            y = pz_r.max.y + 8.0;
                        } else {
                            let pz_r = Rect::from_min_size(pos2(left, y), vec2(w, 32.0));
                            rec.record("#ic-photo-zone", pz_r);
                            kit::fill(&cp, pz_r, 5, white(0.035));
                            kit::dashed(&cp, pz_r, 5.0, white(0.22));
                            kit::txl(
                                &cp,
                                pz_r.min.x + 11.0,
                                pz_r.center().y,
                                tr(lang, "Tocá para adjuntar una captura propia.", "Tap to attach your own screenshot."),
                                T(F::M600, 11.0, 0.0),
                                rgba(210, 218, 246, 0.72),
                            );
                            if !dragged && cui.allocate_rect(pz_r.intersect(body_vp), Sense::click()).clicked() {
                                actions.pick_user_photo_for_poi = Some(poi_id.clone());
                            }
                            y = pz_r.max.y + 8.0;
                        }

                        // Personal Note Input (#ic-note-input)
                        let cur_note = notes.get(&poi_id).map(String::as_str).unwrap_or("");
                        let editing_note = matches!(&ui_state.ime_target, Some(ImeTarget::PoiNote(id)) if id == &poi_id);
                        let note_r = Rect::from_min_size(pos2(left, y), vec2(w, 44.0));
                        rec.record("#ic-note-input", note_r);
                        kit::fill(&cp, note_r, 4, white(0.05));
                        kit::border(&cp, note_r, 4, if editing_note { kit::ACCENT_PINK } else { white(0.14) });
                        let note_txt = if cur_note.is_empty() {
                            i18n.ui(lang, "ic_note_hint")
                        } else {
                            cur_note
                        };
                        let note_col = if cur_note.is_empty() { white(0.45) } else { Color32::from_rgb(238, 242, 255) };
                        kit::para(
                            &cp,
                            pos2(note_r.min.x + 10.0, note_r.min.y + 7.0),
                            note_r.width() - 20.0,
                            15.0,
                            &[(note_txt.to_string(), T(F::M600, 11.5, 0.0), note_col)],
                        );
                        if !dragged && cui.allocate_rect(note_r.intersect(body_vp), Sense::click()).clicked() {
                            actions.focus_poi_note = Some((poi_id.clone(), cur_note.to_string()));
                        }
                        let _ = box_top;
                        y = note_r.max.y + 12.0;
                    }

                    // 4) Code Banner (.ic-code-banner)
                    if let Some(code) = item.code.as_deref().filter(|s| !s.is_empty()) {
                        let cr = Rect::from_min_size(pos2(left, y), vec2(w, 59.0));
                        kit::grad(
                            &cp,
                            cr,
                            6,
                            &[Grad::Linear(90.0, &[(0.0, (16, 185, 129, 0.22)), (1.0, (52, 211, 153, 0.10))])],
                        );
                        kit::border(&cp, cr, 6, rgba(52, 211, 153, 0.58));
                        kit::txl(&cp, cr.min.x + 12.0, cr.min.y + 16.0, i18n.ui(lang, "ic_code_lbl"), T(F::M800, 9.5, 0.4), Color32::from_rgb(134, 239, 172));
                        kit::txl(&cp, cr.min.x + 12.0, cr.min.y + 39.0, code, T(F::M900, 18.0, 1.0), Color32::WHITE);

                        let copy_r = Rect::from_min_size(pos2(cr.max.x - 73.0, cr.min.y + 16.0), vec2(61.0, 27.0));
                        rec.record("#ic-copy-code", copy_r);
                        kit::fill(&cp, copy_r, 5, rgba(16, 185, 129, 0.25));
                        kit::border(&cp, copy_r, 5, rgba(52, 211, 153, 0.55));
                        kit::txc(&cp, copy_r, i18n.ui(lang, "ic_copy"), T(F::M800, 11.0, 0.0), Color32::from_rgb(209, 250, 229));
                        if !dragged && cui.allocate_rect(kit::touch_rect(copy_r).intersect(body_vp), Sense::click()).clicked() {
                            actions.copy_text = Some(code.to_string());
                        }
                        y = cr.max.y + 10.0;
                    }

                    // 5) Description (.ic-desc)
                    let desc = i18n.poi(lang, &item.d);
                    if !desc.is_empty() {
                        let dr = kit::para(&cp, pos2(left, y), w, 18.0, &[(desc.to_string(), T(F::M600, 12.5, 0.0), rgba(240, 242, 255, 0.90))]);
                        y = dr.max.y + 10.0;
                    }

                    // 6) Inventory / Includes rows (.ic-gtavi-rows)
                    if item.tier.is_some() || !item.inc.is_empty() {
                        cp.line_segment([pos2(left, y), pos2(left + w, y)], Stroke::new(1.0, white(0.14)));
                        y += 8.0;
                        if let Some(tier) = item.tier.as_deref() {
                            kit::txl(&cp, left, y + 8.0, i18n.ui(lang, "ic_inventory"), T(F::M700, 11.0, 0.3), rgba(215, 222, 245, 0.78));
                            kit::txr(&cp, left + w, y + 8.0, &i18n.poi(lang, tier).to_uppercase(), T(F::M800, 11.0, 0.3), Color32::WHITE);
                            y += 22.0;
                        }
                        if !item.inc.is_empty() {
                            kit::txl(&cp, left, y + 10.0, i18n.ui(lang, "ic_includes"), T(F::M700, 11.0, 0.3), rgba(215, 222, 245, 0.78));
                            let mut ix = left + w;
                            for inc_key in item.inc.iter().rev() {
                                ix -= 19.0;
                                let ir = Rect::from_min_size(pos2(ix, y + 1.0), vec2(17.0, 17.0));
                                let fname = if inc_key.ends_with(".png") {
                                    inc_key.clone()
                                } else {
                                    format!("blip_{inc_key}.png")
                                };
                                kit::white_icon_asset(&cp, assets, &fname, ir, Color32::WHITE);
                                ix -= 4.0;
                            }
                            y += 24.0;
                        }
                        y += 6.0;
                    }

                    // 7) Guide / What to do box (.ic-how) with optional spoiler tap-to-reveal
                    let hint = i18n.poi(lang, &item.h);
                    if !hint.is_empty() {
                        let is_spo = item.spo == 1 && !ui_state.revealed_spoilers.contains(&poi_id);
                        let lbl_key = if item.c == "perdibles" { "ic_how_missable" } else { "ic_how_do" };
                        let disp_hint = if is_spo {
                            tr(lang, "Esta pista cuenta parte de la historia. Tocá para verla.", "This hint contains story spoilers. Tap to reveal.").to_string()
                        } else {
                            hint.to_string()
                        };
                        let g = kit::para_galley(&cp, w - 26.0, 16.5, &[(disp_hint.clone(), T(F::M600, 12.0, 0.0), Color32::from_rgb(226, 250, 240))]);
                        let box_h = 30.0 + g.size().y + 10.0;
                        let hr = Rect::from_min_size(pos2(left, y), vec2(w, box_h));
                        kit::fill(&cp, hr, 4, rgba(73, 209, 160, 0.10));
                        cp.rect_filled(Rect::from_min_size(hr.min, vec2(3.0, hr.height())), 2, kit::ACCENT_TEAL);
                        kit::txl(&cp, hr.min.x + 13.0, hr.min.y + 14.0, i18n.ui(lang, lbl_key), T(F::M800, 10.0, 0.3), kit::ACCENT_TEAL);
                        kit::para(&cp, pos2(hr.min.x + 13.0, hr.min.y + 26.0), w - 26.0, 16.5, &[(disp_hint, T(F::M600, 12.0, 0.0), Color32::from_rgb(226, 250, 240))]);
                        if is_spo && !dragged && cui.allocate_rect(hr.intersect(body_vp), Sense::click()).clicked() {
                            ui_state.revealed_spoilers.insert(poi_id.clone());
                        }
                        y = hr.max.y + 14.0;
                    }

                    // 8) Action buttons (.ic-actions: Mark found | Set destination | View in 3D)
                    let gap = 6.0;
                    let w1 = ((w - gap * 2.0) * 0.42).round();
                    let w2 = ((w - gap * 2.0) * 0.32).round();
                    let w3 = (w - gap * 2.0 - w1 - w2).max(60.0);
                    let bt = T(F::M700, 11.5, 0.0);

                    let b1 = Rect::from_min_size(pos2(left, y), vec2(w1, 36.0));
                    rec.record("#ic-toggle-found", b1);
                    if is_found {
                        kit::fill(&cp, b1, 4, rgba(73, 209, 160, 0.24));
                        kit::border(&cp, b1, 4, kit::ACCENT_TEAL);
                    } else {
                        kit::fill(&cp, b1, 4, rgba(240, 90, 148, 0.28));
                        kit::border(&cp, b1, 4, kit::ACCENT_PINK);
                    }
                    let f_lbl = if is_found {
                        i18n.ui(lang, "ic_found")
                    } else {
                        i18n.ui(lang, "ic_mark_found")
                    };
                    kit::check_label(&cp, b1, f_lbl, bt, Color32::WHITE);
                    if !dragged && cui.allocate_rect(kit::touch_rect(b1).intersect(body_vp), Sense::click()).clicked() {
                        actions.toggle_found_poi = Some(poi_idx);
                    }

                    let is_wp = waypoint.is_some_and(|wp| (wp.x - item.x).hypot(wp.y - item.y) < 18.0);
                    let b2 = Rect::from_min_size(pos2(b1.max.x + gap, y), vec2(w2, 36.0));
                    rec.record("#ic-set-wp", b2);
                    kit::fill(&cp, b2, 4, rgba(180, 92, 255, 0.24));
                    kit::border(&cp, b2, 4, Color32::from_rgb(192, 132, 252));
                    let wp_lbl = i18n.ui(lang, if is_wp { "loc_clear_wp" } else { "loc_set_wp" });
                    kit::txc(&cp, b2, wp_lbl, bt, Color32::WHITE);
                    if !dragged && cui.allocate_rect(kit::touch_rect(b2).intersect(body_vp), Sense::click()).clicked() {
                        if is_wp {
                            actions.clear_waypoint = true;
                        } else {
                            actions.set_waypoint = Some((item.x, item.y, title_str.to_string()));
                        }
                    }

                    let b3 = Rect::from_min_size(pos2(b2.max.x + gap, y), vec2(w3, 36.0));
                    rec.record("#ic-zoom-3d", b3);
                    kit::fill(&cp, b3, 4, white(0.08));
                    kit::border(&cp, b3, 4, white(0.16));
                    let see = if ui_state.gta.page_open() { crate::i18n::tr(lang, "Ver en mapa", "On the map") } else { i18n.ui(lang, "ic_view_3d") };
                    kit::txc(&cp, b3, see, bt, Color32::WHITE);
                    if !dragged && cui.allocate_rect(kit::touch_rect(b3).intersect(body_vp), Sense::click()).clicked() {
                        actions.zoom_3d_poi = Some(poi_idx);
                    }
                    y = b1.max.y + 12.0;

                    // 9) Step navigation buttons (.ic-portal-nav)
                    if let Some((pos, _, prev_opt, next_opt, _)) = step_nav {
                        cp.line_segment([pos2(left, y), pos2(left + w, y)], Stroke::new(1.0, white(0.10)));
                        y += 9.0;
                        match (prev_opt, next_opt) {
                            (Some(pi), Some(ni)) => {
                                let hw = (w - 8.0) * 0.5;
                                let pr = Rect::from_min_size(pos2(left, y), vec2(hw, 34.0));
                                let nr = Rect::from_min_size(pos2(pr.max.x + 8.0, y), vec2(hw, 34.0));
                                kit::fill(&cp, pr, 4, white(0.08));
                                kit::border(&cp, pr, 4, white(0.18));
                                kit::txc(&cp, pr, &format!("← {} {}", i18n.ui(lang, "ic_step_of"), pos - 1), bt, Color32::WHITE);
                                kit::fill(&cp, nr, 4, rgba(240, 90, 148, 0.28));
                                kit::border(&cp, nr, 4, kit::ACCENT_PINK);
                                kit::txc(&cp, nr, &format!("{} {} →", i18n.ui(lang, "ic_step_of"), pos + 1), bt, Color32::WHITE);
                                rec.record("#ic-next-step", nr);
                                if !dragged && cui.allocate_rect(kit::touch_rect(pr).intersect(body_vp), Sense::click()).clicked() {
                                    actions.select_poi_step = Some(pi);
                                }
                                if !dragged && cui.allocate_rect(kit::touch_rect(nr).intersect(body_vp), Sense::click()).clicked() {
                                    actions.select_poi_step = Some(ni);
                                }
                            }
                            (None, Some(ni)) => {
                                let nr = Rect::from_min_size(pos2(left, y), vec2(w, 34.0));
                                rec.record("#ic-next-step", nr);
                                kit::fill(&cp, nr, 4, rgba(240, 90, 148, 0.28));
                                kit::border(&cp, nr, 4, kit::ACCENT_PINK);
                                kit::txc(&cp, nr, &format!("{} {} →", i18n.ui(lang, "ic_step_of"), pos + 1), bt, Color32::WHITE);
                                if !dragged && cui.allocate_rect(kit::touch_rect(nr).intersect(body_vp), Sense::click()).clicked() {
                                    actions.select_poi_step = Some(ni);
                                }
                            }
                            (Some(pi), None) => {
                                let pr = Rect::from_min_size(pos2(left, y), vec2(w, 34.0));
                                kit::fill(&cp, pr, 4, white(0.08));
                                kit::border(&cp, pr, 4, white(0.18));
                                kit::txc(&cp, pr, &format!("← {} {}", i18n.ui(lang, "ic_step_of"), pos - 1), bt, Color32::WHITE);
                                if !dragged && cui.allocate_rect(kit::touch_rect(pr).intersect(body_vp), Sense::click()).clicked() {
                                    actions.select_poi_step = Some(pi);
                                }
                            }
                            (None, None) => {}
                        }
                        y += 42.0;
                    }

                    // Reserve total scrollable height in child ui
                    let top = cui.min_rect().min;
                    cui.expand_to_include_rect(Rect::from_min_max(top, pos2(body_vp.max.x, y + 12.0)));
                    need = (y + 12.0 - top.y).ceil();
                },
            );
            if (need - ui_state.sheet_need).abs() > 0.5 {
                ui_state.sheet_need = need;
                actions.request_redraw |= tablet;
            }
        });
    let _ = screen;
}
