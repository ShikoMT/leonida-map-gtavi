//! Novedades: what this version brings. It opens by itself the first time after an update and stays in
//! Settings → Updates. For the next version: change `VERSION` and `CARDS`.

use super::kit::{self, F, Grad, T, rgba, white};
use super::layout_record::LayoutRecorder;
use super::modals::{centred, side_frame, side_window};
use super::{ActiveModal, MobileUiState};
use crate::i18n::{Lang, tr};
use crate::scroll::show_vertical_clipped;
use egui::{Color32, CornerRadius, Order, Rect, Sense, pos2, vec2};

/// Version these news belong to (a small fix without news does not change it).
pub const VERSION: &str = "3.1.1";

/// Icon, title and text (Spanish, English).
type Card = (&'static str, [&'static str; 2], [&'static str; 2]);
const CARDS: [Card; 6] = [
    (
        "t_star",
        ["Trofeos y logros", "Trophies"],
        [
            "Los **55** en Progreso, con lo que hay que hacer para cada uno. Los ocultos se destapan al tocarlos.",
            "All **55** in Progress, with what to do for each. Hidden ones are revealed when you tap them.",
        ],
    ),
    (
        "t_pc",
        ["Se marcan desde el juego", "Marked from the game"],
        [
            "Si usás los mods en la PC, los trofeos y coleccionables que conseguís llegan al celular al **sincronizar**.",
            "If you use the mods on your PC, the trophies and collectibles you get reach your phone when you **sync**.",
        ],
    ),
    (
        "c_target",
        ["2.827 lugares más", "2,827 more places"],
        [
            "Ahora son **9.046**: botellas, laboratorios, piezas de Wyman, vuelos de cuchillo, vehículos y más.",
            "Now **9,046**: bottles, labs, Wyman parts, knife flights, vehicles and more.",
        ],
    ),
    (
        "c_bulb",
        ["Más fotos", "More photos"],
        [
            "Casi **5.000** lugares muestran cómo es lo que buscás, y cada vehículo tiene la suya.",
            "Almost **5,000** places show what you are looking for, and every vehicle has its own photo.",
        ],
    ),
    (
        "c_map",
        ["Condados con contorno", "County borders"],
        [
            "Al elegir un **condado** se ve su borde completo y el resto se oscurece. Los íconos usan los colores del juego.",
            "Choose a **county** to see its full border while the rest goes dark. Icons use the game's colors.",
        ],
    ),
    (
        "t_star",
        ["Botón Coleccionables", "Collectibles button"],
        [
            "En la lista, prende todo lo que suma a la **colección**, sin las actividades. Es el mismo que ya estaba en la PC.",
            "In the list, it turns on everything that counts for the **collection**, without activities. Same as on PC.",
        ],
    ),
];

pub fn show_news_modal(ctx: &egui::Context, ui_state: &mut MobileUiState, safe: Rect, now_s: f64, rec: &mut LayoutRecorder) {
    let screen = ctx.screen_rect();
    let lang = ui_state.lang;
    let l = (lang == Lang::En) as usize;
    let tablet = super::is_tablet(screen.size());
    let landscape = safe.width() >= safe.height() && !tablet;
    let title = tr(lang, "Novedades", "What's new");
    let sub = format!("{} {VERSION}", tr(lang, "Versión", "Version"));

    let base_r = if landscape {
        side_window(safe, 384.0)
    } else {
        let size = vec2(if tablet { 560.0 } else { safe.width() }, 760.0_f32.min(safe.height() - 24.0));
        let r = Rect::from_min_size(pos2((safe.center().x - size.x * 0.5).round(), (safe.max.y - size.y).round()), size);
        if tablet { centred(safe, r) } else { r }
    };
    let r = base_r.translate(vec2(0.0, (1.0 - ui_state.modal_anim) * (base_r.height() + 24.0) + ui_state.modal_drag));
    ui_state.hit_rects.modal = Some(r);

    egui::Area::new(egui::Id::new("mobile_news_modal"))
        .fixed_pos(screen.min)
        .order(Order::Foreground)
        .constrain(false)
        .show(ctx, |ui| {
            let bg = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter().clone();
            kit::backdrop(&p, screen, 0.55 * ui_state.modal_anim);
            rec.record("#news-modal", r);
            let mut close = false;
            let (body, ok_r) = if landscape {
                let tabs = [("#news-tab", "t_star", title)];
                let (body, _, x) = side_frame(ui, &p, r, tr(lang, "Leonida Map", "Leonida Map"), &sub, &tabs, 0, 0.0, rec);
                close |= x;
                (body, Rect::from_min_size(pos2(r.min.x + 12.0, r.max.y - 58.0), vec2(170.0, 44.0)))
            } else {
                let low = if tablet { 24 } else { 0 };
                kit::modal_sheet(&p, r, CornerRadius { nw: 24, ne: 24, se: low, sw: low });
                if !tablet {
                    kit::grab_handle(&p, r);
                }
                kit::logo(&p, Rect::from_min_size(pos2(r.min.x + 21.0, r.min.y + 25.0), vec2(30.0, 39.0)));
                kit::txl(&p, r.min.x + 63.0, r.min.y + 37.0, title, T(F::M900, 17.0, 0.0), Color32::WHITE);
                kit::txl(&p, r.min.x + 63.0, r.min.y + 56.0, &sub, T(F::M600, 11.5, 0.0), kit::MUTED);
                let x = Rect::from_min_size(pos2(r.max.x - 57.0, r.min.y + 26.0), vec2(38.0, 38.0));
                rec.record("#news-close", x);
                kit::fill(&p, x, 19, white(0.07));
                kit::symbol(&p, x.center(), "✕", T(F::M600, 16.0, 0.0), white(0.75));
                close |= ui.allocate_rect(kit::touch_rect(x), Sense::click()).clicked();
                let ok = Rect::from_min_max(pos2(r.min.x + 17.0, r.max.y - 62.0), pos2(r.max.x - 17.0, r.max.y - 16.0));
                (Rect::from_min_max(pos2(r.min.x + 1.0, r.min.y + 78.0), pos2(r.max.x - 1.0, ok.min.y - 12.0)), ok)
            };

            show_vertical_clipped(ui, "news_body_scroll", body, &mut ui_state.modal_scroll, now_s, true, |cui, _| {
                let cp = cui.painter().clone();
                let left = body.min.x + 16.0;
                let w = body.width() - 32.0;
                let mut y = cui.min_rect().min.y + if landscape { 16.0 } else { 4.0 };
                let normal = (T(F::M600, 11.8, 0.0), kit::MUTED);
                let strong = (T(F::M700, 11.8, 0.0), Color32::WHITE);
                for (ico, name, text) in &CARDS {
                    let g = kit::para_galley(&cp, w - 78.0, 16.5, &kit::rich(text[l], normal, strong));
                    let cr = Rect::from_min_size(pos2(left, y), vec2(w, (49.0 + g.size().y).ceil().max(66.0)));
                    kit::fill(&cp, cr, 14, white(0.04));
                    kit::border(&cp, cr, 14, white(0.09));
                    let ir = Rect::from_min_size(cr.min + vec2(14.0, 14.0), vec2(38.0, 38.0));
                    kit::grad(&cp, ir, 10, &[Grad::Linear(135.0, &[(0.0, (255, 79, 154, 0.22)), (1.0, (168, 85, 247, 0.22))])]);
                    kit::svg(&cp, ico, ir.shrink(if ico.starts_with("gest") { 5.0 } else { 9.0 }), Color32::WHITE);
                    kit::txl(&cp, ir.max.x + 12.0, cr.min.y + 22.0, name[l], T(F::M800, 13.0, 0.0), Color32::WHITE);
                    cp.galley(pos2(ir.max.x + 12.0, cr.min.y + 35.0), g, Color32::WHITE);
                    y = cr.max.y + 9.0;
                }
                let tip = tr(
                    lang,
                    "Tus encontrados, notas, marcadores y fotos **siguen acá**: no tenés que hacer nada.",
                    "Your found items, notes, markers and photos **are still here**: nothing to do on your side.",
                );
                let g = kit::para_galley(&cp, w - 30.0, 17.0, &kit::rich(tip, (T(F::M600, 12.0, 0.0), white(0.85)), (T(F::M700, 12.0, 0.0), Color32::WHITE)));
                let t = Rect::from_min_size(pos2(left, y), vec2(w, (g.size().y + 24.0).ceil()));
                kit::fill(&cp, t, 12, rgba(255, 79, 154, 0.12));
                kit::border(&cp, t, 12, rgba(255, 120, 190, 0.30));
                cp.galley(pos2(t.min.x + 15.0, (t.center().y - g.size().y * 0.5).round()), g, Color32::WHITE);
                y = t.max.y + 12.0;
                let top = cui.min_rect().min;
                cui.expand_to_include_rect(Rect::from_min_max(top, pos2(body.max.x, y)));
            });

            rec.record("#news-ok", ok_r);
            kit::grad(&p, ok_r, 12, &[Grad::Linear(100.0, kit::PRI)]);
            kit::txc(&p, ok_r, tr(lang, "Entendido", "Got it"), T(F::M700, 13.5, 0.0), Color32::WHITE);
            close |= ui.allocate_rect(ok_r, Sense::click()).clicked();
            close |= bg.clicked() && bg.interact_pointer_pos().is_some_and(|q| !r.contains(q));
            if close {
                ui_state.active_modal = ActiveModal::None;
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_once_after_the_intro_and_never_over_another_window() {
        let mut ui = MobileUiState { news_pending: true, ..Default::default() };
        ui.splash.start();
        assert!(ui.step_animations(0.016) && matches!(ui.active_modal, ActiveModal::None), "waits for the intro");
        ui.splash.started = None;
        ui.active_modal = ActiveModal::Help(0);
        ui.step_animations(0.016);
        assert!(ui.news_pending && matches!(ui.active_modal, ActiveModal::Help(0)));
        ui.active_modal = ActiveModal::None;
        ui.step_animations(0.016);
        assert!(!ui.news_pending && matches!(ui.active_modal, ActiveModal::News));
        ui.active_modal = ActiveModal::None;
        ui.step_animations(0.016);
        assert!(matches!(ui.active_modal, ActiveModal::None), "only once");
    }
}
