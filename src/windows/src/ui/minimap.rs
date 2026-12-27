//! Ventana flotante con el aspecto del minimapa del juego: marco redondeado, camino rosa,
//! destino y norte en el borde. Los controles aparecen al acercar el mouse.

use super::kit::{self, F, T, rgba, white};
use super::{UiActions, UiState};
use crate::camera::Camera;
use crate::i18n::Lang;
use crate::live::PlayerVisual;
use egui::{Color32, CursorIcon, LayerId, Order, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

const PINK: Color32 = Color32::from_rgb(240, 122, 170);
const ROUND: u8 = 9;

/// Lo que calcula la aplicación en cada cuadro para esta ventana.
#[derive(Default)]
pub struct MiniView {
    /// La cámara va detrás del jugador
    pub following: bool,
    pub route: Vec<[f32; 2]>,
    pub meters: f32,
}

fn project(cam: &Camera, ppp: f32, x: f32, y: f32, z: f32) -> Option<Pos2> {
    cam.world_to_screen(glam::Vec3::new(x, z, -y)).map(|s| pos2(s.x / ppp, s.y / ppp))
}

/// Redondea las esquinas del camino (dos pasadas de Chaikin), hasta donde se llega a ver.
fn smooth(route: &[[f32; 2]], reach: f32) -> Vec<[f32; 2]> {
    let mut run = 0.0;
    let end = route.windows(2).position(|w| {
        run += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        run > reach
    });
    let mut v = route[..end.map_or(route.len(), |e| e + 2)].to_vec();
    for _ in 0..2 {
        let n = v.len();
        if n < 3 {
            break;
        }
        let mut out = vec![v[0]];
        for (i, w) in v.windows(2).enumerate() {
            let at = |t: f32| [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
            if i > 0 {
                out.push(at(0.25));
            }
            if i + 2 < n {
                out.push(at(0.75));
            }
        }
        out.push(v[n - 1]);
        v = out;
    }
    v
}

/// Camino como una cinta apoyada en el suelo: se angosta a lo lejos y se desvanece junto al jugador.
fn ribbon(p: &Painter, cam: &Camera, ppp: f32, screen: Rect, v: &MiniView) {
    let reach = cam.distance * 9.0;
    // Tramos cortos: así el recorte detrás de la cámara no se nota
    let step = (cam.distance * 0.06).max(6.0);
    let mut pts: Vec<[f32; 2]> = Vec::new();
    let mut run = 0.0;
    let route = smooth(&v.route, reach);
    for w in route.windows(2) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let l = d[0].hypot(d[1]);
        let n = (l / step).ceil().max(1.0);
        for i in 0..n as usize {
            let t = i as f32 / n;
            pts.push([w[0][0] + d[0] * t, w[0][1] + d[1] * t]);
        }
        run += l;
        if run > reach {
            break;
        }
    }
    if run <= reach {
        pts.extend(route.last());
    }
    let area = screen.expand(60.0);
    let mut parts: Vec<Vec<(Pos2, f32, f32)>> = vec![Vec::new()];
    let mut at = 0.0;
    let mut last: Option<[f32; 2]> = None;
    for q in pts {
        at += last.map_or(0.0, |l: [f32; 2]| (q[0] - l[0]).hypot(q[1] - l[1]));
        last = Some(q);
        let s = project(cam, ppp, q[0], q[1], cam.target.y).filter(|s| area.contains(*s));
        // Ancho en pantalla de media calle en ese punto
        let half = s.map(|s| {
            let eye = cam.eye_position();
            let away = (glam::Vec3::new(q[0], cam.target.y, -q[1]) - eye).length();
            let px = cam.viewport.y / ppp * 0.5 / (crate::camera::FOV_Y_DEG.to_radians() * 0.5).tan() / away;
            (s, (px * 4.2).max(1.6))
        });
        match half {
            Some((s, h)) => {
                let fade = if v.following { ((at - cam.distance * 0.05) / (cam.distance * 0.16)).clamp(0.0, 1.0) } else { 1.0 };
                parts.last_mut().unwrap().push((s, h, fade));
            }
            None if !parts.last().unwrap().is_empty() => parts.push(Vec::new()),
            None => {}
        }
    }
    let edge = Color32::from_rgb(255, 196, 220);
    for part in parts.iter().filter(|p| p.len() > 1) {
        for (grow, col) in [(1.3, edge), (0.0, PINK)] {
            let mut m = egui::Mesh::default();
            for (i, &(s, h, a)) in part.iter().enumerate() {
                let dir = |a: usize, b: usize| (part[b].0 - part[a].0).normalized();
                let before = if i > 0 { dir(i - 1, i) } else { dir(0, 1) };
                let after = if i + 1 < part.len() { dir(i, i + 1) } else { before };
                let mid = (before + after).normalized();
                let mid = if mid == Vec2::ZERO { after } else { mid };
                // En las esquinas la cinta se estira para no afinarse
                let k = (1.0 / mid.dot(after).max(0.55)).min(1.8);
                let n = mid.rot90() * (h + grow) * k;
                let out = mid.rot90() * (h + grow + 0.9) * k;
                let c = col.gamma_multiply(a);
                for (q, c) in [(s - out, Color32::TRANSPARENT), (s - n, c), (s + n, c), (s + out, Color32::TRANSPARENT)] {
                    m.colored_vertex(q, c);
                }
                if i > 0 {
                    let b = i as u32 * 4;
                    for j in 0..3 {
                        m.add_triangle(b - 4 + j, b - 3 + j, b + j);
                        m.add_triangle(b - 3 + j, b + 1 + j, b + j);
                    }
                }
            }
            p.add(m);
        }
    }
}

/// Punto del borde de `r` saliendo de `c` hacia `d`.
fn on_edge(r: Rect, c: Pos2, d: Vec2) -> Pos2 {
    let tx = if d.x > 0.0 { (r.max.x - c.x) / d.x } else if d.x < 0.0 { (r.min.x - c.x) / d.x } else { f32::INFINITY };
    let ty = if d.y > 0.0 { (r.max.y - c.y) / d.y } else if d.y < 0.0 { (r.min.y - c.y) / d.y } else { f32::INFINITY };
    c + d * tx.min(ty).max(0.0)
}

pub fn meters_text(m: f32, lang: Lang) -> String {
    if m < 995.0 {
        return format!("{:.0} m", (m / 10.0).round() * 10.0);
    }
    let km = format!("{:.1} km", m / 1000.0);
    if lang.is_en() { km } else { km.replace('.', ",") }
}

pub fn show(
    ctx: &egui::Context,
    s: &mut UiState,
    lang: Lang,
    player: &PlayerVisual,
    dest: Option<[f32; 2]>,
    cam: &Camera,
    day: f32,
    street: Option<&str>,
    alert: bool,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let ppp = ctx.pixels_per_point().max(0.5);
    let p = ctx.layer_painter(LayerId::new(Order::Background, egui::Id::new("minimap")));
    ribbon(&p, cam, ppp, screen, &s.mini);

    let live = player.active;
    let me = if live { project(cam, ppp, player.disp_x, player.disp_y, player.disp_z.max(0.0)) } else { None };
    let from = me.filter(|m| screen.contains(*m)).unwrap_or(screen.center());
    // Rumbo sobre la pantalla de algo que está para el lado `d` del mapa
    let toward = |d: [f32; 2]| {
        let l = d[0].hypot(d[1]).max(0.001);
        let (dx, dz) = (d[0] / l, -d[1] / l);
        let (sy, cy) = cam.yaw.sin_cos();
        vec2(dx * cy - dz * sy, dx * sy + dz * cy)
    };
    let ring = screen.shrink(15.0);
    let base = if live { [player.disp_x, player.disp_y] } else { [cam.target.x, -cam.target.z] };

    let n = on_edge(ring, from, toward([0.0, 1.0]));
    p.circle_filled(n, 10.5, Color32::from_rgb(22, 22, 28));
    p.circle_stroke(n, 10.5, Stroke::new(1.0_f32, white(0.25)));
    kit::txc(&p, Rect::from_center_size(n, vec2(20.0, 20.0)), "N", T(F::ArialB, 12.0, 0.0), Color32::WHITE);

    if let Some(d) = dest {
        let c = project(cam, ppp, d[0], d[1], cam.target.y)
            .filter(|c| ring.contains(*c))
            .unwrap_or_else(|| on_edge(ring, from, toward([d[0] - base[0], d[1] - base[1]])));
        p.circle_filled(c, 10.0, rgba(40, 12, 28, 0.55));
        p.circle_filled(c, 8.8, Color32::from_rgb(255, 205, 224));
        p.circle_filled(c, 7.2, PINK);
    }
    if let Some(m) = me {
        let (sin, cos) = player.disp_heading_deg.to_radians().sin_cos();
        let a = toward([sin, cos]);
        super::overlays::player_badge(&p, m, a.angle() + std::f32::consts::FRAC_PI_2, 1.0, s.live_connected);
    }

    // Marco
    let near = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|q| screen.contains(q));
    let t = ctx.animate_bool_with_time(egui::Id::new("minimap_ui"), near, 0.16);
    let line = if day > 0.5 { white(0.55) } else { white(0.30) };
    p.rect_stroke(screen, ROUND, Stroke::new(2.0_f32, line), egui::StrokeKind::Inside);

    if dest.is_some() && s.mini.meters > 0.0 {
        let text = meters_text(s.mini.meters, lang);
        let tt = T(F::Semi, 17.0, 0.0);
        let y = 25.0 + 30.0 * t;
        for d in [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(0.0, 1.5)] {
            kit::txl(&p, 16.0 + d.x, y + d.y, &text, tt, rgba(0, 0, 0, 0.45));
        }
        kit::txl(&p, 16.0, y, &text, tt, Color32::WHITE);
    }
    if let Some(street) = street {
        // Si está el aviso de algo cerca, el cartel sube para no taparlo
        let y = screen.max.y - if alert { 66.0 } else { 39.0 };
        super::overlays::street_sign(&p, pos2(12.0, y), street, true);
    }
    if t > 0.01 {
        controls(ctx, s, lang, live, t, actions);
    }
}

/// Aviso del radar en una línea, para no tapar al jugador.
pub fn nearby(ctx: &egui::Context, meters: f32, name: &str) {
    let screen = ctx.screen_rect();
    let p = ctx.layer_painter(LayerId::new(Order::Middle, egui::Id::new("minimap_near")));
    let (dt, nt) = (T(F::Bold, 12.0, 0.0), T(F::Semi, 12.0, 0.0));
    let dist = format!("{meters:.0} m");
    let dw = dt.width(&p, &dist);
    let name = nt.fit(&p, name, screen.width() - 120.0 - dw);
    let w = (dw + 8.0 + nt.width(&p, &name) + 20.0).round();
    let r = Rect::from_min_size(pos2((screen.center().x - w * 0.5).round(), screen.max.y - 30.0), vec2(w, 22.0));
    p.rect_filled(r, 4.0, rgba(24, 24, 34, 0.90));
    let x = kit::txl(&p, r.min.x + 10.0, r.center().y, &dist, dt, PINK).max.x;
    kit::txl(&p, x + 8.0, r.center().y, &name, nt, Color32::WHITE);
}

fn controls(ctx: &egui::Context, s: &mut UiState, lang: Lang, live: bool, t: f32, actions: &mut UiActions) {
    let w = ctx.screen_rect().width();
    let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, 36.0));
    egui::Area::new(egui::Id::new("minimap_bar")).fixed_pos(bar.min).order(Order::Foreground).show(ctx, |ui| {
        ui.multiply_opacity(t);
        let p = ui.painter().clone();
        let top = egui::CornerRadius { nw: ROUND, ne: ROUND, ..Default::default() };
        p.rect_filled(bar, top, rgba(24, 24, 34, 0.94));
        let drag = ui.allocate_rect(bar, Sense::click_and_drag()).on_hover_cursor(CursorIcon::Grab);
        if drag.drag_started_by(egui::PointerButton::Primary) {
            actions.drag_window = true;
        }
        for i in 0..6 {
            p.circle_filled(pos2(16.0 + (i / 2) as f32 * 5.0, 15.5 + (i % 2) as f32 * 5.0), 1.3, white(0.5));
        }
        let cy = 18.0;
        let btn = |ui: &mut Ui, x: f32, icon: &str, on: bool, tip: &str| {
            let r = Rect::from_center_size(pos2(x, cy), vec2(28.0, 26.0));
            let resp = ui.allocate_rect(r, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let p = ui.painter();
            if resp.hovered() {
                kit::fill(p, r, 4, white(0.16));
            }
            kit::svg(p, icon, Rect::from_center_size(r.center(), vec2(16.0, 16.0)), if on { PINK } else { Color32::WHITE });
            resp.on_hover_text(tip).clicked()
        };
        let en = lang.is_en();
        if btn(ui, w - 24.0, "window", false, if en { "Back to the full map" } else { "Volver al mapa completo" }) {
            actions.toggle_floating = true;
        }
        if live && btn(ui, w - 56.0, "follow", s.mini.following, if en { "Follow the player" } else { "Seguir al jugador" }) {
            actions.center_on_player = true;
        }
        // Opacidad, de 35 a 100 %
        let mut pct = (s.float_opacity * 100.0).round();
        let track = Rect::from_center_size(pos2(w - 118.0 - 26.0, cy), vec2(74.0, 3.0));
        let sl = ui.allocate_rect(track.expand2(vec2(7.0, 11.0)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        if let (Some(q), true) = (sl.interact_pointer_pos(), sl.dragged() || sl.clicked()) {
            pct = (35.0 + ((q.x - track.min.x) / track.width()).clamp(0.0, 1.0) * 65.0).round();
            s.float_opacity = pct / 100.0;
            actions.set_float_opacity = Some(s.float_opacity);
        }
        let kx = track.min.x + track.width() * (pct - 35.0) / 65.0;
        kit::fill(&p, track, 1, white(0.25));
        kit::fill(&p, Rect::from_min_max(track.min, pos2(kx, track.max.y)), 1, PINK);
        p.circle_filled(pos2(kx, cy), 5.5, Color32::WHITE);
        kit::txr(&p, w - 74.0, cy, &format!("{pct:.0}%"), T(F::Semi, 11.5, 0.0), white(0.8));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_norte_queda_en_el_borde() {
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0));
        assert_eq!(on_edge(r, pos2(100.0, 70.0), vec2(0.0, -1.0)), pos2(100.0, 0.0));
        assert_eq!(on_edge(r, pos2(100.0, 50.0), vec2(1.0, 0.0)), pos2(200.0, 50.0));
        assert_eq!(meters_text(2607.0, Lang::Es), "2,6 km");
        assert_eq!(meters_text(343.0, Lang::Es), "340 m");
    }
}
