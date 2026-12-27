//! Animated startup intro (`#lm-splash` of the current app): same drawings, timings and curves.
//! The vector layers are rasterised once in background threads and then only moved, scaled and faded.

use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use egui::{Color32, ColorImage, Mesh, Order, Painter, Pos2, Rect, Sense, Shape, TextureHandle, TextureOptions, pos2, vec2};

use super::UiState;
use super::kit::{self, F, Grad, T};
use crate::i18n::{I18n, Lang};

const LOGO: &str = include_str!("../../recursos/intro/logo.svg");
const OUTLINE: &str = include_str!("../../recursos/intro/contorno.txt");
const LEONIDA: &str = include_str!("../../recursos/intro/leonida.txt");
const MAP: &str = include_str!("../../recursos/intro/map.txt");
const SUB_ES: &str = include_str!("../../recursos/intro/sub_es.txt");
const SUB_EN: &str = include_str!("../../recursos/intro/sub_en.txt");

/// The whole animation (pin + letters) before it may leave, and the safety limit.
const MIN_S: f32 = 3.7;
const MAX_S: f32 = 15.0;
const FADE_S: f32 = 0.6;

/// Emblem drawings are 512 units wide, rasterised with this margin around for the glows.
const PAD: f32 = 200.0;
const VB: f32 = 512.0 + PAD * 2.0;
/// Letters: 425.26 x 99.64 units plus margin.
const TW: f32 = 425.26;
const TH: f32 = 99.64;
const TPAD: f32 = 40.0;

/// Pre-blurred versions (CSS px) that get cross-faded to animate `filter: blur()`.
const BLURS: [f32; 7] = [0.0, 0.8, 2.2, 4.5, 8.0, 12.5, 18.0];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Layer {
    Glow(usize),
    Sweep(usize),
    Logo(usize),
    LogoBright,
    Letters(usize),
    LettersShadow(usize),
}

pub struct SplashArt {
    rx: Receiver<(Layer, ColorImage)>,
    pending: usize,
    tex: Vec<(Layer, TextureHandle)>,
    /// Outline points (emblem units) with their distance along the path.
    path: Vec<(Pos2, f32)>,
}

fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let f = |a: f32, b: f32, t: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let m = (lo + hi) * 0.5;
        if f(x1, x2, m) < x { lo = m } else { hi = m }
    }
    f(y1, y2, (lo + hi) * 0.5)
}

type Curve = (f32, f32, f32, f32);

/// CSS keyframes: the curve is applied inside each pair of stops.
fn keys(stops: &[(f32, f32)], c: Curve, t: f32) -> f32 {
    for w in stops.windows(2) {
        if t < w[1].0 {
            let k = bezier(c.0, c.1, c.2, c.3, (t - w[0].0) / (w[1].0 - w[0].0));
            return w[0].1 + (w[1].1 - w[0].1) * k;
        }
    }
    stops[stops.len() - 1].1
}

/// `animation: <dur> <curve> <delay> forwards`, as 0..1 progress.
fn tween(t: f32, delay: f32, dur: f32, c: Curve) -> f32 {
    bezier(c.0, c.1, c.2, c.3, (t - delay) / dur)
}

fn raster(svg: &str, w: u32, h: u32) -> ColorImage {
    let blank = ColorImage::new([w as usize, h as usize], Color32::TRANSPARENT);
    let Ok(tree) = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()) else { return blank };
    let Some(mut pm) = resvg::tiny_skia::Pixmap::new(w, h) else { return blank };
    let tf = resvg::tiny_skia::Transform::from_scale(w as f32 / tree.size().width(), h as f32 / tree.size().height());
    resvg::render(&tree, tf, &mut pm.as_mut());
    ColorImage {
        size: [w as usize, h as usize],
        pixels: pm
            .pixels()
            .iter()
            .map(|c| Color32::from_rgba_premultiplied(c.red(), c.green(), c.blue(), c.alpha()))
            .collect(),
    }
}

/// CSS `brightness(b) saturate(s)` on a premultiplied image.
fn tone(img: &mut ColorImage, b: f32, s: f32) {
    for p in &mut img.pixels {
        let a = p.a() as f32;
        let c = [p.r(), p.g(), p.b()].map(|v| (v as f32 * b).min(a));
        let l = 0.213 * c[0] + 0.715 * c[1] + 0.072 * c[2];
        let [r, g, bl] = c.map(|v| (l + (v - l) * s).round().clamp(0.0, a) as u8);
        *p = Color32::from_rgba_premultiplied(r, g, bl, p.a());
    }
}

fn letters_of(i: usize) -> &'static str {
    [LEONIDA, MAP, SUB_ES, SUB_EN][i]
}

fn svg_of(layer: Layer, w: f32) -> String {
    let u = 512.0 / w; // drawing units per CSS px
    let region = format!(r#"filterUnits="userSpaceOnUse" x="{0}" y="{0}" width="{VB}" height="{VB}""#, -PAD);
    let emblem = |blur: usize, defs: &str, body: &str| {
        let (f, open) = if BLURS[blur] > 0.0 {
            (
                format!(
                    r#"<filter id="css" {region} color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="{}"/></filter>"#,
                    BLURS[blur] * u
                ),
                r#"<g filter="url(#css)">"#,
            )
        } else {
            (String::new(), "<g>")
        };
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{0} {0} {VB} {VB}" width="{VB}" height="{VB}"><defs>{f}{defs}</defs>{open}{body}</g></svg>"#,
            -PAD
        )
    };
    let pin = |attrs: &str| {
        format!(
            r#"<g filter="url(#g)"><g transform="translate(256 256) scale(1.12) translate(-256 -256)"><path fill="none" stroke="url(#s)" stroke-linejoin="round" {attrs} d="{OUTLINE}"/></g></g>"#
        )
    };
    match layer {
        // Filters sit outside the 1.12 scale here, so their radius is multiplied by it
        Layer::Glow(b) => emblem(
            b,
            &format!(
                r##"<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#a855f7"/><stop offset=".55" stop-color="#ff4f9a"/><stop offset="1" stop-color="#ffa64d"/></linearGradient><filter id="g" {region}><feGaussianBlur stdDeviation="{}"/></filter>"##,
                22.0 * 1.12
            ),
            &pin(r#"stroke-width="26""#),
        ),
        Layer::Sweep(b) => emblem(
            b,
            &format!(
                r##"<linearGradient id="s" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffcf56"/><stop offset=".45" stop-color="#ff4f9a"/><stop offset="1" stop-color="#9333ea"/></linearGradient><filter id="g" {region}><feGaussianBlur stdDeviation="{}" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>"##,
                8.0 * 1.12
            ),
            &pin(r#"stroke-width="5" stroke-linecap="round""#),
        ),
        Layer::Logo(_) | Layer::LogoBright => {
            let b = if let Layer::Logo(b) = layer { b } else { 0 };
            // `.logo-img` is 112 % of the emblem, centred
            let inner = LOGO.replacen("width=\"512\" height=\"512\"", "x=\"-30.72\" y=\"-30.72\" width=\"573.44\" height=\"573.44\"", 1);
            emblem(b, "", &inner)
        }
        Layer::Letters(i) | Layer::LettersShadow(i) => {
            let k = TW / (w * 1.85); // letter units per CSS px
            let fill = match i {
                0 => r##"fill="#fff""##,
                1 => r#"fill="url(#m)""#,
                _ => r##"fill="#f4ecff" fill-opacity=".92""##,
            };
            let (fw, fh) = (TW + TPAD * 2.0, TH + TPAD * 2.0);
            let open = if matches!(layer, Layer::LettersShadow(_)) { r#"filter="url(#d)""# } else { "" };
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{0} {0} {fw} {fh}" width="{fw}" height="{fh}"><defs><linearGradient id="m" gradientUnits="userSpaceOnUse" x1="311" y1="0" x2="425.26" y2="0"><stop offset="0" stop-color="#ffe299"/><stop offset=".5" stop-color="#fff"/><stop offset="1" stop-color="#ffb3d9"/></linearGradient><filter id="d" filterUnits="userSpaceOnUse" x="{0}" y="{0}" width="{fw}" height="{fh}" color-interpolation-filters="sRGB"><feOffset in="SourceAlpha" dy="{1}" result="o"/><feFlood flood-color="#1f0a38" flood-opacity=".8"/><feComposite in2="o" operator="in" result="k"/><feMerge result="u"><feMergeNode in="k"/><feMergeNode in="SourceGraphic"/></feMerge><feGaussianBlur in="u" stdDeviation="{2}" result="b"/><feFlood flood-color="#ff4f9a" flood-opacity=".4"/><feComposite in2="b" operator="in" result="p"/><feMerge><feMergeNode in="p"/><feMergeNode in="k"/></feMerge></filter></defs><g {open} {fill}>{3}</g></svg>"##,
                -TPAD,
                2.0 * k,
                12.0 * k,
                letters_of(i)
            )
        }
    }
}

fn outline() -> Vec<(Pos2, f32)> {
    let n: Vec<f32> = OUTLINE
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter_map(|s| s.parse().ok())
        .collect();
    let at = |i: usize| pos2(n[i], n[i + 1]);
    let mut out = vec![(at(0), 0.0f32)];
    let mut i = 2;
    while i + 5 < n.len() {
        let (a, b, c, d) = (out[out.len() - 1].0, at(i), at(i + 2), at(i + 4));
        for s in 1..=4 {
            let t = s as f32 / 4.0;
            let v = 1.0 - t;
            let q = a.to_vec2() * (v * v * v)
                + b.to_vec2() * (3.0 * v * v * t)
                + c.to_vec2() * (3.0 * v * t * t)
                + d.to_vec2() * (t * t * t);
            let (last, len) = out[out.len() - 1];
            let q = q.to_pos2();
            out.push((q, len + last.distance(q)));
        }
        i += 6;
    }
    // Same `scale(1.12)` around the centre that the drawing has
    for (p, _) in &mut out {
        *p = pos2(256.0, 256.0) + (*p - pos2(256.0, 256.0)) * 1.12;
    }
    out
}

impl SplashArt {
    pub fn new(w: f32, ppp: f32, en: bool) -> Self {
        let sub = if en { 3 } else { 2 };
        // Sharp layers first: the big ones share four threads
        let mut groups: Vec<Vec<Layer>> = vec![
            vec![Layer::Logo(0), Layer::Letters(0), Layer::Letters(1), Layer::Letters(sub)],
            vec![Layer::Sweep(0), Layer::LettersShadow(0), Layer::LettersShadow(1), Layer::LettersShadow(sub)],
            vec![Layer::Sweep(1), Layer::Logo(1)],
            vec![Layer::Glow(0)],
        ];
        for b in 1..BLURS.len() {
            groups[3].push(Layer::Glow(b));
            if b > 1 { // level 1 is already in the third group
                groups[2 + b % 2].push(Layer::Sweep(b));
                groups[2 + (b + 1) % 2].push(Layer::Logo(b));
            }
        }
        let (tx, rx) = channel();
        let mut pending = 0;
        for g in groups {
            pending += g.len();
            let tx = tx.clone();
            std::thread::spawn(move || {
                for l in g {
                    let full = (w * VB / 512.0 * ppp).round();
                    let (pw, ph) = match l {
                        Layer::Letters(_) | Layer::LettersShadow(_) => {
                            let k = w * 1.85 / TW * ppp;
                            ((TW + TPAD * 2.0) * k, (TH + TPAD * 2.0) * k)
                        }
                        Layer::Logo(0..=2) | Layer::LogoBright | Layer::Sweep(0..=2) => (full, full),
                        _ => (320.0, 320.0),
                    };
                    let mut img = raster(&svg_of(l, w), pw.round() as u32, ph.round() as u32);
                    if l == Layer::Logo(0) {
                        let mut bright = img.clone();
                        tone(&mut bright, 1.32, 1.18);
                        let _ = tx.send((Layer::LogoBright, bright));
                        tone(&mut img, 1.06, 1.05);
                    } else if let Layer::Logo(_) = l {
                        tone(&mut img, 1.36, 1.21);
                    }
                    let _ = tx.send((l, img));
                }
            });
        }
        // The bright logo travels with the normal one
        Self { rx, pending: pending + 1, tex: Vec::new(), path: outline() }
    }

    /// Receives finished layers; true when everything is on the graphics card.
    fn ready(&mut self, ctx: &egui::Context, wait: bool) -> bool {
        while self.pending > 0 {
            let got = if wait { self.rx.recv().ok() } else { self.rx.try_recv().ok() };
            let Some((l, img)) = got else { return false };
            let t = ctx.load_texture(format!("intro_{l:?}"), img, TextureOptions::LINEAR);
            self.tex.push((l, t));
            self.pending -= 1;
        }
        true
    }

    fn id(&self, l: Layer) -> Option<egui::TextureId> {
        self.tex.iter().find(|(k, _)| *k == l).map(|(_, t)| t.id())
    }

    fn image(&self, p: &Painter, l: Layer, r: Rect, a: f32) {
        if a > 0.002
            && let Some(id) = self.id(l)
        {
            p.image(id, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), alpha(a));
        }
    }

    /// The part of the neon outline already drawn: a fan from the middle of the pin, soft at its tip.
    fn sweep(&self, p: &Painter, l: Layer, r: Rect, drawn: f32, soft: f32, a: f32) {
        let Some(id) = self.id(l) else { return };
        if a <= 0.002 {
            return;
        }
        let uv = |q: Pos2| pos2((q.x + PAD) / VB, (q.y + PAD) / VB);
        let at = |q: Pos2| r.min + uv(q).to_vec2() * r.size();
        let hub = pos2(256.0, 210.0);
        let mut m = Mesh::with_texture(id);
        let push = |m: &mut Mesh, q: Pos2, k: f32| {
            m.vertices.push(egui::epaint::Vertex { pos: at(q), uv: uv(q), color: alpha(a * k) });
        };
        let total = self.path[self.path.len() - 1].1;
        // `drawn` comes in thousandths of the outline (`pathLength="1000"`)
        let drawn = drawn * total / 1000.0;
        let mut before = 0.0;
        for (i, (q, s)) in self.path.iter().enumerate() {
            // The start is round too: its glow spills over the end of the outline
            let cap = 1.0 - (total - s) / (soft * 0.5);
            let k = ((drawn + soft * 0.5 - s) / soft).max(cap).clamp(0.0, 1.0);
            // The hub repeats per point so each slice fades on its own
            push(&mut m, hub, k);
            push(&mut m, hub + (*q - hub).normalized() * 300.0, k);
            if i > 0 && (k > 0.0 || before > 0.0) {
                let n = i as u32 * 2;
                m.add_triangle(n - 2, n - 1, n + 1);
                m.add_triangle(n - 2, n + 1, n);
            }
            before = k;
        }
        p.add(Shape::mesh(m));
    }
}

fn alpha(a: f32) -> Color32 {
    let v = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_premultiplied(v, v, v, v)
}

/// `--w`: min(46vmin, 40vw, 400px); tall windows: min(24vw, 34vmax).
pub fn emblem_width(sw: f32, sh: f32) -> f32 {
    let w = if sw <= sh { (sw * 0.24).min(sh * 0.34) } else { (sw.min(sh) * 0.46).min(sw * 0.4).min(400.0) };
    w.max(40.0)
}

/// Starts the exit (click, Esc, Enter or space). True if the intro was still covering the map.
pub fn skip(ui_state: &mut UiState) -> bool {
    if ui_state.splash_started.is_none() || ui_state.splash_fade_start.is_some() {
        return false;
    }
    ui_state.splash_fade_start = Some(Instant::now());
    true
}

pub fn show_splash_overlay(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    loaded_chunks: usize,
    total_chunks: usize,
) {
    let Some(opened) = ui_state.splash_started else { return };
    let screen = ctx.screen_rect();
    let (sw, sh) = (screen.width(), screen.height());
    let w = emblem_width(sw, sh);

    let fixed = ui_state.splash_fixed;
    let art = ui_state.splash_art.get_or_insert_with(|| SplashArt::new(w, ctx.pixels_per_point(), lang == Lang::En));
    let ready = art.ready(ctx, fixed.is_some());
    if ready && ui_state.splash_play.is_none() {
        ui_state.splash_play = Some(Instant::now());
    }
    let t = fixed.unwrap_or_else(|| ui_state.splash_play.map_or(0.0, |s| s.elapsed().as_secs_f32()));

    if fixed.is_none() && ui_state.splash_fade_start.is_none() {
        let loaded = total_chunks > 0 && loaded_chunks >= total_chunks;
        if (loaded && t >= MIN_S) || opened.elapsed().as_secs_f32() >= MAX_S {
            ui_state.splash_fade_start = Some(Instant::now());
        }
    }
    let fade = ui_state.splash_fade_start.map_or(0.0, |f| f.elapsed().as_secs_f32() / FADE_S);
    if fade >= 1.0 {
        ui_state.splash_started = None;
        ui_state.splash_fade_start = None;
        ui_state.splash_play = None;
        ui_state.splash_art = None;
        return;
    }
    let all = 1.0 - bezier(0.25, 0.1, 0.25, 1.0, fade);
    let leaving = ui_state.splash_fade_start.is_some();

    let mut clicked = false;
    egui::Area::new(egui::Id::new("startup_splash_overlay"))
        .fixed_pos(screen.min)
        .order(Order::Debug)
        .interactable(!leaving)
        .show(ctx, |ui| {
            let mut p = ui.painter().clone();
            p.set_clip_rect(screen);
            if !leaving {
                clicked = ui.allocate_rect(screen, Sense::click_and_drag()).is_pointer_button_down_on();
            }
            p.set_opacity(all);
            // radial-gradient(circle at 50% 48%): reaches the farthest corner
            let far = vec2(sw * 0.5, sh * 0.52).length();
            kit::grad(
                &p,
                screen,
                0.0,
                &[Grad::Radial(
                    far / sw,
                    far / sh,
                    0.5,
                    0.48,
                    &[(0.0, (0x18, 0x0d, 0x33, 1.0)), (0.56, (0x0d, 0x0b, 0x1e, 1.0)), (1.0, (0x07, 0x05, 0x12, 1.0))],
                )],
            );
            if let Some(art) = ui_state.splash_art.as_ref().filter(|_| ready) {
                draw(&p, art, screen, w, t, lang == Lang::En);
            }

            // .lm-skip
            let a = tween(t, 0.8, 0.4, (0.25, 0.1, 0.25, 1.0));
            if a > 0.0 {
                let label = i18n.ui(lang, "splash_skip");
                let f = T(F::M700, 12.0, 0.0);
                let size = vec2((f.width(&p, label) + 30.0).ceil(), 33.0);
                let r = Rect::from_min_size(screen.max - vec2(22.0, 20.0) - size, size);
                let hov = !leaving && ctx.input(|i| i.pointer.hover_pos()).is_some_and(|q| r.contains(q));
                p.set_opacity(all * a);
                kit::fill(&p, r, 16.5, kit::white(if hov { 0.14 } else { 0.06 }));
                kit::border(&p, r, 16.5, kit::white(0.18));
                kit::txc(&p, r, label, f, kit::white(if hov { 1.0 } else { 0.75 }));
            }
            if !leaving {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        });
    if clicked {
        skip(ui_state);
    }
}

fn draw(p: &Painter, art: &SplashArt, screen: Rect, w: f32, t: f32, en: bool) {
    const OUT: Curve = (0.16, 1.0, 0.3, 1.0);
    const SOFT: Curve = (0.22, 1.0, 0.36, 1.0);
    const SLIDE: Curve = (0.65, 0.0, 0.25, 1.0);

    // .lockup: the letters open from behind the pin while everything slides left
    let open = tween(t, 2.0, 1.25, SLIDE);
    let lerp = |a: f32, b: f32| a + (b - a) * open;
    let reveal_w = w * lerp(0.08, 0.28 + 1.85);
    let shift = w * lerp(-0.15, -0.105);
    let c = screen.center();
    let mut left = c.x - (w * (1.0 - 0.38) + reveal_w) / 2.0 + shift;
    let mut cy = c.y;
    if t > 3.3 {
        let ppp = p.ctx().pixels_per_point();
        left = (left * ppp).round() / ppp;
        cy = (cy * ppp).round() / ppp;
    }

    // .reveal + .wm
    if t >= 2.0 {
        let rx = left + w * 0.62;
        let q = p.with_clip_rect(Rect::from_min_size(pos2(rx, cy - w * 0.31), vec2(reveal_w, w * 0.62)));
        let k = w * 1.85 / TW;
        let o = pos2(rx + w * 0.22 + w * lerp(-0.55, 0.0), cy - TH * k / 2.0);
        let full = Rect::from_min_size(o - vec2(TPAD, TPAD) * k, vec2(TW + TPAD * 2.0, TH + TPAD * 2.0) * k);
        let ma = tween(t, 2.7, 0.6, (0.34, 1.56, 0.64, 1.0));
        let sa = tween(t, 2.85, 0.7, OUT);
        let hinge = o + vec2(425.26, 83.15) * k;
        let s = 0.6 + 0.4 * ma;
        let map_r = Rect::from_min_max(hinge + (full.min - hinge) * s, hinge + (full.max - hinge) * s);
        let sub_r = full.translate(vec2(-24.0 * (1.0 - sa) * k, 0.0));
        let parts = [(0, full, 1.0), (1, map_r, ma), (if en { 3 } else { 2 }, sub_r, sa)];
        for (i, r, a) in parts {
            art.image(&q, Layer::LettersShadow(i), r, a);
        }
        for (i, r, a) in parts {
            art.image(&q, Layer::Letters(i), r, a);
        }
    }

    // .emblem-wrap
    let e = t / 2.1;
    let ea = keys(&[(0.0, 0.08), (0.22, 0.88), (0.62, 1.0), (1.0, 1.0)], OUT, e);
    let es = keys(&[(0.0, 1.54), (0.22, 1.26), (0.62, 1.0), (1.0, 1.0)], OUT, e);
    let blur = keys(&[(0.0, 18.0), (0.22, 7.0), (0.62, 0.0), (1.0, 0.0)], OUT, e);
    let hi = BLURS.iter().position(|b| *b >= blur).unwrap_or(BLURS.len() - 1).max(1);
    let mix = ((blur - BLURS[hi - 1]) / (BLURS[hi] - BLURS[hi - 1])).clamp(0.0, 1.0);
    // The second one covers the first, so a plain 1 - mix would look dim halfway
    let levels = [(hi - 1, 1.0 - mix * mix), (hi, mix)];
    let mid = pos2(left + w / 2.0, cy);
    let boxed = |s: f32| Rect::from_center_size(mid, vec2(w, w) * (VB / 512.0) * s);

    let g = t / 6.5;
    let ga = keys(&[(0.0, 0.0), (0.18, 0.35), (0.34, 0.95), (0.55, 0.7), (1.0, 0.6)], SOFT, g);
    let gs = keys(&[(0.0, 0.85), (0.18, 0.97), (0.34, 1.06), (0.55, 1.0), (1.0, 1.01)], SOFT, g);
    for (b, m) in levels {
        art.image(p, Layer::Glow(b), boxed(es * gs), ga * ea * m);
    }

    let l = t / 2.5;
    let la = keys(&[(0.0, 0.0), (0.34, 0.06), (0.62, 1.0), (1.0, 1.0)], SOFT, l);
    if blur > 0.05 {
        for (b, m) in levels {
            let layer = if b == 0 { Layer::LogoBright } else { Layer::Logo(b) };
            art.image(p, layer, boxed(es), la * ea * m);
        }
    } else {
        let bright = 1.0 - keys(&[(0.0, 0.0), (0.62, 0.0), (1.0, 1.0)], SOFT, l);
        if bright < 1.0 {
            art.image(p, Layer::Logo(0), boxed(es), la * ea);
        }
        art.image(p, Layer::LogoBright, boxed(es), la * ea * bright);
    }

    const SWEEP: Curve = (0.4, 0.0, 0.2, 1.0);
    let s = t / 2.3;
    let drawn = 1000.0 * keys(&[(0.0, 0.0), (0.52, 1.0), (1.0, 1.0)], SWEEP, s);
    let sa = keys(&[(0.0, 0.95), (0.52, 1.0), (0.78, 0.7), (1.0, 0.0)], SWEEP, s);
    for (b, m) in levels {
        art.sweep(p, Layer::Sweep(b), boxed(es), drawn, 10.0 + BLURS[b] * 1.5, sa * ea * m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intro_drawings_are_valid() {
        for l in [Layer::Glow(0), Layer::Glow(3), Layer::Sweep(0), Layer::Sweep(2), Layer::Logo(0), Layer::Logo(4)]
            .into_iter()
            .chain((0..4).flat_map(|i| [Layer::Letters(i), Layer::LettersShadow(i)]))
        {
            let img = raster(&svg_of(l, 400.0), 160, 160);
            assert!(img.pixels.iter().any(|p| p.a() > 20), "{l:?} vacio");
        }
        let path = outline();
        assert!(path.len() > 50 && path[path.len() - 1].1 < 985.0);
    }

    #[test]
    fn intro_curves_match_css() {
        assert!((bezier(0.25, 0.1, 0.25, 1.0, 0.5) - 0.8024).abs() < 0.002);
        assert_eq!(keys(&[(0.0, 1.0), (0.5, 3.0), (1.0, 3.0)], (0.0, 0.0, 1.0, 1.0), 2.0), 3.0);
    }
}
