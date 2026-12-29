//! Game launcher & VISE mod manager (`leonida_tracker.luau` + in-game iFruit phone app).
//! Keeps exact copies of reference mod scripts under `recursos/`, backs up any differing
//! pre-existing file before overwriting, and uninstalls strictly our own files.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const LEONIDA_TRACKER_LUAU: &[u8] = include_bytes!("../recursos/leonida_tracker.luau");
/// Avisos de trofeos: se instala junto con el mapa en vivo, salvo que se apague. Sus imágenes van en `datos/mod_trofeos`.
pub const LEONIDA_TROPHIES_LUAU: &[u8] = include_bytes!("../recursos/leonida_trofeos.luau");
pub const LEONIDA_PHONE_LUAU: &[u8] = include_bytes!("../recursos/telefono/leonida_phone.luau");
/// Todo lo demás de la app del teléfono (datos, íconos y letras), con su lugar adentro de `scripts`.
/// La lista la genera `App Telefono/generar_app_telefono.js`.
pub const LEONIDA_PHONE_FILES: &[(&str, &[u8])] = include!("../recursos/telefono/datos_rs.rs");

/// Coleccionables en el minimapa. Los genera `Mod Coleccionables/generar_coleccionables.js`.
const COLLECTIBLES_LUAU: &[u8] = include_bytes!("../recursos/coleccionables/leonida_coleccionables.luau");
const COLLECTIBLES_FILES: &[(&str, &[u8])] = include!("../recursos/coleccionables/datos_rs.rs");

/// Las fotos de los avisos salen de las del mapa: carpeta y nombres de archivo.
#[derive(Clone, Copy)]
pub struct PhonePhotos<'a> {
    pub dir: &'a Path,
    pub names: &'a [&'a str],
}

/// Our own page says where to get VISE: if its address changes, it is fixed there, without a new version.
pub fn vise_help_url(lang: crate::i18n::Lang) -> &'static str {
    crate::i18n::tr(
        lang,
        "https://github.com/ShikoMT/leonida-map-gtavi#conectarlo-con-el-juego",
        "https://github.com/ShikoMT/leonida-map-gtavi/blob/main/README.en.md#connecting-it-to-the-game",
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameConfig {
    #[serde(default)]
    pub vise_dir: String,
    #[serde(default)]
    pub game_exe: String,
    /// Avisos de trofeos en el juego (prendidos salvo que los apaguen)
    #[serde(default = "yes")]
    pub trophies: bool,
    /// Coleccionables en el minimapa del juego
    #[serde(default = "yes")]
    pub collectibles: bool,
}

fn yes() -> bool {
    true
}

impl Default for GameConfig {
    fn default() -> Self {
        Self { vise_dir: String::new(), game_exe: String::new(), trophies: true, collectibles: true }
    }
}

impl GameConfig {
    pub fn load(user_dir: &Path) -> Self {
        fs::read_to_string(user_dir.join("config.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, user_dir: &Path) -> Result<(), String> {
        fs::create_dir_all(user_dir).map_err(|e| format!("Error creando carpeta: {e}"))?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(user_dir.join("config.json"), json).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Default)]
pub struct ModStatus {
    pub vise_dir: String,
    pub vise_found: bool,
    pub scripts_dir_exists: bool,
    pub mod_installed: bool,
    pub mod_up_to_date: bool,
    pub watch_enabled: bool,
    pub vise_loader: bool,
    pub scripthook: bool,
    pub game_exe: String,
    pub phone_installed: bool,
    pub phone_up_to_date: bool,
    pub trophies_on: bool,
    pub trophies_installed: bool,
    pub trophies_up_to_date: bool,
    pub collectibles_on: bool,
    pub collectibles_installed: bool,
    pub collectibles_up_to_date: bool,
}

impl ModStatus {
    /// Los avisos de trofeos y los coleccionables están como se eligió: puestos y al día, o apagados.
    pub fn extras_ok(&self) -> bool {
        (!self.trophies_on || self.trophies_up_to_date) && (!self.collectibles_on || self.collectibles_up_to_date)
    }

    pub fn all_ready(&self) -> bool {
        self.vise_found && self.mod_installed && self.mod_up_to_date && self.extras_ok() && self.watch_enabled && !self.game_exe.is_empty()
    }
}

fn file_contains_ci(p: &Path, needle: &str) -> bool {
    match fs::metadata(p) {
        Ok(m) if m.is_file() && m.len() < 64 * 1024 * 1024 => {}
        _ => return false,
    }
    let Ok(bytes) = fs::read(p) else { return false };
    let n = needle.to_ascii_lowercase().into_bytes();
    if n.is_empty() || bytes.len() < n.len() {
        return false;
    }
    bytes
        .windows(n.len())
        .any(|w| w.iter().zip(&n).all(|(a, b)| a.to_ascii_lowercase() == *b))
}

pub fn is_vise_folder(dir: &Path) -> bool {
    dir.is_dir()
        && (dir.join("vise_core.dll").is_file()
            || dir.join("vise.ini").is_file()
            || dir.join("vodka.exe").is_file()
            || dir.join("scripts").is_dir())
}

pub fn detect_vise_loader(dir: &Path) -> bool {
    dir.join("vise_core.dll").is_file() || file_contains_ci(&dir.join("xinput1_4.dll"), "vise")
}

pub fn detect_scripthook(dir: &Path) -> bool {
    dir.join("ScriptHookVI.dll").is_file()
        || dir.join("shvi").is_dir()
        || ["hid.dll", "xinput1_4.dll", "version.dll"]
            .iter()
            .any(|f| file_contains_ci(&dir.join(f), "scripthook"))
}

pub fn resolve_game_exe(cfg: &GameConfig, dir: &Path) -> Option<PathBuf> {
    if !cfg.game_exe.trim().is_empty() {
        let p = PathBuf::from(cfg.game_exe.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    if dir.is_dir() {
        for base in [Some(dir), dir.parent()] {
            let Some(b) = base else { continue };
            for name in ["vodka.exe", "larp.exe", "JuegoFalso.exe"] {
                let p = b.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn check_watch_enabled(dir: &Path) -> bool {
    let ini_path = dir.join("vise.ini");
    if let Ok(txt) = fs::read_to_string(ini_path) {
        for line in txt.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("enable_luau_watch") {
                    return v.trim().eq_ignore_ascii_case("true") || v.trim() == "1";
                }
            }
        }
    }
    false
}

/// Writes `bytes` to `path`, creating `<filename>.bak-leonida` first if an existing file has
/// different contents (never overwrites without backup).
fn write_with_backup(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if path.is_file() {
        if let Ok(existing) = fs::read(path) {
            if existing == bytes {
                return Ok(());
            }
            let bak_name = format!(
                "{}.bak-leonida",
                path.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("archivo")
            );
            let bak = path.with_file_name(bak_name);
            if !bak.exists() {
                let _ = fs::write(&bak, &existing);
            }
        }
    }
    fs::write(path, bytes).map_err(|e| format!("Error escribiendo {}: {e}", path.display()))
}

pub fn ensure_watch_enabled(dir: &Path) -> Result<(), String> {
    let ini_path = dir.join("vise.ini");
    if !ini_path.is_file() {
        let content = "[vise]\ntick_hz = 60\nlog_level = info\nenable_luau_watch = true\n";
        fs::write(&ini_path, content).map_err(|e| format!("No se pudo crear vise.ini: {e}"))?;
        return Ok(());
    }
    if check_watch_enabled(dir) {
        return Ok(());
    }
    let orig = fs::read_to_string(&ini_path).map_err(|e| format!("Error leyendo vise.ini: {e}"))?;
    let bak = dir.join("vise.ini.bak-leonida");
    if !bak.exists() {
        let _ = fs::write(&bak, &orig);
    }
    let mut found = false;
    let mut lines: Vec<String> = orig
        .lines()
        .map(|l| {
            let trimmed = l.trim();
            if !trimmed.starts_with('#') && !trimmed.starts_with(';') {
                if let Some((k, _)) = trimmed.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("enable_luau_watch") {
                        found = true;
                        return "enable_luau_watch = true".to_string();
                    }
                }
            }
            l.to_string()
        })
        .collect();
    if !found {
        lines.push("enable_luau_watch = true".to_string());
    }
    let out = lines.join("\r\n") + "\r\n";
    fs::write(&ini_path, out).map_err(|e| format!("Error actualizando vise.ini: {e}"))?;
    Ok(())
}

fn phone_script_up_to_date(scripts_dir: &Path) -> bool {
    fs::read(scripts_dir.join("leonida_phone.luau")).is_ok_and(|c| c == LEONIDA_PHONE_LUAU)
        && LEONIDA_PHONE_FILES.iter().all(|(name, bytes)| fs::read(scripts_dir.join(name)).is_ok_and(|c| c == *bytes))
}

/// Achica las fotos del mapa al tamaño del aviso (448x208) en `leonida_map/fotos`. Las que ya están no se
/// rehacen: el nombre cambia si cambia la foto. Las cartas y las fotos verticales van enteras sobre su propio fondo borroso.
fn write_phone_photos(scripts_dir: &Path, photos: PhonePhotos) -> Result<(), String> {
    let to = scripts_dir.join("leonida_map/fotos");
    fs::create_dir_all(&to).map_err(|e| format!("Error creando leonida_map/fotos: {e}"))?;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                while let Some(name) = photos.names.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    // Las cartas están en su subcarpeta; acá van todas juntas
                    let Some(stem) = Path::new(name).file_stem() else { continue };
                    let dst = to.join(stem).with_extension("jpg");
                    // Una foto que falle no frena nada: ese aviso sale sin foto
                    if !dst.is_file() {
                        if let Some(jpg) = phone_photo(&photos.dir.join(name)) {
                            let _ = fs::write(&dst, jpg);
                        }
                    }
                }
            });
        }
    });
    Ok(())
}

fn phone_photo(src: &Path) -> Option<Vec<u8>> {
    use image::{GenericImageView, imageops::FilterType::Triangle};
    let (w, h) = (448, 208);
    let img = image::ImageReader::open(src).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let (iw, ih) = img.dimensions();
    let out = if iw as f32 / ih as f32 > 1.15 && !src.parent().is_some_and(|d| d.ends_with("cartas")) {
        img.resize_to_fill(w, h, Triangle).to_rgb8()
    } else {
        let mut bg = img.resize_to_fill(56, 26, Triangle).blur(2.0).resize_exact(w, h, Triangle).brighten(-60).to_rgb8();
        let card = img.resize(w, h - 16, Triangle).to_rgba8();
        for (x, y, px) in card.enumerate_pixels() {
            let (cx, cy) = (x + (w - card.width()) / 2, y + (h - card.height()) / 2);
            let a = px[3] as f32 / 255.0;
            let q = bg.get_pixel_mut(cx, cy);
            for i in 0..3 {
                q[i] = (px[i] as f32 * a + q[i] as f32 * (1.0 - a)) as u8;
            }
        }
        bg
    };
    let mut jpg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 82).encode_image(&out).ok()?;
    Some(jpg)
}

pub fn compute_status(cfg: &GameConfig, override_dir: Option<&Path>) -> ModStatus {
    let dir = override_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(cfg.vise_dir.trim()));
    let vise_found = !dir.as_os_str().is_empty() && is_vise_folder(&dir);
    let scripts_dir = dir.join("scripts");
    let tracker_path = scripts_dir.join("leonida_tracker.luau");
    let mod_installed = tracker_path.is_file();
    let mod_up_to_date = if mod_installed {
        fs::read(&tracker_path)
            .map(|c| c == LEONIDA_TRACKER_LUAU)
            .unwrap_or(false)
    } else {
        false
    };
    let phone_installed = scripts_dir.join("leonida_phone.luau").is_file();
    let phone_up_to_date = phone_installed && phone_script_up_to_date(&scripts_dir);
    let trophies_file = fs::read(scripts_dir.join("leonida_trofeos.luau")).ok();
    let watch_enabled = vise_found && check_watch_enabled(&dir);
    let game_exe = resolve_game_exe(cfg, &dir)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    ModStatus {
        vise_dir: dir.to_string_lossy().to_string(),
        vise_found,
        scripts_dir_exists: scripts_dir.is_dir(),
        mod_installed,
        mod_up_to_date,
        watch_enabled,
        vise_loader: vise_found && detect_vise_loader(&dir),
        scripthook: vise_found && detect_scripthook(&dir),
        game_exe,
        phone_installed,
        phone_up_to_date,
        trophies_on: cfg.trophies,
        trophies_installed: trophies_file.is_some(),
        trophies_up_to_date: trophies_file.is_some_and(|c| c == LEONIDA_TROPHIES_LUAU),
        collectibles_on: cfg.collectibles,
        collectibles_installed: scripts_dir.join("leonida_coleccionables.luau").is_file(),
        collectibles_up_to_date: fs::read(scripts_dir.join("leonida_coleccionables.luau")).is_ok_and(|c| c == COLLECTIBLES_LUAU)
            && COLLECTIBLES_FILES.iter().all(|(name, bytes)| fs::read(scripts_dir.join(name)).is_ok_and(|c| c == *bytes)),
    }
}

pub fn install_tracker_mod(
    game_dir: &Path,
    found_ids: &HashSet<String>,
    lang_code: &str,
    photos: PhonePhotos,
) -> Result<(), String> {
    if !game_dir.is_dir() {
        return Err(format!("La carpeta no existe: {}", game_dir.display()));
    }
    let scripts_dir = game_dir.join("scripts");
    fs::create_dir_all(&scripts_dir)
        .map_err(|e| format!("No se pudo crear carpeta scripts: {e}"))?;
    write_with_backup(&scripts_dir.join("leonida_tracker.luau"), LEONIDA_TRACKER_LUAU)?;
    if scripts_dir.join("leonida_phone.luau").is_file() {
        install_phone_files(&scripts_dir, photos)?;
        crate::live::write_phone_sync(found_ids, lang_code, "", "", game_dir);
    }
    ensure_watch_enabled(game_dir)?;
    Ok(())
}

/// Primero los datos y los íconos: el juego carga el script apenas aparece.
pub fn install_collectibles_mod(game_dir: &Path) -> Result<(), String> {
    let scripts_dir = game_dir.join("scripts");
    for (name, bytes) in COLLECTIBLES_FILES {
        let to = scripts_dir.join(name);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("Error creando {}: {e}", dir.display()))?;
        }
        if !fs::read(&to).is_ok_and(|c| c == *bytes) {
            fs::write(&to, bytes).map_err(|e| format!("Error escribiendo {}: {e}", to.display()))?;
        }
    }
    write_with_backup(&scripts_dir.join("leonida_coleccionables.luau"), COLLECTIBLES_LUAU)
}

pub fn uninstall_collectibles_mod(game_dir: &Path) -> Result<(), String> {
    let scripts_dir = game_dir.join("scripts");
    let script = scripts_dir.join("leonida_coleccionables.luau");
    if script.is_file() {
        fs::remove_file(&script).map_err(|e| format!("Error eliminando leonida_coleccionables.luau: {e}"))?;
    }
    for (name, _) in COLLECTIBLES_FILES {
        let _ = fs::remove_file(scripts_dir.join(name));
    }
    // Solo si quedó vacía: la app del teléfono usa la misma
    let _ = fs::remove_dir(scripts_dir.join("leonida_map"));
    Ok(())
}

/// Copia los avisos de trofeos. `pics` es `datos/mod_trofeos`; primero van las imágenes, así el juego las encuentra
/// apenas carga el script.
pub fn install_trophies_mod(game_dir: &Path, pics: &Path) -> Result<(), String> {
    let scripts_dir = game_dir.join("scripts");
    let to = scripts_dir.join("leonida_trofeos");
    fs::create_dir_all(&to).map_err(|e| format!("Error creando leonida_trofeos: {e}"))?;
    for e in fs::read_dir(pics).map_err(|e| format!("Faltan las imágenes de los trofeos: {e}"))?.flatten() {
        let dst = to.join(e.file_name());
        let same = fs::metadata(&dst).is_ok_and(|m| e.metadata().is_ok_and(|n| m.len() == n.len()));
        if !same {
            fs::copy(e.path(), &dst).map_err(|e| format!("Error copiando {}: {e}", dst.display()))?;
        }
    }
    write_with_backup(&scripts_dir.join("leonida_trofeos.luau"), LEONIDA_TROPHIES_LUAU)
}

/// Saca el script y solo las imágenes que puso Leonida Map.
pub fn uninstall_trophies_mod(game_dir: &Path, pics: &Path) -> Result<(), String> {
    let scripts_dir = game_dir.join("scripts");
    let script = scripts_dir.join("leonida_trofeos.luau");
    if script.is_file() {
        fs::remove_file(&script).map_err(|e| format!("Error eliminando leonida_trofeos.luau: {e}"))?;
    }
    let to = scripts_dir.join("leonida_trofeos");
    for e in fs::read_dir(pics).into_iter().flatten().flatten() {
        let _ = fs::remove_file(to.join(e.file_name()));
    }
    let _ = fs::remove_dir(&to);
    Ok(())
}

pub fn uninstall_tracker_mod(game_dir: &Path) -> Result<(), String> {
    let scripts_dir = game_dir.join("scripts");
    for name in ["leonida_tracker.luau", "leonida_waypoint_cmd.luau"] {
        let p = scripts_dir.join(name);
        if p.is_file() {
            fs::remove_file(&p).map_err(|e| format!("Error eliminando {name}: {e}"))?;
        }
    }
    Ok(())
}

fn install_phone_files(scripts_dir: &Path, photos: PhonePhotos) -> Result<(), String> {
    let icon_dir = scripts_dir.join("leonida_map");
    fs::create_dir_all(&icon_dir).map_err(|e| format!("Error creando leonida_map: {e}"))?;
    write_phone_photos(scripts_dir, photos)?;
    // Copy Segoe UI from Windows at runtime (never redistributed in repo)
    let fonts_dir = std::env::var("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Windows"))
        .join("Fonts");
    for (src, dst) in [
        ("segoeui.ttf", "fuente.ttf"),
        ("segoeuib.ttf", "fuente_bold.ttf"),
    ] {
        let from = fonts_dir.join(src);
        if from.is_file() {
            let _ = fs::copy(&from, icon_dir.join(dst));
        }
    }
    for (name, bytes) in LEONIDA_PHONE_FILES {
        let to = scripts_dir.join(name);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("Error creando {}: {e}", dir.display()))?;
        }
        // Son datos e imágenes nuestras, siempre iguales a la versión: no hace falta copia de la anterior
        if !fs::read(&to).is_ok_and(|c| c == *bytes) {
            fs::write(&to, bytes).map_err(|e| format!("Error escribiendo {}: {e}", to.display()))?;
        }
    }
    write_with_backup(&scripts_dir.join("leonida_phone.luau"), LEONIDA_PHONE_LUAU)?;
    Ok(())
}

pub fn install_phone_mod(
    game_dir: &Path,
    found_ids: &HashSet<String>,
    lang_code: &str,
    photos: PhonePhotos,
) -> Result<(), String> {
    if !game_dir.is_dir() {
        return Err(format!("La carpeta no existe: {}", game_dir.display()));
    }
    let scripts_dir = game_dir.join("scripts");
    fs::create_dir_all(&scripts_dir)
        .map_err(|e| format!("No se pudo crear carpeta scripts: {e}"))?;
    install_phone_files(&scripts_dir, photos)?;
    crate::live::write_phone_sync(found_ids, lang_code, "", "", game_dir);
    ensure_watch_enabled(game_dir)?;
    Ok(())
}

pub fn uninstall_phone_mod(game_dir: &Path) -> Result<(), String> {
    let scripts_dir = game_dir.join("scripts");
    for name in ["leonida_phone.luau", "leonida_phone_sync.luau"] {
        let p = scripts_dir.join(name);
        if p.is_file() {
            fs::remove_file(&p).map_err(|e| format!("Error eliminando {name}: {e}"))?;
        }
    }
    let icon_dir = scripts_dir.join("leonida_map");
    for (name, _) in LEONIDA_PHONE_FILES {
        let _ = fs::remove_file(scripts_dir.join(name));
    }
    for f in ["fuente.ttf", "fuente_bold.ttf", "titulo.ttf", "texto.ttf", "Montserrat-OFL.txt"] {
        let _ = fs::remove_file(icon_dir.join(f));
    }
    let photos = icon_dir.join("fotos");
    for e in fs::read_dir(&photos).into_iter().flatten().flatten() {
        if e.path().extension().is_some_and(|x| x == "jpg") {
            let _ = fs::remove_file(e.path());
        }
    }
    // Solo si quedaron vacías
    for d in [&photos, &icon_dir.join("pins"), &icon_dir] {
        let _ = fs::remove_dir(d);
    }
    Ok(())
}

pub fn launch_game(exe: &Path) -> Result<String, String> {
    if !exe.is_file() {
        return Err(format!("No existe el ejecutable: {}", exe.display()));
    }
    let cwd = exe
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    std::process::Command::new(exe)
        .current_dir(&cwd)
        .spawn()
        .map_err(|e| format!("No se pudo abrir {}: {e}", exe.display()))?;
    Ok(exe
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collectibles_mod_installs_and_uninstalls_only_its_files() {
        let tmp = std::env::temp_dir().join(format!("leonida_col_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("scripts/leonida_map")).unwrap();
        fs::write(tmp.join("scripts/leonida_map/icon.png"), b"x").unwrap();
        let mut cfg = GameConfig { vise_dir: tmp.to_string_lossy().to_string(), trophies: false, ..Default::default() };
        assert!(!compute_status(&cfg, None).extras_ok());
        install_collectibles_mod(&tmp).unwrap();
        assert!(compute_status(&cfg, None).extras_ok());
        assert!(tmp.join("scripts/lib/leonida_col_datos_1.luau").is_file());
        uninstall_collectibles_mod(&tmp).unwrap();
        assert!(!tmp.join("scripts/leonida_coleccionables.luau").exists() && !tmp.join("scripts/lib/leonida_col_datos_1.luau").exists());
        assert!(tmp.join("scripts/leonida_map/icon.png").is_file(), "lo de la app del teléfono queda");
        cfg.collectibles = false;
        assert!(compute_status(&cfg, None).extras_ok());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn trophies_mod_installs_updates_and_leaves_other_files_alone() {
        let tmp = std::env::temp_dir().join(format!("leonida_trofeos_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("scripts/leonida_trofeos")).unwrap();
        fs::write(tmp.join("scripts/leonida_trofeos.luau"), b"-- otra version").unwrap();
        fs::write(tmp.join("scripts/leonida_trofeos/mia.png"), b"x").unwrap();
        let pics = Path::new("datos/mod_trofeos");
        let mut cfg = GameConfig { vise_dir: tmp.to_string_lossy().to_string(), collectibles: false, ..Default::default() };
        let st = compute_status(&cfg, None);
        assert!(st.trophies_installed && !st.trophies_up_to_date && !st.extras_ok());

        install_trophies_mod(&tmp, pics).unwrap();
        assert!(compute_status(&cfg, None).extras_ok());
        assert_eq!(fs::read(tmp.join("scripts/leonida_trofeos.luau.bak-leonida")).unwrap(), b"-- otra version");
        // cada trofeo con su imagen cuadrada y la redonda de Xbox
        for t in crate::trophies::ALL.iter() {
            for f in [format!("{}.png", t.id), format!("redondo_{}.png", t.id)] {
                assert!(tmp.join("scripts/leonida_trofeos").join(&f).is_file(), "{f}");
            }
        }

        uninstall_trophies_mod(&tmp, pics).unwrap();
        assert!(!tmp.join("scripts/leonida_trofeos.luau").exists());
        let left: Vec<_> = fs::read_dir(tmp.join("scripts/leonida_trofeos")).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["mia.png"], "solo queda lo ajeno");
        assert!(!compute_status(&cfg, None).extras_ok());
        cfg.trophies = false;
        assert!(compute_status(&cfg, None).extras_ok(), "apagado a proposito no es un problema");
        // una configuracion vieja, sin la opcion, los trae prendidos
        assert!(serde_json::from_str::<GameConfig>("{\"vise_dir\":\"x\"}").unwrap().trophies);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn install_backup_byte_exact_match_and_clean_uninstall_on_fake_game() {
        let tmp = std::env::temp_dir().join(format!("leonida_mod_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("scripts")).unwrap();

        // Seed with vise.ini (watch disabled), a pre-existing older tracker, and an unrelated user mod
        fs::write(tmp.join("vise.ini"), "[vise]\nenable_luau_watch = false\n").unwrap();
        let old_tracker = b"-- vieja version del usuario\n";
        fs::write(tmp.join("scripts/leonida_tracker.luau"), old_tracker).unwrap();
        let user_mod = b"-- mod propio de otro autor\n";
        fs::write(tmp.join("scripts/otro_mod_ajeno.luau"), user_mod).unwrap();

        let found = HashSet::from(["portal_01".to_string()]);
        let pois = crate::pois::PoiDatabase::load(Path::new("datos")).unwrap();
        let names = pois.phone_photos();
        let photos = PhonePhotos { dir: Path::new("datos/fotos"), names: &names };
        install_tracker_mod(&tmp, &found, "es", photos).unwrap();
        install_phone_mod(&tmp, &found, "es", photos).unwrap();
        // Los datos del teléfono nombran cada foto y la foto está en el juego
        let data: String = LEONIDA_PHONE_FILES.iter().filter(|f| f.0.ends_with(".luau")).map(|f| std::str::from_utf8(f.1).unwrap()).collect();
        assert!(names.len() > 1000);
        for n in &names {
            let stem = Path::new(n).file_stem().unwrap().to_str().unwrap();
            assert!(data.contains(&format!("\"{stem}\"")), "falta en los datos (correr generar_app_telefono.js): {n}");
            assert!(tmp.join(format!("scripts/leonida_map/fotos/{stem}.jpg")).is_file(), "falta la foto: {n}");
        }

        // 1) Backups must exist before overwrite
        assert_eq!(
            fs::read(tmp.join("scripts/leonida_tracker.luau.bak-leonida")).unwrap(),
            old_tracker
        );
        assert!(tmp.join("vise.ini.bak-leonida").is_file());
        assert!(check_watch_enabled(&tmp));

        // 2) Installed files must match recursos/ BYTE-FOR-BYTE!
        assert_eq!(
            fs::read(tmp.join("scripts/leonida_tracker.luau")).unwrap(),
            fs::read("recursos/leonida_tracker.luau").unwrap()
        );
        assert_eq!(
            fs::read(tmp.join("scripts/leonida_phone.luau")).unwrap(),
            fs::read("recursos/telefono/leonida_phone.luau").unwrap()
        );
        for (f, _) in LEONIDA_PHONE_FILES {
            assert_eq!(fs::read(tmp.join("scripts").join(f)).unwrap(), fs::read(Path::new("recursos/telefono").join(f)).unwrap());
        }

        // 3) Status must report both mods installed and up-to-date
        let cfg = GameConfig {
            vise_dir: tmp.to_string_lossy().to_string(),
            ..Default::default()
        };
        let st = compute_status(&cfg, None);
        assert!(st.vise_found);
        assert!(st.mod_installed && st.mod_up_to_date);
        assert!(st.phone_installed && st.phone_up_to_date);
        assert!(st.watch_enabled);

        // 4) Uninstall must remove ONLY our files and leave user's unrelated mod untouched
        uninstall_tracker_mod(&tmp).unwrap();
        uninstall_phone_mod(&tmp).unwrap();
        assert!(!tmp.join("scripts/leonida_tracker.luau").exists());
        assert!(!tmp.join("scripts/leonida_phone.luau").exists());
        assert!(!tmp.join("scripts/leonida_phone_sync.luau").exists());
        for (f, _) in LEONIDA_PHONE_FILES {
            assert!(!tmp.join("scripts").join(f).exists());
        }
        assert!(!tmp.join("scripts/leonida_map").exists());
        assert_eq!(
            fs::read(tmp.join("scripts/otro_mod_ajeno.luau")).unwrap(),
            user_mod
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    /// Mide y deja las fotos en LEONIDA_FOTOS_A para mirarlas.
    #[test]
    #[ignore]
    fn phone_photos_for_looking() {
        let to = PathBuf::from(std::env::var("LEONIDA_FOTOS_A").unwrap());
        let pois = crate::pois::PoiDatabase::load(Path::new("datos")).unwrap();
        let names = pois.phone_photos();
        let t = std::time::Instant::now();
        write_phone_photos(&to, PhonePhotos { dir: Path::new("datos/fotos"), names: &names }).unwrap();
        println!("{} fotos en {:?}", names.len(), t.elapsed());
    }
}
