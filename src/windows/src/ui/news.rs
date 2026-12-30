//! Novedades: qué trae la versión. Se abre sola la primera vez que se entra después de actualizar
//! y queda en Configuración → Actualizaciones.
//! Para la próxima versión: cambiar `VERSION` y `CARDS`.

use super::kit::{self, F, T};
use super::win::{self, B, MUTED, rect, sys};
use super::{LayoutRecorder, UiState};
use crate::i18n::{Lang, tr};
use egui::{Color32, Rect, pos2, vec2};

/// Versión de estas novedades (una corrección chica sin novedades no la cambia).
pub const VERSION: &str = "3.1.1";

/// Icono, color, título y texto (español, inglés).
type Card = (&'static str, (u8, u8, u8), [&'static str; 2], [&'static str; 2]);
const CARDS: [Card; 8] = [
    (
        "c_map", (255, 122, 182),
        ["Coleccionables, corregido", "Collectibles, fixed"],
        [
            "Las **revistas** que agarrás se van del **minimapa** aunque ya tuvieras otra igual, y se reconocen más de las que ya tenías.",
            "**Magazines** you pick up leave the **minimap** even if you already had another copy, and more of the ones you own are recognized.",
        ],
    ),
    (
        "c_cup", (255, 207, 86),
        ["Trofeos y logros", "Trophies"],
        [
            "Los **55** en Progreso, con lo que hay que hacer. Al ganar uno salta un cartel de **PS5**, **Xbox** o **Steam**.",
            "All **55** in Progress, with what to do for each. Earn one and a **PS5**, **Xbox** or **Steam** pop-up shows up.",
        ],
    ),
    (
        "c_sync", (110, 231, 183),
        ["Una lista por partida", "One list per save"],
        [
            "Con el mod, cada **partida guardada** tiene sus coleccionables. Los trofeos se comparten entre todas.",
            "With the mod, each **saved game** has its own collectibles. Trophies are shared by all of them.",
        ],
    ),
    (
        "c_pin", (125, 211, 252),
        ["2.827 lugares más", "2,827 more places"],
        [
            "Ahora son **9.046**: botellas, laboratorios, piezas de Wyman, vuelos de cuchillo, vehículos y más. Casi 5.000 con foto.",
            "Now **9,046**: bottles, labs, Wyman parts, knife flights, vehicles and more. Almost 5,000 have a photo.",
        ],
    ),
    (
        "c_flag", (192, 132, 252),
        ["Condados a la vista", "Counties at a glance"],
        [
            "Alejá el mapa y pasá el mouse: el **condado** se ilumina con su contorno. Los íconos usan los colores del juego.",
            "Zoom out and move the mouse: the **county** lights up with its border. Icons use the game's colors.",
        ],
    ),
    (
        "c_target", (253, 186, 116),
        ["Prender solo lo que importa", "Show only what matters"],
        [
            "El botón **Coleccionables** de la lista prende todo lo que suma a la colección, sin las actividades.",
            "The **Collectibles** button in the list turns on everything that counts for the collection, without activities.",
        ],
    ),
    (
        "c_live", (255, 140, 198),
        ["Avisos del teléfono", "Phone alerts"],
        [
            "Los avisos de cercanía de la app del **iFruit** tienen diseño nuevo, con foto, y se pueden achicar o apagar.",
            "Nearby alerts from the **iFruit** app have a new look, with a photo, and can be made smaller or turned off.",
        ],
    ),
    (
        "c_pad", (196, 181, 253),
        ["Instalá los mods de nuevo", "Install the mods again"],
        [
            "En **Juego y mods → Mapa en vivo**, tocá **Actualizar** con el juego cerrado. Cada mod se puede apagar.",
            "In **Game and mods → Live map**, click **Update** with the game closed. Each mod can be turned off.",
        ],
    ),
];

pub fn show_news_modal(ctx: &egui::Context, ui_state: &mut UiState, lang: Lang, rec: &mut LayoutRecorder) {
    if !ui_state.show_news {
        return;
    }
    if ui_state.splash_started.is_some() {
        ctx.request_repaint(); // después de la intro
        return;
    }
    let screen = ctx.screen_rect();
    let l = (lang == Lang::En) as usize;
    let list: Vec<(&str, Color32, &str, &str)> =
        CARDS.iter().map(|c| (c.0, Color32::from_rgb(c.1.0, c.1.1, c.1.2), c.2[l], c.3[l])).collect();
    let tip = tr(
        lang,
        "Tus encontrados, notas, marcadores y fotos **siguen acá**: no tenés que hacer nada.",
        "Your found items, notes, markers and photos **are still here**: nothing to do on your side.",
    );
    let close = win::modal(ctx, "news_modal", |ui, p| {
        let bw = 678.0_f32.min(screen.width() - 66.0);
        let cards_h = win::cards_h(&p, bw, &list);
        let tip_h = win::tip_h(&p, bw, true, tip);
        let content = cards_h + 16.0 + tip_h;
        let w = win::centered(screen, bw + 42.0, 71.0 + (5.0 + content + 20.0) + 65.0);
        let w = win::movable(ui, "novedades", w);
        rec.record("#news-modal", w);
        kit::window(&p, w);
        let sub = format!("{} {VERSION}", tr(lang, "Versión", "Version"));
        let mut close = win::header(ui, &p, w, tr(lang, "Novedades", "What's new"), &sub, "#news-title", "#news-close", rec);

        let f = win::foot(&p, w, 63.0);
        let ok = rect(f.max.x - 170.0, f.min.y + 12.0, 150.0, 40.0);
        rec.record("#news-ok", ok);
        close |= win::btn(ui, &p, ok, B::Pri, None, tr(lang, "Entendido", "Got it"), T(F::M700, 12.5, 0.5));
        let again = tr(lang, "Las volvés a ver en Configuración → Actualizaciones", "See them again in Settings → Updates");
        sys(&p, f.min.x + 20.0, ok.center().y, again, F::V600, 11.5, MUTED);

        let body = Rect::from_min_max(pos2(w.min.x + 1.0, w.min.y + 71.0), pos2(w.max.x - 1.0, f.min.y));
        let need = 5.0 + content + 20.0;
        let off = win::scroll(ui, "news", body, need);
        let old = ui.clip_rect();
        if body.height() < need {
            ui.set_clip_rect(body);
        }
        let p = ui.painter().clone();
        let (x, y) = (w.min.x + 21.0, body.min.y + 5.0 - off);
        win::cards(ui, &p, x, y, bw, &list);
        let t = Rect::from_min_size(pos2(x, (y + cards_h + 16.0).round()), vec2(bw, tip_h));
        win::tip(&p, t, Some(("c_bulb", Color32::from_rgb(255, 207, 86))), tip);
        ui.set_clip_rect(old);
        (w, close)
    });
    if close {
        ui_state.show_news = false;
    }
}
