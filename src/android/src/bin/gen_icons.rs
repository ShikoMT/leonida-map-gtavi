//! Generates Android mipmap launcher icons (`ic_launcher.png`) from `recursos/intro/logo.svg`
//! onto a deep Leonida purple background (`#100A22`) with subtle radial pink glow.

use std::path::Path;

fn main() {
    let logo_svg = std::fs::read_to_string("recursos/intro/logo.svg")
        .expect("Falta recursos/intro/logo.svg");
    let wrapped = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
<defs>
  <radialGradient id="bg" cx="50%" cy="42%" r="65%">
    <stop offset="0%" stop-color="#28124d"/>
    <stop offset="55%" stop-color="#140c2b"/>
    <stop offset="100%" stop-color="#0b071a"/>
  </radialGradient>
</defs>
<rect width="512" height="512" rx="96" fill="url(#bg)"/>
<g transform="translate(56 56) scale(0.78125)">
{logo_svg}
</g>
</svg>"##
    );

    let tree = resvg::usvg::Tree::from_str(&wrapped, &resvg::usvg::Options::default())
        .expect("Error parseando SVG de icono");

    let sizes = [
        ("mipmap-mdpi", 48u32),
        ("mipmap-hdpi", 72),
        ("mipmap-xhdpi", 96),
        ("mipmap-xxhdpi", 144),
        ("mipmap-xxxhdpi", 192),
    ];

    for (folder, sz) in sizes {
        let dir = Path::new("android/res").join(folder);
        std::fs::create_dir_all(&dir).expect("mkdir mipmap");
        let mut pm = resvg::tiny_skia::Pixmap::new(sz, sz).expect("pixmap");
        let scale = sz as f32 / tree.size().width();
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
        let out = dir.join("ic_launcher.png");
        pm.save_png(&out).expect("save png");
        println!("Generado {} ({sz}x{sz})", out.display());
    }
}
