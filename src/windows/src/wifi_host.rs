//! Built-in pure-Rust Wi-Fi Host server for the Android app: data and API only, no web pages.
//! Same API routes as `referencia/app_actual/main.rs`, with strict `safe_join`
//! path isolation (never exposes the rest of `usuario/`).

use crate::live::LiveState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostConfig {
    pub port: u16,
    pub auto_start: bool,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            port: 8787,
            auto_start: false,
        }
    }
}

impl HostConfig {
    pub fn load(user_dir: &Path) -> Self {
        fs::read_to_string(user_dir.join("host_config.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .filter(|c| c.port >= 1024)
            .unwrap_or_default()
    }

    pub fn save(&self, user_dir: &Path) {
        let _ = fs::create_dir_all(user_dir);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(user_dir.join("host_config.json"), s);
        }
    }
}

pub fn list_lan_ips() -> Vec<String> {
    use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};
    let mut ips: Vec<Ipv4Addr> = Vec::new();
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() || sock.connect("192.168.0.1:80").is_ok() {
            if let Ok(IpAddr::V4(ip)) = sock.local_addr().map(|a| a.ip()) {
                ips.push(ip);
            }
        }
    }
    if let Ok(name) = std::env::var("COMPUTERNAME") {
        if let Ok(addrs) = (name.as_str(), 0u16).to_socket_addrs() {
            for a in addrs {
                if let IpAddr::V4(ip) = a.ip() {
                    if !ips.contains(&ip) {
                        ips.push(ip);
                    }
                }
            }
        }
    }
    ips.retain(|ip| !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified());
    ips.sort_by_key(|ip| !ip.is_private());
    ips.iter().map(|ip| ip.to_string()).collect()
}

pub fn detect_lan_ip() -> String {
    list_lan_ips()
        .into_iter()
        .next()
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

/// Read-only check whether a Windows Firewall rule exists for `port`. Never modifies the firewall.
pub fn check_firewall_rule(port: u16) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        for rule_name in [
            format!("Leonida Map ({port})"),
            format!("Leonida Local Server ({port})"),
        ] {
            if let Ok(out) = std::process::Command::new("netsh")
                .args([
                    "advfirewall",
                    "firewall",
                    "show",
                    "rule",
                    &format!("name={rule_name}"),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                if out.status.success()
                    && String::from_utf8_lossy(&out.stdout).contains(&rule_name)
                {
                    return true;
                }
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        let _ = port;
        false
    }
}

/// Invoked ONLY when the user explicitly clicks "Abrir puerto en Firewall" in the UI.
/// Launches Windows UAC prompt for `netsh advfirewall`; never called automatically.
pub fn request_open_firewall_port(port: u16) -> Result<(), String> {
    #[cfg(windows)]
    {
        let ps_arg = format!(
            "Start-Process netsh -Verb RunAs -ArgumentList 'advfirewall firewall add rule name=\"Leonida Map ({port})\" dir=in action=allow protocol=TCP localport={port}'"
        );
        use std::os::windows::process::CommandExt;
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps_arg])
            .creation_flags(0x0800_0000) // no console window
            .spawn()
            .map_err(|e| format!("No se pudo abrir solicitud de Firewall: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = port;
        Err("Solo disponible en Windows".to_string())
    }
}

/// Strict path join: rejects `..`, absolute roots, drive prefixes, NUL bytes, and verifies
/// the resulting canonical path stays strictly inside `base`.
pub fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    if rel.contains('\0') || rel.contains('\\') {
        return None;
    }
    let clean = rel.trim_start_matches('/');
    if clean.is_empty() {
        return None;
    }
    let mut joined = base.to_path_buf();
    for comp in Path::new(clean).components() {
        match comp {
            Component::Normal(seg) => {
                let s = seg.to_string_lossy();
                if s.contains("..") || s.contains(':') {
                    return None;
                }
                joined.push(seg);
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    let base_canon = fs::canonicalize(base).ok()?;
    let target_canon = fs::canonicalize(&joined).ok()?;
    if target_canon.starts_with(&base_canon) && target_canon.is_file() {
        Some(target_canon)
    } else {
        None
    }
}

fn url_decode_basic(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn mime_for_path(p: &Path) -> &'static str {
    match p
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("apk") => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
}

fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn system_time_ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn cors_headers(content_type: &str) -> Vec<tiny_http::Header> {
    vec![
        tiny_http::Header::from_bytes("Content-Type", content_type).unwrap(),
        tiny_http::Header::from_bytes("Access-Control-Allow-Origin", "*").unwrap(),
        tiny_http::Header::from_bytes("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
            .unwrap(),
        tiny_http::Header::from_bytes("Access-Control-Allow-Headers", "Content-Type").unwrap(),
        tiny_http::Header::from_bytes("Access-Control-Allow-Private-Network", "true").unwrap(),
        tiny_http::Header::from_bytes("Cache-Control", "no-cache").unwrap(),
    ]
}

fn respond_bytes(
    req: tiny_http::Request,
    status: u16,
    content_type: &str,
    body: Vec<u8>,
) {
    let mut resp = tiny_http::Response::from_data(body).with_status_code(status);
    for h in cors_headers(content_type) {
        resp.add_header(h);
    }
    let _ = req.respond(resp);
}

fn respond_file(req: tiny_http::Request, path: &Path, content_type: &str, download: Option<&str>) {
    let Ok(file) = File::open(path) else {
        respond_bytes(req, 404, "text/plain; charset=utf-8", b"Not found".to_vec());
        return;
    };
    let len = file.metadata().map(|m| m.len() as usize).ok();
    let mut resp = tiny_http::Response::from_file(file).with_status_code(200);
    for h in cors_headers(content_type) {
        resp.add_header(h);
    }
    if let Some(name) = download {
        if let Ok(h) = tiny_http::Header::from_bytes(
            "Content-Disposition",
            format!("attachment; filename=\"{name}\""),
        ) {
            resp.add_header(h);
        }
    }
    let _ = len;
    let _ = req.respond(resp);
}

/// Sin noticias por más de esto, el teléfono se da por desconectado (avisa cada 5 s).
const PHONE_GONE: Duration = Duration::from_secs(12);

/// Último pedido de un teléfono: cuándo llegó y su nombre (vacío si no lo dice).
type LastPhone = Arc<Mutex<Option<(std::time::Instant, String)>>>;

fn note_phone(req: &tiny_http::Request, last: &LastPhone) {
    let name = req.headers().iter().find(|h| h.field.equiv("X-Leonida-Device")).map(|h| {
        h.value.as_str().chars().filter(|c| !c.is_control()).take(24).collect::<String>().trim().to_string()
    });
    let from_here = req.remote_addr().is_none_or(|a| a.ip().is_loopback());
    if name.is_some() || !from_here {
        *last.lock().unwrap() = Some((std::time::Instant::now(), name.unwrap_or_default()));
    }
}

pub struct WifiHost {
    running: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    port: Arc<AtomicU16>,
    server: Option<Arc<tiny_http::Server>>,
}

impl Default for WifiHost {
    fn default() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            port: Arc::new(AtomicU16::new(8787)),
            server: None,
        }
    }
}

impl WifiHost {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn port(&self) -> u16 {
        self.port.load(Ordering::SeqCst)
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(srv) = self.server.take() {
            srv.unblock();
        }
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn start(
        &mut self,
        bind_host: &str,
        port: u16,
        data_dir: PathBuf,
        user_dir: PathBuf,
        game_dir: Arc<Mutex<PathBuf>>,
        live_state: Arc<Mutex<LiveState>>,
        on_progress_synced: Arc<dyn Fn() + Send + Sync>,
        on_phone: Arc<dyn Fn(Option<String>) + Send + Sync>,
    ) -> Result<u16, String> {
        self.stop();
        let addr = format!("{bind_host}:{port}");
        let server = Arc::new(
            tiny_http::Server::http(&addr)
                .map_err(|e| format!("No se pudo abrir {addr}: {e}"))?,
        );
        let actual_port = match server.server_addr() {
            tiny_http::ListenAddr::IP(sa) => sa.port(),
            #[allow(unreachable_patterns)]
            _ => port,
        };

        let stop_flag = Arc::new(AtomicBool::new(false));
        let running = Arc::new(AtomicBool::new(true));
        self.stop_flag = stop_flag.clone();
        self.running = running.clone();
        self.port.store(actual_port, Ordering::SeqCst);
        self.server = Some(server.clone());

        std::thread::spawn(move || {
            let last = LastPhone::default();
            let mut shown: Option<String> = None;
            while !stop_flag.load(Ordering::SeqCst) {
                match server.recv_timeout(Duration::from_millis(120)) {
                    Ok(Some(req)) => {
                        note_phone(&req, &last);
                        let data_c = data_dir.clone();
                        let user_c = user_dir.clone();
                        let game_c = game_dir.clone();
                        let live_c = live_state.clone();
                        let cb_c = on_progress_synced.clone();
                        std::thread::spawn(move || {
                            handle_request(req, &data_c, &user_c, &game_c, &live_c, actual_port, &cb_c);
                        });
                    }
                    Ok(None) => {}
                    Err(_) => break,
                }
                let now = last.lock().unwrap().as_ref().filter(|(t, _)| t.elapsed() < PHONE_GONE).map(|(_, n)| n.clone());
                if now != shown {
                    shown = now.clone();
                    on_phone(now);
                }
            }
            running.store(false, Ordering::SeqCst);
        });

        Ok(actual_port)
    }
}

impl Drop for WifiHost {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle_request(
    mut req: tiny_http::Request,
    data_dir: &Path,
    user_dir: &Path,
    game_dir: &Arc<Mutex<PathBuf>>,
    live_state: &Arc<Mutex<LiveState>>,
    port: u16,
    on_progress_synced: &Arc<dyn Fn() + Send + Sync>,
) {
    let method = req.method().as_str().to_string();
    let raw_url = req.url().to_string();
    let path_only = raw_url.split('?').next().unwrap_or("/");

    if method.eq_ignore_ascii_case("OPTIONS") {
        respond_bytes(req, 204, "text/plain", Vec::new());
        return;
    }

    if path_only == "/api/ping" {
        let st = live_state.lock().unwrap().clone();
        let lan_ip = detect_lan_ip();
        let j = serde_json::json!({
            "ok": true,
            "app": "Leonida Map PC",
            "embedded": true,
            "server_url": format!("http://{lan_ip}:{port}"),
            "live": st.live,
            "hasPos": st.has_pos,
        });
        respond_bytes(req, 200, "application/json; charset=utf-8", j.to_string().into_bytes());
        return;
    }

    if path_only == "/api/pos" || path_only == "/api/live/once" {
        let st = live_state.lock().unwrap().clone();
        let j = serde_json::json!({
            "logFound": st.log_found,
            "live": st.live,
            "hasPos": st.has_pos,
            "x": st.x,
            "y": st.y,
            "z": st.z,
            "heading": st.heading_deg,
            "headingRad": st.heading_rad,
            "speedKmh": st.speed_kmh,
            "gameHour": st.game_hour,
            "gameMin": st.game_min,
        });
        respond_bytes(req, 200, "application/json; charset=utf-8", j.to_string().into_bytes());
        return;
    }

    if path_only == "/api/manifest" {
        let lan_ip = detect_lan_ip();
        let mut data_files = Vec::new();
        for fn_name in [
            "manifest.json",
            "pois.json",
            "labels_es.json",
            "streets.json",
            "county_borders.json",
        ] {
            if let Ok(bytes) = fs::read(data_dir.join(fn_name)) {
                data_files.push(serde_json::json!({
                    "path": fn_name,
                    "size": bytes.len(),
                    "sha256": fnv1a_hex(&bytes),
                }));
            }
        }
        let j = serde_json::json!({
            "app": "Leonida Map - Mapa Interactivo",
            "version": env!("CARGO_PKG_VERSION"),
            "embedded": true,
            "server_url": format!("http://{lan_ip}:{port}"),
            "data_files_count": data_files.len(),
            "data_files": data_files,
            "android_apk": serde_json::Value::Null,
        });
        respond_bytes(req, 200, "application/json; charset=utf-8", j.to_string().into_bytes());
        return;
    }

    if path_only == "/api/waypoint" && method.eq_ignore_ascii_case("POST") {
        let mut body = Vec::new();
        let _ = req.as_reader().take(65536).read_to_end(&mut body);
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        let clear = v.get("clear").and_then(|x| x.as_bool()).unwrap_or(false);
        let x = v.get("x").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let y = v.get("y").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let z = v.get("z").and_then(|x| x.as_f64()).unwrap_or(10.0);
        let label = v.get("name").and_then(|x| x.as_str()).unwrap_or("Destino");
        let gd = game_dir.lock().unwrap().clone();
        let out = match crate::live::write_waypoint_cmd(&gd, clear, x, y, z, label) {
            Ok(seq) => serde_json::json!({ "ok": true, "seq": seq, "mode": if clear { "CLEAR" } else { "SET" } }),
            Err(e) => serde_json::json!({ "ok": false, "error": e }),
        };
        respond_bytes(req, 200, "application/json; charset=utf-8", out.to_string().into_bytes());
        return;
    }

    if path_only == "/api/progress" {
        let prog_path = user_dir.join("progreso.json");
        let cur: serde_json::Value = fs::read_to_string(&prog_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .or_else(|| {
                // Damaged file: the last good copy, so the merge does not start from nothing
                prog_path.exists().then(|| {
                    serde_json::to_value(crate::progress::UserProgress::load_safe(&prog_path, true)).ok()
                })?
            })
            .unwrap_or_else(|| serde_json::json!({ "found": [], "notes": {}, "markers": [] }));
        if method.eq_ignore_ascii_case("GET") {
            respond_bytes(req, 200, "application/json; charset=utf-8", cur.to_string().into_bytes());
            return;
        }
        if method.eq_ignore_ascii_case("POST") {
            let mut body = Vec::new();
            let _ = req.as_reader().take(2 * 1024 * 1024).read_to_end(&mut body);
            let inc: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();

            // El celular guarda una sola lista: lo que ya es de otra partida no se mete en la actual
            let ids = |v: &serde_json::Value| -> Vec<String> {
                v.as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(str::to_owned).collect()
            };
            let mine: BTreeSet<String> = ids(&cur["found"]).into_iter().collect();
            let other: BTreeSet<String> = cur["partidas"]
                .as_object()
                .into_iter()
                .flat_map(|o| o.values())
                .flat_map(ids)
                .filter(|id| !mine.contains(id))
                .collect();
            let mut found_set: BTreeSet<String> = BTreeSet::new();
            for src in [&cur, &inc] {
                if let Some(arr) = src.get("found").and_then(|v| v.as_array()) {
                    for x in arr {
                        if let Some(s) = x.as_str().filter(|s| !other.contains(*s)) {
                            found_set.insert(s.to_string());
                        }
                    }
                }
            }
            let mut notes = serde_json::Map::new();
            for src in [&cur, &inc] {
                if let Some(obj) = src.get("notes").and_then(|v| v.as_object()) {
                    for (k, v) in obj {
                        notes.insert(k.clone(), v.clone());
                    }
                }
            }
            let mut markers_map: std::collections::BTreeMap<String, serde_json::Value> =
                std::collections::BTreeMap::new();
            for src in [&cur, &inc] {
                if let Some(arr) = src.get("markers").and_then(|v| v.as_array()) {
                    for m in arr {
                        let k = m
                            .get("id")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| {
                                // Same name and place = same marker: it is not repeated in each sync
                                let at = |k: &str| m.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0).round();
                                format!(
                                    "m_{}_{}_{}",
                                    m.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                                    at("x"),
                                    at("y")
                                )
                            });
                        markers_map.insert(k, m.clone());
                    }
                }
            }
            let mut merged = cur;
            if let Some(obj) = merged.as_object_mut() {
                obj.insert(
                    "found".into(),
                    serde_json::json!(found_set.into_iter().collect::<Vec<_>>()),
                );
                obj.insert("notes".into(), serde_json::Value::Object(notes));
                obj.insert(
                    "markers".into(),
                    serde_json::json!(markers_map.into_values().collect::<Vec<_>>()),
                );
            }
            let _ = fs::create_dir_all(user_dir);
            let tmp = prog_path.with_extension("json.tmp");
            let _ = fs::write(&tmp, merged.to_string()).and_then(|_| fs::rename(&tmp, &prog_path));
            on_progress_synced();
            if let Some(obj) = merged.as_object_mut() {
                obj.insert("ok".into(), serde_json::json!(true));
            }
            respond_bytes(req, 200, "application/json; charset=utf-8", merged.to_string().into_bytes());
            return;
        }
    }

    if let Some(rest) = path_only
        .strip_prefix("/data/")
        .or_else(|| path_only.strip_prefix("/salida/mapa_3d_oficial/"))
    {
        let dec = url_decode_basic(rest);
        if let Some(full) = safe_join(data_dir, &dec) {
            respond_file(req, &full, mime_for_path(&full), None);
        } else {
            respond_bytes(req, 403, "text/plain; charset=utf-8", b"Forbidden".to_vec());
        }
        return;
    }

    respond_bytes(req, 404, "text/plain; charset=utf-8", b"Not found".to_vec());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Host with a made-up game and progress, to try the phone without the owner's files.
    /// `LEONIDA_DIR=<carpeta> cargo test --release servir_al_telefono -- --ignored` (4 minutes)
    #[test]
    #[ignore]
    fn servir_al_telefono() {
        let dir = PathBuf::from(std::env::var("LEONIDA_DIR").expect("LEONIDA_DIR"));
        let tracker = crate::live::LiveTracker::start(dir.clone(), Arc::new(|| {}));
        let mut host = WifiHost::default();
        host.start(
            "127.0.0.1",
            8799,
            dir.join("datos"),
            dir.join("usuario"),
            Arc::new(Mutex::new(dir.clone())),
            tracker.shared_state.clone(),
            Arc::new(|| println!("progreso recibido")),
            Arc::new(|p| println!("telefono: {p:?}")),
        )
        .unwrap();
        std::thread::sleep(Duration::from_secs(240));
    }

    #[test]
    fn host_blocks_traversal_transfers_large_file_and_syncs_progress() {
        let tmp = std::env::temp_dir().join(format!("leonida_host_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let data_dir = tmp.join("datos");
        let user_dir = tmp.join("usuario");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&user_dir).unwrap();

        // Secret file outside allowed data_dir that MUST NEVER be reachable
        fs::write(user_dir.join("config.json"), r#"{"secret":"do_not_leak"}"#).unwrap();
        fs::write(
            user_dir.join("progreso.json"),
            r#"{"found":["pc_poi_1"],"notes":{"pc_poi_1":"desde pc"},"markers":[],"partida":"pb","partidas":{"pa":["otra_1","pc_poi_1"]}}"#,
        )
        .unwrap();

        // Large > 1.5 MB deterministic binary file inside data_dir
        let big_size = 1_600_000usize;
        let big_bytes: Vec<u8> = (0..big_size).map(|i| ((i * 31 + 17) & 0xFF) as u8).collect();
        fs::write(data_dir.join("big_chunk.bin"), &big_bytes).unwrap();

        // Direct safe_join security checks
        assert!(safe_join(&data_dir, "../usuario/config.json").is_none());
        assert!(safe_join(&data_dir, "..\\usuario\\config.json").is_none());
        assert!(safe_join(&data_dir, "big_chunk.bin").is_some());

        let synced = Arc::new(AtomicBool::new(false));
        let synced2 = synced.clone();
        let phones = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
        let phones2 = phones.clone();
        let mut host = WifiHost::default();
        let port = host
            .start(
                "127.0.0.1",
                0,
                data_dir.clone(),
                user_dir.clone(),
                Arc::new(Mutex::new(PathBuf::new())),
                Arc::new(Mutex::new(LiveState::default())),
                Arc::new(move || {
                    synced2.store(true, Ordering::SeqCst);
                }),
                Arc::new(move |p| phones2.lock().unwrap().push(p)),
            )
            .expect("start host on ephemeral port");
        let base = format!("http://127.0.0.1:{port}");

        // 1) Traversal & user directory exposure must be rejected (403/404)
        for bad_path in [
            "/data/..%2fusuario%2fconfig.json",
            "/data/../usuario/config.json",
            "/usuario/config.json",
        ] {
            let res = ureq::get(&format!("{base}{bad_path}")).call();
            match res {
                Ok(r) => panic!("Expected 403/404 for {bad_path}, got {}", r.status()),
                Err(ureq::Error::Status(code, _)) => assert!(code == 403 || code == 404),
                Err(e) => panic!("Unexpected error: {e}"),
            }
        }

        // 2) Large file (> 1.5 MB) must transfer intact byte-for-byte
        let mut received = Vec::with_capacity(big_size);
        ureq::get(&format!("{base}/data/big_chunk.bin"))
            .call()
            .expect("GET big_chunk.bin")
            .into_reader()
            .read_to_end(&mut received)
            .unwrap();
        assert_eq!(received.len(), big_bytes.len());
        assert_eq!(received, big_bytes);

        // 3) Bidirectional progress sync merges phone + PC progress
        let phone_payload = serde_json::json!({
            "found": ["phone_poi_2", "otra_1"],
            "notes": { "phone_poi_2": "desde celu" },
            "markers": [{ "id": "m1", "name": "Celu", "x": 10.0, "y": 20.0 }]
        });
        let merged_txt = ureq::post(&format!("{base}/api/progress"))
            .set("Content-Type", "application/json")
            .send_string(&phone_payload.to_string())
            .expect("POST /api/progress")
            .into_string()
            .unwrap();
        let merged: serde_json::Value = serde_json::from_str(&merged_txt).unwrap();
        assert_eq!(merged["ok"], true);
        let found: Vec<&str> = merged["found"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(found.contains(&"pc_poi_1"));
        assert!(found.contains(&"phone_poi_2"));
        assert!(!found.contains(&"otra_1"), "Belongs to another save");
        assert_eq!(merged["notes"]["pc_poi_1"], "desde pc");
        assert_eq!(merged["notes"]["phone_poi_2"], "desde celu");
        assert!(synced.load(Ordering::SeqCst));

        // 4) The Android app finds the PC, and there are no web pages
        // Lo que pide esta misma PC no es un teléfono; lo que se presenta como tal, sí
        std::thread::sleep(Duration::from_millis(200));
        assert!(phones.lock().unwrap().is_empty());
        ureq::get(&format!("{base}/api/ping")).set("X-Leonida-Device", "Galaxy A52").call().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(*phones.lock().unwrap(), vec![Some("Galaxy A52".to_string())]);
        let ping = ureq::get(&format!("{base}/api/ping")).call().expect("GET /api/ping").into_string().unwrap();
        assert!(ping.contains("\"ok\":true"));
        for page in ["/", "/dashboard", "/mobile", "/ui/mobile/index.html"] {
            assert!(matches!(ureq::get(&format!("{base}{page}")).call(), Err(ureq::Error::Status(404, _))), "{page}");
        }

        host.stop();
        let _ = fs::remove_dir_all(&tmp);
    }
}
