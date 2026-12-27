//! Puts the icon, the name and the version inside the .exe.
fn main() {
    println!("cargo:rerun-if-changed=recursos/icono.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon_with_id("recursos/icono.ico", "1");
        r.set("ProductName", "Leonida Map - Mapa Interactivo");
        r.set("FileDescription", "Leonida Map - Mapa Interactivo");
        r.set("CompanyName", "ShikoMT");
        r.set("LegalCopyright", "ShikoMT");
        r.set("OriginalFilename", "Leonida Map - Mapa Interactivo.exe");
        r.compile().expect("No se pudo poner el icono en el .exe");
    }
}
