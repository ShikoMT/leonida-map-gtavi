//! Unified asset reader for Android (`AAssetManager`) and desktop filesystem (for tests).

use std::sync::Arc;

#[cfg(target_os = "android")]
mod inner {
    use ndk::asset::AssetManager;
    use std::ffi::CString;

    pub struct PlatformAssets {
        manager: AssetManager,
    }

    // Android's AAssetManager is thread-safe for concurrent open/read/close operations.
    unsafe impl Send for PlatformAssets {}
    unsafe impl Sync for PlatformAssets {}

    impl PlatformAssets {
        pub fn new(manager: AssetManager) -> Self {
            Self { manager }
        }

        pub fn read(&self, rel_path: &str) -> Result<Vec<u8>, String> {
            let clean = rel_path.trim_start_matches('/');
            let cpath = CString::new(clean)
                .map_err(|_| format!("Ruta de asset invalida: {clean}"))?;
            let mut asset = self
                .manager
                .open(&cpath)
                .ok_or_else(|| format!("Asset no encontrado: {clean}"))?;
            asset
                .buffer()
                .map(|b| b.to_vec())
                .map_err(|e| format!("Error leyendo asset {clean}: {e}"))
        }
    }
}

#[cfg(not(target_os = "android"))]
mod inner {
    use std::path::PathBuf;

    pub struct PlatformAssets {
        root: PathBuf,
    }

    impl PlatformAssets {
        pub fn new_desktop(root: PathBuf) -> Self {
            Self { root }
        }

        pub fn read(&self, rel_path: &str) -> Result<Vec<u8>, String> {
            let clean = rel_path.trim_start_matches('/');
            let full = if let Some(rest) = clean.strip_prefix("movil/") {
                self.root.join("datos_movil").join(rest)
            } else if let Some(rest) = clean.strip_prefix("fuentes/") {
                self.root.join("recursos").join("fuentes").join(rest)
            } else if clean.starts_with("trofeos/") {
                self.root.join("datos_prueba").join(clean)
            } else {
                self.root.join("datos").join(clean)
            };
            std::fs::read(&full)
                .map_err(|e| format!("Error leyendo {}: {e}", full.display()))
        }
    }
}

#[derive(Clone)]
pub struct AssetStore {
    inner: Arc<inner::PlatformAssets>,
}

impl AssetStore {
    #[cfg(target_os = "android")]
    pub fn from_android(manager: ndk::asset::AssetManager) -> Self {
        Self {
            inner: Arc::new(inner::PlatformAssets::new(manager)),
        }
    }

    #[cfg(not(target_os = "android"))]
    pub fn from_desktop(root: impl Into<std::path::PathBuf>) -> Self {
        Self {
            inner: Arc::new(inner::PlatformAssets::new_desktop(root.into())),
        }
    }

    pub fn read_bytes(&self, rel_path: &str) -> Result<Vec<u8>, String> {
        self.inner.read(rel_path)
    }

    pub fn read_string(&self, rel_path: &str) -> Result<String, String> {
        let bytes = self.read_bytes(rel_path)?;
        String::from_utf8(bytes)
            .map_err(|e| format!("UTF-8 invalido en {rel_path}: {e}"))
    }
}
