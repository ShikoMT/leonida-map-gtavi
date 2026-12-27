//! Link with the PC app over Wi-Fi (its "Host Wi-Fi", port 8787): search, live GPS, destination and
//! progress. Plain HTTP over std sockets; every request runs outside the drawing thread.

use crate::ui::markers::{CustomMarker, load_markers_from_value, markers_to_value};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

pub const PORT: u16 = 8787;
const MAX_BODY: u64 = 8 * 1024 * 1024;
const CHECK_EVERY: Duration = Duration::from_secs(20);

/// Name shown by the PC while this phone is connected
pub static DEVICE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

type Wake = Arc<dyn Fn() + Send + Sync>;

/// Turns what was typed ("192.168.1.5", "http://…:8787/") into "ip:port".
pub fn parse_address(txt: &str) -> Option<SocketAddr> {
    let t = txt.trim();
    let t = t.strip_prefix("http://").unwrap_or(t).trim_end_matches('/');
    let (ip, port) = match t.split_once(':') {
        Some((ip, p)) => (ip, p.parse().ok().filter(|&p: &u16| p > 0)?),
        None => (t, PORT),
    };
    Some(SocketAddr::new(IpAddr::V4(ip.parse().ok()?), port))
}

fn http(addr: SocketAddr, method: &str, path: &str, body: &str, connect: Duration, read: Duration) -> Result<Value, String> {
    let err = |e: std::io::Error| e.to_string();
    let mut s = TcpStream::connect_timeout(&addr, connect).map_err(err)?;
    s.set_read_timeout(Some(read)).map_err(err)?;
    s.set_write_timeout(Some(read)).map_err(err)?;
    let _ = s.set_nodelay(true);
    // 1.0: the answer comes whole, without chunks, and the server closes at the end
    let req = format!(
        "{method} {path} HTTP/1.0\r\nHost: {addr}\r\nX-Leonida-Device: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        DEVICE.get().map_or("Android", |s| s.as_str()),
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(err)?;
    let mut raw = Vec::new();
    s.take(MAX_BODY).read_to_end(&mut raw).map_err(err)?;
    let cut = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or("empty answer")?;
    let status = String::from_utf8_lossy(&raw[..cut]).split_whitespace().nth(1).unwrap_or("").to_string();
    if status != "200" {
        return Err(format!("HTTP {status}"));
    }
    serde_json::from_slice(&raw[cut + 4..]).map_err(|e| e.to_string())
}

fn get(addr: SocketAddr, path: &str) -> Result<Value, String> {
    http(addr, "GET", path, "", Duration::from_millis(1500), Duration::from_secs(4))
}

fn is_pc(v: &Value) -> bool {
    v["ok"] == json!(true) && v["app"].as_str().is_some_and(|a| a.starts_with("Leonida Map"))
}

fn own_ip() -> Option<Ipv4Addr> {
    // Choosing the route sends nothing
    ["192.168.0.1:9", "10.0.0.1:9", "8.8.8.8:9"].iter().find_map(|to| {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect(to).ok()?;
        match s.local_addr().ok()?.ip() {
            IpAddr::V4(ip) if ip.is_private() => Some(ip),
            _ => None,
        }
    })
}

/// Asks every address of the home network who has the app open (about two seconds).
fn discover() -> Option<SocketAddr> {
    let me = own_ip()?;
    let [a, b, c, d] = me.octets();
    let next = AtomicU32::new(1);
    let done = AtomicBool::new(false);
    let found = Mutex::new(None);
    // Twice: a sleeping Wi-Fi may lose the first knock
    for wait in [250, 600] {
        next.store(1, Ordering::Relaxed);
        std::thread::scope(|sc| {
            for _ in 0..48 {
                sc.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        let h = next.fetch_add(1, Ordering::Relaxed);
                        if h > 254 {
                            break;
                        }
                        if h == d as u32 {
                            continue;
                        }
                        let at = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(a, b, c, h as u8)), PORT);
                        let ans = http(at, "GET", "/api/ping", "", Duration::from_millis(wait), Duration::from_secs(2));
                        if ans.is_ok_and(|v| is_pc(&v)) {
                            *found.lock().unwrap() = Some(at);
                            done.store(true, Ordering::Relaxed);
                        }
                    }
                });
            }
        });
        if done.load(Ordering::Relaxed) {
            break;
        }
    }
    found.into_inner().unwrap()
}

/// The saved PC if it answers; otherwise searches, because the router may have changed its address.
fn reach(saved: Option<SocketAddr>) -> Option<SocketAddr> {
    saved
        .filter(|&a| get(a, "/api/ping").is_ok_and(|v| is_pc(&v)))
        .or_else(discover)
}

#[derive(Debug, Clone, PartialEq)]
pub struct LivePos {
    pub live: bool,
    pub has_pos: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading: f32,
    pub clock: Option<(u32, u32)>,
}

impl LivePos {
    fn from_json(v: &Value) -> Self {
        let f = |k: &str| v[k].as_f64().unwrap_or(0.0) as f32;
        let u = |k: &str, max: u64| v[k].as_u64().filter(|&n| n < max).map(|n| n as u32);
        Self {
            live: v["live"].as_bool().unwrap_or(false),
            has_pos: v["hasPos"].as_bool().unwrap_or(false),
            x: f("x"),
            y: f("y"),
            z: f("z"),
            heading: f("heading"),
            clock: u("gameHour", 24).zip(u("gameMin", 60)),
        }
    }
}

/// What this phone has, to join it with the PC's.
#[derive(Debug, Clone, Default)]
pub struct Mine {
    pub found: BTreeSet<String>,
    pub notes: serde_json::Map<String, Value>,
    pub markers: Vec<CustomMarker>,
}

impl Mine {
    fn from_json(v: &Value) -> Self {
        Self {
            found: v["found"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(),
            notes: v["notes"].as_object().cloned().unwrap_or_default(),
            markers: load_markers_from_value(&v["markers"]),
        }
    }

    /// Changes when either side marks something, to know when they stop matching.
    pub fn print(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.found.hash(&mut h);
        for (k, v) in &self.notes {
            (k, v.as_str()).hash(&mut h);
        }
        self.markers.len().hash(&mut h);
        h.finish()
    }
}

fn same_marker(a: &CustomMarker, b: &CustomMarker) -> bool {
    a.name == b.name && (a.x - b.x).hypot(a.y - b.y) < 1.0
}

fn without_repeats(list: Vec<CustomMarker>) -> Vec<CustomMarker> {
    let mut out: Vec<CustomMarker> = Vec::with_capacity(list.len());
    for m in list {
        if !out.iter().any(|o| same_marker(o, &m)) {
            out.push(m);
        }
    }
    out
}

/// Joins both progresses in the PC and returns the result. Nothing is removed on either side.
fn sync(addr: SocketAddr, mine: &Mine) -> Result<Mine, String> {
    // The desktop preview has made-up progress: it never reaches the real PC app
    #[cfg(not(target_os = "android"))]
    if crate::vista::scale().is_some() {
        return Err("La vista previa no sincroniza el progreso".into());
    }
    let pc = Mine::from_json(&get(addr, "/api/progress")?);
    // Markers have no id and the PC would add them again every time: only the ones it lacks are sent
    let new: Vec<CustomMarker> =
        mine.markers.iter().filter(|m| !pc.markers.iter().any(|p| same_marker(p, m))).cloned().collect();
    let body = json!({
        "mode": "merge",
        "found": mine.found,
        "notes": mine.notes,
        "markers": markers_to_value(&new),
    });
    let ans = http(addr, "POST", "/api/progress", &body.to_string(), Duration::from_secs(2), Duration::from_secs(8))?;
    if ans["ok"] != json!(true) {
        return Err(ans["error"].as_str().unwrap_or("?").to_string());
    }
    let mut all = Mine::from_json(&ans);
    all.markers = without_repeats(all.markers);
    // An answer without what was just sent must never replace the phone's progress
    if !mine.found.is_subset(&all.found) {
        return Err("incomplete answer".into());
    }
    Ok(all)
}

#[derive(Debug)]
pub enum LanEvent {
    /// Answer of "Probar" (`None`: nobody there) with whether the game is running
    Tested(SocketAddr, Option<bool>),
    /// End of a search
    Found(Option<SocketAddr>),
    Synced(Result<(SocketAddr, Mine), Option<String>>),
    /// Destination sent to the game (`true`: it was removed)
    Waypoint(bool, Result<(), String>),
    Pos(LivePos),
    Lost,
    /// Without the live GPS: whether the PC started or stopped answering
    Link(bool),
    /// The PC no longer has the same progress
    Differs,
}

#[derive(Default)]
struct Watch {
    addr: Option<SocketAddr>,
    live: bool,
    paused: bool,
    print: Option<u64>,
    quit: bool,
}

pub struct LanClient {
    watch: Arc<(Mutex<Watch>, Condvar)>,
    tx: mpsc::Sender<LanEvent>,
    rx: mpsc::Receiver<LanEvent>,
    wake: Wake,
}

impl LanClient {
    pub fn start(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let wake: Wake = Arc::new(wake);
        let watch = Arc::new((Mutex::new(Watch::default()), Condvar::new()));
        let (w, t, k) = (watch.clone(), tx.clone(), wake.clone());
        std::thread::spawn(move || follow_pc(&w, &t, &k));
        Self { watch, tx, rx, wake }
    }

    fn set(&self, f: impl FnOnce(&mut Watch)) {
        f(&mut self.watch.0.lock().unwrap());
        self.watch.1.notify_all();
    }

    pub fn set_live(&self, addr: Option<SocketAddr>, live: bool) {
        self.set(|w| (w.addr, w.live) = (addr, live));
    }

    /// Nothing is asked while the app is behind or the screen is off.
    pub fn set_paused(&self, paused: bool) {
        self.set(|w| w.paused = paused);
    }

    /// Progress just joined, to be compared from time to time (`None`: stop comparing).
    pub fn watch_progress(&self, now: Option<&Mine>) {
        self.set(|w| w.print = now.map(Mine::print));
    }

    pub fn poll(&self) -> Vec<LanEvent> {
        self.rx.try_iter().collect()
    }

    fn job(&self, f: impl FnOnce() -> LanEvent + Send + 'static) {
        let (tx, wake) = (self.tx.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let _ = tx.send(f());
            wake();
        });
    }

    pub fn test(&self, addr: SocketAddr) {
        self.job(move || {
            let ans = get(addr, "/api/ping").ok().filter(is_pc);
            LanEvent::Tested(addr, ans.map(|v| v["live"].as_bool().unwrap_or(false)))
        });
    }

    pub fn search(&self) {
        self.job(|| LanEvent::Found(discover()));
    }

    /// Finds the PC, going first to the saved one.
    pub fn reach(&self, saved: Option<SocketAddr>) {
        self.job(move || LanEvent::Found(reach(saved)));
    }

    pub fn sync(&self, saved: Option<SocketAddr>, mine: Mine) {
        self.job(move || {
            LanEvent::Synced(match reach(saved) {
                None => Err(None),
                Some(at) => sync(at, &mine).map(|all| (at, all)).map_err(Some),
            })
        });
    }

    pub fn send_waypoint(&self, addr: SocketAddr, to: Option<(f32, f32, String)>) {
        self.job(move || {
            let clear = to.is_none();
            let body = match to {
                Some((x, y, name)) => json!({ "x": x, "y": y, "z": 10.0, "name": name }),
                None => json!({ "clear": true }),
            };
            let ans = http(addr, "POST", "/api/waypoint", &body.to_string(), Duration::from_secs(2), Duration::from_secs(4));
            LanEvent::Waypoint(clear, match ans {
                Ok(v) if v["ok"] == json!(true) => Ok(()),
                Ok(v) => Err(v["error"].as_str().unwrap_or("?").to_string()),
                Err(e) => Err(e),
            })
        });
    }
}

impl Drop for LanClient {
    fn drop(&mut self) {
        self.set(|w| w.quit = true);
    }
}

/// Long-lived thread: position while the live GPS is on, or else a hello every 5 s so that the PC
/// shows the phone as connected; and the progress check. Sleeps with the app behind.
fn follow_pc(watch: &(Mutex<Watch>, Condvar), tx: &mpsc::Sender<LanEvent>, wake: &Wake) {
    let send = |e| {
        let _ = tx.send(e);
        wake();
    };
    let mut last: Option<LivePos> = None;
    let mut lost = false;
    let mut up: Option<bool> = None;
    let mut checked = Instant::now();
    let mut nap = Duration::ZERO;
    loop {
        let (addr, live, print) = {
            let mut w = watch.0.lock().unwrap();
            if !nap.is_zero() {
                w = watch.1.wait_timeout(w, nap).unwrap().0;
            }
            while !w.quit && (w.paused || w.addr.is_none()) {
                (last, lost, up) = (None, false, None);
                w = watch.1.wait(w).unwrap();
            }
            if w.quit {
                return;
            }
            (w.addr.unwrap(), w.live, w.print)
        };
        nap = Duration::from_secs(5);
        if let Some(print) = print.filter(|_| checked.elapsed() >= CHECK_EVERY) {
            checked = Instant::now();
            let same = get(addr, "/api/progress").is_ok_and(|v| Mine::from_json(&v).print() == print);
            let mut w = watch.0.lock().unwrap();
            if !same && w.print == Some(print) {
                w.print = None;
                drop(w);
                send(LanEvent::Differs);
            }
        }
        if !live {
            (last, lost) = (None, false);
            let ok = get(addr, "/api/ping").is_ok_and(|v| is_pc(&v));
            let w = watch.0.lock().unwrap();
            if w.live || w.addr != Some(addr) {
                nap = Duration::ZERO;
            } else if up != Some(ok) {
                up = Some(ok);
                drop(w);
                send(LanEvent::Link(ok));
            }
            continue;
        }
        up = None;
        let ans = http(addr, "GET", "/api/pos", "", Duration::from_millis(1200), Duration::from_millis(1500));
        {
            // Turned off or changed while it was answering
            let w = watch.0.lock().unwrap();
            if !w.live || w.addr != Some(addr) {
                last = None;
                continue;
            }
        }
        match ans {
            Ok(v) => {
                let p = LivePos::from_json(&v);
                nap = Duration::from_millis(if p.live { 110 } else { 1000 });
                if lost || last.as_ref() != Some(&p) {
                    last = Some(p.clone());
                    send(LanEvent::Pos(p));
                }
                lost = false;
            }
            Err(_) => {
                nap = Duration::from_secs(3);
                if !lost {
                    lost = true;
                    last = None;
                    send(LanEvent::Lost);
                }
            }
        }
    }
}

fn turn(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// Player on the map, moving smoothly between samples (as in the PC app).
#[derive(Default)]
pub struct PlayerVisual {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading: f32,
    to: [f32; 4],
    rest: [f32; 2],
    walking: bool,
    since: Option<Instant>,
}

impl PlayerVisual {
    pub fn push(&mut self, x: f32, y: f32, z: f32, heading: f32) {
        // Far away at once: the game moved the player, the map must not drag the arrow across
        if !self.active || (x - self.to[0]).hypot(y - self.to[1]) > 150.0 {
            (self.x, self.y, self.z, self.heading) = (x, y, z, heading);
            self.to = [x, y, z, heading];
            self.rest = [x, y];
            (self.active, self.walking) = (true, false);
            return;
        }
        // Standing still the game trembles a little: that is not movement
        if (x - self.rest[0]).hypot(y - self.rest[1]) > if self.walking { 0.25 } else { 0.6 } {
            self.walking = true;
            self.rest = [x, y];
            self.since = Some(Instant::now());
        } else if self.walking && self.since.is_none_or(|t| t.elapsed() > Duration::from_millis(450)) {
            self.walking = false;
            self.rest = [self.to[0], self.to[1]];
        }
        if self.walking {
            self.to = [x, y, z, heading];
        } else if turn(self.to[3], heading).abs() > 4.0 {
            self.to[3] = heading;
        }
    }

    /// Returns whether it is still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.active {
            return false;
        }
        let [tx, ty, tz, th] = self.to;
        let dh = turn(self.heading, th);
        if (tx - self.x).hypot(ty - self.y) < 0.02 && (tz - self.z).abs() < 0.1 && dh.abs() < 0.2 {
            (self.x, self.y, self.z, self.heading) = (tx, ty, tz, th);
            return false;
        }
        let k = 1.0 - (-dt * 12.0).exp();
        self.x += (tx - self.x) * k;
        self.y += (ty - self.y) * k;
        self.z += (tz - self.z) * k;
        self.heading = (self.heading + dh * k).rem_euclid(360.0);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// PC that joins the lists the way the real one does: markers without id are always added.
    fn fake_pc(progress: Value) -> SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut cur = progress;
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let (head, cut) = loop {
                    let n = s.read(&mut buf).unwrap();
                    raw.extend_from_slice(&buf[..n]);
                    if let Some(c) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        break (String::from_utf8(raw[..c].to_vec()).unwrap(), c + 4);
                    }
                };
                let len: usize = head.split("Content-Length: ").nth(1).unwrap().lines().next().unwrap().parse().unwrap();
                while raw.len() < cut + len {
                    let n = s.read(&mut buf).unwrap();
                    raw.extend_from_slice(&buf[..n]);
                }
                let out = if head.starts_with("GET /api/ping") {
                    json!({ "ok": true, "app": "Leonida Map PC", "live": true })
                } else if head.starts_with("GET /api/pos") {
                    json!({ "live": true, "hasPos": true, "x": -10.5, "y": 20.0, "z": 3.0, "heading": 90.0, "gameHour": 21, "gameMin": 5 })
                } else if head.starts_with("GET /api/progress") {
                    cur.clone()
                } else if head.starts_with("POST /api/progress") {
                    let inc: Value = serde_json::from_slice(&raw[cut..]).unwrap();
                    let mut a = Mine::from_json(&cur);
                    let b = Mine::from_json(&inc);
                    a.found.extend(b.found);
                    a.notes.extend(b.notes);
                    a.markers.extend(b.markers);
                    cur = json!({ "found": a.found, "notes": a.notes, "markers": markers_to_value(&a.markers), "ok": true });
                    cur.clone()
                } else {
                    json!({ "ok": false, "error": "sin scripts" })
                };
                let _ = s.write_all(format!("HTTP/1.0 200 OK\r\n\r\n{out}").as_bytes());
            }
        });
        at
    }

    fn mk(name: &str, x: f32) -> CustomMarker {
        serde_json::from_value(json!({ "name": name, "x": x, "y": 1.0 })).unwrap()
    }

    #[test]
    fn addresses_as_people_type_them() {
        let a = |t| parse_address(t).map(|a| a.to_string());
        assert_eq!(a(" 192.168.1.5 ").as_deref(), Some("192.168.1.5:8787"));
        assert_eq!(a("http://192.168.1.5:9000/").as_deref(), Some("192.168.1.5:9000"));
        for bad in ["", "hola", "192.168.1", "192.168.1.5:x", "192.168.1.5:0", "https://192.168.1.5"] {
            assert_eq!(a(bad), None, "{bad}");
        }
    }

    #[test]
    fn sync_joins_both_sides_and_never_repeats_markers() {
        let at = fake_pc(json!({ "found": ["a"], "notes": { "a": "pc" }, "markers": markers_to_value(&[mk("Casa", 5.0)]) }));
        let mut me = Mine { found: ["b".to_string()].into(), markers: vec![mk("Casa", 5.0), mk("Bote", 9.0)], ..Default::default() };
        me.notes.insert("b".into(), json!("celu"));
        for _ in 0..3 {
            me = sync(at, &me).unwrap();
            assert_eq!(me.found.len(), 2);
            assert_eq!(me.notes.len(), 2);
            assert_eq!(me.markers.len(), 2, "{:?}", me.markers);
        }
    }

    #[test]
    fn an_answer_that_loses_progress_is_refused() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let _ = s.read(&mut [0u8; 4096]);
                let _ = s.write_all(b"HTTP/1.0 200 OK\r\n\r\n{\"ok\":true,\"found\":[]}");
            }
        });
        assert!(sync(at, &Mine { found: ["b".to_string()].into(), ..Default::default() }).is_err());
    }

    #[test]
    fn live_position_arrives_once_and_stops_when_paused() {
        let at = fake_pc(json!({}));
        let c = LanClient::start(|| {});
        c.set_live(Some(at), true);
        std::thread::sleep(Duration::from_millis(700));
        let ev = c.poll();
        assert_eq!(ev.len(), 1, "a still player must not redraw: {ev:?}");
        assert!(matches!(&ev[0], LanEvent::Pos(p) if p.live && p.x == -10.5 && p.clock == Some((21, 5))));
        c.send_waypoint(at, Some((1.0, 2.0, "x".into())));
        c.test(at);
        std::thread::sleep(Duration::from_millis(400));
        let ev = c.poll();
        assert!(ev.iter().any(|e| matches!(e, LanEvent::Waypoint(false, Err(m)) if m == "sin scripts")));
        assert!(ev.iter().any(|e| matches!(e, LanEvent::Tested(_, Some(true)))));
        c.set_live(Some(at), false);
        std::thread::sleep(Duration::from_millis(400));
        let ev = c.poll();
        assert!(matches!(ev[..], [LanEvent::Link(true)]), "{ev:?}");
        c.set_live(None, false);
        std::thread::sleep(Duration::from_millis(300));
        assert!(c.poll().is_empty());
    }

    #[test]
    fn player_ignores_trembling_and_follows_steps() {
        let mut p = PlayerVisual::default();
        p.push(0.0, 0.0, 0.0, 350.0);
        p.push(0.3, 0.0, 0.0, 351.0);
        assert!(!p.step(0.016));
        p.push(5.0, 0.0, 0.0, 10.0);
        for _ in 0..200 {
            p.step(0.016);
        }
        assert!((p.x - 5.0).abs() < 0.05 && turn(p.heading, 10.0).abs() < 0.5);
        p.push(900.0, 0.0, 0.0, 10.0);
        assert_eq!(p.x, 900.0);
    }
}
