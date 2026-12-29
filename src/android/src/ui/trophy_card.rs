//! Card that pops up when a trophy arrives from the PC, in the look of the chosen console. The sizes
//! are those of the PC app, on a 1080 screen, and shrink to fit the phone.
use super::gta::{cup, tier_color};
use super::kit::{self, F, T, rgba};
use crate::i18n::{Lang, tr};
use crate::photos_mobile::MobilePhotoCache;
use crate::trophies::{self, Trophy};
use egui::{Color32, CornerRadius, LayerId, Order, Painter, Rect, pos2, vec2};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Ps5,
    Xbox,
    Steam,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Ps5, Style::Xbox, Style::Steam];

    pub fn code(self) -> &'static str {
        match self {
            Style::Ps5 => "ps5",
            Style::Xbox => "xbox",
            Style::Steam => "steam",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Style::Ps5 => "PS5",
            Style::Xbox => "Xbox",
            Style::Steam => "Steam",
        }
    }
    pub fn from_code(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.code() == s)
    }
}

const FADE: f32 = 0.45;
const HOLD: f32 = 5.0;
const TOTAL: f32 = FADE * 2.0 + HOLD;
/// Lo que se espera a la imagen antes de salir sin ella
const WAIT_IMAGE: Duration = Duration::from_millis(900);
/// Ejemplo de Configuración: no adelanta nada de la historia
const SAMPLE: &str = "strangers-freaks";

struct Card {
    id: &'static str,
    style: Style,
    asked: Option<Instant>,
    started: Option<Instant>,
    sample: bool,
}

pub struct TrophyCards {
    pub on: bool,
    pub style: Style,
    /// Para capturas: quieta en este segundo
    pub fixed: Option<f32>,
    queue: VecDeque<Card>,
}

impl Default for TrophyCards {
    fn default() -> Self {
        Self { on: true, style: Style::default(), fixed: None, queue: VecDeque::new() }
    }
}

impl TrophyCards {
    pub fn push(&mut self, id: &'static str) {
        let style = self.style;
        self.queue.push_back(Card { id, style, asked: None, started: None, sample: false });
    }

    /// Ejemplo al elegir un estilo; reemplaza al ejemplo anterior.
    pub fn show_sample(&mut self) {
        self.queue.retain(|c| !c.sample);
        self.push(SAMPLE);
        self.queue.back_mut().unwrap().sample = true;
    }

    pub fn drop_samples(&mut self) {
        self.queue.retain(|c| !c.sample);
    }

    /// There is a card on screen or waiting for its turn.
    pub fn busy(&self) -> bool {
        !self.queue.is_empty()
    }
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
fn ease_in(t: f32) -> f32 {
    t.clamp(0.0, 1.0).powi(3)
}

struct Look {
    screen: Rect,
    /// Without the notch, the bars of the phone and the top band
    safe: Rect,
    /// Escala respecto de la pantalla de 1080
    k: f32,
    t: &'static Trophy,
    lang: Lang,
    img: Option<egui::TextureId>,
}

pub fn show(ctx: &egui::Context, cards: &mut TrophyCards, photos: &mut MobilePhotoCache, lang: Lang, safe: Rect, wake: impl Fn() + Send + 'static) {
    let Some(card) = cards.queue.front_mut() else { return };
    let Some(t) = trophies::by_id(card.id) else {
        cards.queue.pop_front();
        return;
    };
    let now = Instant::now();
    let asked = *card.asked.get_or_insert(now);
    let img = if photos.trophies { photos.mini(&t.image(), wake).map(|m| m.0) } else { None };
    if card.started.is_none() && photos.trophies && img.is_none() && now - asked < WAIT_IMAGE {
        return;
    }
    let started = *card.started.get_or_insert(now);
    let e = cards.fixed.unwrap_or((now - started).as_secs_f32());
    let style = card.style;
    if e >= TOTAL {
        cards.queue.pop_front();
        return;
    }
    let screen = ctx.screen_rect();
    let k = (screen.height() / 1080.0).clamp(0.72, 1.25).min((safe.width() - 20.0) / 500.0);
    let l = Look { screen, safe, k, t, lang, img };
    let mut p = ctx.layer_painter(LayerId::new(Order::Tooltip, egui::Id::new("lm_trophy_card")));
    let v = if e < FADE { ease_out(e / FADE) } else { 1.0 - ease_in((e - FADE - HOLD) / FADE) };
    match style {
        Style::Ps5 => ps5(&mut p, &l, v),
        Style::Xbox => xbox(&mut p, &l, e),
        Style::Steam => steam(&p, &l, v),
    }
}

/// Texto con el borde de arriba en `y`, cortado a `w`.
fn text(p: &Painter, l: &Look, at: (f32, f32), w: f32, s: &str, (f, size): (F, f32), c: Color32) {
    let t = T(f, size * l.k, 0.0);
    kit::txl(p, at.0, at.1 + size * l.k * 0.62, &t.fit(p, s, w), t, c);
}

fn picture(p: &Painter, l: &Look, r: Rect, round: f32) {
    if let Some(tex) = l.img {
        kit::image_rect(p, r, CornerRadius::same(round as u8), tex, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    } else {
        cup(p, r.center(), r.height() * 0.62, tier_color(l.t.tier));
    }
}

/// Gris oscura, arriba a la derecha; entra desde el borde. Queda debajo de la barra de arriba.
fn ps5(p: &mut Painter, l: &Look, v: f32) {
    let k = l.k;
    let (w, h) = (470.0 * k, 104.0 * k);
    let x = l.safe.max.x - w - 12.0 + (1.0 - v) * 90.0 * k;
    let y = l.safe.min.y + 10.0;
    p.set_opacity(v);
    let r = Rect::from_min_size(pos2(x, y), vec2(w, h));
    let round = (10.0 * k).round() as u8;
    kit::shadow(p, r, round, 4, 18, rgba(0, 0, 0, 0.45));
    kit::fill(p, r, round, rgba(35, 37, 41, 0.97));
    picture(p, l, Rect::from_min_size(pos2(x + 12.0 * k, y + 12.0 * k), vec2(80.0 * k, 80.0 * k)), 0.0);
    let (tx, tw) = (x + 110.0 * k, w - 128.0 * k);
    text(p, l, (tx, y + 13.0 * k), tw, l.t.name(l.lang), (F::V600, 23.0), Color32::from_rgb(245, 245, 247));
    cup(p, pos2(tx + 9.5 * k, y + 55.0 * k), 18.0 * k, tier_color(l.t.tier));
    text(p, l, (tx + 28.0 * k, y + 43.0 * k), tw - 28.0 * k, l.t.tier.name(l.lang), (F::V400, 18.0), Color32::from_rgb(205, 207, 212));
    text(p, l, (tx, y + 69.0 * k), tw, tr(l.lang, "Trofeo obtenido", "Trophy earned"), (F::V400, 17.0), Color32::from_rgb(160, 163, 170));
}

/// Abajo al centro: aparece un círculo verde, se abre a los lados y al final se cierra.
fn xbox(p: &mut Painter, l: &Look, e: f32) {
    let k = l.k;
    let h = 84.0 * k;
    let line = format!("{} G  -  {}", l.t.g, l.t.name(l.lang));
    let full = (T(F::V600, 22.0 * k, 0.0).width(p, &line) + h + 52.0 * k).clamp(340.0 * k, (640.0 * k).min(l.safe.width() - 20.0));
    let left = TOTAL - e;
    let open = if left < 0.95 { 1.0 - ease_in((0.95 - left) / 0.45) } else { ease_out((e - 0.55) / 0.45) };
    let pop = if left < 0.35 { 1.0 - ease_in((0.35 - left) / 0.35) } else { ease_out(e / 0.30) };
    let s = h * pop;
    if s < 2.0 {
        return;
    }
    let w = s + (full - h) * open;
    let r = Rect::from_center_size(pos2(l.safe.center().x, l.safe.max.y - 40.0 * k - h * 0.5), vec2(w, s));
    p.set_opacity((pop * 1.5).min(1.0));
    let round = (s * 0.5) as u8;
    if open > 0.01 {
        kit::shadow(p, r, round, 4, 16, rgba(0, 0, 0, 0.4));
        kit::fill(p, r, round, rgba(32, 34, 32, 0.97));
    }
    let c = pos2(r.min.x + s * 0.5, r.center().y);
    p.circle_filled(c, s * 0.5, Color32::from_rgb(16, 124, 16));
    // Primero la copa; al abrirse aparece la imagen
    if open < 0.5 || l.img.is_none() {
        cup(p, c, s * 0.5, Color32::WHITE);
    } else {
        let d = s - 8.0 * k;
        picture(p, l, Rect::from_center_size(c, vec2(d, d)), d * 0.5);
    }
    if open > 0.6 {
        p.set_opacity((open - 0.6) / 0.4);
        let (tx, tw) = (r.min.x + h + 14.0 * k, full - h - 48.0 * k);
        let y = r.min.y;
        text(p, l, (tx, y + 15.0 * k), tw, tr(l.lang, "Logro desbloqueado", "Achievement unlocked"), (F::V400, 19.0), Color32::from_rgb(214, 218, 214));
        text(p, l, (tx, y + 41.0 * k), tw, &line, (F::V600, 22.0), Color32::WHITE);
    }
}

/// Sube desde el borde de abajo a la derecha y vuelve a bajar, sin transparencia.
fn steam(p: &Painter, l: &Look, v: f32) {
    let k = l.k;
    let (w, h) = (420.0 * k, 100.0 * k);
    let r = Rect::from_min_size(pos2(l.safe.max.x - w, l.screen.max.y - (h + l.screen.max.y - l.safe.max.y) * v), vec2(w, h));
    kit::fill(p, r, 0, Color32::from_rgb(23, 26, 33));
    kit::grad(p, r, 0, &[kit::Grad::Linear(180.0, &[(0.0, (42, 71, 94, 0.55)), (1.0, (42, 71, 94, 0.0))])]);
    kit::border(p, r, 0, Color32::from_rgb(61, 68, 80));
    picture(p, l, Rect::from_min_size(r.min + vec2(16.0, 16.0) * k, vec2(68.0, 68.0) * k), 0.0);
    let (tx, tw) = (r.min.x + 102.0 * k, w - 118.0 * k);
    text(p, l, (tx, r.min.y + 24.0 * k), tw, tr(l.lang, "¡Logro desbloqueado!", "Achievement unlocked!"), (F::V400, 20.0), Color32::WHITE);
    text(p, l, (tx, r.min.y + 52.0 * k), tw, l.t.name(l.lang), (F::V400, 19.0), Color32::from_rgb(139, 147, 158));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_go_and_come_back_as_text() {
        assert!(Style::ALL.iter().all(|s| Style::from_code(s.code()) == Some(*s)));
    }

    #[test]
    fn samples_do_not_pile_up_or_hide_real_ones() {
        let mut c = TrophyCards::default();
        c.push("trust");
        c.show_sample();
        c.show_sample();
        assert_eq!(c.queue.len(), 2);
        c.drop_samples();
        assert_eq!(c.queue.iter().map(|q| q.id).collect::<Vec<_>>(), ["trust"]);
    }
}
