//! Novedades: qué trae la versión. Se abre sola la primera vez que se entra después de actualizar
//! y queda en Configuración → Actualizaciones.
//! Para la próxima versión: cambiar `VERSION` y `CARDS`.

use super::kit::{self, F, T};
use super::win::{self, B, MUTED, rect, sys};
use super::{LayoutRecorder, UiState};
use crate::i18n::{Lang, tr};
use egui::{Color32, Rect, pos2, vec2};

/// Versión de estas novedades (una corrección chica sin novedades no la cambia).
pub const VERSION: &str = "3.0.0";

/// Icono, color, título y texto (español, inglés).
type Card = (&'static str, (u8, u8, u8), [&'static str; 2], [&'static str; 2]);
const CARDS: [Card; 8] = [
    (
        "c_live", (255, 207, 86),
        ["App hecha de nuevo", "Rebuilt app"],
        [
            "Ahora es un programa **nativo de Windows**, sin un navegador adentro. El mapa se mueve más fluido, también mientras jugás.",
            "It is now a **native Windows** program, with no browser inside. The map moves more smoothly, also while you play.",
        ],
    ),
    (
        "c_pad", (255, 122, 182),
        ["Estilo GTA", "GTA style"],
        [
            "Con el botón **GTA** de la lista, la app se ve como el menú del juego. Volvés con el botón **Clásico**.",
            "With the **GTA** button in the list, the app looks like the game's menu. Go back with the **Classic** button.",
        ],
    ),
    (
        "c_route", (192, 132, 252),
        ["Resumen y progreso", "Brief and progress"],
        [
            "Las misiones secretas paso a paso, lo que podés perderte en cada **capítulo** y cuánto te falta de cada cosa.",
            "Secret missions step by step, what you can miss in each **chapter** and how much is left of everything.",
        ],
    ),
    (
        "c_float", (253, 186, 116),
        ["Minimapa sobre el juego", "Minimap over the game"],
        [
            "La **ventana flotante** ahora es un minimapa: gira con vos y muestra la calle y el camino al destino.",
            "The **floating window** is now a minimap: it turns with you and shows the street and the way to your waypoint.",
        ],
    ),
    (
        "c_target", (125, 211, 252),
        ["Elegí un punto con un clic", "Pick a spot with one click"],
        [
            "Tocá cualquier lugar del mapa: aparece un pin celeste y ahí fijás el **destino** o creás un **marcador**.",
            "Click anywhere on the map: a blue pin shows up and you can set a **waypoint** or create a **marker** there.",
        ],
    ),
    (
        "c_cam", (255, 140, 198),
        ["Cartas en 3D", "3D cards"],
        [
            "Abrí una carta coleccionable en grande y girala con el **mouse** para verla de los dos lados.",
            "Open a trading card full size and turn it with the **mouse** to see both sides.",
        ],
    ),
    (
        "c_radar2", (110, 231, 183),
        ["Límite de FPS", "FPS limit"],
        [
            "Elegí cuántos cuadros usa el mapa para dejarle más placa al juego, y mostrá un **medidor** si querés.",
            "Choose how many frames the map uses to leave more GPU for the game, and show a **meter** if you like.",
        ],
    ),
    (
        "c_map", (196, 181, 253),
        ["Todo más a mano", "Everything closer"],
        [
            "Las capas del mapa están en **Configuración**, las ventanas se mueven y los menús andan con las **flechas**.",
            "Map layers are in **Settings**, windows can be moved and menus work with the **arrow keys**.",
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
