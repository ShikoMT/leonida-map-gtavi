//! Visual drawing kit ported from `referencia/app_pc/src/ui/kit.rs` for Android.
//! - Uses ONLY embedded Montserrat (SemiBold, Bold, ExtraBold, Black) with our patched `vendor/epaint`
//!   for exact browser-like font metrics and optical text centering.
//! - Provides CSS-accurate gradients, shadows, dashed borders, SVG icon rasterization, toggles, and glows.

use super::svg_data::SVGS;
use crate::assets::AssetStore;
use egui::epaint::{RectShape, Shadow};
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureId,
    TextureOptions, pos2, vec2,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// Straight-alpha sRGB color converted to egui's premultiplied `Color32`.
pub const fn rgba_srgb(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        ((r as u32 * a as u32 + 127) / 255) as u8,
        ((g as u32 * a as u32 + 127) / 255) as u8,
        ((b as u32 * a as u32 + 127) / 255) as u8,
        a,
    )
}

pub const fn white(a: f32) -> Color32 {
    rgba_srgb(255, 255, 255, (a * 255.0 + 0.5) as u8)
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    rgba_srgb(r, g, b, (a * 255.0 + 0.5) as u8)
}

/// Colour with straight alpha, for gradients: r, g, b, a (0..1).
pub type C4 = (u8, u8, u8, f32);

pub const PILL: &[(f32, C4)] = &[
    (0.0, (255, 79, 154, 0.90)),
    (0.6, (217, 70, 239, 0.85)),
    (1.0, (168, 85, 247, 0.90)),
];

pub const PRI: &[(f32, C4)] = &[
    (0.0, (255, 79, 154, 1.0)),
    (0.6, (217, 70, 239, 1.0)),
    (1.0, (168, 85, 247, 1.0)),
];

pub const PINK_VIOLET: &[(f32, C4)] = &[
    (0.0, (255, 79, 154, 1.0)),
    (1.0, (168, 85, 247, 1.0)),
];

pub const MUTED: Color32 = rgba(232, 224, 255, 0.66);
pub const LINE: Color32 = white(0.09);
pub const ACCENT_PINK: Color32 = Color32::from_rgb(240, 90, 148);
pub const ACCENT_TEAL: Color32 = Color32::from_rgb(73, 209, 160);

/// Font weights backed by embedded Montserrat (no Windows Segoe UI on Android).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum F {
    M600,
    M700,
    M800,
    M900,
    /// GTA style: condensed (titles) and normal Roboto
    G600,
    G700,
    V300,
    V400,
    V600,
}

impl F {
    pub fn family(self) -> FontFamily {
        match self {
            F::M600 => FontFamily::Name("m600".into()),
            F::M700 => FontFamily::Name("m700".into()),
            F::M800 => FontFamily::Name("m800".into()),
            F::M900 => FontFamily::Name("m900".into()),
            F::G600 => FontFamily::Name("g600".into()),
            F::G700 => FontFamily::Name("g700".into()),
            F::V300 => FontFamily::Name("v300".into()),
            F::V400 => FontFamily::Name("v400".into()),
            F::V600 => FontFamily::Name("v600".into()),
        }
    }

    pub fn id(self, size: f32) -> FontId {
        FontId::new(size, self.family())
    }

    /// Cap-height ratio of Montserrat (used for exact optical vertical centering).
    pub fn cap(self) -> f32 {
        0.70
    }
}

/// Variable Roboto of the phone (Android 12 and later).
fn system_font() -> Option<&'static [u8]> {
    static FONT: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let bytes = std::fs::read("/system/fonts/Roboto-Regular.ttf").ok()?;
        // Older phones ship it without the width axis: every weight would look the same
        bytes.windows(4).take(400).any(|w| w == b"fvar").then_some(bytes)
    })
    .as_deref()
}

thread_local! {
    static SKIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Draws `f` with the GTA skin (square corners, its panels and letters) if `on`.
pub fn skinned<R>(on: bool, f: impl FnOnce() -> R) -> R {
    let old = SKIN.replace(on);
    let r = f();
    SKIN.set(old);
    r
}

pub fn skin() -> bool {
    SKIN.get()
}

fn corner(r: CornerRadius) -> CornerRadius {
    if skin() { CornerRadius::ZERO } else { r }
}

/// Window background of the GTA skin.
pub fn skin_window(p: &Painter, r: Rect) {
    shadow(p, r, 0, 10, 28, rgba(0, 0, 0, 0.5));
    grad(p, r, 0, &[Grad::Linear(180.0, &[(0.0, (44, 37, 57, 0.98)), (1.0, (27, 24, 38, 0.98))])]);
}

/// Installs all 4 Montserrat weights into an `egui::Context`.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    let m600 = include_bytes!("../../recursos/fuentes/Montserrat-SemiBold.ttf");
    let m700 = include_bytes!("../../recursos/fuentes/Montserrat-Bold.ttf");
    let m800 = include_bytes!("../../recursos/fuentes/Montserrat-ExtraBold.ttf");
    let m900 = include_bytes!("../../recursos/fuentes/Montserrat-Black.ttf");

    fonts
        .font_data
        .insert("m600".into(), FontData::from_static(m600).into());
    fonts
        .font_data
        .insert("m700".into(), FontData::from_static(m700).into());
    fonts
        .font_data
        .insert("m800".into(), FontData::from_static(m800).into());
    fonts
        .font_data
        .insert("m900".into(), FontData::from_static(m900).into());

    fonts
        .families
        .insert(FontFamily::Proportional, vec!["m600".into(), "m700".into()]);
    fonts
        .families
        .insert(FontFamily::Monospace, vec!["m600".into()]);
    fonts
        .families
        .insert(FontFamily::Name("m600".into()), vec!["m600".into()]);
    fonts
        .families
        .insert(FontFamily::Name("m700".into()), vec!["m700".into()]);
    fonts
        .families
        .insert(FontFamily::Name("m800".into()), vec!["m800".into()]);
    fonts
        .families
        .insert(FontFamily::Name("m900".into()), vec!["m900".into()]);

    // GTA style: the phone's own Roboto (condensed for titles), read from the system like the PC
    // app reads its fonts from Windows. Without it, Montserrat takes its place.
    for (family, axes, fallback) in [
        ("g600", "wght=600,wdth=75", "m700"),
        ("g700", "wght=750,wdth=75", "m800"),
        ("v300", "wght=300", "m600"),
        ("v400", "wght=400", "m600"),
        ("v600", "wght=600", "m700"),
    ] {
        let mut list = vec![fallback.to_owned()];
        if let Some(bytes) = system_font() {
            let name = format!("{family}@{axes}");
            fonts.font_data.insert(name.clone(), FontData::from_static(bytes).into());
            list.insert(0, name);
        }
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }
    ctx.set_fonts(fonts);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = rgba(13, 11, 28, 0.96);
    visuals.window_fill = rgba(16, 10, 34, 0.92);
    ctx.set_visuals(visuals);
}

/// Text style: font, size (dp), and CSS letter-spacing (dp).
#[derive(Clone, Copy)]
pub struct T(pub F, pub f32, pub f32);

impl T {
    /// Letters of the GTA skin for the windows shared by both styles.
    fn skinned(self) -> Self {
        if !skin() {
            return match self.0 {
                F::G600 => T(F::M700, self.1 * 0.76, self.2),
                F::G700 => T(F::M800, self.1 * 0.76, 0.2),
                F::V300 | F::V400 => T(F::M600, self.1 * 0.92, self.2),
                F::V600 => T(F::M700, self.1 * 0.92, self.2),
                _ => self,
            };
        }
        match self.0 {
            F::M600 => T(F::V400, self.1 * 1.04, self.2),
            F::M700 => T(F::V600, self.1 * 1.04, self.2),
            F::M800 | F::M900 => T(F::G700, self.1 * 1.18, self.2.min(0.4)),
            _ => self,
        }
    }

    pub fn fmt(self, color: Color32) -> TextFormat {
        let t = self.skinned();
        TextFormat {
            font_id: t.0.id(t.1),
            extra_letter_spacing: t.2,
            color,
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

    /// Truncates with "…" to fit within `max` dp.
    pub fn fit(self, p: &Painter, text: &str, max: f32) -> String {
        if max <= 6.0 || self.width(p, text) <= max {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        let (mut lo, mut hi) = (0usize, chars.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let s: String = chars[..mid].iter().collect::<String>() + "…";
            if self.width(p, &s) <= max {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        chars[..lo]
            .iter()
            .collect::<String>()
            .trim_end()
            .to_owned()
            + "…"
    }
}

fn baseline_of(g: &Galley) -> f32 {
    g.rows
        .first()
        .and_then(|r| r.glyphs.first())
        .map(|gl| gl.pos.y)
        .unwrap_or(0.0)
}

/// Draws a single line with optical centering (capital-letter middle on `pos.y`, real ink centered on `pos.x`).
pub fn tx(p: &Painter, pos: Pos2, align: Align2, text: &str, t: T, color: Color32) -> Rect {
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
    let ppp = p.ctx().pixels_per_point().max(1.0);
    let at = pos2((x * ppp).round() / ppp, (y * ppp).round() / ppp);
    let r = Rect::from_min_size(at, size);
    p.galley(at, g, color);
    r
}

pub fn txc(p: &Painter, r: Rect, text: &str, t: T, color: Color32) -> Rect {
    tx(p, r.center(), Align2::CENTER_CENTER, text, t, color)
}

pub fn txl(p: &Painter, x: f32, cy: f32, text: &str, t: T, color: Color32) -> Rect {
    tx(p, pos2(x, cy), Align2::LEFT_CENTER, text, t, color)
}

pub fn txr(p: &Painter, x: f32, cy: f32, text: &str, t: T, color: Color32) -> Rect {
    tx(p, pos2(x, cy), Align2::RIGHT_CENTER, text, t, color)
}

/// Centers a symbol ("×", "→", "▾", "?") by its actual glyph ink bounding box in both axes.
///
/// Montserrat has no triangles, ✕ or ✓ (egui would print "?"), so those are drawn as shapes.
pub fn symbol(p: &Painter, c: Pos2, text: &str, t: T, color: Color32) {
    let (w, h) = (t.1 * 0.30, t.1 * 0.19);
    let tri = match text {
        "▾" => Some([vec2(-w, -h), vec2(w, -h), vec2(0.0, h)]),
        "▴" => Some([vec2(-w, h), vec2(0.0, -h), vec2(w, h)]),
        "▸" => Some([vec2(-h, -w), vec2(h, 0.0), vec2(-h, w)]),
        _ => None,
    };
    if let Some(v) = tri {
        p.add(Shape::convex_polygon(v.iter().map(|d| c + *d).collect(), color, Stroke::NONE));
        return;
    }
    if text == "✕" {
        let d = t.1 * 0.31;
        let st = Stroke::new((t.1 * 0.10).max(1.2), color);
        p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], st);
        p.line_segment([c + vec2(d, -d), c + vec2(-d, d)], st);
        return;
    }
    let g = t.galley(p, text, color);
    let at = if g.mesh_bounds.is_positive() {
        c - g.mesh_bounds.center().to_vec2()
    } else {
        c - g.size() * 0.5
    };
    let ppp = p.ctx().pixels_per_point().max(1.0);
    p.galley(
        pos2((at.x * ppp).round() / ppp, (at.y * ppp).round() / ppp),
        g,
        color,
    );
}

/// Tick + label centered together inside a button `r`; shrinks the text if it does not fit.
pub fn check_label(p: &Painter, r: Rect, text: &str, t: T, color: Color32) {
    let (tick, gap) = (9.0, 6.0);
    let room = r.width() - 12.0 - tick - gap;
    let full = t.width(p, text);
    let t = if full > room { T(t.0, (t.1 * room / full).max(8.5), t.2) } else { t };
    let w = t.width(p, text);
    let x0 = r.center().x - (tick + gap + w) * 0.5;
    check_mark(p, pos2(x0 + tick * 0.5, r.center().y), 1.0, Stroke::new(1.7, color));
    txl(p, x0 + tick + gap, r.center().y, text, t, color);
}

/// App pin inside `r`. The SVG is a 512 px square with wide margins: this fits the pin, not the square.
pub fn logo(p: &Painter, r: Rect) {
    let k = r.height() / 303.6;
    let sq = Rect::from_min_size(
        r.min - vec2(140.4 * k, 104.2 * k),
        vec2(512.0 * k, 512.0 * k),
    );
    svg(p, "logo", sq, Color32::WHITE);
}

/// Small bar at the top of sheets that can be dragged down.
pub fn grab_handle(p: &Painter, sheet: Rect) {
    let r = Rect::from_center_size(pos2(sheet.center().x, sheet.min.y + 7.0), vec2(38.0, 4.0));
    fill(p, r, 2, white(0.28));
}

/// Soft dark halo behind map names (CSS `text-shadow`), with few copies so it stays cheap on phones.
pub fn text_halo(p: &Painter, g: &Arc<Galley>, at: Pos2, c: Color32) {
    for (dx, dy, a) in [
        (0.0, 1.0, 0.70),
        (1.1, 0.0, 0.34),
        (-1.1, 0.0, 0.34),
        (0.0, 2.1, 0.30),
        (0.0, -1.0, 0.30),
    ] {
        p.add(Shape::galley_with_override_text_color(at + vec2(dx, dy), g.clone(), c.gamma_multiply(a)));
    }
}

/// Icon + label optically centered together inside a button `r`.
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
    let w = t.width(p, text);
    let x0 = r.center().x - (ico + gap + w) * 0.5;
    svg(
        p,
        icon,
        Rect::from_center_size(pos2(x0 + ico * 0.5, r.center().y), vec2(ico, ico)),
        color,
    );
    txl(p, x0 + ico + gap, r.center().y, text, t, color);
}

pub fn para_galley(
    p: &Painter,
    width: f32,
    line_h: f32,
    spans: &[(String, T, Color32)],
) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width.max(10.0) + 0.1;
    for (s, t, c) in spans {
        let mut f = t.fmt(*c);
        f.line_height = Some(line_h);
        job.append(s, 0.0, f);
    }
    p.layout_job(job)
}

pub fn para(
    p: &Painter,
    at: Pos2,
    width: f32,
    line_h: f32,
    spans: &[(String, T, Color32)],
) -> Rect {
    let g = para_galley(p, width, line_h, spans);
    let r = Rect::from_min_size(at, g.size());
    p.galley(pos2(at.x.round(), at.y + 0.5), g, Color32::WHITE);
    r
}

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

#[derive(Clone)]
pub enum Grad<'a> {
    Linear(f32, &'a [(f32, C4)]),
    Radial(f32, f32, f32, f32, &'a [(f32, C4)]),
}

thread_local! {
    static TEX: RefCell<HashMap<u64, TextureHandle>> = RefCell::new(HashMap::new());
}

pub fn clear_texture_cache() {
    TEX.with(|m| m.borrow_mut().clear());
}

fn cached(p: &Painter, key: u64, make: impl FnOnce() -> ColorImage) -> TextureId {
    TEX.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 600 {
            m.clear();
        }
        m.entry(key)
            .or_insert_with(|| p.ctx().load_texture("kit", make(), TextureOptions::LINEAR))
            .id()
    })
}

fn sample(stops: &[(f32, C4)], t: f32) -> [f32; 4] {
    let pm = |c: C4| [c.0 as f32 * c.3, c.1 as f32 * c.3, c.2 as f32 * c.3, c.3 * 255.0];
    let mut prev = stops[0];
    for &s in stops {
        if t <= s.0 {
            let k = if s.0 > prev.0 {
                ((t - prev.0) / (s.0 - prev.0)).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let (a, b) = (pm(prev.1), pm(s.1));
            return std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
        }
        prev = s;
    }
    pm(prev.1)
}

pub fn image_rect(
    p: &Painter,
    r: Rect,
    radius: impl Into<CornerRadius>,
    id: TextureId,
    uv: Rect,
    tint: Color32,
) {
    p.add(Shape::Rect(
        RectShape::filled(r, radius, tint).with_texture(id, uv),
    ));
}

pub fn grad(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, layers: &[Grad]) {
    let radius: CornerRadius = corner(radius.into());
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
    let k = (bw.max(bh) / 160.0).max(1.0);
    let (tw, th) = ((bw / k).ceil().max(2.0) as usize, (bh / k).ceil().max(2.0) as usize);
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
        ColorImage {
            size: [tw, th],
            pixels: px,
        }
    });
    image_rect(
        p,
        r,
        radius,
        id,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

pub fn fill(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, c: Color32) {
    p.rect_filled(r, corner(radius.into()), c);
}

pub fn border(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, c: Color32) {
    p.rect_stroke(r, corner(radius.into()), Stroke::new(1.0_f32, c), StrokeKind::Inside);
}

pub fn css_shadow(dy: i8, blur: u8, c: Color32) -> Shadow {
    Shadow {
        offset: [0, dy],
        blur: (blur as f32 * 1.4).min(255.0) as u8,
        spread: 0,
        color: c,
    }
}

pub fn shadow(p: &Painter, r: Rect, radius: impl Into<CornerRadius>, dy: i8, blur: u8, c: Color32) {
    let radius = radius.into();
    let mut sh = css_shadow(dy, blur, c);
    sh.blur = sh.blur.min((r.width().min(r.height()) * 0.65) as u8);
    let shape = Shape::from(sh.as_shape(r, radius));
    p.add(shape);
}

pub fn backdrop(p: &Painter, screen: Rect, alpha: f32) {
    fill(p, screen, 0, rgba(6, 3, 16, alpha));
}

/// Mobile modal window shell (`.lm-win`) with pink & violet corner glows, dark glass fill, border & shadow.
pub fn modal_sheet(p: &Painter, r: Rect, radius: CornerRadius) {
    if skin() {
        skin_window(p, r);
        return;
    }
    shadow(p, r, radius, -8, 36, rgba(0, 0, 0, 0.58));
    fill(p, r, radius, rgba(16, 10, 34, 0.95));
    grad(
        p,
        r,
        radius,
        &[
            Grad::Radial(
                0.55,
                0.38,
                0.5,
                0.0,
                &[(0.0, (255, 79, 154, 0.16)), (0.7, (255, 79, 154, 0.0))],
            ),
            Grad::Radial(
                0.35,
                0.28,
                0.15,
                0.05,
                &[(0.0, (168, 85, 247, 0.14)), (0.7, (168, 85, 247, 0.0))],
            ),
        ],
    );
    border(p, r, radius, white(0.12));
}

pub fn glow(p: &Painter, c: Pos2, r: f32, col: C4) {
    let g = Rect::from_center_size(c, vec2(r * 2.0, r * 2.0));
    grad(
        p,
        g,
        0,
        &[Grad::Radial(
            0.5,
            0.5,
            0.5,
            0.5,
            &[
                (0.0, col),
                (0.45, (col.0, col.1, col.2, col.3 * 0.55)),
                (1.0, (col.0, col.1, col.2, 0.0)),
            ],
        )],
    );
}

pub fn dashed(p: &Painter, r: Rect, radius: f32, c: Color32) {
    let r = r.shrink(0.5);
    let mut pts = Vec::new();
    for (cx, cy, a0) in [
        (r.max.x - radius, r.min.y + radius, -90.0f32),
        (r.max.x - radius, r.max.y - radius, 0.0),
        (r.min.x + radius, r.max.y - radius, 90.0),
        (r.min.x + radius, r.min.y + radius, 180.0),
    ] {
        for i in 0..=4 {
            let a = (a0 + i as f32 * 22.5).to_radians();
            pts.push(pos2(cx + radius * a.cos(), cy + radius * a.sin()));
        }
    }
    pts.push(pts[0]);
    p.extend(Shape::dashed_line(&pts, Stroke::new(1.0_f32, c), 3.0, 3.0));
}

/// Rasterizes one of the embedded SVG icons at crisp native pixel size and caches it.
pub fn svg(p: &Painter, name: &str, r: Rect, color: Color32) {
    let ppp = p.ctx().pixels_per_point().max(1.0);
    let r = Rect::from_min_size(
        pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp),
        r.size(),
    );
    let (w, h) = (
        (r.width() * ppp).round().max(1.0) as u32,
        (r.height() * ppp).round().max(1.0) as u32,
    );
    let mut hs = DefaultHasher::new();
    ("svg", name, w, h).hash(&mut hs);
    let id = cached(p, hs.finish(), || {
        let blank = ColorImage::new([w as usize, h as usize], Color32::TRANSPARENT);
        let Some((_, src)) = SVGS.iter().find(|(n, _)| *n == name) else {
            return blank;
        };
        let Ok(tree) = resvg::usvg::Tree::from_str(src, &resvg::usvg::Options::default()) else {
            return blank;
        };
        let Some(mut pm) = resvg::tiny_skia::Pixmap::new(w, h) else {
            return blank;
        };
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
    p.image(
        id,
        r,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        color,
    );
}

/// Renders a PNG icon from `assets/icons/<name>` tinted white with subtle drop shadow (for group headers & includes).
pub fn white_icon_asset(p: &Painter, assets: &AssetStore, icon_name: &str, r: Rect, tint: Color32) {
    let mut hs = DefaultHasher::new();
    ("white_png", icon_name).hash(&mut hs);
    let id = cached(p, hs.finish(), || {
        let Ok(bytes) = assets.read_bytes(&format!("icons/{icon_name}")) else {
            return ColorImage::new([1, 1], Color32::TRANSPARENT);
        };
        match image::load_from_memory(&bytes) {
            Ok(img) => {
                let img = img.thumbnail(48, 48).to_rgba8();
                ColorImage {
                    size: [img.width() as usize, img.height() as usize],
                    pixels: img
                        .pixels()
                        .map(|c| Color32::from_white_alpha(c.0[3]))
                        .collect(),
                }
            }
            Err(_) => ColorImage::new([1, 1], Color32::TRANSPARENT),
        }
    });
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.image(id, r.translate(vec2(0.0, 1.0)), uv, rgba(0, 0, 0, 0.45));
    p.image(id, r, uv, tint);
}

/// CSS pink-violet toggle switch (`.lm-toggle`).
pub fn toggle(p: &Painter, r: Rect, on: bool) {
    skinned(false, || toggle_round(p, r, on));
}

fn toggle_round(p: &Painter, r: Rect, on: bool) {
    let rad = CornerRadius::same((r.height() * 0.5) as u8);
    if on {
        grad(
            p,
            r,
            rad,
            &[Grad::Linear(
                90.0,
                &[(0.0, (255, 79, 154, 1.0)), (1.0, (168, 85, 247, 1.0))],
            )],
        );
    } else {
        fill(p, r, rad, white(0.18));
    }
    let k = r.height() * 0.5 - 3.0;
    let x = if on {
        r.max.x - 3.0 - k
    } else {
        r.min.x + 3.0 + k
    };
    p.circle_filled(pos2(x, r.center().y), k, Color32::WHITE);
}

/// Expands a visual rect to at least `48 × 48` dp for comfortable finger tapping without enlarging the drawing!
pub fn touch_rect(visual: Rect) -> Rect {
    let min_w = 48.0_f32;
    let min_h = 48.0_f32;
    let ex = ((min_w - visual.width()) * 0.5).max(0.0);
    let ey = ((min_h - visual.height()) * 0.5).max(0.0);
    visual.expand2(vec2(ex, ey))
}

pub fn check_mark(p: &Painter, c: Pos2, k: f32, st: Stroke) {
    p.add(Shape::line(
        vec![
            c + vec2(-4.0 * k, 0.0),
            c + vec2(-1.2 * k, 2.8 * k),
            c + vec2(4.0 * k, -2.8 * k),
        ],
        st,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_svg_parses_cleanly() {
        for (name, src) in SVGS {
            assert!(
                resvg::usvg::Tree::from_str(src, &resvg::usvg::Options::default()).is_ok(),
                "SVG failed to parse: {name}"
            );
        }
    }
}
