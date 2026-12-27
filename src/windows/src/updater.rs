//! Update checker, progress-reporting downloader, and SHA-256 verifier.
//! Self-installation / file replacement is intentionally disabled via `ALLOW_INSTALL_UPDATE = false`.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Safety guard: keeps automatic installation / self-replacement disabled until explicitly enabled.
pub const ALLOW_INSTALL_UPDATE: bool = false;

pub const RELEASES_PAGE: &str = "https://github.com/ShikoMT/leonida-map-gtavi/releases/latest";

pub const DEFAULT_UPDATE_BASE_URL: &str =
    "https://github.com/ShikoMT/leonida-map-gtavi/releases/latest/download";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseManifest {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub data_version: String,
    #[serde(default)]
    pub exe_url: Option<String>,
    #[serde(default)]
    pub exe_sha256: Option<String>,
    #[serde(default)]
    pub data_files_count: usize,
}

#[derive(Debug, Clone)]
pub struct DownloadOutcome {
    pub path: PathBuf,
    pub bytes: u64,
    pub sha256: String,
}

pub fn sha256_bytes_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Version del programa publicada mas nueva que la instalada ("2.1.0" > "v2.0.0").
pub fn is_newer(remote: &str, local: &str) -> bool {
    let nums = |s: &str| -> Option<Vec<u32>> {
        let core = s.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
        let mut v = core.split('.').map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>()?;
        v.resize(4, 0);
        Some(v)
    };
    matches!((nums(remote), nums(local)), (Some(r), Some(l)) if r > l)
}

/// Version de los datos instalados: la guarda `datos/data_version.txt`.
pub fn local_data_version(data_dir: &Path) -> Option<String> {
    let s = std::fs::read_to_string(data_dir.join("data_version.txt")).ok()?;
    Some(s.trim().to_owned()).filter(|s| !s.is_empty())
}

pub fn check_release_manifest(base_url: &str) -> Result<ReleaseManifest, String> {
    let clean = base_url.trim().trim_end_matches('/');
    let url = format!("{clean}/manifest.json");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(6))
        .timeout_read(Duration::from_secs(20))
        .build();
    let resp = agent
        .get(&url)
        .set("User-Agent", "LeonidaMapNativo/2.0")
        .call()
        .map_err(|e| format!("No se pudo consultar {url}: {e}"))?;
    let body = resp
        .into_string()
        .map_err(|e| format!("Error leyendo respuesta: {e}"))?;
    serde_json::from_str::<ReleaseManifest>(&body)
        .map_err(|e| format!("Manifiesto de actualización inválido: {e}"))
}

/// Downloads `url` to `dest_path` while reporting `(bytes_read, total_bytes_opt)` to `on_progress`
/// and verifying SHA-256 against `expected_sha256` (case-insensitive). Deletes partial/bad file on error.
pub fn download_and_verify_sha256(
    url: &str,
    expected_sha256: &str,
    dest_path: &Path,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> Result<DownloadOutcome, String> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Error creando directorio: {e}"))?;
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(60))
        .build();
    let resp = agent
        .get(url)
        .set("User-Agent", "LeonidaMapNativo/2.0")
        .call()
        .map_err(|e| format!("Error descargando {url}: {e}"))?;
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok());

    let tmp_path = dest_path.with_extension("download.tmp");
    let mut file =
        File::create(&tmp_path).map_err(|e| format!("No se pudo crear {}: {e}", tmp_path.display()))?;
    let mut reader = resp.into_reader();
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 32768];
    let mut downloaded = 0u64;

    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(e) = file.write_all(&buf[..n]) {
                    let _ = fs::remove_file(&tmp_path);
                    return Err(format!("Error escribiendo descarga: {e}"));
                }
                hasher.update(&buf[..n]);
                downloaded += n as u64;
                on_progress(downloaded, total);
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp_path);
                return Err(format!("Error leyendo descarga: {e}"));
            }
        }
    }
    let _ = file.sync_all();
    drop(file);

    let digest = hasher.finalize();
    let mut actual = String::with_capacity(64);
    for b in digest {
        actual.push_str(&format!("{b:02x}"));
    }

    let expected = expected_sha256.trim().to_ascii_lowercase();
    if !expected.is_empty() && actual != expected {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "SHA-256 no coincide: esperado {expected}, obtenido {actual}"
        ));
    }

    fs::rename(&tmp_path, dest_path)
        .or_else(|_| {
            let _ = fs::remove_file(dest_path);
            fs::rename(&tmp_path, dest_path)
        })
        .map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Error moviendo descarga a {}: {e}", dest_path.display())
        })?;

    Ok(DownloadOutcome {
        path: dest_path.to_path_buf(),
        bytes: downloaded,
        sha256: actual,
    })
}

/// Installation entry point: intentionally blocked by `ALLOW_INSTALL_UPDATE = false`.
pub fn install_verified_update(_verified_file: &Path) -> Result<(), String> {
    if !ALLOW_INSTALL_UPDATE {
        return Err(
            "Instalación automática desactivada por constante ALLOW_INSTALL_UPDATE = false"
                .to_string(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn newer_versions() {
        assert!(is_newer("2.0.1", "v2.0.0"));
        assert!(is_newer("2.10.0", "v2.9.9"));
        assert!(!is_newer("2.0.0", "v2.0.0"));
        assert!(!is_newer("1.8.0", "v2.0.0"));
        assert!(!is_newer("", "v2.0.0"));
        assert!(!is_newer("rara", "v2.0.0"));
    }

    #[test]
    fn updater_checks_downloads_verifies_sha256_and_blocks_install() {
        let payload_ok: Vec<u8> = (0..180_000).map(|i| ((i * 13 + 7) & 0xFF) as u8).collect();
        let good_sha = sha256_bytes_hex(&payload_ok);
        let mut payload_bad = payload_ok.clone();
        payload_bad[1234] ^= 0xFF;

        let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
        let port = match server.server_addr() {
            tiny_http::ListenAddr::IP(sa) => sa.port(),
            #[allow(unreachable_patterns)]
            _ => 0,
        };
        let base = format!("http://127.0.0.1:{port}");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_c = stop.clone();
        let srv_c = server.clone();
        let ok_c = payload_ok.clone();
        let bad_c = payload_bad.clone();
        let sha_c = good_sha.clone();
        let base_c = base.clone();

        let handle = std::thread::spawn(move || {
            while !stop_c.load(Ordering::SeqCst) {
                if let Ok(Some(req)) = srv_c.recv_timeout(Duration::from_millis(50)) {
                    let url = req.url().to_string();
                    if url == "/manifest.json" {
                        let man = serde_json::json!({
                            "version": "2.1.0",
                            "data_version": "2026.12",
                            "exe_url": format!("{base_c}/payload_ok.bin"),
                            "exe_sha256": sha_c,
                            "data_files_count": 42
                        });
                        let _ = req.respond(tiny_http::Response::from_string(man.to_string()));
                    } else if url == "/payload_ok.bin" {
                        let _ = req.respond(tiny_http::Response::from_data(ok_c.clone()));
                    } else if url == "/payload_bad.bin" {
                        let _ = req.respond(tiny_http::Response::from_data(bad_c.clone()));
                    } else {
                        let _ = req.respond(tiny_http::Response::empty(404));
                    }
                }
            }
        });

        // 1) Check manifest
        let man = check_release_manifest(&base).expect("check_release_manifest");
        assert_eq!(man.version, "2.1.0");
        assert_eq!(man.data_version, "2026.12");
        assert_eq!(man.exe_sha256.as_deref(), Some(good_sha.as_str()));

        let tmp = std::env::temp_dir().join(format!("leonida_upd_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);

        // 2) Valid download + progress + SHA-256 verification
        let mut progress_calls = 0usize;
        let out_ok = download_and_verify_sha256(
            &format!("{base}/payload_ok.bin"),
            &good_sha,
            &tmp.join("ok.bin"),
            |got, total| {
                progress_calls += 1;
                if let Some(t) = total {
                    assert!(got <= t);
                }
            },
        )
        .expect("valid SHA-256 download must succeed");
        assert!(progress_calls >= 1);
        assert_eq!(out_ok.bytes, payload_ok.len() as u64);
        assert_eq!(out_ok.sha256, good_sha);
        assert_eq!(fs::read(&out_ok.path).unwrap(), payload_ok);

        // 3) Corrupted payload MUST be rejected and NOT left on disk
        let bad_path = tmp.join("bad.bin");
        let err = download_and_verify_sha256(
            &format!("{base}/payload_bad.bin"),
            &good_sha,
            &bad_path,
            |_, _| {},
        )
        .expect_err("corrupted SHA-256 must fail");
        assert!(err.contains("SHA-256"));
        assert!(!bad_path.exists());

        // 4) Install is disabled by ALLOW_INSTALL_UPDATE constant
        assert!(!ALLOW_INSTALL_UPDATE);
        assert!(install_verified_update(&out_ok.path).is_err());

        stop.store(true, Ordering::SeqCst);
        server.unblock();
        let _ = handle.join();
        let _ = fs::remove_dir_all(&tmp);
    }
}
