use crate::pois::PoiDatabase;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProgress {
    #[serde(default)]
    pub found: Vec<String>,
    #[serde(default)]
    pub cats: Vec<String>,
    #[serde(rename = "sfOff", default)]
    pub sf_off: Vec<String>,
    #[serde(default = "default_empty_array")]
    pub markers: Value,
    #[serde(default = "default_empty_object")]
    pub notes: Value,
    #[serde(rename = "hideFound", default = "default_true")]
    pub hide_found: bool,
    #[serde(rename = "todMode", default = "default_tod")]
    pub tod_mode: String,
    #[serde(default = "default_lang")]
    pub lang: String,
    /// Preserves any additional fields present in the JSON untouched.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SaveChange {
    Same,
    First,
    New,
    Back,
}

fn default_empty_array() -> Value {
    Value::Array(Vec::new())
}

fn default_empty_object() -> Value {
    Value::Object(serde_json::Map::new())
}

fn default_true() -> bool {
    true
}

fn default_tod() -> String {
    "night".to_string()
}

fn default_lang() -> String {
    "es".to_string()
}

impl Default for UserProgress {
    fn default() -> Self {
        Self {
            found: Vec::new(),
            cats: Vec::new(),
            sf_off: Vec::new(),
            markers: default_empty_array(),
            notes: default_empty_object(),
            hide_found: true,
            tod_mode: default_tod(),
            lang: default_lang(),
            extra: BTreeMap::new(),
        }
    }
}

/// Maps every legacy alias ID -> canonical current POI ID.
pub fn build_alias_map(pois: &PoiDatabase) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for item in &pois.items {
        for old_id in &item.alias {
            map.insert(old_id.clone(), item.id.clone());
        }
    }
    map
}

/// Resolves all IDs in `raw_found` through `alias_map` into a canonical `HashSet<String>`.
pub fn resolve_found_with_aliases(
    raw_found: &[String],
    alias_map: &HashMap<String, String>,
) -> HashSet<String> {
    let mut out = HashSet::with_capacity(raw_found.len());
    for id in raw_found {
        if let Some(canonical) = alias_map.get(id) {
            out.insert(canonical.clone());
        } else {
            out.insert(id.clone());
        }
    }
    out
}

impl UserProgress {
    /// Reads a progress text. A field that does not fit is dropped alone, not everything with it.
    pub fn from_text(text: &str) -> Option<Self> {
        let all: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        if let Ok(p) = serde_json::from_value::<Self>(all.clone()) {
            return Some(p);
        }
        let mut good = serde_json::Map::new();
        for (k, mut v) in all.as_object()?.clone() {
            if let (true, Some(list)) = (["found", "cats", "sfOff"].contains(&k.as_str()), v.as_array_mut()) {
                list.retain(Value::is_string);
            }
            let alone = Value::Object([(k.clone(), v.clone())].into_iter().collect());
            if serde_json::from_value::<Self>(alone).is_ok() {
                good.insert(k, v);
            }
        }
        serde_json::from_value(Value::Object(good)).ok()
    }

    fn read(path: &Path) -> Option<Self> {
        // Another program (antivirus, backup) may hold it for a moment
        for wait in [0, 60, 120, 240] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            match std::fs::read(path) {
                Ok(b) => return Self::from_text(&String::from_utf8_lossy(&b)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
                Err(_) => {}
            }
        }
        None
    }

    /// The user's progress at start. If the file is damaged or gone, the last good copy is used
    /// and the damaged one is kept aside, never overwritten. `write` false: only reads.
    pub fn load_safe(path: &Path, write: bool) -> Self {
        let copy = path.with_extension("respaldo.json");
        if let Some(p) = Self::read(path) {
            let last = Self::read(&copy).map_or(0, |c| c.found.len());
            if write && p.found.len() >= last {
                let _ = p.save_atomic(&copy);
            }
            return p;
        }
        if write && path.exists() {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let _ = std::fs::copy(path, path.with_extension(format!("roto-{secs}.json")));
        }
        Self::read(&copy).unwrap_or_default()
    }

    /// Loads `user_path` if it exists; otherwise starts with a clean empty profile
    /// (`hide_found = true`, 0 found items) without copying the owner's progress.
    pub fn load_or_default(user_path: &Path) -> Result<Self, String> {
        if user_path.exists() {
            let text = std::fs::read_to_string(user_path)
                .map_err(|e| format!("No se pudo leer {}: {e}", user_path.display()))?;
            let prog: Self = serde_json::from_str(&text)
                .map_err(|e| format!("Error parseando {}: {e}", user_path.display()))?;
            return Ok(prog);
        }
        Ok(Self::default())
    }

    /// Loads `user_path` if it exists; otherwise imports `seed_path` (if present) and persists
    /// it safely to `user_path`. Used only when explicitly requested (`--importar-progreso`) or in tests.
    pub fn load_or_import(
        user_path: &Path,
        seed_path: &Path,
        write_if_imported: bool,
    ) -> Result<Self, String> {
        if user_path.exists() {
            let text = std::fs::read_to_string(user_path)
                .map_err(|e| format!("No se pudo leer {}: {e}", user_path.display()))?;
            let prog: Self = serde_json::from_str(&text)
                .map_err(|e| format!("Error parseando {}: {e}", user_path.display()))?;
            return Ok(prog);
        }

        if seed_path.exists() {
            let text = std::fs::read_to_string(seed_path)
                .map_err(|e| format!("No se pudo leer {}: {e}", seed_path.display()))?;
            let prog: Self = serde_json::from_str(&text)
                .map_err(|e| format!("Error parseando {}: {e}", seed_path.display()))?;
            if write_if_imported {
                prog.save_atomic(user_path)?;
            }
            return Ok(prog);
        }

        Ok(Self::default())
    }

    /// Safe atomic write: write to a `.tmp` file in the same directory, flush/sync, then rename.
    pub fn save_atomic(&self, dest: &Path) -> Result<(), String> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("No se pudo crear {}: {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Error serializando progreso: {e}"))?;

        let tmp_name = format!(
            "{}.tmp",
            dest.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("progreso.json")
        );
        let tmp_path = dest.with_file_name(tmp_name);

        {
            let mut file = std::fs::File::create(&tmp_path)
                .map_err(|e| format!("No se pudo crear {}: {e}", tmp_path.display()))?;
            file.write_all(json.as_bytes())
                .map_err(|e| format!("Error escribiendo {}: {e}", tmp_path.display()))?;
            file.sync_all()
                .map_err(|e| format!("Error sincronizando {}: {e}", tmp_path.display()))?;
        }

        let mut moved = std::fs::rename(&tmp_path, dest);
        for wait in [40, 120, 300] {
            if moved.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(wait));
            moved = std::fs::rename(&tmp_path, dest);
        }
        moved.map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            format!(
                "Error renombrando {} -> {}: {e}",
                tmp_path.display(),
                dest.display()
            )
        })?;
        Ok(())
    }

    pub fn sync_from_state(
        &mut self,
        found_ids: &HashSet<String>,
        enabled_cats: &HashSet<String>,
        off_sf: &HashSet<String>,
        hide_found: bool,
        target_day: f32,
    ) {
        let mut f: Vec<String> = found_ids.iter().cloned().collect();
        f.sort();
        self.found = f;

        let mut c: Vec<String> = enabled_cats.iter().cloned().collect();
        c.sort();
        self.cats = c;

        let mut s: Vec<String> = off_sf.iter().cloned().collect();
        s.sort();
        self.sf_off = s;

        self.hide_found = hide_found;
        self.tod_mode = if target_day >= 0.5 {
            "day".to_string()
        } else {
            "night".to_string()
        };
    }

    /// Partida del juego a la que pertenece lo encontrado; vacía hasta conocer una.
    pub fn save_id(&self) -> &str {
        self.extra.get("partida").and_then(Value::as_str).unwrap_or("")
    }

    /// Cambia a la lista de la partida `id`. Los trofeos son de la persona y quedan siempre.
    pub fn enter_save(&mut self, id: &str, found: &mut HashSet<String>) -> SaveChange {
        let old = self.save_id().to_owned();
        if old == id {
            return SaveChange::Same;
        }
        let mut mine: Vec<String> = found.iter().filter(|f| !f.starts_with("trofeo:")).cloned().collect();
        mine.sort();
        let saves = self.extra.entry("partidas".to_owned()).or_insert_with(|| Value::Object(Default::default()));
        if !saves.is_object() {
            *saves = Value::Object(Default::default());
        }
        let saves = saves.as_object_mut().unwrap();
        // La primera se queda con lo que había; la copia "previa" guarda esa lista tal cual estaba
        saves.insert(if old.is_empty() { "previa".to_owned() } else { old.clone() }, mine.into());
        let back = saves.remove(id);
        self.extra.insert("partida".to_owned(), id.into());
        if old.is_empty() {
            return SaveChange::First;
        }
        found.retain(|f| f.starts_with("trofeo:"));
        let known = back.is_some();
        for f in back.iter().filter_map(Value::as_array).flatten().filter_map(Value::as_str) {
            found.insert(f.to_owned());
        }
        if known { SaveChange::Back } else { SaveChange::New }
    }

    pub fn splash_enabled(&self) -> bool {
        self.extra
            .get("splashEnabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    }

    pub fn set_splash_enabled(&mut self, enabled: bool) {
        self.extra
            .insert("splashEnabled".to_string(), Value::Bool(enabled));
    }

    pub fn perf_mode(&self) -> bool {
        self.extra
            .get("perfMode")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn set_perf_mode(&mut self, enabled: bool) {
        self.extra
            .insert("perfMode".to_string(), Value::Bool(enabled));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_save_keeps_its_own_list() {
        let set = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<HashSet<String>>();
        let mut p = UserProgress::default();
        let mut f = set(&["carta_1", "trofeo:trust"]);
        assert_eq!(p.enter_save("pa", &mut f), SaveChange::First);
        assert_eq!(f, set(&["carta_1", "trofeo:trust"]));
        assert_eq!(p.extra["partidas"]["previa"], serde_json::json!(["carta_1"]));
        assert_eq!(p.enter_save("pa", &mut f), SaveChange::Same);
        f.insert("carta_2".into());
        assert_eq!(p.enter_save("pb", &mut f), SaveChange::New);
        assert_eq!(f, set(&["trofeo:trust"]));
        f.insert("carta_9".into());
        f.insert("trofeo:t".into());
        // Lo guardado sobrevive a escribir y leer el archivo
        p = UserProgress::from_text(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(p.enter_save("pa", &mut f), SaveChange::Back);
        assert_eq!(f, set(&["carta_1", "carta_2", "trofeo:trust", "trofeo:t"]));
        assert_eq!(p.enter_save("pb", &mut f), SaveChange::Back);
        assert_eq!(f, set(&["carta_9", "trofeo:trust", "trofeo:t"]));
    }

    #[test]
    fn progress_survives_a_damaged_file() {
        let dir = std::env::temp_dir().join(format!("leonida_safe_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("progreso.json");
        assert!(UserProgress::load_safe(&f, true).found.is_empty());

        // A good start leaves a copy
        std::fs::write(&f, r#"{"found":["a","b","c"],"notes":{"a":"x"}}"#).unwrap();
        assert_eq!(UserProgress::load_safe(&f, true).found.len(), 3);

        // Cut in half: the copy is used and the damaged file stays aside
        std::fs::write(&f, r#"{"found":["a","b","#).unwrap();
        let p = UserProgress::load_safe(&f, true);
        assert_eq!((p.found.len(), p.notes["a"].as_str()), (3, Some("x")));
        let aside = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("roto")).count();
        assert_eq!(aside, 1);

        // Empty or gone
        std::fs::write(&f, "").unwrap();
        assert_eq!(UserProgress::load_safe(&f, true).found.len(), 3);
        std::fs::remove_file(&f).unwrap();
        assert_eq!(UserProgress::load_safe(&f, true).found.len(), 3);

        // One wrong field does not take the rest with it
        let p = UserProgress::from_text(r#"{"found":["a",7,"b"],"lang":null,"hideFound":"1","notes":{"a":"x"}}"#).unwrap();
        assert_eq!((p.found.len(), p.lang.as_str(), p.notes["a"].as_str()), (2, "es", Some("x")));
        let _ = std::fs::remove_dir_all(&dir);
    }
    use crate::pois::PoiItem;

    #[test]
    fn alias_id_resolves_to_new_poi_id() {
        let db = PoiDatabase {
            groups: vec![],
            categories: vec![],
            items: vec![PoiItem {
                id: "new_id_123".into(),
                c: "comercios".into(),
                sf: None,
                n: "247 en Millport".into(),
                x: 0.0,
                y: 0.0,
                z: 0.0,
                r: String::new(),
                d: String::new(),
                h: String::new(),
                ic: None,
                sub: None,
                alias: vec!["old_legacy_id_999".into()],
                img: None,
                code: None,
                ch: None,
                step: None,
                vm: None,
                gz: None,
                spo: 0,
                tier: None,
                inc: vec![],
                ty: None,
            }],
            cat_index: HashMap::new(),
            cat_colors_rgb: vec![],
            enabled: vec![],
        };

        let amap = build_alias_map(&db);
        let raw = vec![
            "old_legacy_id_999".to_string(),
            "direct_id_456".to_string(),
        ];
        let resolved = resolve_found_with_aliases(&raw, &amap);

        assert!(resolved.contains("new_id_123"));
        assert!(!resolved.contains("old_legacy_id_999"));
        assert!(resolved.contains("direct_id_456"));
    }

    #[test]
    fn import_preserves_all_fields_and_saves_atomically() {
        let tmp_dir = std::env::temp_dir().join("leonida_progress_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let seed = tmp_dir.join("seed.json");
        let user = tmp_dir.join("usuario").join("progreso.json");

        let sample = r#"{
            "found": ["portal_01"],
            "cats": ["misterios"],
            "sfOff": ["misterios::aliens"],
            "markers": [{"name": "Scuttlebutt Dr", "x": -2224.28, "y": -5555.21}],
            "notes": {"portal_01": "revisado"},
            "hideFound": true,
            "todMode": "night",
            "lang": "es"
        }"#;
        std::fs::write(&seed, sample).unwrap();

        let mut loaded = UserProgress::load_or_import(&user, &seed, true).unwrap();
        assert!(user.exists());
        assert_eq!(loaded.found, vec!["portal_01"]);
        assert_eq!(loaded.cats, vec!["misterios"]);
        assert_eq!(loaded.sf_off, vec!["misterios::aliens"]);
        assert!(loaded.hide_found);
        assert_eq!(loaded.tod_mode, "night");
        assert_eq!(loaded.lang, "es");
        assert_eq!(loaded.markers.as_array().unwrap().len(), 1);
        assert_eq!(loaded.notes["portal_01"], "revisado");

        // Update found list and re-save atomically, verifying preserved fields survive intact
        let mut found_set = HashSet::new();
        found_set.insert("portal_01".to_string());
        found_set.insert("portal_02".to_string());
        let mut cats_set = HashSet::new();
        cats_set.insert("portal".to_string());
        let sf_set = HashSet::new();
        loaded.sync_from_state(&found_set, &cats_set, &sf_set, false, 1.0);
        loaded.save_atomic(&user).unwrap();

        // Reload from user file (seed should now be ignored)
        let reloaded = UserProgress::load_or_import(&user, &seed, true).unwrap();
        assert_eq!(reloaded.found, vec!["portal_01", "portal_02"]);
        assert_eq!(reloaded.tod_mode, "day");
        assert!(!reloaded.hide_found);
        assert_eq!(reloaded.lang, "es");
        assert_eq!(reloaded.markers[0]["name"], "Scuttlebutt Dr");
        assert_eq!(reloaded.notes["portal_01"], "revisado");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn new_profile_starts_empty_with_hide_found_true_and_respects_saved_false() {
        let tmp_dir = std::env::temp_dir().join("leonida_new_profile_test");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let missing = tmp_dir.join("progreso.json");
        let fresh = UserProgress::load_or_default(&missing).unwrap();
        assert!(fresh.found.is_empty());
        assert!(fresh.hide_found);

        std::fs::write(&missing, r#"{"found":["p1"],"hideFound":false}"#).unwrap();
        let saved = UserProgress::load_or_default(&missing).unwrap();
        assert_eq!(saved.found, vec!["p1"]);
        assert!(!saved.hide_found);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
