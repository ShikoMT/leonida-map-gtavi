//! Tarjeta que salta al ganar un trofeo, igual que la del mod `leonida_trofeos`: tres estilos, cada
//! uno donde y como sale en su plataforma. Las medidas son del mod, sobre una pantalla de 1080.
use super::UiState;
use super::gta::{cup, tier_color};
use super::kit::{self, F, T, rgba};
use crate::i18n::{Lang, tr};
use crate::photos::PhotoStatus;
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
    /// Desde y hasta cuándo queda quieta
    fn still(self) -> (f32, f32) {
        if self == Style::Xbox { (1.0, TOTAL - 0.95) } else { (FADE, FADE + HOLD) }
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
    /// `None`: el mismo que en el juego
    pub choice: Option<Style>,
    /// El último que avisó el mod
    pub game: Option<Style>,
    /// Para capturas: quieta en este segundo
    pub fixed: Option<f32>,
    queue: VecDeque<Card>,
}

impl Default for TrophyCards {
    fn default() -> Self {
        Self { on: true, choice: None, game: None, fixed: None, queue: VecDeque::new() }
    }
}

impl TrophyCards {
    pub fn style(&self) -> Style {
        self.choice.or(self.game).unwrap_or_default()
    }

    pub fn push(&mut self, id: &'static str) {
        let style = self.style();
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

    /// Con la tarjeta quieta no se redibuja: cuándo le toca volver a moverse.
    pub fn wake_at(&self) -> Option<Instant> {
        let c = self.queue.front()?;
        Some(c.started? + Duration::from_secs_f32(c.style.still().1))
    }
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
fn ease_in(t: f32) -> f32 {
    t.clamp(0.0, 1.0).powi(3)
}

struct Look<'a> {
    screen: Rect,
    /// Escala respecto de la pantalla de 1080
    k: f32,
    t: &'static Trophy,
    lang: Lang,
    img: Option<&'a egui::TextureHandle>,
}

pub fn show(ctx: &egui::Context, s: &mut UiState, lang: Lang, on_ready: &std::sync::Arc<dyn Fn() + Send + Sync>) {
    let Some(card) = s.trophy_cards.queue.front_mut() else { return };
    let Some(t) = trophies::ALL.iter().find(|t| t.id == card.id) else {
        s.trophy_cards.queue.pop_front();
        return;
    };
    let now = Instant::now();
    let asked = *card.asked.get_or_insert(now);
    let mut img = None;
    let mut waiting = false;
    if let Some(cache) = s.gta.thumbs.as_mut().filter(|c| c.has_cover(&t.image())) {
        let cb = on_ready.clone();
        match cache.get_or_request(&t.image_small(), move || cb()) {
            PhotoStatus::Ready(tex, _) => img = Some(tex.clone()),
            PhotoStatus::Loading => waiting = true,
            PhotoStatus::Missing => {}
        }
    }
    if card.started.is_none() && waiting && now - asked < WAIT_IMAGE {
        ctx.request_repaint();
        return;
    }
    let started = *card.started.get_or_insert(now);
    let e = s.trophy_cards.fixed.unwrap_or((now - started).as_secs_f32());
    let style = card.style;
    if e >= TOTAL {
        s.trophy_cards.queue.pop_front();
        ctx.request_repaint();
        return;
    }
    let (a, b) = style.still();
    if s.trophy_cards.fixed.is_none() && !(a..b).contains(&e) {
        ctx.request_repaint();
    }
    let screen = ctx.screen_rect();
    let l = Look { screen, k: (screen.height() / 1080.0).clamp(0.72, 1.25), t, lang, img: img.as_ref() };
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
        kit::image_rect(p, r, CornerRadius::same(round as u8), tex.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    } else {
        cup(p, r.center(), r.height() * 0.62, tier_color(l.t.tier));
    }
}

/// Gris oscura, arriba a la derecha; entra desde el borde. Queda debajo de la barra de la ventana.
fn ps5(p: &mut Painter, l: &Look, v: f32) {
    let k = l.k;
    let (w, h) = (470.0 * k, 104.0 * k);
    let x = l.screen.max.x - w - 24.0 * k + (1.0 - v) * 90.0 * k;
    let y = l.screen.min.y + 58.0 + 20.0 * k;
    p.set_opacity(v);
    let r = Rect::from_min_size(pos2(x, y), vec2(w, h));
    let round = (10.0 * k).round() as u8;
    kit::shadow(p, r, round, 4, 18, rgba(0, 0, 0, 0.45));
    kit::fill(p, r, round, rgba(35, 37, 41, 0.97));
    picture(p, l, Rect::from_min_size(pos2(x + 12.0 * k, y + 12.0 * k), vec2(80.0 * k, 80.0 * k)), 0.0);
    let (tx, tw) = (x + 110.0 * k, w - 128.0 * k);
    text(p, l, (tx, y + 13.0 * k), tw, l.t.name(l.lang), (F::Bold, 23.0), Color32::from_rgb(245, 245, 247));
    cup(p, pos2(tx + 9.5 * k, y + 55.0 * k), 18.0 * k, tier_color(l.t.tier));
    text(p, l, (tx + 28.0 * k, y + 43.0 * k), tw - 28.0 * k, l.t.tier.name(l.lang), (F::Sans, 18.0), Color32::from_rgb(205, 207, 212));
    text(p, l, (tx, y + 69.0 * k), tw, tr(l.lang, "Trofeo obtenido", "Trophy earned"), (F::Sans, 17.0), Color32::from_rgb(160, 163, 170));
}

/// Abajo al centro: aparece un círculo verde, se abre a los lados y al final se cierra.
fn xbox(p: &mut Painter, l: &Look, e: f32) {
    let k = l.k;
    let h = 84.0 * k;
    let line = format!("{} G  -  {}", l.t.g, l.t.name(l.lang));
    let full = (T(F::Bold, 22.0 * k, 0.0).width(p, &line) + h + 52.0 * k).clamp(340.0 * k, 640.0 * k);
    let left = TOTAL - e;
    let open = if left < 0.95 { 1.0 - ease_in((0.95 - left) / 0.45) } else { ease_out((e - 0.55) / 0.45) };
    let pop = if left < 0.35 { 1.0 - ease_in((0.35 - left) / 0.35) } else { ease_out(e / 0.30) };
    let s = h * pop;
    if s < 2.0 {
        return;
    }
    let w = s + (full - h) * open;
    let r = Rect::from_center_size(pos2(l.screen.center().x, l.screen.max.y - 60.0 * k - h * 0.5), vec2(w, s));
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
        text(p, l, (tx, y + 15.0 * k), tw, tr(l.lang, "Logro desbloqueado", "Achievement unlocked"), (F::Sans, 19.0), Color32::from_rgb(214, 218, 214));
        text(p, l, (tx, y + 41.0 * k), tw, &line, (F::Bold, 22.0), Color32::WHITE);
    }
}

/// Sube desde el borde de abajo a la derecha y vuelve a bajar, sin transparencia.
fn steam(p: &Painter, l: &Look, v: f32) {
    let k = l.k;
    let (w, h) = (420.0 * k, 100.0 * k);
    let r = Rect::from_min_size(pos2(l.screen.max.x - w, l.screen.max.y - h * v), vec2(w, h));
    kit::fill(p, r, 0, Color32::from_rgb(23, 26, 33));
    kit::grad(p, r, 0, &[kit::Grad::Linear(180.0, &[(0.0, (42, 71, 94, 0.55)), (1.0, (42, 71, 94, 0.0))])]);
    kit::border(p, r, 0, Color32::from_rgb(61, 68, 80));
    picture(p, l, Rect::from_min_size(r.min + vec2(16.0, 16.0) * k, vec2(68.0, 68.0) * k), 0.0);
    let (tx, tw) = (r.min.x + 102.0 * k, w - 118.0 * k);
    text(p, l, (tx, r.min.y + 24.0 * k), tw, tr(l.lang, "¡Logro desbloqueado!", "Achievement unlocked!"), (F::Sans, 20.0), Color32::WHITE);
    text(p, l, (tx, r.min.y + 52.0 * k), tw, l.t.name(l.lang), (F::Sans, 19.0), Color32::from_rgb(139, 147, 158));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_game_unless_one_is_chosen() {
        let mut c = TrophyCards::default();
        assert_eq!(c.style(), Style::Ps5);
        c.game = Some(Style::Steam);
        assert_eq!(c.style(), Style::Steam);
        c.choice = Some(Style::Xbox);
        assert_eq!(c.style(), Style::Xbox);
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
