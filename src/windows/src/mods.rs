//! Game launcher & VISE mod manager (`leonida_tracker.luau` + in-game iFruit phone app).
//! Keeps exact copies of reference mod scripts under `recursos/`, backs up any differing
//! pre-existing file before overwriting, and uninstalls strictly our own files.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const LEONIDA_TRACKER_LUAU: &[u8] = include_bytes!("../recursos/leonida_tracker.luau");
pub const LEONIDA_PHONE_LUAU: &[u8] = include_bytes!("../recursos/telefono/leonida_phone.luau");
pub const LEONIDA_PHONE_ICON: &[u8] = include_bytes!("../recursos/telefono/leonida_map/icon.png");
pub const LEONIDA_PHONE_PICS: &[(&str, &[u8])] = &[
    ("cats.png", include_bytes!("../recursos/telefono/leonida_map/cats.png")),
    ("cats2.png", include_bytes!("../recursos/telefono/leonida_map/cats2.png")),
    ("ui.png", include_bytes!("../recursos/telefono/leonida_map/ui.png")),
];
pub const LEONIDA_PHONE_DATA: &[(&str, &[u8])] = &[
    ("leonida_phone_data_1.luau", include_bytes!("../recursos/telefono/lib/leonida_phone_data_1.luau")),
    ("leonida_phone_data_2.luau", include_bytes!("../recursos/telefono/lib/leonida_phone_data_2.luau")),
    ("leonida_phone_data_3.luau", include_bytes!("../recursos/telefono/lib/leonida_phone_data_3.luau")),
    ("leonida_phone_data_4.luau", include_bytes!("../recursos/telefono/lib/leonida_phone_data_4.luau")),
    ("leonida_phone_data_5.luau", include_bytes!("../recursos/telefono/lib/leonida_phone_data_5.luau")),
    ("leonida_phone_data_6.luau", include_bytes!("../recursos/telefono/lib/leonida_phone_data_6.luau")),
    ("leonida_phone_data_7.luau", include_bytes!("../recursos/telefono/lib/leonida_phone_data_7.luau")),
];

/// Our own page says where to get VISE: if its address changes, it is fixed there, without a new version.
pub fn vise_help_url(lang: crate::i18n::Lang) -> &'static str {
    crate::i18n::tr(
        lang,
        "https://github.com/ShikoMT/leonida-map-gtavi#conectarlo-con-el-juego",
        "https://github.com/ShikoMT/leonida-map-gtavi/blob/main/README.en.md#connecting-it-to-the-game",
    )
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameConfig {
    #[serde(default)]
    pub vise_dir: String,
    #[serde(default)]
    pub game_exe: String,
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
}

impl ModStatus {
    pub fn all_ready(&self) -> bool {
        self.vise_found && self.mod_installed && self.mod_up_to_date && self.watch_enabled && !self.game_exe.is_empty()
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
    let main_ok = fs::read(scripts_dir.join("leonida_phone.luau"))
        .map(|c| c == LEONIDA_PHONE_LUAU)
        .unwrap_or(false);
    main_ok
        && LEONIDA_PHONE_DATA.iter().all(|(name, body)| {
            fs::read(scripts_dir.join("lib").join(name))
                .map(|c| c == *body)
                .unwrap_or(false)
        })
        && fs::read(scripts_dir.join("leonida_map").join("icon.png"))
            .map(|c| c == LEONIDA_PHONE_ICON)
            .unwrap_or(false)
        && LEONIDA_PHONE_PICS.iter().all(|(name, bytes)| {
            fs::read(scripts_dir.join("leonida_map").join(name))
                .map(|c| c == *bytes)
                .unwrap_or(false)
        })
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
    }
}

pub fn install_tracker_mod(
    game_dir: &Path,
    found_ids: &HashSet<String>,
    lang_code: &str,
) -> Result<(), String> {
    if !game_dir.is_dir() {
        return Err(format!("La carpeta no existe: {}", game_dir.display()));
    }
    let scripts_dir = game_dir.join("scripts");
    fs::create_dir_all(&scripts_dir)
        .map_err(|e| format!("No se pudo crear carpeta scripts: {e}"))?;
    write_with_backup(&scripts_dir.join("leonida_tracker.luau"), LEONIDA_TRACKER_LUAU)?;
    if scripts_dir.join("leonida_phone.luau").is_file() {
        install_phone_files(&scripts_dir)?;
        crate::live::write_phone_sync(found_ids, lang_code, game_dir);
    }
    ensure_watch_enabled(game_dir)?;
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

fn install_phone_files(scripts_dir: &Path) -> Result<(), String> {
    let icon_dir = scripts_dir.join("leonida_map");
    fs::create_dir_all(&icon_dir).map_err(|e| format!("Error creando leonida_map: {e}"))?;
    write_with_backup(&icon_dir.join("icon.png"), LEONIDA_PHONE_ICON)?;
    for (name, bytes) in LEONIDA_PHONE_PICS {
        write_with_backup(&icon_dir.join(name), bytes)?;
    }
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
    let lib_dir = scripts_dir.join("lib");
    fs::create_dir_all(&lib_dir).map_err(|e| format!("Error creando scripts/lib: {e}"))?;
    for (name, bytes) in LEONIDA_PHONE_DATA {
        write_with_backup(&lib_dir.join(name), bytes)?;
    }
    write_with_backup(&scripts_dir.join("leonida_phone.luau"), LEONIDA_PHONE_LUAU)?;
    Ok(())
}

pub fn install_phone_mod(
    game_dir: &Path,
    found_ids: &HashSet<String>,
    lang_code: &str,
) -> Result<(), String> {
    if !game_dir.is_dir() {
        return Err(format!("La carpeta no existe: {}", game_dir.display()));
    }
    let scripts_dir = game_dir.join("scripts");
    fs::create_dir_all(&scripts_dir)
        .map_err(|e| format!("No se pudo crear carpeta scripts: {e}"))?;
    install_phone_files(&scripts_dir)?;
    crate::live::write_phone_sync(found_ids, lang_code, game_dir);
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
    if icon_dir.is_dir() {
        for f in [
            "icon.png",
            "cats.png",
            "cats2.png",
            "ui.png",
            "fuente.ttf",
            "fuente_bold.ttf",
        ] {
            let _ = fs::remove_file(icon_dir.join(f));
        }
        let _ = fs::remove_dir(&icon_dir);
    }
    for (name, _) in LEONIDA_PHONE_DATA {
        let _ = fs::remove_file(scripts_dir.join("lib").join(name));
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
        install_tracker_mod(&tmp, &found, "es").unwrap();
        install_phone_mod(&tmp, &found, "es").unwrap();

        // 1) Backups must exist before overwrite
        assert_eq!(
            fs::read(tmp.join("scripts/leonida_tracker.luau.bak-leonida")).unwrap(),
            old_tracker
        );
        assert!(tmp.join("vise.ini.bak-leonida").is_file());
        assert!(check_watch_enabled(&tmp));

        // 2) Installed files must match recursos/ AND referencia/app_actual/telefono/ BYTE-FOR-BYTE!
        assert_eq!(
            fs::read(tmp.join("scripts/leonida_tracker.luau")).unwrap(),
            fs::read("recursos/leonida_tracker.luau").unwrap()
        );
        assert_eq!(
            fs::read(tmp.join("scripts/leonida_phone.luau")).unwrap(),
            fs::read("referencia/app_actual/telefono/leonida_phone.luau").unwrap()
        );
        assert_eq!(
            fs::read(tmp.join("scripts/leonida_map/icon.png")).unwrap(),
            fs::read("referencia/app_actual/telefono/leonida_map/icon.png").unwrap()
        );
        for (pic, _) in LEONIDA_PHONE_PICS {
            assert_eq!(
                fs::read(tmp.join("scripts/leonida_map").join(pic)).unwrap(),
                fs::read(Path::new("referencia/app_actual/telefono/leonida_map").join(pic)).unwrap()
            );
        }
        for (libf, _) in LEONIDA_PHONE_DATA {
            assert_eq!(
                fs::read(tmp.join("scripts/lib").join(libf)).unwrap(),
                fs::read(Path::new("referencia/app_actual/telefono/lib").join(libf)).unwrap()
            );
        }

        // 3) Status must report both mods installed and up-to-date
        let cfg = GameConfig {
            vise_dir: tmp.to_string_lossy().to_string(),
            game_exe: String::new(),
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
        for (libf, _) in LEONIDA_PHONE_DATA {
            assert!(!tmp.join("scripts/lib").join(libf).exists());
        }
        assert_eq!(
            fs::read(tmp.join("scripts/otro_mod_ajeno.luau")).unwrap(),
            user_mod
        );

        let _ = fs::remove_dir_all(&tmp);
    }
}
