//! Live tracking integration with GTA VI via VISE (`vise.log`, `leonida_waypoint_cmd.luau`,
//! `leonida_phone_sync.luau`), smooth player interpolation, trail history, and proximity radar.

use crate::pois::PoiDatabase;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveWaypoint {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone)]
pub struct LiveState {
    pub log_found: bool,
    pub live: bool,
    pub has_pos: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading_deg: f32,
    pub heading_rad: f32,
    pub speed_kmh: f32,
    pub teleported: bool,
    pub game_hour: Option<u32>,
    pub game_min: Option<u32>,
    pub waypoint: Option<LiveWaypoint>,
    pub wp_ack: Option<(String, String)>,
    pub updated_at_ms: u64,
}

impl Default for LiveState {
    fn default() -> Self {
        Self {
            log_found: false,
            live: false,
            has_pos: false,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            heading_deg: 0.0,
            heading_rad: 0.0,
            speed_kmh: 0.0,
            teleported: false,
            game_hour: None,
            game_min: None,
            waypoint: None,
            wp_ack: None,
            updated_at_ms: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum LiveEvent {
    State(LiveState),
    PhoneFound { id: String, found: bool },
    /// Partida que el juego tiene cargada
    Save(String),
    /// Trofeo que el juego ya da por ganado
    Trophy(&'static str),
    /// Recién ganado: va con tarjeta
    NewTrophy(&'static str),
    /// Estilo de cartel elegido en el juego
    TrophyStyle(String),
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn system_time_ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn parse_pos_line(line: &str) -> Option<(f64, f64, f64, f64)> {
    let idx = line.find("LEONIDA_POS ")?;
    let mut parts = line[idx + 12..].split_whitespace();
    let x: f64 = parts.next()?.parse().ok()?;
    let y: f64 = parts.next()?.parse().ok()?;
    let z: f64 = parts.next()?.parse().ok()?;
    let h: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    if !x.is_finite() || !y.is_finite() || !z.is_finite() || (x == 0.0 && y == 0.0) {
        return None;
    }
    Some((x, y, z, if h.is_finite() { h } else { 0.0 }))
}

pub fn parse_wp_line(line: &str) -> Option<Option<LiveWaypoint>> {
    let idx = line.find("LEONIDA_WP ")?;
    let rest = line[idx + 11..].trim();
    if rest == "OFF" {
        return Some(None);
    }
    let mut parts = rest.split_whitespace();
    let x: f64 = parts.next()?.parse().ok()?;
    let y: f64 = parts.next()?.parse().ok()?;
    let z: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some(Some(LiveWaypoint {
        x: x as f32,
        y: y as f32,
        z: if z.is_finite() { z as f32 } else { 0.0 },
    }))
}

pub fn parse_wp_ack_line(line: &str) -> Option<(String, String)> {
    let idx = line.find("LEONIDA_WP_OK ")?;
    let mut parts = line[idx + 14..].split_whitespace();
    let seq = parts.next()?.to_string();
    let mode = parts.next()?.to_string();
    Some((seq, mode))
}

pub fn parse_time_line(line: &str) -> Option<(u32, u32)> {
    let idx = line.find("LEONIDA_TIME ")?;
    let mut parts = line[idx + 13..].split_whitespace();
    let h: i32 = parts.next()?.parse().ok()?;
    let m: i32 = parts.next()?.parse().ok()?;
    if (0..=23).contains(&h) && (0..=59).contains(&m) {
        Some((h as u32, m as u32))
    } else {
        None
    }
}

/// "LEONIDA_PARTIDA <id>": lo que se escriba después es de esa partida.
fn parse_save_line(line: &str) -> Option<&str> {
    let id = line[line.find("LEONIDA_PARTIDA ")? + 16..].split_whitespace().next()?;
    (id.starts_with('p') && id.len() < 24 && id.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(id)
}

pub fn parse_found_line(line: &str) -> Option<(String, bool)> {
    if let Some(i) = line.find("LEONIDA_FALTA ") {
        return Some((line[i + 14..].split_whitespace().next()?.to_string(), false));
    }
    let idx = line.find("LEONIDA_FOUND ")?;
    let mut parts = line[idx + 14..].split_whitespace();
    let flag = parts.next()?;
    let id = parts.next()?;
    if id.is_empty() {
        return None;
    }
    let found = flag == "1" || flag.eq_ignore_ascii_case("true");
    Some((id.to_string(), found))
}

/// Trofeos de todo el registro: el mod los escribe al cargar la partida y el resto del registro
/// puede haber crecido mucho desde entonces.
fn trophies_in(log: &Path) -> (Vec<&'static str>, Option<String>, Option<String>) {
    use std::io::BufRead;
    let Ok(f) = File::open(log) else { return Default::default() };
    let mut style = None;
    let mut save = None;
    let mut out: Vec<&'static str> = Vec::new();
    for line in std::io::BufReader::new(f).split(b'\n').map_while(Result::ok) {
        let line = String::from_utf8_lossy(&line);
        if let Some(s) = crate::trophies::parse_style_line(&line) {
            style = Some(s.to_owned());
        }
        if let Some(id) = parse_save_line(&line) {
            save = Some(id.to_owned());
        }
        if let Some(id) = crate::trophies::parse_line(&line) {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    (out, style, save)
}

fn lua_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\r' | '\n' => out.push(' '),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Generates the exact one-shot Luau waypoint script hot-reloaded by VISE.
pub fn build_waypoint_luau(seq: &str, clear: bool, x: f64, y: f64, z: f64, label: &str) -> String {
    let safe_label: String = label
        .chars()
        .map(|c| match c {
            '\r' | '\n' | '"' | '\\' => ' ',
            _ => c,
        })
        .take(80)
        .collect();

    if clear {
        return format!(
            r#"-- Auto-generated by Mapa de Leonida (one-shot waypoint clear; hot-reloaded by VISE)
local CMD_SEQ = "{seq}"

vise.on_tick(function()
    if vise.storage.get("leonida_wp_seq") == CMD_SEQ then
        return
    end
    local waited = 0
    while not vise.native.available() and waited < 15000 do
        vise.wait(150)
        waited += 150
    end
    if not vise.native.available() then
        return
    end
    pcall(vise.native.call, "MAP::SET_WAYPOINT_OFF", "->")
    pcall(vise.native.call, "MAP::CLEAR_GPS_PLAYER_WAYPOINT", "->")
    vise.storage.set("leonida_wp_seq", CMD_SEQ)
    vise.log("LEONIDA_WP_OK " .. CMD_SEQ .. " CLEAR")
end)
"#
        );
    }

    let fx = format!("{:.2}", x);
    let fy = format!("{:.2}", y);
    let fz = format!("{:.2}", if z.is_finite() { z } else { 10.0 });
    let comment = if safe_label.trim().is_empty() {
        format!("{fx}, {fy}")
    } else {
        safe_label
    };
    format!(
        r#"-- Auto-generated by Mapa de Leonida (one-shot waypoint set; hot-reloaded by VISE)
-- Target: {comment}
local CMD_SEQ = "{seq}"
local TARGET_X = {fx}
local TARGET_Y = {fy}
local TARGET_Z = {fz}

vise.on_tick(function()
    if vise.storage.get("leonida_wp_seq") == CMD_SEQ then
        return
    end
    local waited = 0
    while not vise.native.available() and waited < 15000 do
        vise.wait(150)
        waited += 150
    end
    if not vise.native.available() then
        return
    end
    -- CRITICAL GTA VI 1.0.2.1 ABI: unpacked f32,f32,f32,i32 (never packed v3)
    local ok = pcall(
        vise.native.call,
        "HUD::_SET_NEW_WAYPOINT_AT_COORD",
        "f32,f32,f32,i32->",
        TARGET_X,
        TARGET_Y,
        TARGET_Z,
        0
    )
    vise.storage.set("leonida_wp_seq", CMD_SEQ)
    if ok then
        vise.log(string.format("LEONIDA_WP_OK %s SET %.2f %.2f %.2f", CMD_SEQ, TARGET_X, TARGET_Y, TARGET_Z))
    else
        vise.log("LEONIDA_WP_ERR " .. CMD_SEQ)
    end
end)
"#
    )
}

/// Writes `scripts/leonida_waypoint_cmd.luau` atomically so VISE hot-reloads it immediately.
pub fn write_waypoint_cmd(
    game_dir: &Path,
    clear: bool,
    x: f64,
    y: f64,
    z: f64,
    label: &str,
) -> Result<String, String> {
    let scripts_dir = game_dir.join("scripts");
    if !scripts_dir.is_dir() {
        return Err(format!(
            "No se encontró la carpeta scripts de VISE ({})",
            scripts_dir.display()
        ));
    }
    let seq = now_ms().to_string();
    let content = build_waypoint_luau(&seq, clear, x, y, z, label);
    let wp_file = scripts_dir.join("leonida_waypoint_cmd.luau");
    let tmp_file = scripts_dir.join("leonida_waypoint_cmd.luau.tmp");
    fs::write(&tmp_file, &content)
        .and_then(|_| fs::rename(&tmp_file, &wp_file))
        .or_else(|_| {
            let _ = fs::remove_file(&tmp_file);
            fs::write(&wp_file, &content)
        })
        .map_err(|e| format!("Error escribiendo leonida_waypoint_cmd.luau: {e}"))?;
    Ok(seq)
}

/// Writes `scripts/leonida_phone_sync.luau` whenever the phone app or the minimap collectibles are installed.
/// `hide`: categories switched off in the filters, for the minimap.
pub fn write_phone_sync(found_ids: &HashSet<String>, lang_code: &str, hide: &str, save: &str, game_dir: &Path) {
    let scripts_dir = game_dir.join("scripts");
    if !["leonida_phone.luau", "leonida_coleccionables.luau"].iter().any(|f| scripts_dir.join(f).is_file()) {
        return;
    }
    let mut found: Vec<&str> = found_ids
        .iter()
        .map(|s| s.as_str())
        .filter(|s| !s.contains(',') && !s.starts_with("trofeo:"))
        .collect();
    found.sort_unstable();
    let lang = if lang_code.eq_ignore_ascii_case("en") {
        "en"
    } else {
        "es"
    };
    let seq = now_ms();
    let content = format!(
        r#"-- Auto-generado por Leonida Map: encontrados, idioma y filtros para los mods de Leonida Map.
local SYNC = {{ seq = "{seq}", lang = "{lang}", found = {found}, hide = {hide}, partida = {save} }}
local sent = false
vise.events.on("leonida:sync_request", function()
    sent = false
end)
vise.on_tick(function()
    if not sent then
        sent = true
        vise.events.emit("leonida:sync", SYNC)
    end
end)
"#,
        found = lua_quote(&found.join(",")),
        hide = lua_quote(hide),
        save = lua_quote(save)
    );
    let p = scripts_dir.join("leonida_phone_sync.luau");
    let tmp = scripts_dir.join("leonida_phone_sync.luau.tmp");
    if fs::write(&tmp, &content).and_then(|_| fs::rename(&tmp, &p)).is_err() {
        let _ = fs::remove_file(&tmp);
        let _ = fs::write(&p, &content);
    }
}

/// Where VISE writes when the game folder is not writable, in its own order of preference:
/// `%LOCALAPPDATA%\VISE` and then `%TEMP%\VISE`. A game running inside an app container sees
/// its own copy of both.
fn fallback_logs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        let local = PathBuf::from(local);
        out.push(local.join("VISE/vise.log"));
        if let Ok(rd) = fs::read_dir(local.join("Packages")) {
            for e in rd.flatten() {
                let ac = e.path().join("AC");
                out.push(ac.join("VISE/vise.log"));
                out.push(ac.join("Temp/VISE/vise.log"));
            }
        }
    }
    out.push(std::env::temp_dir().join("VISE/vise.log"));
    out
}

/// The log in use: the one in the game folder, unless VISE is writing a newer one elsewhere.
fn pick_log(game_log: &Path, others: &[PathBuf]) -> PathBuf {
    let stamp = |p: &Path| fs::metadata(p).ok().filter(|m| m.is_file()).and_then(|m| m.modified().ok());
    let mut best = (stamp(game_log), game_log.to_path_buf());
    for p in others {
        let t = stamp(p);
        if t > best.0 {
            best = (t, p.clone());
        }
    }
    best.1
}

/// Background thread tailing the `vise.log` of the chosen game folder.
pub struct LiveTracker {
    vise_dir: Arc<Mutex<PathBuf>>,
    reset_flag: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    pub shared_state: Arc<Mutex<LiveState>>,
    rx: mpsc::Receiver<LiveEvent>,
}

impl LiveTracker {
    pub fn start(initial_dir: PathBuf, on_update: Arc<dyn Fn() + Send + Sync>) -> Self {
        let vise_dir = Arc::new(Mutex::new(initial_dir));
        let reset_flag = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let shared_state = Arc::new(Mutex::new(LiveState::default()));
        let (tx, rx) = mpsc::channel();

        let dir_c = vise_dir.clone();
        let rst_c = reset_flag.clone();
        let stop_c = stop_flag.clone();
        let st_c = shared_state.clone();

        std::thread::spawn(move || {
            let mut log_offset: Option<u64> = None;
            let mut partial_line = String::new();
            let mut speed_kmh: f64 = 0.0;
            let mut last_move: Option<(f64, f64, u64)> = None;
            let mut vise_log = PathBuf::new();
            let mut picked_at: Option<std::time::Instant> = None;

            while !stop_c.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(60));
                if stop_c.load(Ordering::Relaxed) {
                    break;
                }

                if rst_c.swap(false, Ordering::SeqCst) {
                    log_offset = None;
                    partial_line.clear();
                    speed_kmh = 0.0;
                    last_move = None;
                    picked_at = None;
                }

                let cur_dir = dir_c.lock().unwrap().clone();
                if cur_dir.as_os_str().is_empty() {
                    continue;
                }
                // Which file VISE is using is checked every two seconds, not on every read
                if picked_at.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                    picked_at = Some(std::time::Instant::now());
                    let chosen = pick_log(&cur_dir.join("vise.log"), &fallback_logs());
                    if chosen != vise_log {
                        vise_log = chosen;
                        log_offset = None;
                        partial_line.clear();
                    }
                }
                let now = now_ms();

                let meta = match fs::metadata(&vise_log) {
                    Ok(m) if m.is_file() => m,
                    _ => {
                        let mut st = st_c.lock().unwrap();
                        if st.log_found || st.live {
                            st.log_found = false;
                            st.live = false;
                            let snap = st.clone();
                            drop(st);
                            let _ = tx.send(LiveEvent::State(snap));
                            on_update();
                        }
                        log_offset = None;
                        continue;
                    }
                };

                let file_len = meta.len();
                let mtime_ms = meta.modified().map(system_time_ms).unwrap_or(now);
                let is_backlog = log_offset.is_none();

                let (lines_opt, is_fresh) = match log_offset {
                    None => {
                        let start = file_len.saturating_sub(49_152);
                        log_offset = Some(file_len);
                        let to_read = (file_len - start) as usize;
                        if to_read == 0 {
                            (None, false)
                        } else if let Ok(mut f) = File::open(&vise_log) {
                            if f.seek(SeekFrom::Start(start)).is_ok() {
                                let mut buf = vec![0u8; to_read];
                                if let Ok(n) = f.read(&mut buf) {
                                    let txt = String::from_utf8_lossy(&buf[..n]);
                                    let lines: Vec<String> =
                                        txt.lines().map(|s| s.to_string()).collect();
                                    let fresh = now.saturating_sub(mtime_ms) < 3000;
                                    (Some(lines), fresh)
                                } else {
                                    (None, false)
                                }
                            } else {
                                (None, false)
                            }
                        } else {
                            (None, false)
                        }
                    }
                    Some(mut off) => {
                        if file_len < off {
                            // File truncated (game restarted)
                            off = 0;
                            partial_line.clear();
                            last_move = None;
                            speed_kmh = 0.0;
                        }
                        if file_len == off {
                            log_offset = Some(off);
                            let mut st = st_c.lock().unwrap();
                            if st.live && now.saturating_sub(st.updated_at_ms) > 2500 {
                                st.live = false;
                                st.speed_kmh = 0.0;
                                speed_kmh = 0.0;
                                let snap = st.clone();
                                drop(st);
                                let _ = tx.send(LiveEvent::State(snap));
                                on_update();
                            }
                            continue;
                        }

                        let to_read = (file_len - off).min(262_144) as usize;
                        let read_from = off;
                        log_offset = Some(off + to_read as u64);

                        if let Ok(mut f) = File::open(&vise_log) {
                            if f.seek(SeekFrom::Start(read_from)).is_ok() {
                                let mut buf = vec![0u8; to_read];
                                if let Ok(n) = f.read(&mut buf) {
                                    partial_line.push_str(&String::from_utf8_lossy(&buf[..n]));
                                    if let Some(last_nl) = partial_line.rfind('\n') {
                                        let chunk = partial_line[..last_nl].to_string();
                                        partial_line = partial_line[last_nl + 1..].to_string();
                                        let lines: Vec<String> =
                                            chunk.lines().map(|s| s.to_string()).collect();
                                        (Some(lines), true)
                                    } else {
                                        (None, true)
                                    }
                                } else {
                                    (None, true)
                                }
                            } else {
                                (None, true)
                            }
                        } else {
                            (None, true)
                        }
                    }
                };

                if let Some(lines) = lines_opt {
                    let mut latest_pos: Option<(f64, f64, f64, f64)> = None;
                    let mut dirty = false;

                    if is_backlog {
                        let (ids, style, save) = trophies_in(&vise_log);
                        if let Some(id) = save {
                            let _ = tx.send(LiveEvent::Save(id));
                        }
                        if let Some(s) = style {
                            let _ = tx.send(LiveEvent::TrophyStyle(s));
                        }
                        for id in ids {
                            let _ = tx.send(LiveEvent::Trophy(id));
                        }
                        on_update();
                    } else {
                        for line in &lines {
                            let ev = crate::trophies::parse_new_line(line)
                                .map(LiveEvent::NewTrophy)
                                .or_else(|| crate::trophies::parse_line(line).map(LiveEvent::Trophy))
                                .or_else(|| crate::trophies::parse_style_line(line).map(|s| LiveEvent::TrophyStyle(s.to_owned())));
                            if let Some(ev) = ev {
                                let _ = tx.send(ev);
                                on_update();
                            }
                        }
                        for line in &lines {
                            if let Some(id) = parse_save_line(line) {
                                let _ = tx.send(LiveEvent::Save(id.to_owned()));
                                on_update();
                            } else if let Some((id, found)) = parse_found_line(line) {
                                let _ = tx.send(LiveEvent::PhoneFound { id, found });
                                on_update();
                            }
                        }
                    }

                    let mut st = st_c.lock().unwrap();
                    st.log_found = true;

                    for line in &lines {
                        if let Some(p) = parse_pos_line(line) {
                            latest_pos = Some(p);
                        }
                        if let Some(wp) = parse_wp_line(line) {
                            st.waypoint = wp;
                            dirty = true;
                        }
                        if let Some((seq, mode)) = parse_wp_ack_line(line) {
                            st.wp_ack = Some((seq, mode));
                            dirty = true;
                        }
                        if let Some((h, m)) = parse_time_line(line) {
                            st.game_hour = Some(h);
                            st.game_min = Some(m);
                            dirty = true;
                        }
                    }

                    if let Some((x, y, z, h)) = latest_pos {
                        let ts = if is_fresh { now } else { mtime_ms };
                        let mut teleported = false;
                        if is_fresh {
                            if let Some((lx, ly, lt)) = last_move {
                                let dt = ((ts.saturating_sub(lt)) as f64 / 1000.0).max(0.03);
                                let dist = ((x - lx).powi(2) + (y - ly).powi(2)).sqrt();
                                if dist > 150.0 {
                                    speed_kmh = 0.0;
                                    teleported = true;
                                } else if dt < 2.0 {
                                    let inst = (dist / dt) * 3.6;
                                    speed_kmh = speed_kmh * 0.6 + inst.min(500.0) * 0.4;
                                    if speed_kmh < 0.8 {
                                        speed_kmh = 0.0;
                                    }
                                } else {
                                    speed_kmh = 0.0;
                                }
                            }
                            last_move = Some((x, y, ts));
                        } else {
                            speed_kmh = 0.0;
                        }

                        let deg = ((360.0 - h.to_degrees()) % 360.0 + 360.0) % 360.0;
                        st.has_pos = true;
                        st.live = is_fresh;
                        st.x = x as f32;
                        st.y = y as f32;
                        st.z = z as f32;
                        st.heading_deg = deg as f32;
                        st.heading_rad = h as f32;
                        st.speed_kmh = speed_kmh as f32;
                        st.teleported = teleported;
                        st.updated_at_ms = ts;
                        dirty = true;
                    }

                    if dirty {
                        let snap = st.clone();
                        drop(st);
                        let _ = tx.send(LiveEvent::State(snap));
                        on_update();
                    }
                }
            }
        });

        Self {
            vise_dir,
            reset_flag,
            stop_flag,
            shared_state,
            rx,
        }
    }

    pub fn set_game_dir(&self, dir: PathBuf) {
        *self.vise_dir.lock().unwrap() = dir;
        self.reset_flag.store(true, Ordering::SeqCst);
    }

    pub fn game_dir(&self) -> PathBuf {
        self.vise_dir.lock().unwrap().clone()
    }

    pub fn poll_events(&self) -> Vec<LiveEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }
}

impl Drop for LiveTracker {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
    }
}

/// Smooth interpolated player position + trail polyline (0 redraws once settled!).
#[derive(Default)]
pub struct PlayerVisual {
    pub active: bool,
    pub disp_x: f32,
    pub disp_y: f32,
    pub disp_z: f32,
    pub disp_heading_deg: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub target_z: f32,
    pub target_heading_deg: f32,
    pub trail: Vec<[f32; 3]>,
    pub trail_dirty: bool,
    walking: bool,
    /// Lugar y momento del último movimiento de verdad
    rest_at: [f32; 2],
    rest_since: Option<Instant>,
}

/// Quieto, el personaje se balancea unos centímetros y gira apenas: eso no mueve el mapa.
const STILL_M: f32 = 0.6;
const STILL_DEG: f32 = 4.0;

fn turn(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

impl PlayerVisual {
    /// Devuelve si hay algo nuevo para dibujar.
    pub fn push_sample(&mut self, x: f32, y: f32, z: f32, heading_deg: f32, teleported: bool) -> bool {
        let now = Instant::now();
        if self.active && !teleported {
            if (x - self.rest_at[0]).hypot(y - self.rest_at[1]) > if self.walking { 0.25 } else { STILL_M } {
                self.walking = true;
                self.rest_at = [x, y];
                self.rest_since = Some(now);
            } else if self.walking && self.rest_since.is_none_or(|t| now - t > Duration::from_millis(450)) {
                self.walking = false;
                self.rest_at = [self.target_x, self.target_y];
            }
            let turned = turn(self.target_heading_deg, heading_deg).abs() > if self.walking { 0.5 } else { STILL_DEG };
            if !self.walking && !turned {
                return false;
            }
            if !self.walking {
                self.target_heading_deg = heading_deg;
                return true;
            }
        }
        if !self.active || teleported {
            self.rest_at = [x, y];
            self.walking = false;
            self.disp_x = x;
            self.disp_y = y;
            self.disp_z = z;
            self.disp_heading_deg = heading_deg;
            self.active = true;
            if teleported {
                self.trail.clear();
                self.trail_dirty = true;
            }
        }
        self.target_x = x;
        self.target_y = y;
        self.target_z = z;
        self.target_heading_deg = heading_deg;

        let should_add = match self.trail.last() {
            None => true,
            Some(&[lx, ly, _]) => (x - lx).hypot(y - ly) >= 8.0,
        };
        if should_add {
            self.trail.push([x, y, z]);
            if self.trail.len() > 1400 {
                self.trail.remove(0);
            }
            self.trail_dirty = true;
        }
        true
    }

    pub fn clear_trail(&mut self) {
        if !self.trail.is_empty() {
            self.trail.clear();
            self.trail_dirty = true;
        }
    }

    /// Smoothly steps displayed player pose toward latest sample.
    /// Returns `true` only while still moving (returns `false` when settled -> 0 idle redraws).
    pub fn step_interp(&mut self, dt: f32) -> bool {
        if !self.active {
            return false;
        }
        let dx = self.target_x - self.disp_x;
        let dy = self.target_y - self.disp_y;
        let dz = self.target_z - self.disp_z;
        let mut dh = (self.target_heading_deg - self.disp_heading_deg + 540.0) % 360.0 - 180.0;
        if dh < -180.0 {
            dh += 360.0;
        }
        if dx.hypot(dy) < 0.02 && dz.abs() < 0.1 && dh.abs() < 0.2 {
            self.disp_x = self.target_x;
            self.disp_y = self.target_y;
            self.disp_z = self.target_z;
            self.disp_heading_deg = self.target_heading_deg;
            return false;
        }
        let k = 1.0 - (-dt * 12.0).exp();
        self.disp_x += dx * k;
        self.disp_y += dy * k;
        self.disp_z += dz * k;
        self.disp_heading_deg = (self.disp_heading_deg + dh * k + 360.0) % 360.0;
        true
    }
}

/// Proximity Radar (< 220 m to unfound trackable secrets) with cooldown & soft audio chime.
#[derive(Debug, Clone)]
pub struct RadarAlert {
    pub poi_idx: usize,
    pub dist_m: f32,
}

#[derive(Default)]
pub struct ProximityRadar {
    pub current: Option<RadarAlert>,
    last_beep_at: HashMap<String, Instant>,
    dismissed: HashSet<String>,
}

impl ProximityRadar {
    pub fn dismiss_current(&mut self, pois: &PoiDatabase) {
        if let Some(a) = self.current.take() {
            if let Some(item) = pois.items.get(a.poi_idx) {
                self.dismissed.insert(item.id.clone());
            }
        }
    }

    /// Evaluates proximity (< 220 m) to unfound trackable POIs.
    pub fn update(
        &mut self,
        px: f32,
        py: f32,
        pois: &PoiDatabase,
        found_ids: &HashSet<String>,
        enabled: bool,
        play_sound: bool,
    ) {
        if !enabled {
            self.current = None;
            return;
        }
        let mut best: Option<(usize, f32)> = None;
        for (idx, item) in pois.items.iter().enumerate() {
            let is_trackable = pois
                .cat_index
                .get(&item.c)
                .map(|&ci| pois.categories[ci].trackable)
                .unwrap_or(false);
            if !is_trackable || found_ids.contains(&item.id) || self.dismissed.contains(&item.id) {
                continue;
            }
            // Skip ATMs for proximity spam
            if item.c == "atms" {
                continue;
            }
            let d = (item.x - px).hypot(item.y - py);
            if d < 220.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((idx, d));
            }
        }

        if let Some((idx, dist_m)) = best {
            let id = &pois.items[idx].id;
            let now = Instant::now();
            let should_beep = play_sound
                && self
                    .last_beep_at
                    .get(id)
                    .map(|t| now.duration_since(*t) > Duration::from_secs(30))
                    .unwrap_or(true);
            if should_beep {
                self.last_beep_at.insert(id.clone(), now);
                play_soft_radar_beep();
            }
            self.current = Some(RadarAlert { poi_idx: idx, dist_m });
        } else {
            self.current = None;
        }
    }
}

/// Soft non-blocking radar chime on Windows (never freezes render loop).
pub fn play_soft_radar_beep() {
    #[cfg(windows)]
    std::thread::spawn(|| {
        unsafe extern "system" {
            fn Beep(dwFreq: u32, dwDuration: u32) -> i32;
        }
        unsafe {
            Beep(880, 65);
            std::thread::sleep(Duration::from_millis(35));
            Beep(1175, 85);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_still_player_does_not_move_the_map() {
        let mut p = PlayerVisual::default();
        p.push_sample(100.0, 200.0, 5.0, 359.0, false);
        for i in 0..200 {
            let a = i as f32 * 0.7;
            assert!(!p.push_sample(100.0 + a.sin() * 0.3, 200.0 + a.cos() * 0.3, 5.0, 359.0 + a.sin() * 2.0, false));
            assert!(!p.step_interp(0.016));
        }
        assert_eq!((p.disp_x, p.disp_y), (100.0, 200.0));
        assert!(p.push_sample(103.0, 200.0, 5.0, 10.0, false));
        for _ in 0..200 {
            p.step_interp(0.016);
        }
        assert_eq!((p.disp_x, p.disp_heading_deg), (103.0, 10.0));
    }

    #[test]
    fn parses_all_vise_log_protocol_lines() {
        assert_eq!(
            parse_pos_line("[12:00:01] LEONIDA_POS -2350.5 5537.25 14.2 1.5708"),
            Some((-2350.5, 5537.25, 14.2, 1.5708))
        );
        assert_eq!(parse_pos_line("LEONIDA_POS 0 0 0 0"), None);
        assert_eq!(parse_wp_line("LEONIDA_WP OFF"), Some(None));
        assert_eq!(
            parse_wp_line("LEONIDA_WP 100.5 -200.25 12.0"),
            Some(Some(LiveWaypoint { x: 100.5, y: -200.25, z: 12.0 }))
        );
        assert_eq!(
            parse_wp_ack_line("LEONIDA_WP_OK 1700000001 SET 10 20 5"),
            Some(("1700000001".to_string(), "SET".to_string()))
        );
        assert_eq!(parse_time_line("LEONIDA_TIME 21 45"), Some((21, 45)));
        assert_eq!(parse_time_line("LEONIDA_TIME 25 99"), None);
        assert_eq!(
            parse_found_line("LEONIDA_FOUND 1 portal_03"),
            Some(("portal_03".to_string(), true))
        );
        assert_eq!(
            parse_found_line("LEONIDA_FOUND 0 portal_03"),
            Some(("portal_03".to_string(), false))
        );
    }

    #[test]
    fn follows_the_log_vise_is_writing() {
        let tmp = std::env::temp_dir().join(format!("leonida_pick_log_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("otra")).unwrap();
        let (game, other) = (tmp.join("vise.log"), tmp.join("otra/vise.log"));
        let others = [other.clone(), tmp.join("no_existe/vise.log")];
        // None yet: the game folder stays
        assert_eq!(pick_log(&game, &others), game);
        // Only the fallback exists
        fs::write(&other, "a").unwrap();
        assert_eq!(pick_log(&game, &others), other);
        // An old one in the game folder does not hide the one being written
        fs::write(&game, "a").unwrap();
        let old = std::time::SystemTime::now() - Duration::from_secs(3600);
        fs::File::options().write(true).open(&game).unwrap().set_modified(old).unwrap();
        assert_eq!(pick_log(&game, &others), other);
        // And the other way round
        fs::File::options().write(true).open(&other).unwrap().set_modified(old - Duration::from_secs(60)).unwrap();
        assert_eq!(pick_log(&game, &others), game);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn live_tracker_tails_truncates_and_writes_commands() {
        let tmp = std::env::temp_dir().join(format!("leonida_live_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("scripts")).unwrap();
        let log_path = tmp.join("vise.log");
        fs::write(&log_path, "[boot] VISE ready\n").unwrap();

        let woke = Arc::new(AtomicBool::new(false));
        let woke2 = woke.clone();
        let tracker = LiveTracker::start(
            tmp.clone(),
            Arc::new(move || {
                woke2.store(true, Ordering::SeqCst);
            }),
        );
        // Lo que esté escrito antes de la primera lectura cuenta como viejo
        for _ in 0..250 {
            if tracker.shared_state.lock().unwrap().log_found {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(tracker.shared_state.lock().unwrap().log_found, "The log was never read");

        // Append live telemetry lines
        {
            let mut f = fs::OpenOptions::new().append(true).open(&log_path).unwrap();
            // En una sola escritura: si va linea por linea, el lector puede tomarla por la mitad.
            f.write_all(
                b"LEONIDA_POS -1200.0 400.0 15.0 0.5\n\
                  LEONIDA_TIME 14 30\n\
                  LEONIDA_WP -1000.0 500.0 10.0\n\
                  LEONIDA_WP_OK 42 SET -1000.0 500.0 10.0\n\
                  LEONIDA_FOUND 1 portal_01\n\
                  [INFO] leonida_trofeos: estilo steam\n\
                  [INFO] LEONIDA_TROFEO_NUEVO trust\n\
                  [INFO] LEONIDA_TROFEO trust\n",
            )
            .unwrap();
            f.flush().unwrap();
        }

        let mut got_pos = false;
        let mut got_found = false;
        let mut got_trophy = false;
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..40 {
            for ev in tracker.poll_events() {
                match ev {
                    LiveEvent::State(s) if s.has_pos && s.live => {
                        assert!((s.x + 1200.0).abs() < 0.1);
                        assert_eq!(s.game_hour, Some(14));
                        assert_eq!(s.game_min, Some(30));
                        assert!(s.waypoint.is_some());
                        assert_eq!(s.wp_ack, Some(("42".to_string(), "SET".to_string())));
                        got_pos = true;
                    }
                    LiveEvent::PhoneFound { id, found } => {
                        assert_eq!(id, "portal_01");
                        assert!(found);
                        got_found = true;
                    }
                    LiveEvent::TrophyStyle(s) => seen.push(s),
                    LiveEvent::NewTrophy(id) => seen.push(format!("nuevo {id}")),
                    LiveEvent::Trophy(id) => {
                        seen.push(id.to_owned());
                        got_trophy = true;
                    }
                    _ => {}
                }
            }
            if got_pos && got_found && got_trophy {
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        assert!(got_pos, "Expected live LEONIDA_POS event");
        assert!(got_found, "Expected live LEONIDA_FOUND event");
        assert!(got_trophy, "Expected live LEONIDA_TROFEO event");
        assert_eq!(seen, ["steam", "nuevo trust", "trust"]);
        assert_eq!(trophies_in(&log_path), (vec!["trust"], Some("steam".to_owned()), None));

        // Truncate vise.log (simulating game restart) and write a fresh position
        fs::write(&log_path, "LEONIDA_POS -3000.0 1500.0 10.0 0.0\n").unwrap();
        let mut got_after_trunc = false;
        for _ in 0..40 {
            for ev in tracker.poll_events() {
                if let LiveEvent::State(s) = ev {
                    if (s.x + 3000.0).abs() < 0.1 {
                        got_after_trunc = true;
                    }
                }
            }
            if got_after_trunc {
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        assert!(got_after_trunc, "Tracker must recover after vise.log truncation");

        // Waypoint command write
        let seq = write_waypoint_cmd(&tmp, false, -500.0, 600.0, 12.0, "Test WP").unwrap();
        let wp_txt = fs::read_to_string(tmp.join("scripts/leonida_waypoint_cmd.luau")).unwrap();
        assert!(wp_txt.contains(&seq));
        assert!(wp_txt.contains("-500.00"));

        // Phone sync write (only when leonida_phone.luau exists)
        fs::write(tmp.join("scripts/leonida_phone.luau"), "-- phone").unwrap();
        let mut fset = HashSet::new();
        fset.insert("portal_01".to_string());
        write_phone_sync(&fset, "en", "aros,saltos", "p0a1b2c", &tmp);
        let sync_txt = fs::read_to_string(tmp.join("scripts/leonida_phone_sync.luau")).unwrap();
        assert!(sync_txt.contains("lang = \"en\""));
        assert!(sync_txt.contains("portal_01"));
        assert!(sync_txt.contains("hide = \"aros,saltos\""));
        assert!(sync_txt.contains("partida = \"p0a1b2c\""));
        assert_eq!(parse_save_line("[INFO] LEONIDA_PARTIDA p0a1b2c"), Some("p0a1b2c"));
        assert_eq!(parse_save_line("LEONIDA_PARTIDA ../x"), None);
        assert_eq!(parse_found_line("[INFO] LEONIDA_FALTA carta_1"), Some(("carta_1".to_owned(), false)));

        // Stationary interpolation returns false (0 redraws when idle)
        let mut pv = PlayerVisual::default();
        pv.push_sample(-100.0, 200.0, 5.0, 90.0, false);
        assert!(!pv.step_interp(0.016));

        drop(tracker);
        let _ = fs::remove_dir_all(&tmp);
    }
}
