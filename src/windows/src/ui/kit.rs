//! Drawing helpers that reproduce the look of the current app (CSS) with egui:
//! exact fonts and letter spacing, optically centred text, CSS gradients, shadows,
//! the app's own SVG icons and the blurred backdrop behind windows.

use super::rgba_srgb;
use super::svg_data::SVGS;
use egui::epaint::{RectShape, Shadow};
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Galley, Painter, Pos2,
    Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureId, TextureOptions, pos2, vec2,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// Lightly blurred screen (behind the window) and heavily blurred screen (seen through the
/// window itself). Registered first by the renderer, so their ids never change.
pub const BLUR_BACK: TextureId = TextureId::User(0);
pub const BLUR_WINDOW: TextureId = TextureId::User(1);

/// First shape of an open window: everything painted before it gets blurred.
pub fn is_backdrop(s: &Shape) -> bool {
    match s {
        Shape::Rect(r) => r.brush.as_ref().is_some_and(|b| b.fill_texture_id == BLUR_BACK),
        Shape::Vec(v) => v.iter().any(is_backdrop),
        _ => false,
    }
}

/// Backdrop of the windows: `rgba(6,3,16,.55)` over the screen blurred 3 px.
pub fn backdrop(p: &Painter, screen: Rect, alpha: f32) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    image_rect(p, screen, 0.0, BLUR_BACK, uv, Color32::WHITE);
    fill(p, screen, 0.0, rgba(6, 3, 16, alpha));
}

/// Fonts of the current app, as Chromium resolves them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[allow(dead_code)]
pub enum F {
    Sans,
    Semi,
    Bold,
    Black,
    Italic,
    Arial,
    ArialB,
    ArialBlk,
    M600,
    M700,
    M800,
    M900,
    Mono,
    MonoB,
    /// Segoe UI Variable Text (las ventanas de la app actual)
    V600,
    V700,
    /// Bahnschrift condensada (estilo GTA), leída de Windows
    G600,
    G700,
    /// Segoe UI Variable fina, para las listas y el reloj del estilo GTA
    V300,
    V400,
}

impl F {
    pub const ALL: [(F, &'static str, &'static str); 19] = [
        (F::V300, "v@wght=300,opsz=20", "SegUIVar.ttf"),
        (F::V400, "v@wght=400,opsz=20", "SegUIVar.ttf"),
        (F::G600, "g@wght=600,wdth=75", "bahnschrift.ttf"),
        (F::G700, "g@wght=700,wdth=75", "bahnschrift.ttf"),
        (F::V600, "v@wght=600,opsz=10.5", "SegUIVar.ttf"),
        (F::V700, "v@wght=700,opsz=10.5", "SegUIVar.ttf"),
        (F::Semi, "semibold", "seguisb.ttf"),
        (F::Bold, "bold", "segoeuib.ttf"),
        (F::Black, "black", "seguibl.ttf"),
        (F::Italic, "italic", "segoeuii.ttf"),
        (F::Arial, "arial", "arial.ttf"),
        (F::ArialB, "arialb", "arialbd.ttf"),
        (F::ArialBlk, "arialblk", "ariblk.ttf"),
        (F::Mono, "mono", "consola.ttf"),
        (F::MonoB, "monob", "consolab.ttf"),
        (F::M600, "m600", ""),
        (F::M700, "m700", ""),
        (F::M800, "m800", ""),
        (F::M900, "m900", ""),
    ];

    pub fn family(self) -> FontFamily {
        match Self::ALL.iter().find(|(f, _, _)| *f == self) {
            Some((_, name, _)) => FontFamily::Name((*name).into()),
            None => FontFamily::Proportional,
        }
    }

    pub fn id(self, size: f32) -> FontId {
        FontId::new(size, self.family())
    }

    /// Height of capital letters, as a fraction of the font size.
    fn cap(self) -> f32 {
        match self {
            F::Arial | F::ArialB | F::ArialBlk => 0.716,
            F::Mono | F::MonoB => 0.638,
            _ => 0.70,
        }
    }

    /// Montserrat (SIL Open Font License) ships inside the executable.
    pub fn embedded(self) -> Option<&'static [u8]> {
        match self {
            F::M600 => Some(include_bytes!("../../recursos/fuentes/Montserrat-SemiBold.ttf")),
            F::M700 => Some(include_bytes!("../../recursos/fuentes/Montserrat-Bold.ttf")),
            F::M800 => Some(include_bytes!("../../recursos/fuentes/Montserrat-ExtraBold.ttf")),
            F::M900 => Some(include_bytes!("../../recursos/fuentes/Montserrat-Black.ttf")),
            _ => None,
        }
    }
}

/// Text style: font, size and CSS `letter-spacing` in px.
#[derive(Clone, Copy)]
pub struct T(pub F, pub f32, pub f32);

impl T {
    /// Las barras y páginas están medidas con las letras del juego: en el clásico van con Montserrat.
    fn look(self) -> Self {
        if !classic() {
            return self;
        }
        match self.0 {
            F::G600 => T(F::M700, self.1 * 0.76, self.2),
            F::G700 => T(F::M800, self.1 * 0.76, 0.2),
            F::V300 | F::V400 => T(F::M600, self.1 * 0.90, self.2),
            F::Semi => T(F::M600, self.1 * 0.92, self.2),
            F::V600 | F::Bold => T(F::M700, self.1 * 0.92, self.2),
            _ => self,
        }
    }

    pub fn fmt(self, color: Color32) -> TextFormat {
        let t = self.look();
        TextFormat {
            font_id: t.0.id(t.1),
            extra_letter_spacing: t.2,
            color: ink(color),
            valign: Align::Center,
            ..Default::default()
        }
    }

    pub fn galley(self, p: &Painter, text: &str, color: Color32) -> Arc<Galley> {
        p.layout_job(LayoutJob::single_section(text.to_owned(), self.fmt(color)))
    }

    pub fn width(self, p: &Painter, text: &str) -> f32 {
        self.galley(p, text, Color32::WHITE).size().x
    }

    /// Shortens the text with "…" so that it fits in `max` px.
    pub fn fit(self, p: &Painter, text: &str, max: f32) -> String {
        if self.width(p, text) <= max {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        let (mut lo, mut hi) = (0usize, chars.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let s: String = chars[..mid].iter().collect::<String>() + "…";
            if self.width(p, &s) <= max { lo = mid } else { hi = mid - 1 }
        }
        chars[..lo].iter().collect::<String>().trim_end().to_owned() + "…"
    }
}

fn baseline_of(g: &Galley) -> f32 {
    g.rows
        .first()
        .and_then(|r| r.glyphs.first())
        .map(|gl| gl.pos.y)
        .unwrap_or(0.0)
}

/// Draws one line. With vertical centring, the middle of the capital letters lands on `pos.y`
/// (centring the font box, as egui does, leaves the text visibly low). With horizontal
/// centring, the ink itself is centred. Returns the box of the text.
pub fn tx(p: &Painter, pos: Pos2, align: Align2, text: &str, t: T, color: Color32) -> Rect {
    let t = t.look();
    let g = t.galley(p, text, color);
    let size = g.size();
    let x = match align.x() {
        Align::Min => pos.x,
        Align::Center => {
            if g.mesh_bounds.is_positive() {
                pos.x - g.mesh_bounds.center().x
            } else {
                pos.x - size.x * 0.5
            }
        }
        Align::Max => pos.x - size.x,
    };
    let y = match align.y() {
        Align::Min => pos.y,
        Align::Center => pos.y + t.0.cap() * t.1 * 0.5 - baseline_of(&g),
        Align::Max => pos.y - size.y,
    };
    let ppp = p.ctx().pixels_per_point();
    let at = pos2((x * ppp).round() / ppp, (y * ppp).round() / ppp);
    let r = Rect::from_min_size(at, size);
    p.galley(at, g, color);
    r
}

pub fn txc(p: &Painter, r: Rect, text: &str, t: T, color: Color32) -> Rect {
    mark(r, text);
    tx(p, r.center(), Align2::CENTER_CENTER, text, t, color)
}

pub fn txl(p: &Painter, x: f32, cy: f32, text: &str, t: T, color: Color32) -> Rect {
    tx(p, pos2(x, cy), Align2::LEFT_CENTER, text, t, color)
}

pub fn txr(p: &Painter, x: f32, cy: f32, text: &str, t: T, color: Color32) -> Rect {
    tx(p, pos2(x, cy), Align2::RIGHT_CENTER, text, t, color)
}

/// Centres a symbol ("×", "→") by its ink in both directions.
pub fn symbol(p: &Painter, c: Pos2, text: &str, t: T, color: Color32) {
    let g = t.galley(p, text, color);
    let at = c - g.mesh_bounds.center().to_vec2();
    let ppp = p.ctx().pixels_per_point();
    p.galley(pos2((at.x * ppp).round() / ppp, (at.y * ppp).round() / ppp), g, color);
}

/// Icon + label centred together inside a button.
#[allow(clippy::too_many_arguments)]
pub fn icon_label(
    p: &Painter,
    r: Rect,
    icon: &str,
    ico: f32,
    gap: f32,
    text: &str,
    t: T,
    color: Color32,
) {
    mark(r, text);
    let w = t.width(p, text);
    // El dibujo no siempre llena su caja: se centra lo que se ve
    let x0 = r.center().x - (ico + gap + w) * 0.5 - svg_inset(icon) * ico * 0.5;
    svg(p, icon, Rect::from_center_size(pos2(x0 + ico * 0.5, r.center().y), vec2(ico, ico)), color);
    txl(p, x0 + ico + gap, r.center().y, text, t, color);
}

/// Paragraph with CSS `line-height`; `spans` alternate style and colour. Returns its box.
pub fn para(p: &Painter, at: Pos2, width: f32, line_h: f32, spans: &[(String, T, Color32)]) -> Rect {
    let g = para_galley(p, width, line_h, spans);
    let r = Rect::from_min_size(at, g.size());
    p.galley(pos2(at.x.round(), at.y + 0.6), g, Color32::WHITE);
    r
}

pub fn para_galley(p: &Painter, width: f32, line_h: f32, spans: &[(String, T, Color32)]) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width + 0.05;
    for (s, t, c) in spans {
        let mut f = t.fmt(*c);
        f.line_height = Some(line_h);
        job.append(s, 0.0, f);
    }
    p.layout_job(job)
}

/// "texto **negrita** texto" into spans.
pub fn rich(s: &str, base: (T, Color32), strong: (T, Color32)) -> Vec<(String, T, Color32)> {
    s.split("**")
        .enumerate()
        .filter(|(_, x)| !x.is_empty())
        .map(|(i, x)| {
            let (t, c) = if i % 2 == 1 { strong } else { base };
            (x.to_owned(), t, c)
        })
        .collect()
}

pub const fn white(a: f32) -> Color32 {
    rgba_srgb(255, 255, 255, (a * 255.0 + 0.5) as u8)
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    rgba_srgb(r, g, b, (a * 255.0 + 0.5) as u8)
}

/// Colour with straight alpha, for gradients: r, g, b, a (0..1).
pub type C4 = (u8, u8, u8, f32);

#[derive(Clone)]
pub enum Grad<'a> {
    /// CSS `linear-gradient(<angle>deg, …)`
    Linear(f32, &'a [(f32, C4)]),
    /// CSS `radial-gradient(rx ry at cx cy, …)`, everything as a fraction of the box
    Radial(f32, f32, f32, f32, &'a [(f32, C4)]),
}

thread_local! {
    static TEX: RefCell<HashMap<u64, TextureHandle>> = RefCell::new(HashMap::new());
}

fn cached(p: &Painter, key: u64, make: impl FnOnce() -> ColorImage) -> TextureId {
    TEX.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 900 {
            m.clear();
        }
        m.entry(key)
            .or_insert_with(|| p.ctx().load_texture("kit", make(), TextureOptions::LINEAR))
            .id()
    })
}

fn sample(stops: &[(f32, C4)], t: f32) -> [f32; 4] {
    // Interpolated premultiplied, like CSS
    let pm = |c: C4| [c.0 as f32 * c.3, c.1 as f32 * c.3, c.2 as f32 * c.3, c.3 * 255.0];
    let mut prev = stops[0];
    for &s in stops {
        if t <= s.0 {
            let k = if s.0 > prev.0 { ((t - prev.0) / (s.0 - prev.0)).clamp(0.0, 1.0) } else { 1.0 };
            let (a, b) = (pm(prev.1), pm(s.1));
            return std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
        }
        prev = s;
    }
    pm(prev.1)
}

/// Rounded box filled with one or more CSS gradients (the first one is painted last, as in CSS).
thread_local! {
    static SKIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CLASSIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Dibuja `f` (barras y páginas compartidas) con las letras y las puntas redondeadas del clásico si `on`.
pub fn classic_look<R>(on: bool, f: impl FnOnce() -> R) -> R {
    let old = CLASSIC.replace(on);
    let r = f();
    CLASSIC.set(old);
    r
}

pub fn classic() -> bool {
    CLASSIC.get()
}

/// Dibuja `f` con el tema GTA (sin puntas redondeadas y con sus colores) si `on`.
pub fn skinned<R>(on: bool, f: impl FnOnce() -> R) -> R {
    let old = SKIN.replace(on);
    let r = f();
    SKIN.set(old);
    r
}

/// ¿Se está dibujando una ventana del mapa con el tema GTA?
pub fn skin() -> bool {
    SKIN.get()
}

/// Valor del estilo clásico o del tema GTA.
pub fn sk<V>(classic: V, gta: V) -> V {
    if skin() { gta } else { classic }
}

/// Fondo de las ventanas del mapa con el tema GTA: violeta oscuro y una línea rosa que se va.
pub fn skin_window(p: &Painter, r: Rect) {
    shadow(p, r, 0, 12, 30, rgba(0, 0, 0, 0.5));
    grad(p, r, 0, &[Grad::Linear(180.0, &[(0.0, (44, 37, 57, 0.97)), (1.0, (27, 24, 38, 0.97))])]);
}

/// Línea rosa que se desvanece hacia la derecha.
pub fn pink_line(p: &Painter, x: f32, y: f32, w: f32) {
    let pink = Color32::from_rgb(243, 122, 184);
    let mut m = egui::Mesh::default();
    for (t, c) in [(0.0, pink), (0.4, pink), (1.0, Color32::TRANSPARENT)] {
        m.colored_vertex(pos2(x + w * t, y), c);
        m.colored_vertex(pos2(x + w * t, y + 2.0), c);
    }
    for k in [0, 2] {
        m.add_triangle(k, k + 1, k + 2);
        m.add_triangle(k + 1, k + 3, k + 2);
    }
    p.add(m);
}

pub fn grad(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, layers: &[Grad]) {
    let radius: CornerRadius = sk(radius.into(), CornerRadius::ZERO);
    let mut h = DefaultHasher::new();
    let (bw, bh) = (r.width().round().max(1.0), r.height().round().max(1.0));
    (bw as u32, bh as u32).hash(&mut h);
    for l in layers {
        let (head, stops): (&[f32], _) = match l {
            Grad::Linear(a, s) => (&[*a], s),
            Grad::Radial(a, b, c, d, s) => (&[*a, *b, *c, *d], s),
        };
        head.len().hash(&mut h);
        head.iter().for_each(|v| v.to_bits().hash(&mut h));
        for (t, c) in stops.iter() {
            (t.to_bits(), c.0, c.1, c.2, c.3.to_bits()).hash(&mut h);
        }
    }
    // Big, soft gradients do not need one texel per pixel
    let k = (bw.max(bh) / 256.0).max(1.0);
    let (tw, th) = ((bw / k).ceil() as usize, (bh / k).ceil() as usize);
    let id = cached(p, h.finish(), || {
        let mut px = vec![Color32::TRANSPARENT; tw * th];
        for y in 0..th {
            for x in 0..tw {
                let fx = (x as f32 + 0.5) / tw as f32;
                let fy = (y as f32 + 0.5) / th as f32;
                let mut acc = [0.0f32; 4];
                for l in layers.iter().rev() {
                    let c = match l {
                        Grad::Linear(deg, stops) => {
                            let (s, c) = deg.to_radians().sin_cos();
                            let len = (bw * s).abs() + (bh * c).abs();
                            let t = ((fx - 0.5) * bw * s - (fy - 0.5) * bh * c) / len + 0.5;
                            sample(stops, t)
                        }
                        Grad::Radial(rx, ry, cx, cy, stops) => {
                            let (dx, dy) = ((fx - cx) / rx, (fy - cy) / ry);
                            sample(stops, (dx * dx + dy * dy).sqrt())
                        }
                    };
                    let inv = 1.0 - c[3] / 255.0;
                    acc = std::array::from_fn(|i| c[i] + acc[i] * inv);
                }
                let q = |v: f32| v.round().clamp(0.0, 255.0) as u8;
                px[y * tw + x] =
                    Color32::from_rgba_premultiplied(q(acc[0]), q(acc[1]), q(acc[2]), q(acc[3]));
            }
        }
        ColorImage { size: [tw, th], pixels: px }
    });
    image_rect(p, r, radius, id, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

pub fn image_rect(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, id: TextureId, uv: Rect, tint: Color32) {
    p.add(Shape::Rect(RectShape::filled(r, radius, tint).with_texture(id, uv)));
}

pub fn fill(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, c: Color32) {
    p.rect_filled(r, sk(radius.into(), CornerRadius::ZERO), c);
}

/// 1 px CSS border, inside the box.
pub fn border(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, c: Color32) {
    p.rect_stroke(r, sk(radius.into(), CornerRadius::ZERO), Stroke::new(1.0_f32, c), StrokeKind::Inside);
}

/// CSS `box-shadow: 0 <dy>px <blur>px <color>`.
pub fn shadow(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, dy: i8, blur: u8, c: Color32) {
    let radius = radius.into();
    let mut sh = css_shadow(dy, blur, c);
    // Con más difuminado que tamaño, epaint deja rayas en las esquinas
    sh.blur = sh.blur.min((r.width().min(r.height()) * 0.75) as u8);
    let shape = Shape::from(sh.as_shape(r, radius));
    for clip in shadow_clips(p.clip_rect(), r, radius) {
        p.with_clip_rect(clip).add(shape.clone());
    }
}

/// Dashed rounded border (CSS `1px dashed`).
pub fn dashed(p: &Painter, r: Rect, radius: f32, c: Color32) {
    let r = r.shrink(0.5);
    let mut pts = Vec::new();
    for (cx, cy, a0) in [
        (r.max.x - radius, r.min.y + radius, -90.0f32),
        (r.max.x - radius, r.max.y - radius, 0.0),
        (r.min.x + radius, r.max.y - radius, 90.0),
        (r.min.x + radius, r.min.y + radius, 180.0),
    ] {
        for i in 0..=5 {
            let a = (a0 + i as f32 * 18.0).to_radians();
            pts.push(pos2(cx + radius * a.cos(), cy + radius * a.sin()));
        }
    }
    pts.push(pts[0]);
    p.extend(Shape::dashed_line(&pts, Stroke::new(1.0_f32, c), 3.0, 3.0));
}

/// One of the app's own SVG icons, rasterised at the exact pixel size and tinted.
pub fn svg(p: &Painter, name: &str, r: Rect, color: Color32) {
    let ppp = p.ctx().pixels_per_point();
    let r = Rect::from_min_size(
        pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp),
        r.size(),
    );
    let (w, h) = ((r.width() * ppp).round() as u32, (r.height() * ppp).round() as u32);
    let mut hs = DefaultHasher::new();
    ("svg", name, w, h).hash(&mut hs);
    let id = cached(p, hs.finish(), || {
        let blank = ColorImage::new([w.max(1) as usize, h.max(1) as usize], Color32::TRANSPARENT);
        let Some((_, src)) = SVGS.iter().find(|(n, _)| *n == name) else { return blank };
        let Ok(tree) = resvg::usvg::Tree::from_str(src, &resvg::usvg::Options::default()) else {
            return blank;
        };
        let Some(mut pm) = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1)) else { return blank };
        let tf = resvg::tiny_skia::Transform::from_scale(
            w as f32 / tree.size().width(),
            h as f32 / tree.size().height(),
        );
        resvg::render(&tree, tf, &mut pm.as_mut());
        ColorImage {
            size: [w as usize, h as usize],
            pixels: pm
                .pixels()
                .iter()
                .map(|c| Color32::from_rgba_premultiplied(c.red(), c.green(), c.blue(), c.alpha()))
                .collect(),
        }
    });
    p.image(id, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ink(color));
}

/// Aire vacío a la izquierda de un ícono, como fracción de su ancho.
pub fn svg_inset(name: &str) -> f32 {
    thread_local! {
        static INSET: RefCell<HashMap<String, f32>> = RefCell::new(HashMap::new());
    }
    INSET.with(|m| {
        *m.borrow_mut().entry(name.to_owned()).or_insert_with(|| {
            let opt = resvg::usvg::Options::default();
            let tree = SVGS.iter().find(|(n, _)| *n == name).and_then(|(_, s)| resvg::usvg::Tree::from_str(s, &opt).ok());
            tree.map_or(0.0, |t| (t.root().stroke_bounding_box().left() / t.size().width()).clamp(0.0, 0.4))
        })
    })
}

/// Parte de un ícono que tiene dibujo, en fracciones de su cuadro.
pub fn svg_ink(name: &str) -> Rect {
    thread_local! {
        static INK: RefCell<HashMap<String, Rect>> = RefCell::new(HashMap::new());
    }
    INK.with(|m| {
        *m.borrow_mut().entry(name.to_owned()).or_insert_with(|| {
            const N: u32 = 64;
            let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let opt = resvg::usvg::Options::default();
            let tree = SVGS.iter().find(|(n, _)| *n == name).and_then(|(_, s)| resvg::usvg::Tree::from_str(s, &opt).ok());
            let (Some(t), Some(mut pm)) = (tree, resvg::tiny_skia::Pixmap::new(N, N)) else { return full };
            let tf = resvg::tiny_skia::Transform::from_scale(N as f32 / t.size().width(), N as f32 / t.size().height());
            resvg::render(&t, tf, &mut pm.as_mut());
            ink_box(N as usize, |i| pm.pixels()[i].alpha())
        })
    })
}

/// Caja de lo visible en una imagen cuadrada de `n` px, en fracciones.
pub fn ink_box(n: usize, alpha: impl Fn(usize) -> u8) -> Rect {
    let mut r = Rect::NOTHING;
    for y in 0..n {
        for x in 0..n {
            if alpha(y * n + x) > 90 {
                r.extend_with(pos2(x as f32, y as f32));
                r.extend_with(pos2(x as f32 + 1.0, y as f32 + 1.0));
            }
        }
    }
    if !r.is_positive() {
        return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
    Rect::from_min_max((r.min.to_vec2() / n as f32).to_pos2(), (r.max.to_vec2() / n as f32).to_pos2())
}

/// Botones dibujados en el cuadro (rectángulo y texto), para medir el centrado.
pub static MEASURE: std::sync::Mutex<Option<Vec<(Rect, String)>>> = std::sync::Mutex::new(None);
/// Con `--sin-letras` los textos e íconos no se pintan: la diferencia entre las dos
/// capturas es exactamente la tinta de cada botón.
pub static NO_INK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn mark(r: Rect, s: &str) {
    if let Ok(mut m) = MEASURE.lock()
        && let Some(v) = m.as_mut()
    {
        v.push((r, s.to_owned()));
    }
}

fn ink(c: Color32) -> Color32 {
    if NO_INK.load(std::sync::atomic::Ordering::Relaxed) { Color32::TRANSPARENT } else { c }
}

/// PNG de `datos/icons` pintado de blanco con sombra (`brightness(0) invert(1)`).
pub fn white_png(p: &Painter, path: &std::path::Path, r: Rect) {
    let mut hs = DefaultHasher::new();
    ("png", path).hash(&mut hs);
    let id = cached(p, hs.finish(), || match image::open(path) {
        Ok(img) => {
            let img = img.thumbnail(51, 51).to_rgba8();
            ColorImage {
                size: [img.width() as usize, img.height() as usize],
                pixels: img.pixels().map(|c| Color32::from_white_alpha(c.0[3])).collect(),
            }
        }
        Err(_) => ColorImage::new([1, 1], Color32::TRANSPARENT),
    });
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.image(id, r.translate(vec2(0.0, 1.0)), uv, rgba(0, 0, 0, 0.45));
    p.image(id, r, uv, Color32::WHITE);
}

/// Sombra con el alcance de la de CSS: la de epaint se corta antes que la curva del navegador.
pub fn css_shadow(dy: i8, blur: u8, c: Color32) -> Shadow {
    Shadow { offset: [0, dy], blur: (blur as f32 * 1.6).min(255.0) as u8, spread: 0, color: c }
}

/// Luz del mapa (0 = noche, 1 = día), para el color de `veil`.
pub static DAY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(255);

/// Capa lisa debajo de los paneles: hace de `backdrop-filter`, sin que se vean íconos ni calles a través.
pub fn veil() -> Color32 {
    let k = DAY.load(std::sync::atomic::Ordering::Relaxed) as f32 / 255.0;
    let m = |n: f32, d: f32| (n + (d - n) * k) as u8;
    rgba(m(14.0, 60.0), m(26.0, 134.0), m(52.0, 168.0), 0.82)
}

/// Las cuatro franjas alrededor de la caja: en CSS la sombra no se pinta debajo de ella,
/// y con fondos transparentes se notaría como un color más oscuro.
pub fn shadow_clips(clip: Rect, r: Rect, radius: CornerRadius) -> [Rect; 4] {
    let h = r.shrink(1.0 + radius.nw.max(radius.sw) as f32 * 0.3);
    let h = Rect::from_min_max(h.min.round(), h.max.round());
    let (a, b) = (clip.min, clip.max);
    [
        Rect::from_min_max(a, pos2(b.x, h.min.y)),
        Rect::from_min_max(pos2(a.x, h.max.y), b),
        Rect::from_min_max(pos2(a.x, h.min.y), pos2(h.min.x, h.max.y)),
        Rect::from_min_max(pos2(h.max.x, h.min.y), pos2(b.x, h.max.y)),
    ]
    .map(|c| c.intersect(clip))
}

/// Símbolo suelto (✕, −, ↻...) con su tinta centrada en el botón.
pub fn symbol_in(p: &Painter, r: Rect, text: &str, t: T, color: Color32) {
    mark(r, text);
    symbol(p, r.center(), text, t, color);
}

/// Sombra del texto de los botones "Jugar": 0 1px 2px rgba(60,20,70,.45).
pub fn text_shadow(p: &Painter, r: Rect, icon: Option<(&str, f32, f32)>, text: &str, t: T) {
    let w = t.width(p, text);
    let (ico, gap) = icon.map_or((0.0, 0.0), |i| (i.1, i.2));
    let shift = icon.map_or(0.0, |i| svg_inset(i.0) * i.1 * 0.5);
    let x = r.center().x - (ico + gap + w) * 0.5 - shift + ico + gap;
    for (dx, dy, a) in [(0.0, 1.0, 0.22), (-1.0, 1.0, 0.08), (1.0, 1.0, 0.08), (0.0, 2.0, 0.10), (0.0, 0.0, 0.06)] {
        tx(p, pos2(x + dx, r.center().y + dy), Align2::LEFT_CENTER, text, t, rgba(60, 20, 70, a));
    }
}

/// Gradient of the active tab, the switches and the main buttons of the windows.
pub const PILL: &[(f32, C4)] = &[
    (0.0, (255, 79, 154, 0.9)),
    (0.6, (217, 70, 239, 0.85)),
    (1.0, (168, 85, 247, 0.9)),
];

/// Drop-in replacement of `Painter::text` that centres on the capital letters.
pub fn text(p: &Painter, pos: Pos2, align: Align2, s: impl ToString, font: FontId, color: Color32) -> Rect {
    let f = F::ALL
        .iter()
        .map(|x| x.0)
        .find(|f| f.family() == font.family)
        .unwrap_or(F::Sans);
    tx(p, pos, align, &s.to_string(), T(f, font.size, 0.0), color)
}

/// Soft text shadow (CSS `text-shadow: 0 1px <blur>px`), approximated with faint rings.
pub fn text_glow(p: &mut Vec<Shape>, g: &Arc<Galley>, at: Pos2, blur: f32, c: Color32) {
    for (r, n, a) in [(0.0, 1, 0.42), (blur * 0.28, 8, 0.17), (blur * 0.6, 8, 0.07)] {
        for i in 0..n {
            let (s, k) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            let col = c.gamma_multiply(a);
            p.push(Shape::galley_with_override_text_color(
                pos2(at.x + r * k, at.y + 1.0 + r * s),
                g.clone(),
                col,
            ));
        }
    }
}

/// `txl` with a soft shadow under the letters.
pub fn txl_glow(p: &Painter, x: f32, cy: f32, s: &str, t: T, c: Color32, blur: f32, sh: Color32) -> Rect {
    let g = t.galley(p, s, c);
    let ppp = p.ctx().pixels_per_point();
    let y = cy + t.0.cap() * t.1 * 0.5 - baseline_of(&g);
    let at = pos2((x * ppp).round() / ppp, (y * ppp).round() / ppp);
    let mut v = Vec::new();
    text_glow(&mut v, &g, at, blur, sh);
    p.extend(v);
    let r = Rect::from_min_size(at, g.size());
    p.galley(at, g, c);
    r
}

/// Window of the app (`.lm-win`): blurred glass, pink and violet glows, border and shadow.
pub fn window(p: &Painter, r: Rect) {
    let screen = p.ctx().screen_rect();
    shadow(p, r, 14, 30, 80, rgba(0, 0, 0, 0.6));
    let uv = Rect::from_min_max(
        pos2(r.min.x / screen.width(), r.min.y / screen.height()),
        pos2(r.max.x / screen.width(), r.max.y / screen.height()),
    );
    image_rect(p, r, 14, BLUR_WINDOW, uv, Color32::WHITE);
    // La ventana de la app actual ve el fondo ya oscurecido dos veces
    fill(p, r, 14, rgba(6, 3, 16, 0.8));
    fill(p, r, 14, rgba(16, 10, 34, 0.86));
    grad(
        p,
        r,
        14,
        &[
            Grad::Radial(0.55, 0.40, 0.5, 0.0, &[(0.0, (255, 79, 154, 0.16)), (0.7, (255, 79, 154, 0.0))]),
            Grad::Radial(0.35, 0.30, 0.15, 0.05, &[(0.0, (168, 85, 247, 0.14)), (0.7, (168, 85, 247, 0.0))]),
        ],
    );
    border(p, r, 14, white(0.12));
}

/// CSS switch: gradient track when on, white knob with a small shadow.
pub fn toggle(p: &Painter, r: Rect, on: bool) {
    skinned(false, || toggle_round(p, r, on));
}

fn toggle_round(p: &Painter, r: Rect, on: bool) {
    let rad = CornerRadius::same((r.height() * 0.5) as u8);
    if on {
        grad(p, r, rad, &[Grad::Linear(90.0, &[(0.0, (255, 79, 154, 1.0)), (1.0, (168, 85, 247, 1.0))])]);
    } else {
        fill(p, r, rad, white(0.18));
    }
    let k = r.height() * 0.5 - 3.0;
    let x = if on { r.max.x - 3.0 - k } else { r.min.x + 3.0 + k };
    let knob = Rect::from_center_size(pos2(x, r.center().y), vec2(k * 2.0, k * 2.0));
    shadow(p, knob, k as u8, 2, 6, rgba(0, 0, 0, 0.35));
    p.circle_filled(knob.center(), k, Color32::WHITE);
}

/// Dark tooltip bubble, vertically centred on `cy`.
pub fn bubble(ctx: &egui::Context, x: f32, cy: f32, s: &str) {
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("kit_bubble")));
    let t = T(F::Semi, 12.0, 0.0);
    let w = t.width(&p, s);
    let r = Rect::from_min_size(pos2(x, (cy - 13.5).round()), vec2((w + 20.0).round(), 27.0));
    fill(&p, r, 4, rgba(14, 12, 28, 0.95));
    border(&p, r, 4, white(0.14));
    txc(&p, r, s, t, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_svg_parses() {
        for (name, src) in SVGS {
            assert!(
                resvg::usvg::Tree::from_str(src, &resvg::usvg::Options::default()).is_ok(),
                "{name}"
            );
        }
    }
}
