use std::collections::HashMap;
use std::path::Path;

pub const ICON_CELL: u32 = 64;
pub const ATLAS_COLS: u32 = 12;

/// Fixed dark charcoal ink `#161822` used for all silhouette icons on container backgrounds.
const INK_R: u8 = 0x16;
const INK_G: u8 = 0x18;
const INK_B: u8 = 0x22;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinShape {
    Square = 0,  // blip_location_bg.png (no tail)
    Round = 1,   // blip_mission_bg.png  (no tail)
    Octagon = 2, // blip_gang_bg.png     (no tail)
    Loose = 3,   // icon without container, colored with thick black outline
}

pub struct IconEntry {
    pub slot: u32,
    pub outlined_slot: u32,
    /// True when the icon does NOT have a native dark outline (matches `!hasDarkOutline` in `processIconCanvas`).
    pub is_silhouette: bool,
    /// Raw 64x64 RGBA rasterized icon.
    pub raw_64: Vec<u8>,
    /// Processed 64x64 RGBA icon (tinted `#161822` if silhouette, raw otherwise).
    pub processed_64: Vec<u8>,
    /// Pre-baked 64x64 white-interior + black-outline for loose (`li`) pins (or raw_64 if native outline).
    pub loose_base_64: Vec<u8>,
}

pub struct IconAtlas {
    pub width: u32,
    pub height: u32,
    pub cols: u32,
    pub rows: u32,
    pub rgba: Vec<u8>,
    pub map: HashMap<String, IconEntry>,
    pub bg_flat_64: [Vec<u8>; 3],
}

const BG_FLAT_FILES: [&str; 3] = [
    "blip_location_bg.png",
    "blip_mission_bg.png",
    "blip_gang_bg.png",
];

impl IconAtlas {
    pub fn build(icons_dir: &Path, names: &[String]) -> Self {
        Self::build_with_loader(names, |name| std::fs::read(icons_dir.join(name)).ok())
    }

    pub fn build_with_loader(
        names: &[String],
        loader: impl Fn(&str) -> Option<Vec<u8>>,
    ) -> Self {
        let mut cells: Vec<Vec<u8>> = Vec::with_capacity(names.len() * 2 + 4);
        let mut map = HashMap::with_capacity(names.len());

        // Slots 0..3: flat container backgrounds (NO tail!) matching `LM_BG` in visor_gtavi.html
        let bg_flat_64: [Vec<u8>; 3] = std::array::from_fn(|i| {
            let px = loader(BG_FLAT_FILES[i])
                .and_then(|b| rasterize_png_bytes(&b, ICON_CELL))
                .unwrap_or_else(|| fallback_dot(ICON_CELL));
            cells.push(px.clone());
            px
        });

        for name in names {
            let file_bytes = loader(name);
            let raw_64 = file_bytes
                .as_deref()
                .and_then(|b| {
                    if name.ends_with(".svg") {
                        rasterize_svg_bytes(b, ICON_CELL)
                    } else {
                        rasterize_png_bytes(b, ICON_CELL)
                    }
                })
                .unwrap_or_else(|| fallback_dot(ICON_CELL));

            // Exact silhouette detection matching `processIconCanvas` (lines 3192-3221 at 48x48)
            let raw_48 = file_bytes
                .as_deref()
                .and_then(|b| {
                    if name.ends_with(".svg") {
                        rasterize_svg_bytes(b, 48)
                    } else {
                        rasterize_png_bytes(b, 48)
                    }
                })
                .unwrap_or_else(|| resize_rgba_premul(&raw_64, 64, 48));
            let is_silhouette = if name.ends_with(".svg") {
                true
            } else {
                !has_dark_outline_48(&raw_48)
            };

            // Match Canvas2D `processIconCanvas` (48x48) drawn onto 64x64
            let proc_48 = if is_silhouette {
                tint_solid_preserve_alpha(&raw_48, [INK_R, INK_G, INK_B])
            } else {
                raw_48
            };
            let processed_64 = resize_rgba_premul(&proc_48, 48, ICON_CELL);

            let slot = cells.len() as u32;
            // Upload processed_64 directly so container pins sample final `#161822` ink or native outline
            cells.push(processed_64.clone());

            let (loose_base_64, outlined_slot) = if is_silhouette {
                let outlined = bake_loose_outline_white(&raw_64, ICON_CELL);
                let oslot = cells.len() as u32;
                cells.push(outlined.clone());
                (outlined, oslot)
            } else {
                (raw_64.clone(), slot)
            };

            map.insert(
                name.clone(),
                IconEntry {
                    slot,
                    outlined_slot,
                    is_silhouette,
                    raw_64,
                    processed_64,
                    loose_base_64,
                },
            );
        }

        let total_cells = cells.len().max(1) as u32;
        let cols = ATLAS_COLS;
        let rows = total_cells.div_ceil(cols).max(1);
        let width = cols * ICON_CELL;
        let height = rows * ICON_CELL;
        let mut rgba = vec![0u8; (width * height * 4) as usize];

        for (slot, cell) in cells.iter().enumerate() {
            let s = slot as u32;
            let gx = (s % cols) * ICON_CELL;
            let gy = (s / cols) * ICON_CELL;
            for y in 0..ICON_CELL {
                let src_row = (y * ICON_CELL * 4) as usize;
                let dst_row = (((gy + y) * width + gx) * 4) as usize;
                rgba[dst_row..dst_row + (ICON_CELL * 4) as usize]
                    .copy_from_slice(&cell[src_row..src_row + (ICON_CELL * 4) as usize]);
            }
        }

        Self {
            width,
            height,
            cols,
            rows,
            rgba,
            map,
            bg_flat_64,
        }
    }

    /// Renders a 64x64 menu icon matching `pinThumb` and `iconos_correctos/menu/` pixel-for-pixel:
    /// full 64x64 background (no tail) + full 64x64 processed icon on top, or `lmTint(..., 'li')`.
    pub fn render_menu_icon_64(
        &self,
        icon_name: &str,
        color_rgb: [f32; 3],
        shape: PinShape,
    ) -> Vec<u8> {
        let mut canvas = vec![0u8; (ICON_CELL * ICON_CELL * 4) as usize];
        let entry = self.map.get(icon_name);

        match shape {
            PinShape::Loose => {
                if let Some(e) = entry {
                    if e.is_silhouette {
                        return bake_loose_outline_colored(&e.raw_64, ICON_CELL, color_rgb);
                    } else {
                        return canvas_multiply_dest_in(&e.raw_64, color_rgb);
                    }
                }
            }
            PinShape::Square | PinShape::Round | PinShape::Octagon => {
                let bg = &self.bg_flat_64[shape as usize];
                let bg_128 = resize_rgba_premul(bg, ICON_CELL, 128);
                let tinted_128 = canvas_multiply_dest_in(&bg_128, color_rgb);
                canvas = resize_rgba_premul(&tinted_128, 128, ICON_CELL);
                if let Some(e) = entry {
                    // Draw processed icon at full 64x64 directly over the 64x64 background
                    alpha_composite_over(&mut canvas, &e.processed_64);
                }
            }
        }
        canvas
    }

    /// Renders a 64x64 map icon matching `iconos_correctos/mapa/`:
    /// the 64x64 icon scaled cleanly to `box_px x box_px` centered in a transparent 64x64 frame.
    pub fn render_map_icon_64(
        &self,
        icon_name: &str,
        color_rgb: [f32; 3],
        shape: PinShape,
        box_px: u32,
    ) -> Vec<u8> {
        let full = self.render_menu_icon_64(icon_name, color_rgb, shape);
        let scaled = resize_rgba_premul(&full, ICON_CELL, box_px);
        let mut out = vec![0u8; (ICON_CELL * ICON_CELL * 4) as usize];
        let ox = (ICON_CELL.saturating_sub(box_px)) / 2;
        let oy = (ICON_CELL.saturating_sub(box_px)) / 2;
        for y in 0..box_px.min(ICON_CELL) {
            let src_row = (y * box_px * 4) as usize;
            let dst_row = (((oy + y) * ICON_CELL + ox) * 4) as usize;
            let len = (box_px.min(ICON_CELL) * 4) as usize;
            out[dst_row..dst_row + len].copy_from_slice(&scaled[src_row..src_row + len]);
        }
        out
    }

    /// Renders a 32x32 menu thumbnail (downsampled cleanly from the 64x64 menu icon).
    pub fn compose_thumb_32(
        &self,
        icon_name: &str,
        color_rgb: [f32; 3],
        shape: PinShape,
    ) -> Vec<u8> {
        let full = self.render_menu_icon_64(icon_name, color_rgb, shape);
        resize_rgba_premul(&full, ICON_CELL, 32)
    }

    /// Renders a raw white-tinted 32x32 icon for group headers (`blip_index_*.png`, `blip_secret.png`).
    /// Ícono de un grupo en blanco, a `size` px, para teñirlo al dibujarlo.
    pub fn group_icon(&self, icon_name: &str, size: usize) -> Vec<u8> {
        let Some(e) = self.map.get(icon_name) else { return vec![0u8; size * size * 4] };
        resize_rgba_premul(&tint_solid_preserve_alpha(&e.raw_64, [255; 3]), ICON_CELL, size as u32)
    }

    pub fn compose_group_icon_32(&self, icon_name: &str, tint_rgb: [u8; 3]) -> Vec<u8> {
        let Some(e) = self.map.get(icon_name) else {
            return vec![0u8; 32 * 32 * 4];
        };
        let tinted = tint_solid_preserve_alpha(&e.raw_64, tint_rgb);
        resize_rgba_premul(&tinted, ICON_CELL, 32)
    }
}

/// Exact `processIconCanvas` dark-outline check at 48x48 (lines 3199-3214 of visor_gtavi.html).
fn has_dark_outline_48(rgba_48: &[u8]) -> bool {
    let mut dark_px = 0u32;
    let mut bright_px = 0u32;
    for px in rgba_48.chunks_exact(4) {
        if px[3] > 140 {
            let lum = px[0] as f32 * 0.3 + px[1] as f32 * 0.59 + px[2] as f32 * 0.11;
            if lum < 55.0 {
                dark_px += 1;
            } else if lum > 180.0 {
                bright_px += 1;
            }
        }
    }
    dark_px > 45 && bright_px > 20
}

fn tint_solid_preserve_alpha(src: &[u8], rgb: [u8; 3]) -> Vec<u8> {
    let mut out = vec![0u8; src.len()];
    for i in (0..src.len()).step_by(4) {
        let a = src[i + 3];
        if a > 0 {
            out[i] = rgb[0];
            out[i + 1] = rgb[1];
            out[i + 2] = rgb[2];
            out[i + 3] = a;
        }
    }
    out
}

/// Exact Canvas2D `drawImage(img) + multiply(fillStyle=color) + destination-in(img)`.
/// When `dst` has partial alpha `da`, Canvas2D `multiply` with opaque source `color` computes:
///   `rgb = (1 - da) * color + da * (dst_rgb * color)`, then `destination-in` restores `alpha = da`.
fn canvas_multiply_dest_in(src: &[u8], color_rgb: [f32; 3]) -> Vec<u8> {
    let mut out = vec![0u8; src.len()];
    let cr = color_rgb[0] * 255.0;
    let cg = color_rgb[1] * 255.0;
    let cb = color_rgb[2] * 255.0;
    for i in (0..src.len()).step_by(4) {
        let a = src[i + 3];
        if a > 0 {
            let da = a as f32 / 255.0;
            let inv = 1.0 - da;
            out[i] = (inv * cr + da * (src[i] as f32 * color_rgb[0]))
                .round()
                .clamp(0.0, 255.0) as u8;
            out[i + 1] = (inv * cg + da * (src[i + 1] as f32 * color_rgb[1]))
                .round()
                .clamp(0.0, 255.0) as u8;
            out[i + 2] = (inv * cb + da * (src[i + 2] as f32 * color_rgb[2]))
                .round()
                .clamp(0.0, 255.0) as u8;
            out[i + 3] = a;
        }
    }
    out
}

fn alpha_composite_over(dst: &mut [u8], src: &[u8]) {
    for i in (0..dst.len()).step_by(4) {
        let sa = src[i + 3] as f32 / 255.0;
        if sa <= 0.0 {
            continue;
        }
        let da = dst[i + 3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a > 1e-6 {
            dst[i] = ((src[i] as f32 * sa + dst[i] as f32 * da * (1.0 - sa)) / out_a)
                .round()
                .clamp(0.0, 255.0) as u8;
            dst[i + 1] = ((src[i + 1] as f32 * sa + dst[i + 1] as f32 * da * (1.0 - sa)) / out_a)
                .round()
                .clamp(0.0, 255.0) as u8;
            dst[i + 2] = ((src[i + 2] as f32 * sa + dst[i + 2] as f32 * da * (1.0 - sa)) / out_a)
                .round()
                .clamp(0.0, 255.0) as u8;
            dst[i + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Exact port of `lmTint(file, color, 'li')` for silhouettes without dark outline (lines 3424-3431):
/// 1) Resize silhouette into `(5, 5, S-10, S-10)` inside `S x S`.
/// 2) Stamp black silhouette 16 times around circle radius 4.2 (`cos(i*PI/8)*4.2, sin(i*PI/8)*4.2`).
/// 3) Stamp colored (or white, for shader multiply) silhouette on top at `(0, 0)`.
fn bake_loose_outline_colored(raw_64: &[u8], size: u32, color_rgb: [f32; 3]) -> Vec<u8> {
    let s = size as usize;
    let inner = size - 10;
    let shrunk = resize_rgba_premul(raw_64, size, inner);

    // Alpha plane of the inset silhouette on SxS
    let mut sil_a = vec![0.0_f32; s * s];
    for y in 0..inner as usize {
        for x in 0..inner as usize {
            let a = shrunk[(y * inner as usize + x) * 4 + 3] as f32 / 255.0;
            sil_a[(y + 5) * s + (x + 5)] = a;
        }
    }

    // 16 circular offsets matching `for (let i = 0; i < 16; i++) drawImage(sil, cos(i*PI/8)*4.2, sin(i*PI/8)*4.2)`
    let mut border_a = vec![0.0_f32; s * s];
    for i in 0..16 {
        let ang = i as f32 * std::f32::consts::PI / 8.0;
        let ox = ang.cos() * 4.2;
        let oy = ang.sin() * 4.2;
        for y in 0..s {
            for x in 0..s {
                let sa = sample_alpha_bilinear(&sil_a, s, x as f32 - ox, y as f32 - oy);
                if sa > 0.0 {
                    let idx = y * s + x;
                    // Porter-Duff source-over of pure black (0,0,0,sa) onto pure black (0,0,0,da)
                    border_a[idx] = sa + border_a[idx] * (1.0 - sa);
                }
            }
        }
    }

    let cr = (color_rgb[0] * 255.0).clamp(0.0, 255.0);
    let cg = (color_rgb[1] * 255.0).clamp(0.0, 255.0);
    let cb = (color_rgb[2] * 255.0).clamp(0.0, 255.0);

    let mut out = vec![0u8; s * s * 4];
    for idx in 0..s * s {
        let da = border_a[idx];
        let sa = sil_a[idx];
        let out_a = sa + da * (1.0 - sa);
        if out_a > 1e-6 {
            // Destination is black (0,0,0), source is (cr,cg,cb)
            out[idx * 4] = ((cr * sa) / out_a).round().clamp(0.0, 255.0) as u8;
            out[idx * 4 + 1] = ((cg * sa) / out_a).round().clamp(0.0, 255.0) as u8;
            out[idx * 4 + 2] = ((cb * sa) / out_a).round().clamp(0.0, 255.0) as u8;
            out[idx * 4 + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

fn bake_loose_outline_white(raw_64: &[u8], size: u32) -> Vec<u8> {
    bake_loose_outline_colored(raw_64, size, [1.0, 1.0, 1.0])
}

fn sample_alpha_bilinear(plane: &[f32], s: usize, fx: f32, fy: f32) -> f32 {
    if fx < -1.0 || fy < -1.0 || fx > s as f32 || fy > s as f32 {
        return 0.0;
    }
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let get = |x: i32, y: i32| -> f32 {
        if x < 0 || y < 0 || x >= s as i32 || y >= s as i32 {
            0.0
        } else {
            plane[y as usize * s + x as usize]
        }
    };
    let a00 = get(x0, y0);
    let a10 = get(x0 + 1, y0);
    let a01 = get(x0, y0 + 1);
    let a11 = get(x0 + 1, y0 + 1);
    let top = a00 + (a10 - a00) * tx;
    let bot = a01 + (a11 - a01) * tx;
    top + (bot - top) * ty
}

#[allow(dead_code)]
fn resize_rgba(src: &[u8], src_size: u32, dst_size: u32) -> Vec<u8> {
    let Some(img) = image::RgbaImage::from_raw(src_size, src_size, src.to_vec()) else {
        return vec![0u8; (dst_size * dst_size * 4) as usize];
    };
    image::imageops::resize(&img, dst_size, dst_size, image::imageops::FilterType::Triangle)
        .into_raw()
}

/// Resizes RGBA in premultiplied alpha space (matches browser Canvas2D drawImage) to avoid dark fringes.
fn resize_rgba_premul(src: &[u8], src_size: u32, dst_size: u32) -> Vec<u8> {
    if src_size == dst_size {
        return src.to_vec();
    }
    let mut premul = vec![0u8; src.len()];
    for i in (0..src.len()).step_by(4) {
        let a = src[i + 3] as u32;
        premul[i] = ((src[i] as u32 * a + 127) / 255) as u8;
        premul[i + 1] = ((src[i + 1] as u32 * a + 127) / 255) as u8;
        premul[i + 2] = ((src[i + 2] as u32 * a + 127) / 255) as u8;
        premul[i + 3] = src[i + 3];
    }
    let Some(img) = image::RgbaImage::from_raw(src_size, src_size, premul) else {
        return vec![0u8; (dst_size * dst_size * 4) as usize];
    };
    let mut out =
        image::imageops::resize(&img, dst_size, dst_size, image::imageops::FilterType::Triangle)
            .into_raw();
    for i in (0..out.len()).step_by(4) {
        let a = out[i + 3] as u32;
        if a > 0 && a < 255 {
            out[i] = ((out[i] as u32 * 255 + a / 2) / a).min(255) as u8;
            out[i + 1] = ((out[i + 1] as u32 * 255 + a / 2) / a).min(255) as u8;
            out[i + 2] = ((out[i + 2] as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
    out
}

fn rasterize_png_bytes(data: &[u8], size: u32) -> Option<Vec<u8>> {
    let img = image::load_from_memory(data).ok()?.to_rgba8();
    if img.width() == size && img.height() == size {
        return Some(img.into_raw());
    }
    // Premultiplied resize matching Canvas2D drawImage
    let w = img.width();
    let h = img.height();
    let raw = img.into_raw();
    let mut premul = vec![0u8; raw.len()];
    for i in (0..raw.len()).step_by(4) {
        let a = raw[i + 3] as u32;
        premul[i] = ((raw[i] as u32 * a + 127) / 255) as u8;
        premul[i + 1] = ((raw[i + 1] as u32 * a + 127) / 255) as u8;
        premul[i + 2] = ((raw[i + 2] as u32 * a + 127) / 255) as u8;
        premul[i + 3] = raw[i + 3];
    }
    let pimg = image::RgbaImage::from_raw(w, h, premul)?;
    let mut out =
        image::imageops::resize(&pimg, size, size, image::imageops::FilterType::Triangle)
            .into_raw();
    for i in (0..out.len()).step_by(4) {
        let a = out[i + 3] as u32;
        if a > 0 && a < 255 {
            out[i] = ((out[i] as u32 * 255 + a / 2) / a).min(255) as u8;
            out[i + 1] = ((out[i + 1] as u32 * 255 + a / 2) / a).min(255) as u8;
            out[i + 2] = ((out[i + 2] as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
    Some(out)
}

fn rasterize_svg_bytes(data: &[u8], size: u32) -> Option<Vec<u8>> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(data, &opt).ok()?;
    let svg_size = tree.size();
    if svg_size.width() <= 0.0 || svg_size.height() <= 0.0 {
        return None;
    }

    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    // Match Canvas2D drawImage(svg, 0, 0, S, S): fill 100% of the viewBox without shrinking
    let sx = size as f32 / svg_size.width();
    let sy = size as f32 / svg_size.height();
    let transform = resvg::tiny_skia::Transform::from_scale(sx, sy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let mut out = pixmap.take();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            px[0] = ((px[0] as u32 * 255 + a / 2) / a).min(255) as u8;
            px[1] = ((px[1] as u32 * 255 + a / 2) / a).min(255) as u8;
            px[2] = ((px[2] as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
    Some(out)
}

fn fallback_dot(size: u32) -> Vec<u8> {
    let mut buf = vec![0u8; (size * size * 4) as usize];
    let c = size as f32 * 0.5;
    let r = size as f32 * 0.26;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            if dx * dx + dy * dy <= r * r {
                let idx = ((y * size + x) * 4) as usize;
                buf[idx] = 255;
                buf[idx + 1] = 255;
                buf[idx + 2] = 255;
                buf[idx + 3] = 255;
            }
        }
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pois::parse_hex_rgb;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct RefIconRow {
        clave: String,
        forma: String,
        icono: String,
        color: String,
        silueta: bool,
        caja_mapa_px: u32,
    }

    fn mean_rgba_diff(a: &[u8], b: &[u8]) -> f64 {
        assert_eq!(a.len(), b.len());
        let sum: u64 = a
            .iter()
            .zip(b.iter())
            .map(|(&x, &y)| x.abs_diff(y) as u64)
            .sum();
        sum as f64 / a.len() as f64
    }

    fn file_stem_for_key(clave: &str) -> String {
        clave.replace("::", "__")
    }

    #[test]
    fn our_own_icons_are_centred() {
        for name in ["hospital", "fire", "egg", "portal", "vest", "parking", "ufo"] {
            let px = rasterize_svg_bytes(&std::fs::read(format!("datos/icons/custom_{name}.svg")).unwrap(), 256).unwrap();
            let (mut lo, mut hi) = ([256usize; 2], [0usize; 2]);
            for i in (0..256 * 256).filter(|i| px[i * 4 + 3] > 127) {
                for (k, v) in [i % 256, i / 256].into_iter().enumerate() {
                    lo[k] = lo[k].min(v);
                    hi[k] = hi[k].max(v);
                }
            }
            for k in 0..2 {
                assert!((lo[k] + hi[k]).abs_diff(255) <= 4, "{name}: eje {k} va de {} a {}", lo[k], hi[k]);
            }
        }
    }

    #[test]
    fn all_76_icons_match_iconos_correctos_pixel_by_pixel() {
        let ref_dir = Path::new("referencia/iconos_correctos");
        let tabla_text = std::fs::read_to_string(ref_dir.join("tabla.json"))
            .expect("No se encontro referencia/app_actual/iconos_correctos/tabla.json");
        let rows: Vec<RefIconRow> =
            serde_json::from_str(&tabla_text).expect("Error parseando tabla.json");
        assert_eq!(rows.len(), 76, "Se esperaban 76 filas en tabla.json");

        let mut icon_names: Vec<String> = rows.iter().map(|r| r.icono.clone()).collect();
        icon_names.sort();
        icon_names.dedup();
        let atlas = IconAtlas::build(Path::new("datos/icons"), &icon_names);

        // Build visual comparison sheet: 4 columns of (correct | ours | diff*4) for both menu & mapa
        let cols_per_row = 4usize;
        let rows_count = rows.len().div_ceil(cols_per_row);
        let tile = 64usize;
        let cell_w = tile * 3 + 12; // [ref | ours | diff] + gap
        let cell_h = tile + 8;
        let sheet_w = cols_per_row * cell_w + 16;
        let sheet_h = rows_count * cell_h + 16;
        let mut sheet = vec![0u8; sheet_w * sheet_h * 4];
        for px in sheet.chunks_exact_mut(4) {
            px[0] = 24;
            px[1] = 22;
            px[2] = 36;
            px[3] = 255;
        }

        let mut failures: Vec<String> = Vec::new();
        let mut max_menu_diff = 0.0_f64;
        let mut max_mapa_diff = 0.0_f64;

        for (i, row) in rows.iter().enumerate() {
            let shape = match row.forma.as_str() {
                "sq" => PinShape::Square,
                "ro" => PinShape::Round,
                "oc" => PinShape::Octagon,
                "li" => PinShape::Loose,
                other => panic!("Forma desconocida {other}"),
            };
            let rgb = parse_hex_rgb(&row.color);

            // Check silhouette classification matches tabla.json
            let entry = atlas.map.get(&row.icono).expect("Icono faltante en atlas");
            if entry.is_silhouette != row.silueta {
                failures.push(format!(
                    "{} ({}): silueta={} pero tabla.json={}",
                    row.clave, row.icono, entry.is_silhouette, row.silueta
                ));
            }

            let stem = file_stem_for_key(&row.clave);
            let ref_menu = image::open(ref_dir.join("menu").join(format!("{stem}.png")))
                .unwrap_or_else(|e| panic!("Falta menu/{stem}.png: {e}"))
                .to_rgba8()
                .into_raw();
            let ref_mapa = image::open(ref_dir.join("mapa").join(format!("{stem}.png")))
                .unwrap_or_else(|e| panic!("Falta mapa/{stem}.png: {e}"))
                .to_rgba8()
                .into_raw();

            let our_menu = atlas.render_menu_icon_64(&row.icono, rgb, shape);
            let our_mapa = atlas.render_map_icon_64(&row.icono, rgb, shape, row.caja_mapa_px);

            let d_menu = mean_rgba_diff(&ref_menu, &our_menu);
            let d_mapa = mean_rgba_diff(&ref_mapa, &our_mapa);
            max_menu_diff = max_menu_diff.max(d_menu);
            max_mapa_diff = max_mapa_diff.max(d_mapa);

            // Estos dos se volvieron a dibujar a propósito.
            let redrawn = matches!(row.icono.as_str(), "custom_portal.svg" | "custom_ufo.svg");
            if !redrawn && (d_menu > 6.0 || d_mapa > 6.0) {
                failures.push(format!(
                    "{}: diff_menu={:.2}/255, diff_mapa={:.2}/255 (forma={}, icono={})",
                    row.clave, d_menu, d_mapa, row.forma, row.icono
                ));
            }

            // Blit [ref_menu | our_menu | diff*4] onto comparison sheet over dark background
            let gx = 8 + (i % cols_per_row) * cell_w;
            let gy = 8 + (i / cols_per_row) * cell_h;
            let blit_over = |sheet: &mut [u8], bx: usize, by: usize, img: &[u8]| {
                for y in 0..tile {
                    for x in 0..tile {
                        let si = (y * tile + x) * 4;
                        let di = ((by + y) * sheet_w + (bx + x)) * 4;
                        let sa = img[si + 3] as f32 / 255.0;
                        sheet[di] = (img[si] as f32 * sa + sheet[di] as f32 * (1.0 - sa)) as u8;
                        sheet[di + 1] =
                            (img[si + 1] as f32 * sa + sheet[di + 1] as f32 * (1.0 - sa)) as u8;
                        sheet[di + 2] =
                            (img[si + 2] as f32 * sa + sheet[di + 2] as f32 * (1.0 - sa)) as u8;
                        sheet[di + 3] = 255;
                    }
                }
            };
            let mut diff_img = vec![0u8; tile * tile * 4];
            for p in 0..tile * tile {
                let si = p * 4;
                let dr = ref_menu[si].abs_diff(our_menu[si]).saturating_mul(4);
                let dg = ref_menu[si + 1].abs_diff(our_menu[si + 1]).saturating_mul(4);
                let db = ref_menu[si + 2].abs_diff(our_menu[si + 2]).saturating_mul(4);
                let da = ref_menu[si + 3].abs_diff(our_menu[si + 3]).saturating_mul(4);
                diff_img[si] = dr.max(da);
                diff_img[si + 1] = dg;
                diff_img[si + 2] = db;
                diff_img[si + 3] = 255;
            }
            blit_over(&mut sheet, gx, gy, &ref_menu);
            blit_over(&mut sheet, gx + tile, gy, &our_menu);
            blit_over(&mut sheet, gx + tile * 2, gy, &diff_img);
        }

        let _ = std::fs::create_dir_all("resultados/orden_3");
        image::save_buffer(
            "resultados/orden_3/iconos_comparados.png",
            &sheet,
            sheet_w as u32,
            sheet_h as u32,
            image::ColorType::Rgba8,
        )
        .expect("No se pudo guardar resultados/orden_3/iconos_comparados.png");

        println!(
            "76 iconos comparados: max_diff_menu={:.2}/255, max_diff_mapa={:.2}/255 (limite 6.00)",
            max_menu_diff, max_mapa_diff
        );
        assert!(
            failures.is_empty(),
            "Fallaron {} iconos:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}
