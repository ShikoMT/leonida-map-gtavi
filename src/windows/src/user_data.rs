//! Where the user's things live, and the one-time copy from the previous app.
//!
//! - Portable (and the development folder): `usuario` next to the program.
//! - Installed: `%APPDATA%\Leonida Map`.
//! - The previous app used `%APPDATA%\MapaLeonidaGTAVI`: it is only read, never changed.

use std::fs;
use std::path::{Path, PathBuf};

pub const PORTABLE_MARK: &str = "portable.txt";
const FOLDER: &str = "Leonida Map";
const OLD_FOLDER: &str = "MapaLeonidaGTAVI";

pub fn user_dir(root: &Path, appdata: Option<&Path>) -> PathBuf {
    let beside = root.join("usuario");
    match appdata {
        Some(base) if !root.join(PORTABLE_MARK).is_file() && !beside.is_dir() => base.join(FOLDER),
        _ => beside,
    }
}

/// Copies progress, settings and photos the first time: from the installed 3.x (for the portable)
/// or from the previous app. True if it did.
pub fn import_previous(user_dir: &Path, appdata: Option<&Path>) -> bool {
    let has = |d: &Path| d.join("progreso.json").is_file();
    let any = ["progreso.json", "progreso.respaldo.json"].iter().any(|f| user_dir.join(f).exists());
    let Some(base) = appdata.filter(|_| !any) else { return false };
    let Some(old) = [FOLDER, OLD_FOLDER].iter().map(|f| base.join(f)).find(|d| d != user_dir && has(d)) else {
        return false;
    };
    if fs::create_dir_all(user_dir).is_err() {
        return false;
    }
    if let Ok(list) = fs::read_dir(old.join("photos")) {
        let to = user_dir.join("photos");
        let _ = fs::create_dir_all(&to);
        for e in list.flatten() {
            let dest = to.join(e.file_name());
            if e.path().is_file() && !dest.exists() {
                let _ = fs::copy(e.path(), dest);
            }
        }
    }
    for f in ["config.json", "host_config.json"] {
        if old.join(f).is_file() && !user_dir.join(f).exists() {
            let _ = fs::copy(old.join(f), user_dir.join(f));
        }
    }
    // The progress goes last: if something fails before, the next start tries again
    let tmp = user_dir.join("progreso.json.nuevo");
    fs::copy(old.join("progreso.json"), &tmp).is_ok()
        && fs::rename(&tmp, user_dir.join("progreso.json")).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_and_previous_app_copy() {
        let base = std::env::temp_dir().join(format!("leonida_user_data_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (root, app) = (base.join("app"), base.join("roaming"));
        let old = app.join(OLD_FOLDER);
        fs::create_dir_all(old.join("photos")).unwrap();
        fs::create_dir_all(&root).unwrap();

        // Installed: the user's folder of Windows. Portable: next to the program
        let mine = user_dir(&root, Some(&app));
        assert_eq!(mine, app.join(FOLDER));
        fs::write(root.join(PORTABLE_MARK), "x").unwrap();
        assert_eq!(user_dir(&root, Some(&app)), root.join("usuario"));

        assert!(!import_previous(&mine, Some(&app)), "nothing to copy yet");
        let text = r#"{"found":["a","b"],"cats":["portal"],"lang":"en"}"#;
        fs::write(old.join("progreso.json"), text).unwrap();
        fs::write(old.join("config.json"), "{}").unwrap();
        fs::write(old.join("photos/a.jpg"), "foto").unwrap();
        assert!(import_previous(&mine, Some(&app)));
        assert_eq!(fs::read_to_string(mine.join("progreso.json")).unwrap(), text);
        assert_eq!(fs::read_to_string(mine.join("photos/a.jpg")).unwrap(), "foto");
        assert!(mine.join("config.json").is_file());

        // Only once, and the previous app keeps everything
        fs::write(mine.join("progreso.json"), "{}").unwrap();
        assert!(!import_previous(&mine, Some(&app)));
        assert_eq!(fs::read_to_string(mine.join("progreso.json")).unwrap(), "{}");
        assert_eq!(fs::read_to_string(old.join("progreso.json")).unwrap(), text);
        let _ = fs::remove_dir_all(&base);
    }
}
