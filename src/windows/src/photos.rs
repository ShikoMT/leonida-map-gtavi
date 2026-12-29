use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

const MAX_CACHED_PHOTOS: usize = 16;
const MAX_PHOTO_DIM: u32 = 1024;
const MAX_USER_PHOTO_DIM: u32 = 960;

pub const USER_PHOTO_PREFIX: &str = "user::";
/// Portadas de Resumen: `datos/portadas/<clave>.jpg`. Si hay una igual en `usuario/portadas`, manda esa.
const COVER_PREFIX: &str = "portada:";

pub fn cover_key(story: &str) -> String {
    format!("{COVER_PREFIX}{}", sanitize_photo_id(story))
}

/// La misma, chica: reducida de más se ve dentada en una tarjeta.
const SMALL_COVER_PREFIX: &str = "portadita:";

pub fn small_cover_key(story: &str) -> String {
    format!("{SMALL_COVER_PREFIX}{}", sanitize_photo_id(story))
}

pub fn sanitize_photo_id(poi_id: &str) -> String {
    poi_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(120)
        .collect()
}

pub fn user_photo_key(poi_id: &str) -> String {
    format!("{USER_PHOTO_PREFIX}{}", sanitize_photo_id(poi_id))
}

pub struct DecodedPhoto {
    pub rel_path: String,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    /// Set when a background save also completed for a user photo safe ID
    pub saved_user_id: Option<String>,
}

pub enum PhotoStatus<'a> {
    Ready(&'a TextureHandle, [usize; 2]),
    Loading,
    Missing,
}

pub struct PhotoCache {
    fotos_dir: PathBuf,
    user_photos_dir: PathBuf,
    user_photo_ids: HashSet<String>,
    covers_dir: PathBuf,
    covers: HashSet<String>,
    tx: Sender<Result<DecodedPhoto, String>>,
    rx: Receiver<Result<DecodedPhoto, String>>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    textures: HashMap<String, (TextureHandle, [usize; 2])>,
    lru: VecDeque<String>,
    max_items: usize,
    max_dim: u32,
    max_jobs: usize,
}

impl PhotoCache {
    pub fn new(fotos_dir: PathBuf, user_photos_dir: PathBuf) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut user_photo_ids = HashSet::new();
        if let Ok(rd) = std::fs::read_dir(&user_photos_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("jpg"))
                    .unwrap_or(false)
                {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        user_photo_ids.insert(stem.to_string());
                    }
                }
            }
        }
        let covers_dir = user_photos_dir.with_file_name("portadas");
        let covers = [&covers_dir, &fotos_dir.with_file_name("portadas")]
            .into_iter()
            .filter_map(|d| std::fs::read_dir(d).ok())
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".jpg").map(|s| format!("{COVER_PREFIX}{s}")))
            .collect();
        Self {
            fotos_dir,
            user_photos_dir,
            user_photo_ids,
            covers_dir,
            covers,
            tx,
            rx,
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            textures: HashMap::new(),
            lru: VecDeque::new(),
            max_items: MAX_CACHED_PHOTOS,
            max_dim: MAX_PHOTO_DIM,
            max_jobs: usize::MAX,
        }
    }

    /// Fotos chicas para las cuadrículas: muchas a la vez, de a pocas por vez.
    pub fn thumbs(fotos_dir: PathBuf, user_photos_dir: PathBuf) -> Self {
        Self { max_items: 90, max_dim: 640, max_jobs: 4, ..Self::new(fotos_dir, user_photos_dir) }
    }

    pub fn has_user_photo(&self, poi_id: &str) -> bool {
        let safe = sanitize_photo_id(poi_id);
        !safe.is_empty() && self.user_photo_ids.contains(&safe)
    }

    /// Hay portada para esa clave (ver `cover_key`) y se puede leer.
    pub fn has_cover(&self, key: &str) -> bool {
        self.covers.contains(key) && !self.failed.contains(key)
    }

    /// Uploads any photos decoded on background threads into egui textures (evicting oldest above limit).
    pub fn poll_uploads(&mut self, ctx: &egui::Context) -> bool {
        let mut updated = false;
        while let Ok(res) = self.rx.try_recv() {
            match res {
                Ok(photo) => {
                    self.in_flight.remove(&photo.rel_path);
                    self.failed.remove(&photo.rel_path);
                    if let Some(safe) = photo.saved_user_id {
                        self.user_photo_ids.insert(safe);
                    }
                    let img =
                        ColorImage::from_rgba_unmultiplied([photo.width, photo.height], &photo.rgba);
                    let tex_name = format!("poi_photo:{}", photo.rel_path);
                    let handle = ctx.load_texture(tex_name, img, TextureOptions::LINEAR);
                    self.insert_lru(photo.rel_path, handle, [photo.width, photo.height]);
                    updated = true;
                }
                Err(rel_path) => {
                    self.in_flight.remove(&rel_path);
                    self.failed.insert(rel_path);
                    updated = true;
                }
            }
        }
        updated
    }

    fn insert_lru(&mut self, key: String, handle: TextureHandle, dims: [usize; 2]) {
        self.lru.retain(|k| k != &key);
        self.lru.push_back(key.clone());
        self.textures.insert(key, (handle, dims));

        while self.lru.len() > self.max_items {
            if let Some(evict) = self.lru.pop_front() {
                self.textures.remove(&evict);
            }
        }
    }

    /// Imagen ya hecha (vista del mapa).
    pub fn put(&mut self, ctx: &egui::Context, key: String, size: [usize; 2], rgba: &[u8]) {
        let handle = ctx.load_texture(&key, ColorImage::from_rgba_unmultiplied(size, rgba), TextureOptions::LINEAR);
        self.insert_lru(key, handle, size);
    }

    /// Lo que ya está cargado, sin pedir nada.
    pub fn peek(&mut self, key: &str) -> Option<(&TextureHandle, [usize; 2])> {
        if !self.textures.contains_key(key) {
            return None;
        }
        self.lru.retain(|k| k != key);
        self.lru.push_back(key.to_string());
        self.textures.get(key).map(|(t, d)| (t, *d))
    }

    /// Toma las fotos propias que guardó o borró la otra caché.
    pub fn sync_user(&mut self, from: &PhotoCache) {
        self.user_photo_ids.clone_from(&from.user_photo_ids);
        let old = |k: &String| k.contains(USER_PHOTO_PREFIX);
        self.textures.retain(|k, _| !old(k));
        self.lru.retain(|k| !old(k));
        self.failed.retain(|k| !old(k));
    }

    pub fn is_loading_any(&self) -> bool {
        !self.in_flight.is_empty()
    }

    /// Requests a photo on demand (loads in a background thread only when a card opens it).
    /// Supports both bundled reference photos (`rel_path`) and user photos (`"user::<safe_id>"`).
    pub fn get_or_request(
        &mut self,
        rel_path: &str,
        on_ready: impl Fn() + Send + 'static,
    ) -> PhotoStatus<'_> {
        if self.textures.contains_key(rel_path) {
            self.lru.retain(|k| k != rel_path);
            self.lru.push_back(rel_path.to_string());
            let (tex, dims) = self.textures.get(rel_path).unwrap();
            return PhotoStatus::Ready(tex, *dims);
        }
        if self.failed.contains(rel_path) {
            return PhotoStatus::Missing;
        }
        if !self.in_flight.contains(rel_path) && self.in_flight.len() < self.max_jobs {
            self.in_flight.insert(rel_path.to_string());
            let full_path = if let Some(safe) = rel_path.strip_prefix("grande:").unwrap_or(rel_path).strip_prefix(USER_PHOTO_PREFIX) {
                self.user_photos_dir.join(format!("{safe}.jpg"))
            } else if let Some(name) = rel_path.strip_prefix(COVER_PREFIX).or_else(|| rel_path.strip_prefix(SMALL_COVER_PREFIX)) {
                let file = format!("{name}.jpg");
                let own = self.covers_dir.join(&file);
                if own.is_file() { own } else { self.fotos_dir.with_file_name("portadas").join(file) }
            } else {
                self.fotos_dir.join(rel_path.split_once(':').map_or(rel_path, |v| v.1))
            };
            let key = rel_path.to_string();
            let tx = self.tx.clone();
            let max = self.max_dim;
            std::thread::spawn(move || {
                let result = decode_photo_file(&full_path, &key, max);
                let _ = tx.send(result);
                on_ready();
            });
        }
        PhotoStatus::Loading
    }

    /// Encodes and saves a user-chosen image file to `usuario/photos/<safe_id>.jpg` on a worker thread.
    pub fn save_user_photo_from_file(
        &mut self,
        poi_id: &str,
        src_path: PathBuf,
        on_ready: impl Fn() + Send + 'static,
    ) {
        let safe = sanitize_photo_id(poi_id);
        if safe.is_empty() {
            return;
        }
        let key = user_photo_key(poi_id);
        self.textures.remove(&key);
        self.failed.remove(&key);
        self.in_flight.insert(key.clone());
        self.user_photo_ids.insert(safe.clone());

        let dest_dir = self.user_photos_dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = (|| -> Result<DecodedPhoto, String> {
                let img = image::open(&src_path).map_err(|_| key.clone())?;
                save_and_decode_user_image(img, &dest_dir, &safe, &key)
            })();
            let _ = tx.send(res);
            on_ready();
        });
    }

    /// Encodes and saves RGBA pixels pasted from clipboard (`Ctrl+V`) to `usuario/photos/<safe_id>.jpg`.
    pub fn save_user_photo_from_rgba(
        &mut self,
        poi_id: &str,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        on_ready: impl Fn() + Send + 'static,
    ) {
        let safe = sanitize_photo_id(poi_id);
        if safe.is_empty() || width == 0 || height == 0 {
            return;
        }
        let key = user_photo_key(poi_id);
        self.textures.remove(&key);
        self.failed.remove(&key);
        self.in_flight.insert(key.clone());
        self.user_photo_ids.insert(safe.clone());

        let dest_dir = self.user_photos_dir.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = (|| -> Result<DecodedPhoto, String> {
                let buf = image::RgbaImage::from_raw(width, height, rgba)
                    .ok_or_else(|| key.clone())?;
                let img = image::DynamicImage::ImageRgba8(buf);
                save_and_decode_user_image(img, &dest_dir, &safe, &key)
            })();
            let _ = tx.send(res);
            on_ready();
        });
    }

    pub fn delete_user_photo(&mut self, poi_id: &str) -> Result<(), String> {
        let safe = sanitize_photo_id(poi_id);
        let key = user_photo_key(poi_id);
        self.user_photo_ids.remove(&safe);
        self.textures.remove(&key);
        self.in_flight.remove(&key);
        self.failed.remove(&key);
        self.lru.retain(|k| k != &key);

        let path = self.user_photos_dir.join(format!("{safe}.jpg"));
        if path.is_file() {
            std::fs::remove_file(&path)
                .map_err(|e| format!("Error borrando foto {}: {e}", path.display()))?;
        }
        Ok(())
    }
}

fn save_and_decode_user_image(
    img: image::DynamicImage,
    dest_dir: &PathBuf,
    safe_id: &str,
    key: &str,
) -> Result<DecodedPhoto, String> {
    std::fs::create_dir_all(dest_dir).map_err(|_| key.to_string())?;
    let resized = if img.width() > MAX_USER_PHOTO_DIM || img.height() > MAX_USER_PHOTO_DIM {
        img.resize(
            MAX_USER_PHOTO_DIM,
            MAX_USER_PHOTO_DIM,
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    let dest_path = dest_dir.join(format!("{safe_id}.jpg"));
    let rgb = resized.to_rgb8();
    let mut out_file = std::fs::File::create(&dest_path).map_err(|_| key.to_string())?;
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out_file, 82);
    enc.encode(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    )
    .map_err(|_| key.to_string())?;

    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok(DecodedPhoto {
        rel_path: key.to_string(),
        width: w as usize,
        height: h as usize,
        rgba: rgba.into_raw(),
        saved_user_id: Some(safe_id.to_string()),
    })
}

fn decode_photo_file(path: &PathBuf, rel_path: &str, max: u32) -> Result<DecodedPhoto, String> {
    let img = image::open(path).map_err(|_| rel_path.to_string())?;
    // Las tarjetas altas de Progreso y las pedidas "en grande" van enteras
    let kind = rel_path.split_once(':').map_or("", |v| v.0);
    let max = match kind {
        "gris" | "chica" => 460,
        "portadita" => 128,
        "grisg" | "grande" => MAX_PHOTO_DIM,
        _ if img.height() > img.width() => MAX_PHOTO_DIM,
        _ => max,
    };
    let resized = if img.width() > max || img.height() > max {
        img.resize(
            max,
            max,
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    let mut rgba = resized.to_rgba8();
    if kind.starts_with("gris") {
        // Carta sin encontrar: casi sin color y más oscura
        for px in rgba.pixels_mut() {
            let l = px[0] as f32 * 0.30 + px[1] as f32 * 0.59 + px[2] as f32 * 0.11;
            for c in &mut px.0[..3] {
                *c = ((l + (*c as f32 - l) * 0.16) * 0.50 + 8.0) as u8;
            }
        }
    }
    let (w, h) = rgba.dimensions();
    Ok(DecodedPhoto {
        rel_path: rel_path.to_string(),
        width: w as usize,
        height: h as usize,
        rgba: rgba.into_raw(),
        saved_user_id: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_photo_save_discover_and_delete_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("leonida_photo_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let photos_dir = tmp.join("photos");
        let mut cache = PhotoCache::new(PathBuf::from("datos"), photos_dir.clone());
        let poi_id = "portal/01:test";
        assert!(!cache.has_user_photo(poi_id));

        let rgba = vec![240u8, 90, 148, 255].repeat(16 * 16);
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let done2 = done.clone();
        cache.save_user_photo_from_rgba(poi_id, 16, 16, rgba, move || {
            done2.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        for _ in 0..100 {
            if done.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(done.load(std::sync::atomic::Ordering::SeqCst));
        let expected_path = photos_dir.join(format!("{}.jpg", sanitize_photo_id(poi_id)));
        assert!(expected_path.is_file(), "JPEG should be written to disk");

        // Fresh cache must auto-discover persisted user photo on startup
        let mut cache2 = PhotoCache::new(PathBuf::from("datos"), photos_dir.clone());
        assert!(cache2.has_user_photo(poi_id));
        cache2.delete_user_photo(poi_id).unwrap();
        assert!(!cache2.has_user_photo(poi_id));
        assert!(!expected_path.exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
