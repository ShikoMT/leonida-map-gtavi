//! Lightweight async photo cache for Android:
//! - Loads official POI photos & 3D collectible cards (`gris:` grayscale + color) from `AssetStore`.
//! - Loads/saves/deletes private user photos (`filesDir/user_photos/<id>.jpg`), resized <= 960 px
//!   to keep private app storage tiny and memory well within budget (max 12 textures in GPU).

use crate::assets::AssetStore;
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

const MAX_CACHED_PHOTOS: usize = 12;
const MAX_OFFICIAL_DIM: u32 = 812;
const MAX_USER_SAVE_DIM: u32 = 960;
/// Small pictures of the GTA pages: enough for a screen and a half of cards
const MAX_MINIS: usize = 48;
const MINI_DIM: u32 = 520;
const MINI_JOBS: usize = 4;

/// File name used for user photos and covers.
pub fn safe_id(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

pub enum PhotoStatus {
    Ready(TextureHandle, [usize; 2]),
    Loading,
    Missing,
}

pub struct MobilePhotoCache {
    assets: AssetStore,
    user_dir: PathBuf,
    textures: HashMap<String, (TextureHandle, [usize; 2])>,
    lru: VecDeque<String>,
    loading: HashSet<String>,
    missing: HashSet<String>,
    minis: HashMap<String, (TextureHandle, [usize; 2], u64)>,
    tick: u64,
    user_ids: HashSet<String>,
    covers_dir: Option<PathBuf>,
    covers: HashSet<String>,
    app_covers: HashSet<String>,
    /// The app carries the pictures of the trophies
    pub trophies: bool,
    tx: Sender<(String, Option<ColorImage>)>,
    rx: Receiver<(String, Option<ColorImage>)>,
}

impl MobilePhotoCache {
    pub fn new(assets: AssetStore, files_dir: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        let user_dir = files_dir.join("user_photos");
        // Covers copied to the phone by hand win over the ones in the app
        let covers_dir = files_dir
            .parent()
            .and_then(|d| d.file_name())
            .map(|pkg| PathBuf::from("/storage/emulated/0/Android/data").join(pkg).join("files/portadas"));
        let stems = |d: &Path| -> HashSet<String> {
            std::fs::read_dir(d)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "jpg"))
                .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned()))
                .collect()
        };
        let user_ids = stems(&user_dir);
        let covers = covers_dir.as_deref().map(stems).unwrap_or_default();
        let app_covers = assets
            .read_string("portadas/lista.txt")
            .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
            .unwrap_or_default();
        let trophies = assets.read_string("trofeos/lista.txt").is_ok();
        Self {
            trophies,
            assets,
            user_dir,
            textures: HashMap::new(),
            lru: VecDeque::new(),
            loading: HashSet::new(),
            missing: HashSet::new(),
            minis: HashMap::new(),
            tick: 0,
            user_ids,
            covers_dir,
            covers,
            app_covers,
            tx,
            rx,
        }
    }

    /// Looks again at the folder of the user's own photos.
    pub fn reload_user_photos(&mut self) {
        self.user_ids = std::fs::read_dir(&self.user_dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "jpg"))
            .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned()))
            .collect();
        self.missing.clear();
    }

    pub fn user_photo_path(&self, poi_id: &str) -> PathBuf {
        let safe: String = poi_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.user_dir.join(format!("{safe}.jpg"))
    }

    pub fn has_user_photo(&self, poi_id: &str) -> bool {
        self.user_ids.contains(&safe_id(poi_id))
    }

    /// Saves raw image bytes picked from Android gallery/photo-picker, resized <= 960 px JPEG
    /// inside private `filesDir/user_photos/` (no external storage permissions needed!).
    pub fn save_user_photo_bytes(&mut self, poi_id: &str, raw_bytes: &[u8]) -> Result<(), String> {
        let img = image::load_from_memory(raw_bytes)
            .map_err(|e| format!("No se pudo leer la imagen elegida: {e}"))?;
        let resized = if img.width() > MAX_USER_SAVE_DIM || img.height() > MAX_USER_SAVE_DIM {
            img.thumbnail(MAX_USER_SAVE_DIM, MAX_USER_SAVE_DIM)
        } else {
            img
        };
        let rgb = resized.to_rgb8();
        std::fs::create_dir_all(&self.user_dir)
            .map_err(|e| format!("No se pudo crear carpeta de fotos: {e}"))?;
        let dest = self.user_photo_path(poi_id);
        let tmp = dest.with_extension("jpg.tmp");
        let mut f = std::fs::File::create(&tmp)
            .map_err(|e| format!("No se pudo crear foto temporal: {e}"))?;
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 85);
        enc.encode_image(&rgb)
            .map_err(|e| format!("Error guardando JPEG: {e}"))?;
        drop(f);
        std::fs::rename(&tmp, &dest).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Error finalizando foto propia: {e}")
        })?;
        self.user_ids.insert(safe_id(poi_id));
        self.minis.remove(&format!("mini:user:{poi_id}"));

        let key = format!("user:{poi_id}");
        self.textures.remove(&key);
        self.missing.remove(&key);
        self.loading.remove(&key);
        Ok(())
    }

    pub fn delete_user_photo(&mut self, poi_id: &str) {
        let p = self.user_photo_path(poi_id);
        let _ = std::fs::remove_file(p);
        self.user_ids.remove(&safe_id(poi_id));
        self.minis.remove(&format!("mini:user:{poi_id}"));
        let key = format!("user:{poi_id}");
        self.textures.remove(&key);
        self.missing.remove(&key);
        self.loading.remove(&key);
    }

    pub fn poll_uploads(&mut self, ctx: &egui::Context) -> bool {
        let mut uploaded = false;
        while let Ok((key, img_opt)) = self.rx.try_recv() {
            self.loading.remove(&key);
            if let Some(img) = img_opt {
                let dims = img.size;
                let handle = ctx.load_texture(format!("photo:{key}"), img, TextureOptions::LINEAR);
                uploaded = true;
                if key.starts_with("mini:") {
                    self.minis.insert(key, (handle, dims, self.tick));
                    while self.minis.len() > MAX_MINIS {
                        let Some(old) = self.minis.iter().min_by_key(|(_, v)| v.2).map(|(k, _)| k.clone()) else { break };
                        self.minis.remove(&old);
                    }
                    continue;
                }
                self.textures.insert(key.clone(), (handle, dims));
                self.lru.retain(|k| k != &key);
                self.lru.push_back(key);
                while self.lru.len() > MAX_CACHED_PHOTOS {
                    if let Some(old) = self.lru.pop_front() {
                        self.textures.remove(&old);
                    }
                }
            } else {
                self.missing.insert(key);
            }
        }
        uploaded
    }

    pub fn has_cover(&self, safe: &str) -> bool {
        self.covers.contains(safe) || self.app_covers.contains(safe)
    }

    /// Small version of a picture: `<file>`, `gris:<file>`, `user:<poi id>`, `portada:<name>` or `trofeo:<id>`.
    pub fn mini(&mut self, what: &str, on_ready: impl FnOnce() + Send + 'static) -> Option<(egui::TextureId, [usize; 2])> {
        let key = format!("mini:{what}");
        self.tick += 1;
        if let Some(v) = self.minis.get_mut(&key) {
            v.2 = self.tick;
            return Some((v.0.id(), v.1));
        }
        // A few at a time: fast scrolling must not start dozens of decoders
        let busy = self.loading.iter().filter(|k| k.starts_with("mini:")).count();
        if busy >= MINI_JOBS || self.missing.contains(&key) || self.loading.contains(&key) {
            return None;
        }
        self.loading.insert(key.clone());
        let file = if let Some(id) = what.strip_prefix("user:") {
            Some(self.user_photo_path(id))
        } else {
            what.strip_prefix("portada:")
                .filter(|n| self.covers.contains(*n))
                .and_then(|n| Some(self.covers_dir.as_ref()?.join(format!("{n}.jpg"))))
        };
        // `cara:` keeps only the front of a card (the file has both sides next to each other)
        let (front, what) = what.strip_prefix("cara:").map_or((false, what), |w| (true, w));
        let grey = what.starts_with("gris:");
        let asset = match what.strip_prefix("portada:") {
            Some(n) => format!("portadas/{n}.jpg"),
            None => match what.strip_prefix("trofeo:") {
                Some(n) => format!("trofeos/{n}.jpg"),
                None => format!("fotos/{}", what.trim_start_matches("gris:")),
            },
        };
        let (assets, tx) = (self.assets.clone(), self.tx.clone());
        thread::spawn(move || {
            let bytes = match file {
                Some(f) => std::fs::read(f).ok(),
                None => assets.read_bytes(&asset).ok(),
            };
            let img = bytes.and_then(|b| {
                if !front {
                    return decode_bytes_to_color_image(&b, grey, MINI_DIM);
                }
                let ci = decode_bytes_to_color_image(&b, grey, MAX_OFFICIAL_DIM)?;
                let (w, h) = (ci.size[0], ci.size[1]);
                let fw = ((w as f32 * crate::ui::card3d::FACE).round() as usize).clamp(1, w);
                let pixels = ci.pixels.chunks_exact(w).flat_map(|r| &r[..fw]).copied().collect();
                Some(ColorImage { size: [fw, h], pixels })
            });
            let _ = tx.send((key, img));
            on_ready();
        });
        None
    }

    pub fn get_or_request_user(
        &mut self,
        poi_id: &str,
        on_ready: impl FnOnce() + Send + 'static,
    ) -> PhotoStatus {
        let path = self.user_photo_path(poi_id);
        if !self.has_user_photo(poi_id) {
            return PhotoStatus::Missing;
        }
        let key = format!("user:{poi_id}");
        if let Some((h, dims)) = self.textures.get(&key) {
            return PhotoStatus::Ready(h.clone(), *dims);
        }
        if self.loading.contains(&key) {
            return PhotoStatus::Loading;
        }
        self.loading.insert(key.clone());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let decoded = load_file_image(&path, false);
            let _ = tx.send((key, decoded));
            on_ready();
        });
        PhotoStatus::Loading
    }

    /// Requests an official photo (`rel_path`, optionally prefixed with `"gris:"` for unfound 3D cards).
    pub fn get_or_request(
        &mut self,
        rel_path: &str,
        on_ready: impl FnOnce() + Send + 'static,
    ) -> PhotoStatus {
        let key = rel_path.to_string();
        if let Some((h, dims)) = self.textures.get(&key) {
            return PhotoStatus::Ready(h.clone(), *dims);
        }
        if self.missing.contains(&key) {
            return PhotoStatus::Missing;
        }
        if self.loading.contains(&key) {
            return PhotoStatus::Loading;
        }
        self.loading.insert(key.clone());
        let assets = self.assets.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let (grey, clean_rel) = if let Some(rest) = key.strip_prefix("gris:") {
                (true, rest)
            } else {
                (false, key.as_str())
            };
            let asset_rel = format!("fotos/{clean_rel}");
            let decoded = assets
                .read_bytes(&asset_rel)
                .ok()
                .and_then(|bytes| decode_bytes_to_color_image(&bytes, grey, MAX_OFFICIAL_DIM));
            let _ = tx.send((key, decoded));
            on_ready();
        });
        PhotoStatus::Loading
    }

    pub fn clear_gpu(&mut self) {
        self.textures.clear();
        self.minis.clear();
        self.lru.clear();
    }
}

fn load_file_image(path: &Path, grey: bool) -> Option<ColorImage> {
    let bytes = std::fs::read(path).ok()?;
    decode_bytes_to_color_image(&bytes, grey, MAX_OFFICIAL_DIM)
}

fn decode_bytes_to_color_image(bytes: &[u8], grey: bool, max: u32) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let resized = if img.width() > max || img.height() > max {
        img.thumbnail(max, max)
    } else {
        img
    };
    let mut rgba = resized.to_rgba8();
    if grey {
        for p in rgba.pixels_mut() {
            let l = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) * 0.62;
            let v = l.round().clamp(0.0, 255.0) as u8;
            p[0] = v;
            p[1] = v;
            p[2] = v;
        }
    }
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}
