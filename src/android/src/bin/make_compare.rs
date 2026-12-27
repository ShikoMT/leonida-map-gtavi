//! Builds side-by-side comparison sheets (Reference left vs Native Android right)
//! from `referencia/pantallas/*.jpg` and `resultados/orden_2/*.png`, plus the 3 idle clarity views.

use image::{GenericImageView, ImageBuffer, Rgba, RgbaImage, imageops::FilterType};
use std::path::Path;

fn blit(dst: &mut RgbaImage, src: &RgbaImage, ox: u32, oy: u32) {
    let (dw, dh) = dst.dimensions();
    let (sw, sh) = src.dimensions();
    for y in 0..sh {
        if oy + y >= dh {
            break;
        }
        for x in 0..sw {
            if ox + x >= dw {
                break;
            }
            dst.put_pixel(ox + x, oy + y, *src.get_pixel(x, y));
        }
    }
}

fn load_resized_h(path: &Path, target_h: u32) -> Option<RgbaImage> {
    let img = image::open(path).ok()?;
    let (w, h) = img.dimensions();
    if h == 0 {
        return None;
    }
    let nw = ((w as f64 * target_h as f64) / h as f64).round().max(1.0) as u32;
    Some(img.resize_exact(nw, target_h, FilterType::Triangle).to_rgba8())
}

fn make_pair(left_path: &Path, right_path: &Path, out_path: &Path, target_h: u32) -> bool {
    let (Some(l), Some(r)) = (load_resized_h(left_path, target_h), load_resized_h(right_path, target_h)) else {
        return false;
    };
    let gap = 16u32;
    let pad = 16u32;
    let w = pad * 2 + l.width() + gap + r.width();
    let h = pad * 2 + target_h;
    let mut canvas: RgbaImage = ImageBuffer::from_pixel(w, h, Rgba([13, 11, 28, 255]));
    blit(&mut canvas, &l, pad, pad);
    blit(&mut canvas, &r, pad + l.width() + gap, pad);
    canvas.save(out_path).is_ok()
}

fn main() {
    let ref_dir = Path::new("referencia/pantallas");
    let out_dir = Path::new("resultados/orden_2");
    let cmp_dir = out_dir.join("comparaciones");
    std::fs::create_dir_all(&cmp_dir).expect("mkdir comparaciones");

    let mut pairs: Vec<(String, RgbaImage)> = Vec::new();
    let mut entries: Vec<String> = std::fs::read_dir(ref_dir)
        .expect("ref dir")
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.ends_with(".jpg").then_some(n)
        })
        .collect();
    entries.sort();

    for jpg in &entries {
        let stem = jpg.trim_end_matches(".jpg");
        let ref_p = ref_dir.join(jpg);
        let act_p = out_dir.join(format!("{stem}.png"));
        let pair_p = cmp_dir.join(format!("cmp_{stem}.png"));
        if act_p.exists() && make_pair(&ref_p, &act_p, &pair_p, 720) {
            if let Ok(im) = image::open(&pair_p) {
                pairs.push((stem.to_string(), im.resize(760, 760, FilterType::Triangle).to_rgba8()));
            }
            println!("Par generado: {}", pair_p.display());
        }
    }

    // Contact sheet (2 columns) combining all comparison pairs
    if !pairs.is_empty() {
        let cols = 2u32;
        let rows = (pairs.len() as u32).div_ceil(cols);
        let cell_w = pairs.iter().map(|(_, i)| i.width()).max().unwrap_or(760) + 20;
        let cell_h = pairs.iter().map(|(_, i)| i.height()).max().unwrap_or(720) + 20;
        let mut sheet: RgbaImage =
            ImageBuffer::from_pixel(cols * cell_w + 20, rows * cell_h + 20, Rgba([10, 8, 22, 255]));
        for (idx, (_, im)) in pairs.iter().enumerate() {
            let c = idx as u32 % cols;
            let r = idx as u32 / cols;
            let ox = 20 + c * cell_w + (cell_w - 20 - im.width()) / 2;
            let oy = 20 + r * cell_h + (cell_h - 20 - im.height()) / 2;
            blit(&mut sheet, im, ox, oy);
        }
        let sheet_p = out_dir.join("hoja_comparacion_pantallas.png");
        sheet.save(&sheet_p).expect("save contact sheet");
        println!("Hoja completa guardada: {}", sheet_p.display());
    }

    // 3 idle clarity views side-by-side against reference
    let clarity_pairs = [
        ("clarity_leonida.png", "referencia/pantallas/01_general.jpg", "cmp_nitidez_leonida.png"),
        ("clarity_county.png", "referencia/pantallas/18_general_horizontal.jpg", "cmp_nitidez_condado.png"),
        ("clarity_vice3d.png", "referencia/pantallas/07_ficha_foto.jpg", "cmp_nitidez_vice_3d.png"),
    ];
    let mut clar_imgs = Vec::new();
    for (act, rf, out_name) in clarity_pairs {
        let ap = out_dir.join(act);
        let rp = Path::new(rf);
        let op = out_dir.join(out_name);
        if ap.exists() && rp.exists() && make_pair(rp, &ap, &op, 900) {
            println!("Nitidez generada: {}", op.display());
            if let Ok(im) = image::open(&op) {
                clar_imgs.push(im.to_rgba8());
            }
        }
    }
    if !clar_imgs.is_empty() {
        let max_w = clar_imgs.iter().map(|i| i.width()).max().unwrap_or(1000) + 32;
        let total_h: u32 = clar_imgs.iter().map(|i| i.height() + 24).sum::<u32>() + 24;
        let mut sheet: RgbaImage = ImageBuffer::from_pixel(max_w, total_h, Rgba([10, 8, 22, 255]));
        let mut y = 24u32;
        for im in clar_imgs {
            blit(&mut sheet, &im, (max_w - im.width()) / 2, y);
            y += im.height() + 24;
        }
        let out_c = out_dir.join("hoja_nitidez_3_vistas.png");
        sheet.save(&out_c).expect("save clarity sheet");
        println!("Hoja de nitidez guardada: {}", out_c.display());
    }
}
