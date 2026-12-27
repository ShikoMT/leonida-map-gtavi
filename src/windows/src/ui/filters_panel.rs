//! Aviso para reiniciar el progreso.
use super::kit::{self, F, T};
use super::{UiActions, UiState};
use crate::i18n::{I18n, Lang};
use egui::{Color32, Order, Rect, Sense, pos2, vec2};
use egui::emath::GuiRounding;

/// Confirmation dialog for Reset progress
pub fn reset_dialog(ctx: &egui::Context, ui_state: &mut UiState, lang: Lang, i18n: &I18n, actions: &mut UiActions) {
    let screen = ctx.screen_rect();
    if ui_state.confirm_reset_progress {
        egui::Area::new(egui::Id::new("reset_confirm"))
            .fixed_pos(screen.min)
            .order(Order::Tooltip)
            .show(ctx, |ui| {
                let p = ui.painter().clone();
                ui.allocate_rect(screen, Sense::click());
                kit::backdrop(&p, screen, 0.55);
                let body = [(i18n.ui(lang, "reset_body").to_owned(), T(F::M600, 12.5, 0.0), kit::white(0.86))];
                let g = kit::para_galley(&p, 316.0, 18.0, &body);
                let win = Rect::from_center_size(screen.center(), vec2(360.0, 118.0 + g.size().y)).round_ui();
                let win = super::win::movable(ui, "reinicio", win);
                kit::window(&p, win);
                let x = win.min.x + 22.0;
                kit::txl(&p, x, win.min.y + 31.0, i18n.ui(lang, "reset_title"), T(F::M900, 17.0, 0.17), Color32::WHITE);
                p.galley(pos2(x, win.min.y + 52.0), g, Color32::WHITE);
                let y = win.max.y - 54.0;
                let half = (win.width() - 44.0 - 10.0) * 0.5;
                let no = Rect::from_min_size(pos2(x, y), vec2(half, 34.0));
                let yes = no.translate(vec2(half + 10.0, 0.0));
                let bt = T(F::M700, 12.5, 0.0);
                let rn = ui.allocate_rect(no, Sense::click());
                kit::fill(&p, no, 9, kit::white(if rn.hovered() { 0.13 } else { 0.07 }));
                kit::border(&p, no, 9, kit::white(0.14));
                kit::txc(&p, no, i18n.ui(lang, "btn_cancel"), bt, Color32::WHITE);
                let ry = ui.allocate_rect(yes, Sense::click());
                kit::fill(&p, yes, 9, Color32::from_rgb(if ry.hovered() { 214 } else { 190 }, 42, 78));
                kit::txc(&p, yes, i18n.ui(lang, "btn_confirm_reset"), bt, Color32::WHITE);
                if ry.clicked() {
                    ui_state.confirm_reset_progress = false;
                    actions.reset_progress = true;
                } else if rn.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    ui_state.confirm_reset_progress = false;
                }
            });
    }
}
