//! 3D collectible card renderer ported from `referencia/app_pc/src/ui/card3d.rs`.
//! Supports finger-drag rotation with spring physics, front/back/edge rendering,
//! grayscale unfound vs color + dynamic angled metallic shine when found, and full-screen big view!

use super::kit::{self, F, T, rgba, white};
use crate::i18n::{I18n, Lang, tr};
use crate::photos_mobile::{MobilePhotoCache, PhotoStatus};
use crate::pois::PoiItem;
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Order, Painter, Pos2, Rect, Sense, TextureId, Ui, pos2, vec2};
use std::f32::consts::PI;

pub const ASPECT: f32 = 400.0 / 573.0;
pub const FACE: f32 = 400.0 / 812.0;
const THICK: f32 = 0.020;
const ROUND: f32 = 0.030;

#[derive(Clone, Default)]
pub struct CardPose {
    pub of: Option<usize>,
    pub yaw: f32,
    pub pitch: f32,
    pub vy: f32,
    pub vp: f32,
    pub grab: bool,
}

#[derive(Clone, Copy)]
struct Look {
    grey: Option<TextureId>,
    color: Option<TextureId>,
    found: f32,
    shine: ([f32; 3], f32),
}

pub fn is_card(it: &PoiItem) -> bool {
    it.img.as_deref().is_some_and(|i| i.starts_with("cartas/"))
}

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
        let (x, z) = (
            v[0] * self.cy + v[2] * self.sy,
            -v[0] * self.sy + v[2] * self.cy,
        );
        [x, v[1] * self.cp - z * self.sp, v[1] * self.sp + z * self.cp]
    }
    fn at(&self, v: [f32; 3]) -> Pos2 {
        const D: f32 = 3.4;
        let q = self.turn(v);
        let k = D / (D - q[2]) * self.h;
        self.c + vec2(q[0] * k, q[1] * k)
    }
    fn sees(&self, n: [f32; 3], v: [f32; 3]) -> bool {
        let (n, v) = (self.turn(n), self.turn(v));
        n[0] * -v[0] + n[1] * -v[1] + n[2] * (3.4 - v[2]) > 0.0
    }
    fn light(&self, n: [f32; 3]) -> f32 {
        let n = self.turn(n);
        (0.60 + 0.43 * (n[0] * -0.24 + n[1] * -0.34 + n[2] * 0.91)).clamp(0.34, 1.0)
    }
}

fn outline(steps: usize) -> Vec<([f32; 2], [f32; 2])> {
    let (w, h) = (ASPECT * 0.5, 0.5);
    let mut out = Vec::with_capacity((steps + 1) * 4);
    for (i, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]
        .into_iter()
        .enumerate()
    {
        for j in 0..=steps {
            let a = -PI * 0.5 + (i as f32 + j as f32 / steps as f32) * PI * 0.5;
            let n = [a.cos(), a.sin()];
            out.push((
                [sx * (w - ROUND) + n[0] * ROUND, sy * (h - ROUND) + n[1] * ROUND],
                n,
            ));
        }
    }
    out
}

fn draw_card_mesh(p: &Painter, c: Pos2, h: f32, yaw: f32, pitch: f32, look: &Look) {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let v = View { c, h, sy, cy, sp, cp };
    let half = THICK * 0.5;
    let front = v.sees([0.0, 0.0, 1.0], [0.0, 0.0, half]);
    let rim = outline(4);
    let n = rim.len();
    let feather = 1.0 / p.ctx().pixels_per_point().max(1.0);

    // Card edge thickness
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
        let q = [
            v.at([a[0], a[1], near]),
            v.at([b[0], b[1], near]),
            v.at([b[0], b[1], -near]),
            v.at([a[0], a[1], -near]),
        ];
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

    // Front or back face
    let z = near;
    let (cols, inner, arc) = (12, 16, 4);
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
        pos2(
            if front { u } else { 1.0 - FACE + u },
            (y + 0.5).clamp(0.001, 0.999),
        )
    };
    let mut grid: Vec<([f32; 2], Pos2)> = Vec::with_capacity(rows.len() * (cols + 1));
    for (y, inset) in &rows {
        let w = ASPECT * 0.5 - inset;
        for i in 0..=cols {
            let x = -w + 2.0 * w * i as f32 / cols as f32;
            grid.push(([x, *y], v.at([x, *y, z])));
        }
    }
    let face = |tex: TextureId, col: &dyn Fn([f32; 2]) -> Color32, textured: bool| {
        let mut m = Mesh::with_texture(tex);
        let at = |q: [f32; 2]| if textured { uv(q[0], q[1]) } else { WHITE_UV };
        for (q, pos) in &grid {
            m.vertices.push(Vertex {
                pos: *pos,
                uv: at(*q),
                color: col(*q),
            });
        }
        let s = cols as u32 + 1;
        for r in 0..rows.len() as u32 - 1 {
            for i in 0..cols as u32 {
                let k = r * s + i;
                m.add_triangle(k, k + 1, k + s);
                m.add_triangle(k + 1, k + s + 1, k + s);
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
                let a = f * k * (bell(mid, 0.17) + 0.45 * bell(mid + 0.34, 0.05))
                    + flash * 0.9 * bell(sweep, 0.13);
                let a = (a * 0.85).min(1.0);
                Color32::from_rgba_premultiplied((r * a) as u8, (g * a) as u8, (b * a) as u8, 0)
            },
            false,
        );
    }
}

fn load_look(
    ctx: &egui::Context,
    photos: &mut MobilePhotoCache,
    it: &PoiItem,
    found: bool,
    wake: impl Fn() + Send + Sync + Clone + 'static,
) -> Option<Look> {
    let img = it.img.as_deref()?;
    let f = ctx.animate_bool_with_time(egui::Id::new(("carta", &it.id)), found, 0.7);
    let grey = if f < 1.0 {
        let w = wake.clone();
        match photos.get_or_request(&format!("gris:{img}"), move || w()) {
            PhotoStatus::Ready(t, _) => Some(t.id()),
            _ => None,
        }
    } else {
        None
    };
    let color = if f > 0.0 {
        let w = wake.clone();
        match photos.get_or_request(img, move || w()) {
            PhotoStatus::Ready(t, _) => Some(t.id()),
            _ => None,
        }
    } else {
        None
    };
    (grey.is_some() || color.is_some()).then(|| Look {
        grey,
        color,
        found: f,
        shine: shine_of(img),
    })
}

/// Interactive 3D card inside the POI card or full-screen lightbox.
/// Returns `(clicked, still_animating)`.
#[allow(clippy::too_many_arguments)]
pub fn show_card_3d(
    ui: &mut Ui,
    p: &Painter,
    pose: &mut CardPose,
    photos: &mut MobilePhotoCache,
    idx: usize,
    it: &PoiItem,
    found: bool,
    zone: Rect,
    h: f32,
    keep_back: bool,
    id_salt: &str,
    wake: impl Fn() + Send + Sync + Clone + 'static,
) -> (bool, bool) {
    let ctx = ui.ctx().clone();
    let c = zone.center();
    let hit = Rect::from_center_size(c, vec2(h * ASPECT, h))
        .expand(12.0)
        .intersect(zone);
    let resp = ui.interact(hit, ui.id().with((id_salt, idx)), Sense::click_and_drag());
    if pose.of != Some(idx) {
        *pose = CardPose {
            of: Some(idx),
            yaw: -0.70,
            pitch: 0.12,
            ..Default::default()
        };
    }

    let dt = ctx.input(|i| i.stable_dt).clamp(0.004, 1.0 / 30.0);
    let mut animating = false;
    if resp.dragged() {
        let d = resp.drag_delta();
        let k = 3.8 / h.max(180.0);
        pose.yaw += d.x * k;
        pose.pitch = (pose.pitch - d.y * k).clamp(-1.25, 1.25);
        pose.vy = (d.x * k / dt).clamp(-9.0, 9.0);
        pose.vp = 0.0;
        pose.grab = true;
        animating = true;
    } else {
        pose.grab = false;
        pose.yaw = (pose.yaw + PI).rem_euclid(PI * 2.0) - PI;
        let ty = if keep_back && pose.yaw.abs() > PI * 0.5 {
            PI * pose.yaw.signum()
        } else {
            0.0
        };
        let tp = 0.0;
        let (ey, ep) = (ty - pose.yaw, tp - pose.pitch);
        if ey.abs() + ep.abs() > 0.002 || pose.vy.abs() + pose.vp.abs() > 0.01 {
            for _ in 0..4 {
                let sdt = dt * 0.25;
                pose.vy += ((ty - pose.yaw) * 95.0 - pose.vy * 14.0) * sdt;
                pose.vp += ((tp - pose.pitch) * 95.0 - pose.vp * 14.0) * sdt;
                pose.yaw += pose.vy * sdt;
                pose.pitch += pose.vp * sdt;
            }
            animating = true;
        } else {
            pose.yaw = ty;
            pose.pitch = tp;
            pose.vy = 0.0;
            pose.vp = 0.0;
        }
    }

    let w = h * ASPECT * pose.yaw.cos().abs().max(0.16);
    let sh = Rect::from_center_size(
        c + vec2(0.0, h * 0.02),
        vec2(w * 0.92, h * 0.94 * pose.pitch.cos().max(0.3)),
    );
    kit::shadow(p, sh, 8, 10, 24, rgba(0, 0, 0, 0.55));

    match load_look(&ctx, photos, it, found, wake) {
        Some(l) => draw_card_mesh(p, c, h, pose.yaw, pose.pitch, &l),
        None => {
            let box_r = Rect::from_center_size(c, vec2(h * ASPECT, h));
            kit::fill(p, box_r, 8, white(0.06));
            kit::border(p, box_r, 8, white(0.14));
        }
    }
    (resp.clicked(), animating)
}

/// Full-screen 3D card modal (finger-rotatable 360° with front & back).
/// Returns `(close, toggle_found, still_animating)`.
#[allow(clippy::too_many_arguments)]
pub fn show_big_card_modal(
    ctx: &egui::Context,
    pose: &mut CardPose,
    photos: &mut MobilePhotoCache,
    lang: Lang,
    i18n: &I18n,
    idx: usize,
    it: &PoiItem,
    found: bool,
    safe_bottom_dp: f32,
    wake: impl Fn() + Send + Sync + Clone + 'static,
) -> (bool, bool, bool) {
    let screen = ctx.screen_rect();
    let mut close = false;
    let mut toggle_found = false;
    let mut anim = false;

    egui::Area::new(egui::Id::new("big_card_3d_modal"))
        .fixed_pos(screen.min)
        .order(Order::Tooltip)
        .constrain(false)
        .show(ctx, |ui| {
            let bg_resp = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter().clone();
            kit::backdrop(&p, screen, 0.84);

            let card_h = (screen.height() - 220.0 - safe_bottom_dp).clamp(200.0, 440.0);
            let zone = Rect::from_center_size(
                pos2(screen.center().x, screen.center().y - 34.0),
                vec2(screen.width() - 24.0, card_h + 36.0),
            );
            let (_, a) = show_card_3d(
                ui,
                &p,
                pose,
                photos,
                idx,
                it,
                found,
                zone,
                card_h,
                true,
                "card_big",
                wake,
            );
            anim = a;

            let y = zone.center().y + card_h * 0.5 + 26.0;
            let name = i18n.poi(lang, &it.n);
            kit::txc(
                &p,
                Rect::from_center_size(pos2(screen.center().x, y), vec2(screen.width() - 32.0, 24.0)),
                name,
                T(F::M800, 15.0, 0.0),
                Color32::WHITE,
            );
            let tip = tr(
                lang,
                "Arrastrá para girarla · Tocá afuera para cerrar",
                "Drag to spin · Tap outside to close",
            );
            kit::txc(
                &p,
                Rect::from_center_size(pos2(screen.center().x, y + 22.0), vec2(screen.width() - 32.0, 20.0)),
                tip,
                T(F::M600, 11.5, 0.0),
                white(0.65),
            );

            let btn_r = Rect::from_center_size(pos2(screen.center().x, y + 60.0), vec2(210.0, 42.0));
            let btn_resp = ui.allocate_rect(kit::touch_rect(btn_r), Sense::click());
            if found {
                kit::fill(&p, btn_r, 10, rgba(73, 209, 160, 0.22));
                kit::border(&p, btn_r, 10, kit::ACCENT_TEAL);
            } else {
                kit::grad(&p, btn_r, 10, &[kit::Grad::Linear(100.0, kit::PRI)]);
            }
            let lbl = if found {
                tr(lang, "Encontrada", "Found")
            } else {
                tr(lang, "Marcar encontrada", "Mark found")
            };
            kit::check_label(&p, btn_r, lbl, T(F::M700, 13.0, 0.0), Color32::WHITE);
            if btn_resp.clicked() {
                toggle_found = true;
            } else if bg_resp.clicked() {
                close = true;
            }
        });

    (close, toggle_found, anim)
}
