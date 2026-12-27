//! Update that downloads only what changed. Each release publishes `archivos.json`: every file of the
//! portable zip with its SHA-256 and where it sits inside the zip. The app compares it with its own
//! folder, asks for those pieces of the zip, checks them and leaves them ready in `.actualizacion`.
//! A copy of this program then swaps them with the app closed, keeping what it replaces so that a
//! failure at any point can be undone. The user's folder is never read or written.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

pub const APP_EXE: &str = "Leonida Map - Mapa Interactivo.exe";
/// Files of the installed version, one per line: only these may be removed by an update
const OWN_LIST: &str = "datos/archivos.txt";
const APPLY: &str = "--aplicar-actualizacion";
/// The program was opened again after an update by parts that could not be finished
pub const FAILED: &str = "--actualizacion-fallo";
/// Pieces closer than this are asked for together
const GAP: u64 = 32 * 1024;
const GROUP: u64 = 8 * 1024 * 1024;

/// Path, size, SHA-256, where its data starts in the zip, how much it takes there and method (0 or 8)
#[derive(Debug, Clone, Deserialize)]
pub struct Piece(pub String, pub u64, pub String, pub u64, pub u64, pub u16);

#[derive(Debug, Clone, Deserialize)]
pub struct List {
    pub formato: u32,
    pub version: String,
    pub zip: String,
    pub zip_size: u64,
    pub files: Vec<Piece>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Plan {
    version: String,
    files: Vec<String>,
    gone: Vec<String>,
}

fn work(home: &Path) -> PathBuf {
    home.join(".actualizacion")
}

/// Only plain relative paths of the program, never the user's folder nor the portable mark.
fn allowed(rel: &str) -> bool {
    let plain = !rel.is_empty()
        && !rel.contains(['\\', ':'])
        && Path::new(rel).components().all(|c| matches!(c, Component::Normal(_)))
        && !rel.split('/').any(|s| s.is_empty() || s.ends_with(['.', ' ']));
    let top = rel.split('/').next().unwrap_or("");
    plain && (rel == APP_EXE || rel == "LEEME.txt" || (rel.contains('/') && ["datos", "licencias"].contains(&top)))
}

fn matches(p: &Path, f: &Piece) -> bool {
    fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == f.1)
        && fs::read(p).is_ok_and(|b| crate::updater::sha256_bytes_hex(&b).eq_ignore_ascii_case(&f.2))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(8)).timeout_read(Duration::from_secs(60)).build()
}

fn get_list(base: &str, info: &crate::updater::ReleaseFile, version: &str) -> Result<List, String> {
    let url = format!("{base}/archivos.json");
    let resp = agent().get(&url).set("User-Agent", "LeonidaMapNativo/3.0").call().map_err(|e| e.to_string())?;
    let mut body = Vec::new();
    resp.into_reader().take(8 << 20).read_to_end(&mut body).map_err(|e| e.to_string())?;
    if !crate::updater::sha256_bytes_hex(&body).eq_ignore_ascii_case(&info.sha256) {
        return Err("archivos.json no coincide".into());
    }
    let list: List = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    let has = |n: &str| list.files.iter().any(|f| f.0 == n);
    let zip_ok = list.zip.ends_with(".zip") && list.zip.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if list.formato != 1 || list.version != version || !zip_ok || !has(APP_EXE) || !has("datos/pois.json") {
        return Err("archivos.json no sirve para esta versión".into());
    }
    if let Some(f) = list.files.iter().find(|f| !allowed(&f.0)) {
        return Err(format!("ruta no permitida: {}", f.0));
    }
    Ok(list)
}

/// Pieces that are close together, in the order of the zip.
fn groups(mut need: Vec<Piece>) -> Vec<Vec<Piece>> {
    need.sort_by_key(|f| f.3);
    let mut out: Vec<Vec<Piece>> = Vec::new();
    for f in need {
        if let Some(g) = out.last_mut() {
            let (first, last) = (g[0].3, &g[g.len() - 1]);
            if f.3 <= last.3 + last.4 + GAP && f.3 + f.4 - first <= GROUP {
                g.push(f);
                continue;
            }
        }
        out.push(vec![f]);
    }
    out
}

/// Downloads what changed and leaves it ready. An error means the full download has to be used;
/// nothing of the installed app has been touched.
pub fn prepare(base: &str, home: &Path, mut on_progress: impl FnMut(u64, u64)) -> Result<(), String> {
    let own = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_owned()));
    if own.is_none_or(|n| n != APP_EXE) {
        return Err("el programa tiene otro nombre".into());
    }
    prepare_in(base, home, &mut on_progress)
}

fn prepare_in(base: &str, home: &Path, on_progress: &mut dyn FnMut(u64, u64)) -> Result<(), String> {
    let base = base.trim_end_matches('/');
    let man = crate::updater::check_release_manifest(base)?;
    let info = man.parts.ok_or("la versión nueva no trae la lista de archivos")?;
    let list = get_list(base, &info, &man.version)?;
    let need: Vec<Piece> = list.files.iter().filter(|f| !matches(&home.join(&f.0), f)).cloned().collect();
    let gone: Vec<String> = fs::read_to_string(home.join(OWN_LIST))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| l.contains('/') && allowed(l) && !list.files.iter().any(|f| f.0.eq_ignore_ascii_case(l)))
        .map(str::to_owned)
        .collect();
    let groups = groups(need);
    let span = |g: &Vec<Piece>| g[g.len() - 1].3 + g[g.len() - 1].4 - g[0].3;
    let total: u64 = groups.iter().map(span).sum();
    if groups.is_empty() || total > list.zip_size / 2 {
        return Err(format!("conviene la descarga completa ({total} de {} bytes)", list.zip_size));
    }

    let dir = work(home);
    let _ = fs::remove_dir_all(&dir);
    let new = dir.join("nuevo");
    let (agent, url) = (agent(), format!("{base}/{}", list.zip));
    let mut got = 0u64;
    let mut plan = Plan { version: list.version.clone(), files: Vec::new(), gone };
    let mut run = || -> Result<(), String> {
        for g in &groups {
            let (from, len) = (g[0].3, span(g));
            let resp = agent
                .get(&url)
                .set("User-Agent", "LeonidaMapNativo/3.0")
                .set("Range", &format!("bytes={from}-{}", from + len - 1))
                .call()
                .map_err(|e| e.to_string())?;
            if resp.status() != 206 {
                return Err("el servidor no manda pedazos".into());
            }
            let mut r = resp.into_reader().take(len);
            let mut data = Vec::with_capacity(len as usize);
            let mut buf = [0u8; 64 * 1024];
            loop {
                let n = r.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..n]);
                got += n as u64;
                on_progress(got, total);
            }
            if data.len() as u64 != len {
                return Err("la descarga se cortó".into());
            }
            for f in g {
                let raw = &data[(f.3 - from) as usize..][..f.4 as usize];
                let bytes = match f.5 {
                    0 => raw.to_vec(),
                    8 => {
                        let mut v = Vec::new();
                        flate2::read::DeflateDecoder::new(raw).take(f.1 + 1).read_to_end(&mut v).map_err(|e| format!("{}: {e}", f.0))?;
                        v
                    }
                    _ => return Err(format!("{}: compresión desconocida", f.0)),
                };
                if bytes.len() as u64 != f.1 || !crate::updater::sha256_bytes_hex(&bytes).eq_ignore_ascii_case(&f.2) {
                    return Err(format!("{} llegó dañado", f.0));
                }
                write_whole(&new.join(&f.0), &bytes).map_err(|e| format!("{}: {e}", f.0))?;
                plan.files.push(f.0.clone());
            }
        }
        // The program goes last: until then, the installed one can undo everything
        plan.files.sort_by_key(|f| f == APP_EXE);
        write_whole(&dir.join("plan.json"), &serde_json::to_vec(&plan).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    };
    let res = run();
    if res.is_err() {
        let _ = fs::remove_dir_all(&dir);
    }
    res
}

fn write_whole(p: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    let mut f = fs::File::create(p)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// Opens a copy of this program that makes the swap. The app has to close right after this.
pub fn run_apply(home: &Path) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let helper = crate::updater::temp_folder().join(format!("Aplicar-Leonida-Map-{}.exe", std::process::id()));
    fs::create_dir_all(crate::updater::temp_folder()).map_err(|e| e.to_string())?;
    fs::copy(&me, &helper).map_err(|e| e.to_string())?;
    std::process::Command::new(&helper).current_dir(std::env::temp_dir()).arg(APPLY).arg(home).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// First thing the program does: true when it was opened only to make the swap.
pub fn helper_main() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|a| a != APPLY) {
        return false;
    }
    let Some(home) = args.next().map(PathBuf::from) else { return true };
    let exe = home.join(APP_EXE);
    let version = read_plan(&home).map(|p| p.version).unwrap_or_default();
    let res = wait_closed(&exe).and_then(|_| apply(&home));
    if res.is_ok() {
        note_version(&home, &version);
    }
    let mut c = std::process::Command::new(&exe);
    c.current_dir(&home).env_remove("LEONIDA_PRUEBA_ACTUALIZAR");
    if let Err(e) = &res {
        let _ = fs::write(std::env::temp_dir().join("leonida-map-actualizacion-error.txt"), e);
        c.arg(FAILED);
    }
    let _ = c.spawn();
    true
}

/// A program that is running cannot be opened for writing.
fn wait_closed(exe: &Path) -> Result<(), String> {
    for _ in 0..100 {
        if fs::OpenOptions::new().append(true).open(exe).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("la app sigue abierta".into())
}

/// Antivirus and indexers may hold a file for a moment.
fn insist<R>(mut f: impl FnMut() -> std::io::Result<R>) -> std::io::Result<R> {
    for _ in 0..15 {
        if let Ok(r) = f() {
            return Ok(r);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    f()
}

fn read_plan(home: &Path) -> Result<Plan, String> {
    let plan: Plan = serde_json::from_slice(&fs::read(work(home).join("plan.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if plan.files.iter().chain(&plan.gone).all(|f| allowed(f)) { Ok(plan) } else { Err("ruta no permitida".into()) }
}

fn apply(home: &Path) -> Result<(), String> {
    let (dir, plan) = (work(home), read_plan(home)?);
    let (new, old) = (dir.join("nuevo"), dir.join("antes"));
    if let Some(f) = plan.files.iter().find(|f| !new.join(f).is_file()) {
        return Err(format!("falta {f}"));
    }
    let named = |f: &str, e: std::io::Error| format!("{f}: {e}");
    for f in plan.files.iter().chain(&plan.gone).filter(|f| home.join(f).exists()) {
        let to = old.join(f);
        fs::create_dir_all(to.parent().unwrap_or(&old)).map_err(|e| named(f, e))?;
        insist(|| fs::copy(home.join(f), &to)).map_err(|e| named(f, e))?;
    }
    write_whole(&dir.join("aplicando"), b"1").map_err(|e| named("aplicando", e))?;
    let swap = || -> Result<(), String> {
        for f in plan.gone.iter().filter(|f| home.join(f).exists()) {
            insist(|| fs::remove_file(home.join(f))).map_err(|e| named(f, e))?;
        }
        for f in &plan.files {
            let to = home.join(f);
            fs::create_dir_all(to.parent().unwrap_or(home)).map_err(|e| named(f, e))?;
            insist(|| fs::rename(new.join(f), &to)).map_err(|e| named(f, e))?;
        }
        Ok(())
    };
    let res = swap();
    if res.is_err() {
        undo(home, &plan);
    } else {
        finish(home);
    }
    res
}

/// Leaves the folder as it was before the swap.
fn undo(home: &Path, plan: &Plan) {
    let old = work(home).join("antes");
    let mut whole = true;
    for f in plan.files.iter().chain(&plan.gone) {
        let (saved, to) = (old.join(f), home.join(f));
        if !saved.exists() {
            let _ = fs::remove_file(&to); // it did not exist before
        } else if f == APP_EXE && fs::read(&saved).ok() == fs::read(&to).ok() {
            // Not replaced yet, and it may be the one running
        } else {
            whole &= insist(|| fs::copy(&saved, &to)).is_ok();
        }
    }
    if whole {
        finish(home);
    }
}

fn finish(home: &Path) {
    // The mark goes first: without it, the rest is only leftovers
    let _ = insist(|| fs::remove_file(work(home).join("aplicando")));
    let _ = fs::remove_dir_all(work(home));
}

/// At start-up, before reading any data: a swap cut by a power failure is finished or undone.
pub fn recover(home: &Path, version: &str) {
    if !work(home).is_dir() {
        return;
    }
    if work(home).join("aplicando").exists() {
        if let Ok(plan) = read_plan(home) {
            // The program is the last file: if this is already the new one, nothing was left to do
            let done = plan.version == version && plan.files.last().is_some_and(|f| f == APP_EXE) && !work(home).join("nuevo").join(APP_EXE).exists();
            if !done {
                undo(home, &plan);
                return;
            }
        }
    }
    finish(home);
}

/// The version that Windows shows in "Installed apps", when this folder is the installed one.
#[cfg(windows)]
fn note_version(home: &Path, version: &str) {
    use std::os::windows::process::CommandExt;
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\LeonidaMap";
    let reg = |args: &[&str]| std::process::Command::new("reg").args(args).creation_flags(0x0800_0000).output();
    let here = home.to_string_lossy().to_lowercase();
    let ours = reg(&["query", KEY, "/v", "InstallLocation"])
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.split("REG_SZ").nth(1).is_some_and(|v| v.trim().to_lowercase() == here)));
    if ours {
        let _ = reg(&["add", KEY, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", version, "/f"]);
    }
}
#[cfg(not(windows))]
fn note_version(_: &Path, _: &str) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updater::sha256_bytes_hex as sha;
    use std::sync::{Arc, Mutex};

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("leonida_partes_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }
    fn put(home: &Path, f: &str, t: &str) {
        write_whole(&home.join(f), t.as_bytes()).unwrap();
    }
    fn text(home: &Path, f: &str) -> String {
        fs::read_to_string(home.join(f)).unwrap_or_else(|_| "(no está)".into())
    }
    /// An installed app with progress of its own
    fn installed(name: &str) -> PathBuf {
        let h = folder(name);
        put(&h, APP_EXE, "programa viejo");
        put(&h, "datos/pois.json", "lugares viejos");
        put(&h, "datos/fotos/igual.jpg", "foto igual");
        put(&h, "datos/fotos/vieja.jpg", "ya no va");
        put(&h, "datos/fotos/mia.jpg", "la puso el usuario");
        put(&h, OWN_LIST, "datos/pois.json\ndatos/fotos/igual.jpg\ndatos/fotos/vieja.jpg\nusuario/progreso.json\n../afuera.txt\n");
        put(&h, "usuario/progreso.json", "2039 encontrados");
        h
    }

    /// Serves a release. `touch` can spoil what is sent for a range.
    fn release(files: &[(&str, &str)], pad: usize, touch: fn(&mut Vec<u8>)) -> (String, Arc<Mutex<Vec<String>>>, Arc<tiny_http::Server>) {
        let (mut zip, mut rows) = (vec![0u8; 40], Vec::new());
        for (name, body) in files {
            let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(body.as_bytes()).unwrap();
            let z = z.finish().unwrap();
            rows.push(serde_json::json!([name, body.len(), sha(body.as_bytes()), zip.len(), z.len(), 8]));
            zip.extend(z);
        }
        zip.resize(zip.len() + pad, 7);
        let list = serde_json::json!({ "formato": 1, "version": "9.9.9", "zip": "p.zip", "zip_size": zip.len(), "files": rows }).to_string();
        let man = serde_json::json!({ "version": "9.9.9", "partes": { "size": list.len(), "sha256": sha(list.as_bytes()) } }).to_string();
        let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
        let base = format!("http://{}", server.server_addr());
        let (asked, s) = (Arc::new(Mutex::new(Vec::new())), server.clone());
        let log = asked.clone();
        std::thread::spawn(move || {
            for req in s.incoming_requests() {
                let r = match req.url() {
                    "/manifest.json" => tiny_http::Response::from_data(man.clone()),
                    "/archivos.json" => tiny_http::Response::from_data(list.clone()),
                    _ => {
                        let h = req.headers().iter().find(|h| h.field.equiv("Range")).unwrap().value.to_string();
                        let (x, y) = h.strip_prefix("bytes=").unwrap().split_once('-').unwrap();
                        let mut part = zip[x.parse().unwrap()..=y.parse::<usize>().unwrap()].to_vec();
                        touch(&mut part);
                        log.lock().unwrap().push(h);
                        tiny_http::Response::from_data(part).with_status_code(206)
                    }
                };
                let _ = req.respond(r);
            }
        });
        (base, asked, server)
    }
    const NEW: [(&str, &str); 4] =
        [(APP_EXE, "programa nuevo"), ("datos/fotos/igual.jpg", "foto igual"), ("datos/fotos/nueva.jpg", "foto nueva"), ("datos/pois.json", "lugares nuevos")];

    #[test]
    fn downloads_only_what_changed_and_keeps_the_progress() {
        let h = installed("bien");
        let (base, asked, s) = release(&NEW, 4000, |_| {});
        let mut last = (0, 0);
        prepare_in(&base, &h, &mut |a, b| last = (a, b)).unwrap();
        assert!(last.0 == last.1 && last.1 < 200, "{last:?}");
        assert_eq!(asked.lock().unwrap().len(), 1, "pieces that are close go together");
        // Nothing changes until the swap
        assert_eq!(text(&h, "datos/pois.json"), "lugares viejos");
        assert!(!work(&h).join("nuevo/datos/fotos/igual.jpg").exists());
        apply(&h).unwrap();
        assert_eq!(text(&h, APP_EXE), "programa nuevo");
        assert_eq!(text(&h, "datos/pois.json"), "lugares nuevos");
        assert_eq!(text(&h, "datos/fotos/nueva.jpg"), "foto nueva");
        assert_eq!(text(&h, "datos/fotos/vieja.jpg"), "(no está)");
        assert_eq!(text(&h, "datos/fotos/mia.jpg"), "la puso el usuario");
        assert_eq!(text(&h, "usuario/progreso.json"), "2039 encontrados");
        assert!(!work(&h).exists());
        s.unblock();
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn a_bad_download_touches_nothing() {
        for (name, touch) in [("rota", (|b| b[3] ^= 0xff) as fn(&mut Vec<u8>)), ("corta", |b| b.truncate(20))] {
            let h = installed(name);
            let (base, _, s) = release(&NEW, 4000, touch);
            assert!(prepare_in(&base, &h, &mut |_, _| {}).is_err());
            assert!(!work(&h).exists() && text(&h, "datos/pois.json") == "lugares viejos");
            s.unblock();
            let _ = fs::remove_dir_all(&h);
        }
        // Too much to download: the full one is better
        let h = installed("mucho");
        let (base, _, s) = release(&NEW, 0, |_| {});
        assert!(prepare_in(&base, &h, &mut |_, _| {}).unwrap_err().contains("completa"));
        s.unblock();
        let _ = fs::remove_dir_all(&h);
    }

    #[test]
    fn a_swap_that_fails_or_is_cut_is_undone() {
        let same = |h: &Path| {
            assert_eq!(text(h, APP_EXE), "programa viejo");
            assert_eq!(text(h, "datos/pois.json"), "lugares viejos");
            assert_eq!(text(h, "datos/fotos/vieja.jpg"), "ya no va");
            assert_eq!(text(h, "datos/fotos/nueva.jpg"), "(no está)");
            assert_eq!(text(h, "usuario/progreso.json"), "2039 encontrados");
            assert!(!work(h).exists());
        };
        let (base, _, s) = release(&NEW, 4000, |_| {});
        // The program cannot be replaced: it is open
        let h = installed("abierta");
        prepare_in(&base, &h, &mut |_, _| {}).unwrap();
        let open = {
            use std::os::windows::fs::OpenOptionsExt;
            fs::OpenOptions::new().read(true).share_mode(1).open(h.join(APP_EXE)).unwrap()
        };
        assert!(apply(&h).is_err());
        drop(open);
        same(&h);
        let _ = fs::remove_dir_all(&h);
        // The PC was turned off half way
        let h = installed("cortada");
        prepare_in(&base, &h, &mut |_, _| {}).unwrap();
        let plan = read_plan(&h).unwrap();
        for f in plan.files.iter().chain(&plan.gone).filter(|f| h.join(f).exists()) {
            put(&work(&h).join("antes"), f, &text(&h, f));
        }
        put(&work(&h), "aplicando", "1");
        fs::remove_file(h.join("datos/fotos/vieja.jpg")).unwrap();
        for f in plan.files.iter().filter(|f| *f != APP_EXE) {
            fs::rename(work(&h).join("nuevo").join(f), h.join(f)).unwrap();
        }
        recover(&h, "3.0.3");
        same(&h);
        let _ = fs::remove_dir_all(&h);
        s.unblock();
    }

    #[test]
    fn only_paths_of_the_program() {
        for ok in [APP_EXE, "LEEME.txt", "datos/pois.json", "datos/fotos/a b.jpg", "licencias/x.txt"] {
            assert!(allowed(ok), "{ok}");
        }
        for bad in ["portable.txt", "usuario/progreso.json", "../x", "datos/../usuario/progreso.json", "/datos/x", "C:/x", "datos\\..\\x", "datos", "datos/", "datos/x:y", "datos/.. /x", ""] {
            assert!(!allowed(bad), "{bad}");
        }
    }
}
