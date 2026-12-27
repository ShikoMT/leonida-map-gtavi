//! Carta coleccionable en 3D: un cuerpo con frente, dorso y canto que se agarra y se gira
//! con el mouse. Sin encontrar se ve gris y apagada; encontrada, a color y con un reflejo
//! del tono de la carta que se mueve con la inclinación.

use super::kit::{self, F, T, rgba, white};
use super::{UiActions, UiState};
use crate::i18n::{I18n, Lang, tr};
use crate::photos::PhotoStatus;
use crate::pois::{PoiDatabase, PoiItem};
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, CursorIcon, Painter, Pos2, Rect, Sense, TextureId, Ui, pos2, vec2};
use std::f32::consts::PI;
use std::sync::Arc;

/// Ancho sobre alto de una cara.
pub const ASPECT: f32 = 400.0 / 573.0;
/// Ancho de una cara dentro de la imagen, que trae frente y dorso uno al lado del otro.
const FACE: f32 = 400.0 / 812.0;
const THICK: f32 = 0.020;
const ROUND: f32 = 0.030;

pub type OnReady = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Default)]
pub struct Pose {
    of: Option<usize>,
    yaw: f32,
    pitch: f32,
    vy: f32,
    vp: f32,
    grab: bool,
}

#[derive(Clone, Copy)]
pub enum Slot {
    Panel,
    Map,
    Big,
}

#[derive(Clone, Copy)]
struct Look {
    grey: Option<TextureId>,
    color: Option<TextureId>,
    /// 0 sin encontrar, 1 encontrada
    found: f32,
    shine: ([f32; 3], f32),
    fine: bool,
}

/// Tono y fuerza del reflejo según el color de la carta.
fn shine_of(img: &str) -> ([f32; 3], f32) {
    let c = img.rsplit('_').nth(1).unwrap_or("");
    let (rgb, k) = match c {
        "gold" => ((255, 214, 96), 0.62),
        "yellow" => ((255, 232, 120), 0.46),
        "silver" => ((226, 238, 255), 0.58),
        "white" => ((255, 255, 255), 0.42),
        "bronze" | "brorange" => ((255, 172, 104), 0.54),
        "orange" => ((255, 176, 92), 0.46),
        "teal" => ((104, 255, 236), 0.50),
        "ltblue" => ((140, 220, 255), 0.48),
        "blue" | "navyblue" => ((112, 164, 255), 0.50),
        "green" => ((128, 255, 164), 0.46),
        "purple" => ((204, 142, 255), 0.50),
        "pink" | "dypink" => ((255, 150, 214), 0.48),
        "red" | "deepred" | "maroon" => ((255, 122, 122), 0.46),
        _ => ((255, 255, 255), 0.22),
    };
    ([rgb.0 as f32, rgb.1 as f32, rgb.2 as f32], k)
}

struct View {
    c: Pos2,
    h: f32,
    sy: f32,
    cy: f32,
    sp: f32,
    cp: f32,
}

impl View {
    fn turn(&self, v: [f32; 3]) -> [f32; 3] {
        let (x, z) = (v[0] * self.cy + v[2] * self.sy, -v[0] * self.sy + v[2] * self.cy);
        [x, v[1] * self.cp - z * self.sp, v[1] * self.sp + z * self.cp]
    }
    /// Punto de la carta (alto 1, y hacia abajo) en la pantalla.
    fn at(&self, v: [f32; 3]) -> Pos2 {
        const D: f32 = 3.4;
        let q = self.turn(v);
        let k = D / (D - q[2]) * self.h;
        self.c + vec2(q[0] * k, q[1] * k)
    }
    /// ¿Se ve una cara con esta normal que pasa por `v`?
    fn sees(&self, n: [f32; 3], v: [f32; 3]) -> bool {
        let (n, v) = (self.turn(n), self.turn(v));
        n[0] * -v[0] + n[1] * -v[1] + n[2] * (3.4 - v[2]) > 0.0
    }
    fn light(&self, n: [f32; 3]) -> f32 {
        let n = self.turn(n);
        (0.60 + 0.43 * (n[0] * -0.24 + n[1] * -0.34 + n[2] * 0.91)).clamp(0.34, 1.0)
    }
}

/// Contorno de la carta con las puntas redondeadas, en sentido horario.
fn outline(steps: usize) -> Vec<([f32; 2], [f32; 2])> {
    let (w, h) = (ASPECT * 0.5, 0.5);
    let mut out = Vec::with_capacity((steps + 1) * 4);
    for (i, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().enumerate() {
        for j in 0..=steps {
            let a = -PI * 0.5 + (i as f32 + j as f32 / steps as f32) * PI * 0.5;
            let n = [a.cos(), a.sin()];
            out.push(([sx * (w - ROUND) + n[0] * ROUND, sy * (h - ROUND) + n[1] * ROUND], n));
        }
    }
    out
}

fn draw(p: &Painter, c: Pos2, h: f32, yaw: f32, pitch: f32, look: &Look) {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let v = View { c, h, sy, cy, sp, cp };
    let half = THICK * 0.5;
    let front = v.sees([0.0, 0.0, 1.0], [0.0, 0.0, half]);
    let rim = outline(if look.fine { 6 } else { 3 });
    let n = rim.len();
    let feather = 1.0 / p.ctx().pixels_per_point();

    // Canto
    let mut side = Mesh::default();
    let near = if front { half } else { -half };
    for i in 0..n {
        let ((a, na), (b, nb)) = (rim[i], rim[(i + 1) % n]);
        let nn = [(na[0] + nb[0]) * 0.5, (na[1] + nb[1]) * 0.5, 0.0];
        if !v.sees(nn, [a[0], a[1], 0.0]) {
            continue;
        }
        let l = v.light(nn);
        let g = |w: f32, x: f32| (x * l * (w * look.found + 0.52 * (1.0 - look.found))) as u8;
        let col = Color32::from_rgb(g(1.0, 238.0), g(1.0, 232.0), g(1.0, 220.0));
        let q = [v.at([a[0], a[1], near]), v.at([b[0], b[1], near]), v.at([b[0], b[1], -near]), v.at([a[0], a[1], -near])];
        let out = {
            let d = (q[2] - q[3]).normalized();
            let o = vec2(d.y, -d.x);
            if o.dot(q[3] - q[0]) >= 0.0 { o } else { -o }
        } * feather;
        let k = side.vertices.len() as u32;
        for pt in q {
            side.colored_vertex(pt, col);
        }
        side.colored_vertex(q[2] + out, Color32::TRANSPARENT);
        side.colored_vertex(q[3] + out, Color32::TRANSPARENT);
        for t in [[0, 1, 2], [0, 2, 3], [3, 2, 4], [3, 4, 5]] {
            side.add_triangle(k + t[0], k + t[1], k + t[2]);
        }
    }
    p.add(side);

    // Cara: filas que se angostan en las puntas, para no necesitar recorte
    let z = near;
    let (cols, inner) = if look.fine { (16, 22) } else { (8, 12) };
    let arc = if look.fine { 6 } else { 3 };
    let mut rows: Vec<(f32, f32)> = Vec::new();
    for j in 0..=arc {
        let a = j as f32 / arc as f32 * PI * 0.5;
        rows.push((-0.5 + ROUND * (1.0 - a.sin()), ROUND * (1.0 - a.cos())));
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    for j in 1..inner {
        rows.push((-0.5 + ROUND + (1.0 - 2.0 * ROUND) * j as f32 / inner as f32, 0.0));
    }
    let top: Vec<_> = rows.iter().take(arc + 1).map(|r| (-r.0, r.1)).rev().collect();
    rows.extend(top);
    let l = v.light([0.0, 0.0, if front { 1.0 } else { -1.0 }]);
    let uv = |x: f32, y: f32| {
        let u = (if front { x } else { -x }) / ASPECT + 0.5;
        let u = (u * FACE).clamp(0.0015, FACE - 0.0015);
        pos2(if front { u } else { 1.0 - FACE + u }, (y + 0.5).clamp(0.001, 0.999))
    };
    let mut grid: Vec<([f32; 2], Pos2)> = Vec::with_capacity(rows.len() * (cols + 1));
    for (y, inset) in &rows {
        let w = ASPECT * 0.5 - inset;
        for i in 0..=cols {
            let x = -w + 2.0 * w * i as f32 / cols as f32;
            grid.push(([x, *y], v.at([x, *y, z])));
        }
    }
    let edge: Vec<Pos2> = rim.iter().map(|r| v.at([r.0[0], r.0[1], z])).collect();
    let face = |tex: TextureId, col: &dyn Fn([f32; 2]) -> Color32, textured: bool| {
        let mut m = Mesh::with_texture(tex);
        let at = |q: [f32; 2]| if textured { uv(q[0], q[1]) } else { WHITE_UV };
        for (q, pos) in &grid {
            m.vertices.push(Vertex { pos: *pos, uv: at(*q), color: col(*q) });
        }
        let s = cols as u32 + 1;
        for r in 0..rows.len() as u32 - 1 {
            for i in 0..cols as u32 {
                let k = r * s + i;
                m.add_triangle(k, k + 1, k + s);
                m.add_triangle(k + 1, k + s + 1, k + s);
            }
        }
        // Borde suavizado
        if textured {
            let k = m.vertices.len() as u32;
            for i in 0..n {
                let (a, b) = (edge[(i + n - 1) % n], edge[(i + 1) % n]);
                let d = (b - a).normalized();
                let mut o = vec2(d.y, -d.x);
                if o.dot(edge[i] - v.c) < 0.0 {
                    o = -o;
                }
                let q = rim[i].0;
                m.vertices.push(Vertex { pos: edge[i], uv: at(q), color: col(q) });
                m.vertices.push(Vertex { pos: edge[i] + o * feather, uv: at(q), color: Color32::TRANSPARENT });
            }
            for i in 0..n as u32 {
                let (a, b) = (k + i * 2, k + (i + 1) % n as u32 * 2);
                m.add_triangle(a, b, a + 1);
                m.add_triangle(b, b + 1, a + 1);
            }
        }
        p.add(m);
    };
    let f = look.found;
    if let Some(t) = look.grey.filter(|_| f < 1.0) {
        let c = Color32::from_gray((l * 255.0) as u8);
        face(t, &|_| c, true);
    }
    if let Some(t) = look.color.filter(|_| f > 0.0) {
        let c = Color32::from_gray((l * 255.0) as u8).gamma_multiply(f);
        face(t, &|_| c, true);
    }
    // Reflejo: una banda ancha y otra fina que corren con la inclinación, y un destello al encontrarla
    if f > 0.0 {
        let ([r, g, b], k) = look.shine;
        let yy = if front { yaw } else { yaw - PI };
        let mid = 0.70 + yy.sin() * 1.15 - pitch * 0.8;
        let flash = if f < 1.0 { (f * PI).sin() } else { 0.0 };
        let sweep = -0.4 + f * 2.2;
        face(
            TextureId::default(),
            &|q| {
                let s = (q[0] / ASPECT + 0.5) * 0.62 + (q[1] + 0.5) * 0.62;
                let bell = |c: f32, w: f32| (-((s - c) / w).powi(2)).exp();
                let a = f * k * (bell(mid, 0.17) + 0.45 * bell(mid + 0.34, 0.05)) + flash * 0.9 * bell(sweep, 0.13);
                let a = (a * 0.85).min(1.0);
                Color32::from_rgba_premultiplied((r * a) as u8, (g * a) as u8, (b * a) as u8, 0)
            },
            false,
        );
    }
}

fn look(ctx: &egui::Context, s: &mut UiState, on_ready: &OnReady, it: &PoiItem, found: bool, fine: bool) -> Option<Look> {
    let img = it.img.as_deref()?;
    let f = ctx.animate_bool_with_time(egui::Id::new(("carta", &it.id)), found, 0.8);
    let cache = s.gta.thumbs.as_mut()?;
    let mut get = |name: String| {
        let cb = on_ready.clone();
        match cache.get_or_request(&name, move || cb()) {
            PhotoStatus::Ready(t, _) => Some(t.id()),
            _ => None,
        }
    };
    let (g, c) = if fine { ("grisg:", "grande:") } else { ("gris:", "chica:") };
    let grey = if f < 1.0 { get(format!("{g}{img}")) } else { None };
    let color = if f > 0.0 { get(format!("{c}{img}")) } else { None };
    (grey.is_some() || color.is_some()).then(|| Look { grey, color, found: f, shine: shine_of(img), fine })
}

pub fn is_card(it: &PoiItem) -> bool {
    it.img.as_deref().is_some_and(|i| i.starts_with("cartas/"))
}

/// Carta de la cuadrícula: solo el frente, con una leve inclinación al pasar el mouse.
pub fn small(p: &Painter, s: &mut UiState, on_ready: &OnReady, it: &PoiItem, found: bool, r: Rect, hover: Option<Pos2>) -> bool {
    let ctx = p.ctx().clone();
    let Some(l) = look(&ctx, s, on_ready, it, found, false) else { return false };
    let t = ctx.animate_bool_with_time(egui::Id::new(("carta_h", &it.id)), hover.is_some(), 0.16);
    let d = hover.map_or(vec2(0.0, 0.0), |h| (h - r.center()) / r.size() * 2.0);
    draw(p, r.center(), r.height() * (1.0 + 0.03 * t), d.x * 0.34 * t, -d.y * 0.26 * t, &l);
    true
}

/// Carta grande que se agarra. Devuelve si le hicieron clic.
#[allow(clippy::too_many_arguments)]
pub fn show(ui: &mut Ui, p: &Painter, s: &mut UiState, on_ready: &OnReady, idx: usize, it: &PoiItem, found: bool, zone: Rect, h: f32, slot: Slot) -> bool {
    let ctx = ui.ctx().clone();
    let c = zone.center();
    let hit = Rect::from_center_size(c, vec2(h * ASPECT, h)).expand(10.0).intersect(zone);
    let resp = ui.interact(hit, ui.id().with(("carta3d", slot as usize)), Sense::click_and_drag());
    let pose = &mut s.cards[slot as usize];
    if pose.of != Some(idx) {
        // Entra girando un poco
        *pose = Pose { of: Some(idx), yaw: -0.75, pitch: 0.12, ..Default::default() };
    }
    let dt = ctx.input(|i| i.stable_dt).min(1.0 / 30.0);
    if resp.dragged_by(egui::PointerButton::Primary) {
        let d = resp.drag_delta();
        let k = 3.4 / h.max(220.0);
        pose.yaw += d.x * k;
        pose.pitch = (pose.pitch - d.y * k).clamp(-1.25, 1.25);
        (pose.vy, pose.vp) = ((d.x * k / dt).clamp(-9.0, 9.0), 0.0);
        pose.grab = true;
    } else {
        pose.grab = false;
        pose.yaw = (pose.yaw + PI).rem_euclid(PI * 2.0) - PI;
        // La ampliada se queda del lado que mires; las demás vuelven al frente
        let mut ty = if matches!(slot, Slot::Big) && pose.yaw.abs() > PI * 0.5 { PI * pose.yaw.signum() } else { 0.0 };
        let mut tp = 0.0;
        if let Some(m) = resp.hover_pos() {
            let d = (m - c) / vec2(h * ASPECT, h) * 2.0;
            ty += d.x.clamp(-1.0, 1.0) * 0.24;
            tp = -d.y.clamp(-1.0, 1.0) * 0.18;
        }
        let (ey, ep) = (ty - pose.yaw, tp - pose.pitch);
        if ey.abs() + ep.abs() > 0.002 || pose.vy.abs() + pose.vp.abs() > 0.01 {
            for _ in 0..4 {
                let dt = dt * 0.25;
                pose.vy += ((ty - pose.yaw) * 95.0 - pose.vy * 14.0) * dt;
                pose.vp += ((tp - pose.pitch) * 95.0 - pose.vp * 14.0) * dt;
                pose.yaw += pose.vy * dt;
                pose.pitch += pose.vp * dt;
            }
            ctx.request_repaint();
        } else {
            (pose.yaw, pose.pitch, pose.vy, pose.vp) = (ty, tp, 0.0, 0.0);
        }
    }
    let (mut yaw, mut pitch, grab) = (pose.yaw, pose.pitch, pose.grab);
    if let Some(y) = s.card_fixed {
        (yaw, pitch) = (y, 0.2);
    }
    let w = h * ASPECT * yaw.cos().abs().max(0.16);
    let sh = Rect::from_center_size(c + vec2(0.0, h * 0.02), vec2(w * 0.92, h * 0.94 * pitch.cos().max(0.3)));
    kit::shadow(p, sh, 8, 10, 28, rgba(0, 0, 0, 0.55));
    match look(&ctx, s, on_ready, it, found, true) {
        Some(l) => draw(p, c, h, yaw, pitch, &l),
        None => kit::fill(p, Rect::from_center_size(c, vec2(h * ASPECT, h)), 6, white(0.05)),
    }
    if grab {
        ctx.set_cursor_icon(CursorIcon::Grabbing);
    } else if resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::Grab);
    }
    resp.clicked()
}

/// La carta ampliada en el centro de la ventana.
#[allow(clippy::too_many_arguments)]
pub fn show_big(ctx: &egui::Context, s: &mut UiState, lang: Lang, i18n: &I18n, pois: &PoiDatabase, found: &std::collections::HashSet<String>, on_ready: &OnReady, actions: &mut UiActions) {
    let Some(idx) = s.card_big else {
        s.cards[Slot::Big as usize] = Pose::default();
        return;
    };
    let Some(it) = pois.items.get(idx).filter(|i| is_card(i)) else {
        s.card_big = None;
        return;
    };
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("carta_grande")).fixed_pos(screen.min).order(egui::Order::Foreground).constrain(false).show(ctx, |ui| {
        let out = ui.allocate_rect(screen, Sense::click());
        let p = ui.painter().clone();
        kit::backdrop(&p, screen, 0.80);
        let h = (screen.height() - 190.0).clamp(220.0, 900.0);
        let zone = Rect::from_center_size(screen.center() - vec2(0.0, 26.0), vec2(screen.width(), h + 40.0));
        let got = found.contains(&it.id);
        show(ui, &p, s, on_ready, idx, it, got, zone, h, Slot::Big);
        let y = zone.center().y + h * 0.5 + 34.0;
        let line = |y: f32| Rect::from_center_size(pos2(screen.center().x, y), vec2(screen.width(), 24.0));
        let name = if it.r.is_empty() { i18n.poi(lang, &it.n).to_owned() } else { format!("{} · {}", i18n.poi(lang, &it.n), i18n.poi(lang, &it.r)) };
        kit::txc(&p, line(y), &name, T(F::Bold, 15.0, 0.0), Color32::WHITE);
        let tip = tr(lang, "Agarrala para girarla · Clic afuera para cerrar", "Grab it to spin it · Click outside to close");
        kit::txc(&p, line(y + 23.0), tip, T(F::Sans, 12.0, 0.0), white(0.6));
        let b = Rect::from_center_size(pos2(screen.center().x, y + 56.0), vec2(190.0, 30.0));
        let label = if got { tr(lang, "✓ Encontrada", "✓ Found") } else { tr(lang, "✓ Marcar encontrada", "✓ Mark as found") };
        if super::poi_card::ibtn(ui, &p, b, label, if got { super::poi_card::S::Found } else { super::poi_card::S::Primary }) {
            actions.toggle_found_poi = Some(idx);
        } else if out.clicked() {
            s.card_big = None;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_side_facing_you_is_drawn() {
        for (yaw, front) in [(0.0_f32, true), (1.0, true), (2.2, false), (PI, false), (-2.5, false)] {
            let v = View { c: pos2(0.0, 0.0), h: 100.0, sy: yaw.sin(), cy: yaw.cos(), sp: 0.0, cp: 1.0 };
            assert_eq!(v.sees([0.0, 0.0, 1.0], [0.0, 0.0, 0.01]), front, "giro {yaw}");
        }
    }

    #[test]
    fn the_shine_follows_the_card_colour() {
        assert_eq!(shine_of("cartas/clbfut_croydon_gold_01a.webp").0[2], 96.0);
        assert!(shine_of("cartas/by_wrestl_bonez_reg_01a.webp").1 < 0.3);
    }
}
