//! Piezas comunes de las ventanas (`.lm-win`, `.lm-seg`, `.lm-btn`, `.lm-rows`, `.lm-badge`...)
//! con los mismos valores que la app actual.

use super::LayoutRecorder;
use super::kit::{self, F, Grad, T, rgba, white};
use egui::{Color32, CornerRadius, CursorIcon, Order, Painter, Rect, Response, Sense, Ui, Vec2, pos2, vec2};

pub const MUTED: Color32 = rgba(232, 224, 255, 0.66);
pub const LINE: Color32 = white(0.09);
pub const LEAD: T = T(F::V600, 13.0, 0.0);
pub const TAB: T = T(F::M700, 12.5, 0.0);
const PINK: kit::C4 = (255, 79, 154, 1.0);
const VIOLET: kit::C4 = (168, 85, 247, 1.0);
pub const PRI: &[(f32, kit::C4)] = &[(0.0, PINK), (0.6, (217, 70, 239, 1.0)), (1.0, VIOLET)];
pub const GO: &[(f32, kit::C4)] = &[
    (0.0, (253, 180, 109, 1.0)),
    (0.22, (243, 149, 117, 1.0)),
    (0.5, (228, 101, 131, 1.0)),
    (0.8, (147, 80, 145, 1.0)),
    (1.0, (89, 65, 155, 1.0)),
];
pub const PINK_VIOLET: &[(f32, kit::C4)] = &[(0.0, PINK), (1.0, VIOLET)];

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x.round(), y.round()), vec2(w.round(), h.round()))
}

pub fn click(ui: &mut Ui, r: Rect) -> Response {
    ui.allocate_rect(r, Sense::click()).on_hover_cursor(CursorIcon::PointingHand)
}

/// Texto de Segoe UI: en el navegador la letra queda un pelo más abajo que el medio de su renglón.
pub fn sys(p: &Painter, x: f32, cy: f32, s: &str, f: F, size: f32, c: Color32) -> Rect {
    kit::txl(p, x, cy + size * 0.064, s, T(f, size, 0.0), c)
}

/// Fondo borroso + capa de la ventana en una sola área. `body` devuelve si hay que cerrar.
/// El clic afuera de la ventana también cierra.
pub fn modal(ctx: &egui::Context, id: &str, body: impl FnOnce(&mut Ui, Painter) -> (Rect, bool)) -> bool {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new(id))
        .fixed_pos(screen.min)
        .order(Order::Tooltip)
        .constrain(false)
        .show(ctx, |ui| {
            let back = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter().clone();
            kit::backdrop(&p, screen, 0.55);
            let (win, close) = body(ui, p);
            let outside = back.clicked()
                && back.interact_pointer_pos().is_some_and(|q| !win.contains(q));
            close || outside
        })
        .inner
}

/// Rectángulo centrado con el alto pedido (o el que entre en la pantalla).
#[derive(Clone, Copy)]
struct Growth {
    tab: usize,
    /// Ya se cambió de pestaña desde que se abrió
    moved: bool,
    screen: egui::Vec2,
    from: (f32, f32),
    to: (f32, f32),
    began: f64,
    pass: u64,
}

const GROW_S: f64 = 0.26;

/// Ventana con pestañas: al cambiar de pestaña el borde de arriba queda quieto y el alto pasa
/// de uno a otro con una animación. Devuelve el lugar y la opacidad del contenido nuevo.
pub fn tabbed(ctx: &egui::Context, id: &str, tab: usize, screen: Rect, w: f32, h: f32) -> (Rect, f32) {
    let key = egui::Id::new(("ventana", id));
    let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());
    let c = centered(screen, w, h);
    let fresh = Growth { tab, moved: false, screen: screen.size(), from: (c.min.y, c.height()), to: (c.min.y, c.height()), began: -9.0, pass };
    let mut g: Growth = ctx.data(|d| d.get_temp(key)).filter(|g: &Growth| pass <= g.pass + 2 && g.screen == screen.size()).unwrap_or(fresh);
    let at = |g: &Growth| {
        let t = ((now - g.began) / GROW_S).clamp(0.0, 1.0) as f32;
        let e = 1.0 - (1.0 - t).powi(3);
        ((g.from.0 + (g.to.0 - g.from.0) * e, g.from.1 + (g.to.1 - g.from.1) * e), t)
    };
    if g.tab != tab {
        g.from = at(&g).0;
        g.began = now;
        g.tab = tab;
        g.moved = true;
    }
    if g.moved {
        // Solo sube si hacia abajo no entra
        let top = g.from.0.min(screen.max.y - 16.0 - c.height()).max(c.min.y.min(g.from.0)).round();
        g.to = (top, c.height());
    } else {
        (g.from, g.to) = (fresh.from, fresh.to);
    }
    g.pass = pass;
    ctx.data_mut(|d| d.insert_temp(key, g));
    let ((y, h), t) = at(&g);
    if t < 1.0 {
        ctx.request_repaint();
    }
    (Rect::from_min_size(pos2(c.min.x, y), vec2(c.width(), h)), t * t * (3.0 - 2.0 * t))
}

/// Ocupa el lugar de la ventana y deja moverla agarrándola de la cabecera. El corrimiento dura
/// mientras la app esté abierta; con doble clic vuelve al centro. Nunca se sale de la pantalla.
pub fn movable(ui: &mut Ui, id: &str, w: Rect) -> Rect {
    let key = egui::Id::new(("corrida", id));
    let screen = ui.ctx().screen_rect();
    let fit = |o: Vec2| {
        let lo = screen.min - w.min;
        let hi = screen.max - w.max;
        vec2(o.x.clamp(lo.x.min(0.0), hi.x.max(0.0)), o.y.clamp(lo.y.min(0.0), hi.y.max(0.0)))
    };
    let saved: Vec2 = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let mut off = fit(saved);
    ui.allocate_rect(w.translate(off), Sense::click());
    let head = Rect::from_min_size(w.min, vec2(w.width(), 71.0_f32.min(w.height()))).translate(off);
    let grab = ui.interact(head, key, Sense::click_and_drag());
    if grab.double_clicked() {
        off = Vec2::ZERO;
        ui.data_mut(|d| d.insert_temp(key, off));
    } else if grab.dragged() {
        off = fit(off + grab.drag_delta());
        ui.data_mut(|d| d.insert_temp(key, off));
    }
    if grab.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    }
    let r = w.translate(off);
    Rect::from_min_size(pos2(r.min.x.round(), r.min.y.round()), r.size())
}

pub fn centered(screen: Rect, w: f32, h: f32) -> Rect {
    let w = w.min(screen.width() - 24.0);
    let h = h.min(screen.height() - 24.0);
    rect((screen.width() - w) * 0.5, (screen.height() - h) * 0.5, w, h)
}

/// `.lm-x`
pub fn close_x(ui: &mut Ui, p: &Painter, r: Rect) -> bool {
    let resp = click(ui, r);
    if resp.hovered() {
        kit::fill(p, r, 9, white(0.08));
    }
    kit::symbol_in(p, r, "✕", T(F::Arial, 16.0, 0.0), if resp.hovered() { Color32::WHITE } else { white(0.75) });
    resp.clicked()
}

/// Cabecera con el pin (71 px). Devuelve si tocaron la cruz.
#[allow(clippy::too_many_arguments)]
pub fn header(ui: &mut Ui, p: &Painter, w: Rect, title: &str, sub: &str, title_id: &str, x_id: &str, rec: &mut LayoutRecorder) -> bool {
    let ico = Rect::from_min_size(pos2(w.min.x + 21.0, w.min.y + 19.0), vec2(30.0, 39.0));
    glow(p, ico.center(), 30.0, (255, 79, 154, 0.34));
    kit::svg(p, "logo", ico, Color32::WHITE);
    let tr = kit::txl(p, w.min.x + 63.0, w.min.y + 30.5, title, T(F::M900, 17.0, 0.17), Color32::WHITE);
    let sr = sys(p, w.min.x + 63.0, w.min.y + 49.3, sub, F::V600, 11.5, MUTED);
    if !title_id.is_empty() {
        rec.record(title_id, Rect::from_min_size(tr.min, vec2(tr.width().max(sr.width()), 20.0)));
    }
    let x = rect(w.max.x - 53.0, w.min.y + 21.6, 34.0, 34.0);
    rec.record(x_id, x);
    close_x(ui, p, x)
}

/// Resplandor redondo suave (los `drop-shadow` de la app actual).
pub fn glow(p: &Painter, c: egui::Pos2, r: f32, col: kit::C4) {
    let g = Rect::from_center_size(c, vec2(r * 2.0, r * 2.0));
    kit::grad(p, g, 0, &[Grad::Radial(0.5, 0.5, 0.5, 0.5, &[
        (0.0, col),
        (0.45, (col.0, col.1, col.2, col.3 * 0.55)),
        (1.0, (col.0, col.1, col.2, 0.0)),
    ])]);
}

pub struct Tab<'a> {
    pub icon: &'a str,
    pub label: &'a str,
    pub id: &'a str,
    /// Punto de estado: `Some((id, listo))`
    pub dot: Option<(&'a str, bool)>,
}

/// Puntito amarillo de "hay algo para actualizar".
pub fn upd_dot(p: &Painter, c: egui::Pos2) {
    p.circle_filled(c, 6.5, Color32::from_rgb(20, 18, 30));
    p.circle_filled(c, 4.5, Color32::from_rgb(255, 207, 86));
}

/// `.lm-seg`: control con pestañas. Devuelve la que tocaron.
pub fn seg(ui: &mut Ui, p: &Painter, r: Rect, tabs: &[Tab], sel: usize, gap: f32, rec: &mut LayoutRecorder) -> Option<usize> {
    kit::fill(p, r, 11, rgba(0, 0, 0, 0.28));
    kit::border(p, r, 11, LINE);
    let n = tabs.len() as f32;
    let room = r.width() - 8.0 - 4.0 * (n - 1.0);
    // Todas iguales; si a alguna no le entra el texto, cada una según el suyo
    let need: Vec<f32> = tabs.iter().map(|t| 16.0 + gap + TAB.width(p, t.label) + if t.dot.is_some() { gap + 7.0 } else { 0.0 }).collect();
    let even = need.iter().all(|&k| k + 12.0 <= room / n);
    let extra = (room - need.iter().sum::<f32>()) / n;
    let mut out = None;
    let mut next = r.min.x + 4.0;
    for (i, t) in tabs.iter().enumerate() {
        let w = if even { room / n } else { need[i] + extra };
        let x0 = next;
        next += w + 4.0;
        let b = Rect::from_min_max(pos2(x0.round(), r.min.y + 4.0), pos2((x0 + w).round(), r.max.y - 4.0));
        if !t.id.is_empty() {
            rec.record(t.id, b);
        }
        let resp = click(ui, b);
        let on = i == sel;
        if on {
            kit::shadow(p, b, 8, 6, 18, rgba(255, 79, 154, 0.35));
            kit::grad(p, b, 8, &[Grad::Linear(100.0, kit::PILL)]);
        }
        let c = if on || resp.hovered() { Color32::WHITE } else { white(0.62) };
        let tail = if t.dot.is_some() { gap + 7.0 } else { 0.0 };
        let tw = TAB.width(p, t.label);
        let inner = Rect::from_min_size(b.min, vec2(b.width() - tail, b.height()));
        kit::icon_label(p, inner, t.icon, 16.0, gap, t.label, TAB, c);
        if let Some((id, ok)) = t.dot {
            let dx = inner.center().x + (16.0 + gap + tw - kit::svg_inset(t.icon) * 16.0) * 0.5 + gap;
            let d = Rect::from_min_size(pos2(dx, b.center().y - 3.5), vec2(7.0, 7.0));
            let col = if ok { (52, 211, 153) } else { (255, 207, 86) };
            glow(p, d.center(), 7.0, (col.0, col.1, col.2, 0.4));
            p.circle_filled(d.center(), 3.5, Color32::from_rgb(col.0, col.1, col.2));
            rec.record(id, d);
        }
        if resp.clicked() && !on {
            out = Some(i);
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
pub enum B {
    /// Rosa a violeta
    Pri,
    /// Atardecer (Jugar)
    Go,
    Plain,
    Danger,
    Warn,
}

/// `.lm-btn`
pub fn btn(ui: &mut Ui, p: &Painter, r: Rect, kind: B, icon: Option<(&str, f32, f32)>, label: &str, t: T) -> bool {
    let resp = click(ui, r);
    let hov = resp.hovered();
    let mut b = r;
    let mut c = Color32::WHITE;
    match kind {
        B::Pri | B::Go => {
            let (stops, s) = if kind == B::Pri { (PRI, (255, 79, 154)) } else { (GO, (228, 101, 131)) };
            if hov {
                b = r.translate(vec2(0.0, -1.0));
            }
            let (dy, blur, a) = if hov { (12, 28, 0.5) } else { (8, 22, 0.32) };
            kit::shadow(p, b, 10, dy, blur, rgba(s.0, s.1, s.2, a));
            kit::grad(p, b, 10, &[Grad::Linear(100.0, stops)]);
        }
        B::Plain => {
            kit::fill(p, b, 10, white(if hov { 0.12 } else { 0.06 }));
            kit::border(p, b, 10, white(0.16));
        }
        B::Danger => {
            kit::fill(p, b, 10, rgba(251, 113, 133, if hov { 0.2 } else { 0.1 }));
            kit::border(p, b, 10, rgba(251, 113, 133, 0.4));
            c = Color32::from_rgb(254, 205, 211);
        }
        B::Warn => {
            kit::fill(p, b, 10, rgba(251, 191, 36, if hov { 0.14 } else { 0.07 }));
            kit::border(p, b, 10, rgba(251, 191, 36, 0.4));
            c = Color32::from_rgb(253, 230, 138);
        }
    }
    if kind == B::Go {
        kit::text_shadow(p, b, icon, label, t);
    }
    match icon {
        Some((i, size, gap)) => kit::icon_label(p, b, i, size, gap, label, t, c),
        None => {
            kit::txc(p, b, label, t, c);
        }
    }
    resp.clicked()
}

/// Botón chico (`.lm-btn.sm`): el ancho sale del texto. Se da el borde derecho.
pub fn btn_sm_right(ui: &mut Ui, p: &Painter, right: f32, cy: f32, label: &str) -> (Rect, bool) {
    let t = T(F::M700, 12.0, 0.0);
    let w = (t.width(p, label) + 26.0).round();
    let r = rect(right - w, cy - 17.0, w, 34.0);
    let c = btn(ui, p, r, B::Plain, None, label, t);
    (r, c)
}

/// `.lm-lbl` (el rótulo en mayúsculas). `y` es el borde de arriba del renglón de 14 px.
pub fn label(p: &Painter, x: f32, y: f32, s: &str) {
    kit::txl(p, x, y + 7.5, &s.to_uppercase(), T(F::M800, 11.0, 0.88), MUTED);
}

/// `.lm-rows`
pub fn rows_box(p: &Painter, r: Rect) {
    kit::fill(p, r, 12, white(0.04));
    kit::border(p, r, 12, LINE);
}

pub fn dark_box(p: &Painter, r: Rect) {
    kit::fill(p, r, 12, rgba(0, 0, 0, 0.28));
    kit::border(p, r, 12, LINE);
}

/// Línea entre filas, de borde a borde.
pub fn row_line(p: &Painter, r: Rect, y: f32) {
    kit::fill(p, Rect::from_min_size(pos2(r.min.x + 1.0, y.round()), vec2(r.width() - 2.0, 1.0)), 0, LINE);
}

/// Título y detalle de una fila (`.lm-tx`). `y` es el borde de arriba de la fila.
pub fn row_text(p: &Painter, x: f32, y: f32, title: &str, sub: &str) {
    kit::txl(p, x, y + 20.0, title, T(F::M700, 13.0, 0.0), Color32::WHITE);
    sys(p, x, y + 38.5, sub, F::V600, 11.5, MUTED);
}

/// `.lm-badge`. `tone`: 0 neutro, 1 bien, 2 atención, 3 mal.
pub fn badge(p: &Painter, right: f32, cy: f32, s: &str, tone: u8, id: &str, rec: &mut LayoutRecorder) {
    let (c, fg) = match tone {
        1 => ((52, 211, 153, 0.15, 0.35), Color32::from_rgb(110, 231, 183)),
        2 => ((255, 207, 86, 0.12, 0.32), Color32::from_rgb(253, 230, 138)),
        3 => ((251, 113, 133, 0.14, 0.35), Color32::from_rgb(253, 164, 175)),
        _ => ((255, 255, 255, 0.08, 0.12), white(0.78)),
    };
    let t = T(F::V700, 11.0, 0.0);
    let w = (t.width(p, s) + 20.0).round();
    let r = rect(right - w, cy - 11.5, w, 23.0);
    rec.record(id, r);
    kit::fill(p, r, 11, rgba(c.0, c.1, c.2, c.3));
    kit::border(p, r, 11, rgba(c.0, c.1, c.2, c.4));
    kit::txc(p, r, s, t, fg);
}

/// `.lm-pathbox`: ícono, ruta y botón. Devuelve si tocaron el botón.
#[allow(clippy::too_many_arguments)]
pub fn path_box(ui: &mut Ui, p: &Painter, r: Rect, icon: &str, path: &str, button: &str, ids: (&str, &str), rec: &mut LayoutRecorder) -> bool {
    dark_box(p, r);
    kit::svg(p, icon, rect(r.min.x + 13.0, r.center().y - 9.0, 18.0, 18.0), MUTED);
    let (b, clicked) = btn_sm_right(ui, p, r.max.x - 8.0, r.center().y, button);
    let x = r.min.x + 41.0;
    let max = b.min.x - 10.0 - x;
    let t = T(F::Mono, 12.0, 0.0);
    rec.record(ids.0, rect(x, r.center().y - 7.0, max, 14.0));
    rec.record(ids.1, b);
    kit::txl(p, x, r.center().y, &t.fit(p, path, max), t, Color32::from_rgb(236, 230, 255));
    clicked
}

/// Alto de una tarjeta (`.lm-card`) según los renglones del texto.
pub fn card_h(p: &Painter, w: f32, text: &str) -> f32 {
    let g = kit::para_galley(p, w - 78.0, 18.45, &card_spans(text));
    (52.0 + 18.45 * g.rows.len() as f32).max(66.0)
}

fn card_spans(s: &str) -> Vec<(String, T, Color32)> {
    kit::rich(s, (T(F::V600, 12.3, 0.0), MUTED), (T(F::V600, 12.3, 0.0), Color32::WHITE))
}

/// `.lm-card`
pub fn card(ui: &mut Ui, p: &Painter, r: Rect, icon: &str, ic: Color32, title: &str, text: &str) {
    let hov = ui.rect_contains_pointer(r);
    kit::fill(p, r, 12, white(if hov { 0.07 } else { 0.04 }));
    kit::border(p, r, 12, white(if hov { 0.16 } else { 0.09 }));
    let b = rect(r.min.x + 15.0, r.min.y + 15.0, 36.0, 36.0);
    kit::fill(p, b, 10, white(0.07));
    kit::svg(p, icon, Rect::from_center_size(b.center(), vec2(18.0, 18.0)), ic);
    kit::txl(p, r.min.x + 63.0, r.min.y + 24.0, title, T(F::M800, 13.5, 0.0), Color32::WHITE);
    kit::para(p, pos2(r.min.x + 63.0, r.min.y + 37.0), r.width() - 78.0, 18.45, &card_spans(text));
}

/// Ancho de las tarjetas de un renglón: una sola lo ocupa entero.
fn card_w(w: f32, n: usize) -> f32 {
    if n == 1 { w } else { (w - 10.0) * 0.5 }
}

/// Tarjetas de a dos por renglón. Devuelve el alto total.
pub fn cards(ui: &mut Ui, p: &Painter, x: f32, y: f32, w: f32, list: &[(&str, Color32, &str, &str)]) -> f32 {
    let mut cy = y;
    for pair in list.chunks(2) {
        let cw = card_w(w, pair.len());
        let h = pair.iter().map(|c| card_h(p, cw, c.3)).fold(0.0, f32::max);
        for (i, c) in pair.iter().enumerate() {
            let r = Rect::from_min_max(
                pos2((x + i as f32 * (cw + 10.0)).round(), cy.round()),
                pos2((x + i as f32 * (cw + 10.0) + cw).round(), (cy + h).round()),
            );
            card(ui, p, r, c.0, c.1, c.2, c.3);
        }
        cy += h + 10.0;
    }
    cy - 10.0 - y
}

pub fn cards_h(p: &Painter, w: f32, list: &[(&str, Color32, &str, &str)]) -> f32 {
    list.chunks(2)
        .map(|pair| pair.iter().map(|c| card_h(p, card_w(w, pair.len()), c.3)).fold(0.0, f32::max) + 10.0)
        .sum::<f32>()
        - 10.0
}

/// Texto de presentación (`.lm-lead`).
pub fn lead(s: &str) -> Vec<(String, T, Color32)> {
    kit::rich(s, (LEAD, MUTED), (T(F::V600, 13.0, 0.0), Color32::WHITE))
}

pub fn lead_h(p: &Painter, w: f32, s: &str) -> f32 {
    19.5 * kit::para_galley(p, w, 19.5, &lead(s)).rows.len() as f32
}

fn tip_spans(s: &str) -> Vec<(String, T, Color32)> {
    kit::rich(s, (T(F::V600, 12.5, 0.0), white(0.85)), (T(F::V700, 12.5, 0.0), Color32::WHITE))
}

pub fn tip_h(p: &Painter, w: f32, icon: bool, s: &str) -> f32 {
    let tw = if icon { w - 58.0 } else { w - 30.0 };
    26.0 + 18.75 * kit::para_galley(p, tw, 18.75, &tip_spans(s)).rows.len() as f32
}

pub fn tip_bg(p: &Painter, r: Rect) {
    kit::grad(p, r, 12, &[Grad::Linear(135.0, &[(0.0, (255, 79, 154, 0.12)), (1.0, (168, 85, 247, 0.10))])]);
    kit::border(p, r, 12, rgba(255, 120, 190, 0.3));
}

/// `.lm-tip`
pub fn tip(p: &Painter, r: Rect, icon: Option<(&str, Color32)>, s: &str) {
    tip_bg(p, r);
    let mut x = r.min.x + 15.0;
    if let Some((i, c)) = icon {
        kit::svg(p, i, rect(x, r.center().y - 9.0, 18.0, 18.0), c);
        x += 28.0;
    }
    let g = kit::para_galley(p, r.max.x - 15.0 - x, 18.75, &tip_spans(s));
    p.galley(pos2(x, (r.center().y - g.size().y * 0.5).round()), g, Color32::WHITE);
}

/// `.lm-foot`: banda de abajo. Devuelve su rectángulo.
pub fn foot(p: &Painter, w: Rect, h: f32) -> Rect {
    let f = Rect::from_min_max(pos2(w.min.x + 1.0, w.max.y - 1.0 - h), w.max - vec2(1.0, 1.0));
    kit::fill(p, f, CornerRadius { nw: 0, ne: 0, sw: 13, se: 13 }, rgba(0, 0, 0, 0.15));
    kit::fill(p, Rect::from_min_size(f.min, vec2(f.width(), 1.0)), 0, LINE);
    f
}

/// `kbd`: tecla con centro en `cy`. Devuelve el ancho.
pub fn key(p: &Painter, x: f32, cy: f32, s: &str) -> f32 {
    let t = T(F::M700, 11.5, 0.0);
    let w = key_w(p, s);
    let r = Rect::from_min_size(pos2(x.round(), (cy - 11.0).round()), vec2(w, 22.0));
    kit::fill(p, r.translate(vec2(0.0, 2.0)), 7, rgba(0, 0, 0, 0.35));
    kit::grad(p, r, 7, &[Grad::Linear(180.0, &[(0.0, (255, 255, 255, 0.14)), (1.0, (255, 255, 255, 0.06))])]);
    kit::border(p, r, 7, white(0.14));
    kit::txc(p, r, s, t, Color32::WHITE);
    w
}

pub fn key_w(p: &Painter, s: &str) -> f32 {
    (T(F::M700, 11.5, 0.0).width(p, s) + 16.0).max(26.0).round()
}

/// Tilde dibujada, centrada en `c`.
pub fn check(p: &Painter, c: egui::Pos2, k: f32, st: egui::Stroke) {
    p.add(egui::Shape::line(
        vec![c + vec2(-4.0 * k, 0.0), c + vec2(-1.2 * k, 2.8 * k), c + vec2(4.0 * k, -2.8 * k)],
        st,
    ));
}

/// Cuánto se movió el contenido al arrastrarlo con el botón izquierdo, con un poco de envión al soltar.
/// Un clic que se movió más de 6 px deja de ser clic, así que no choca con los botones de adentro.
pub fn drag_scroll(ui: &Ui, key: egui::Id, body: Rect) -> egui::Vec2 {
    let vk = key.with("v");
    let (down, drag, from, d, dt, vel) = ui.input(|i| {
        let p = &i.pointer;
        (p.primary_down(), p.is_decidedly_dragging(), p.press_origin(), p.delta(), i.stable_dt.min(0.05), p.velocity())
    });
    let mine = from.is_some_and(|q| body.contains(q)) && ui.is_enabled();
    if down && mine {
        ui.data_mut(|m| m.insert_temp(vk, if drag { vel } else { egui::Vec2::ZERO }));
        if drag {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            return d;
        }
        return egui::Vec2::ZERO;
    }
    let v: egui::Vec2 = ui.data(|m| m.get_temp(vk)).unwrap_or_default();
    if down || v.length() < 25.0 {
        if v != egui::Vec2::ZERO {
            ui.data_mut(|m| m.remove::<egui::Vec2>(vk));
        }
        return egui::Vec2::ZERO;
    }
    ui.data_mut(|m| m.insert_temp(vk, v * (-5.5 * dt).exp()));
    ui.ctx().request_repaint();
    v * dt
}

/// Cuerpo con desplazamiento cuando la ventana no entra en la pantalla.
/// Devuelve cuánto hay que subir el contenido.
pub fn scroll(ui: &mut Ui, id: &str, body: Rect, content: f32) -> f32 {
    let max = (content - body.height()).max(0.0);
    let key = egui::Id::new(id).with("scroll");
    let mut off: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
    if max > 0.0 && ui.rect_contains_pointer(body) {
        off -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    if max > 0.0 && id.starts_with("gta_") {
        off -= drag_scroll(ui, key, body).y;
    }
    off = off.clamp(0.0, max).round();
    ui.data_mut(|d| d.insert_temp(key, off));
    super::nav::list(body, key, off, max);
    if max > 0.0 {
        let h = (body.height() * body.height() / content).max(30.0);
        let y = body.min.y + (body.height() - h) * off / max;
        kit::fill(&ui.painter().clone(), Rect::from_min_size(pos2(body.max.x - 6.0, y), vec2(6.0, h)), 3, white(0.16));
    }
    off
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput, Pos2};

    /// Un cuadro con esos eventos; devuelve dónde quedó la ventana.
    fn frame(ctx: &egui::Context, t: f64, events: Vec<Event>) -> Rect {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0));
        let mut out = Rect::NOTHING;
        let input = RawInput { screen_rect: Some(screen), time: Some(t), events, ..Default::default() };
        let _ = ctx.run(input, |ctx| {
            egui::Area::new(egui::Id::new("prueba")).fixed_pos(screen.min).constrain(false).show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click());
                out = movable(ui, "prueba", centered(screen, 400.0, 300.0));
            });
        });
        out
    }

    fn press(p: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn drag(ctx: &egui::Context, t: f64, a: Pos2, b: Pos2) -> Rect {
        frame(ctx, t, vec![Event::PointerMoved(a)]);
        frame(ctx, t + 0.05, vec![press(a, true)]);
        frame(ctx, t + 0.10, vec![Event::PointerMoved(a + (b - a) * 0.5)]);
        frame(ctx, t + 0.15, vec![Event::PointerMoved(b)]);
        frame(ctx, t + 0.20, vec![press(b, false)]);
        frame(ctx, t + 0.25, vec![])
    }

    #[test]
    fn windows_move_by_the_header_and_stay_on_screen() {
        let ctx = egui::Context::default();
        let start = frame(&ctx, 0.0, vec![]);
        assert_eq!(start.min, pos2(300.0, 200.0));
        // Desde la cabecera se mueve lo mismo que el mouse
        let r = drag(&ctx, 1.0, pos2(400.0, 220.0), pos2(500.0, 270.0));
        assert_eq!(r.min, pos2(400.0, 250.0));
        // Desde el cuerpo no
        assert_eq!(drag(&ctx, 2.0, pos2(500.0, 450.0), pos2(300.0, 400.0)), r);
        // Contra el borde queda entera adentro
        let r = drag(&ctx, 3.0, pos2(500.0, 270.0), pos2(-900.0, -900.0));
        assert_eq!(r.min, pos2(0.0, 0.0));
        // Doble clic: vuelve al centro
        let p = pos2(100.0, 20.0);
        frame(&ctx, 5.0, vec![Event::PointerMoved(p)]);
        for i in 0..4 {
            frame(&ctx, 5.05 + i as f64 * 0.05, vec![press(p, i % 2 == 0)]);
        }
        assert_eq!(frame(&ctx, 5.4, vec![]), start);
    }
}
