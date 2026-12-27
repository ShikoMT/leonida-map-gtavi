// Instalador de Leonida Map - Mapa Interactivo.
// El mismo .exe hace de instalador (con la app empaquetada al final del archivo)
// y de desinstalador (copia sin el paquete, en la carpeta instalada).
// Sin el paquete y con otro nombre es el "puente": baja el instalador completo de la
// última versión y sigue igual. Es lo que recibe el botón de actualizar de la 2.x,
// que solo sabe cambiar un .exe chico por otro.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::Emitter;

const MAGIC: &[u8; 8] = b"LMPAYLD1";
const APP_EXE: &str = "Leonida Map - Mapa Interactivo.exe";
const APP_NAME: &str = "Leonida Map - Mapa Interactivo";
const SHORT_NAME: &str = "Leonida Map";
const UNINST_EXE: &str = "Desinstalar Leonida Map.exe";
const UNINST_LIST: &str = "desinstalar.json";
const REG_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\LeonidaMap";
const OLD_INNO_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{8E4C7A91-3D2B-4F62-9A15-6C0E4D2F8B1A}_is1";
const HOMEPAGE: &str = "https://github.com/ShikoMT/leonida-map-gtavi";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------- modo de arranque
struct Mode {
    uninstall: bool,
    /// Actualizar en su lugar la carpeta `dir`; el programa se abría con el nombre `run_as`
    update: bool,
    run_as: Option<String>,
    dir: Option<PathBuf>,
    temp_copy: Option<PathBuf>,
}
static MODE: OnceLock<Mode> = OnceLock::new();

fn arg_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

// ---------------------------------------------------------------- paquete al final del .exe
struct Payload {
    offset: u64,
    len: u64,
}

/// Instalador completo que bajó el puente (si no, el paquete está en este mismo .exe).
static DOWNLOADED: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Versión que dice el manifiesto de lo que se bajó.
static DOWNLOADED_VERSION: Mutex<Option<String>> = Mutex::new(None);

fn payload_file() -> io::Result<PathBuf> {
    match DOWNLOADED.lock().unwrap().clone() {
        Some(p) => Ok(p),
        None => std::env::current_exe(),
    }
}

fn find_payload() -> io::Result<Option<Payload>> {
    find_payload_in(&payload_file()?)
}

fn find_payload_in(file: &Path) -> io::Result<Option<Payload>> {
    let mut f = File::open(file)?;
    let size = f.metadata()?.len();
    if size < 16 {
        return Ok(None);
    }
    f.seek(SeekFrom::Start(size - 16))?;
    let mut tail = [0u8; 16];
    f.read_exact(&mut tail)?;
    if &tail[8..16] != MAGIC {
        return Ok(None);
    }
    let len = u64::from_le_bytes(tail[0..8].try_into().unwrap());
    if len + 16 > size {
        return Ok(None);
    }
    Ok(Some(Payload { offset: size - 16 - len, len }))
}

/// Ventana de lectura sobre una parte del archivo (el .zip pegado al final del .exe).
struct Section {
    f: File,
    start: u64,
    len: u64,
    pos: u64,
}
impl Section {
    fn open(p: &Payload) -> io::Result<Self> {
        let mut f = File::open(payload_file()?)?;
        f.seek(SeekFrom::Start(p.offset))?;
        Ok(Section { f, start: p.offset, len: p.len, pos: 0 })
    }
}
impl Read for Section {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.len.saturating_sub(self.pos) as usize;
        if left == 0 {
            return Ok(0);
        }
        let n = buf.len().min(left);
        let r = self.f.read(&mut buf[..n])?;
        self.pos += r as u64;
        Ok(r)
    }
}
impl Seek for Section {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => n as i64,
            SeekFrom::End(n) => self.len as i64 + n,
            SeekFrom::Current(n) => self.pos as i64 + n,
        };
        if target < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "seek negativo"));
        }
        self.pos = target as u64;
        self.f.seek(SeekFrom::Start(self.start + self.pos))?;
        Ok(self.pos)
    }
}

fn open_archive() -> Result<zip::ZipArchive<Section>, String> {
    let p = find_payload()
        .map_err(|e| e.to_string())?
        .ok_or("este instalador no tiene los archivos de la app adentro")?;
    zip::ZipArchive::new(Section::open(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- puente: bajar el instalador completo
const RELEASE_URL: &str = "https://github.com/ShikoMT/leonida-map-gtavi/releases/latest/download";
/// Mientras haya que bajar, la descarga ocupa el 70 % de la barra y copiar el resto.
static BRIDGE: AtomicBool = AtomicBool::new(false);
static CURL: Mutex<Option<std::process::Child>> = Mutex::new(None);

fn release_url() -> String {
    // Solo para probar contra un servidor en la misma PC
    std::env::var("LEONIDA_PRUEBA_URL")
        .ok()
        .filter(|u| u.starts_with("http://127.0.0.1:"))
        .unwrap_or_else(|| RELEASE_URL.to_string())
}

fn stop_curl() {
    if let Some(mut c) = CURL.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// curl.exe viene con Windows. Sin límite de tiempo total: corta solo si pasa un minuto sin recibir casi nada.
fn curl(url: &str, out: &Path, resume: bool, mut tick: impl FnMut(u64)) -> Result<(), String> {
    let mut c = Command::new("curl.exe");
    c.args(["-sSLf", "--connect-timeout", "15", "--speed-limit", "500", "--speed-time", "60"]);
    if resume {
        c.args(["-C", "-"]);
    }
    c.arg("-o").arg(out).arg(url).creation_flags(NO_WINDOW);
    let child = c.spawn().map_err(|e| format!("no se pudo iniciar la descarga: {e}"))?;
    *CURL.lock().unwrap() = Some(child);
    loop {
        std::thread::sleep(Duration::from_millis(120));
        tick(fs::metadata(out).map(|m| m.len()).unwrap_or(0));
        let mut g = CURL.lock().unwrap();
        let Some(ch) = g.as_mut() else { return Err("se canceló la descarga".into()) };
        if let Some(st) = ch.try_wait().map_err(|e| e.to_string())? {
            *g = None;
            return if st.success() {
                Ok(())
            } else {
                Err(format!("no se pudo descargar, revisá tu conexión a internet (código {})", st.code().unwrap_or(-1)))
            };
        }
    }
}

fn sha256_file(p: &Path) -> io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    io::copy(&mut File::open(p)?, &mut h)?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Si este .exe no trae el paquete, baja el instalador completo y comprueba que llegó sano.
fn ensure_payload(app: Option<&tauri::AppHandle>) -> Result<(), String> {
    if find_payload().map_err(|e| e.to_string())?.is_some() {
        return Ok(());
    }
    BRIDGE.store(true, Ordering::Relaxed);
    emit(app, 0.0, "", "down");
    let base = release_url();
    let tmp = std::env::temp_dir().join("leonida-map-descarga");
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let man_path = tmp.join("manifest.json");
    curl(&format!("{base}/manifest.json"), &man_path, false, |_| {})?;
    let man: serde_json::Value = serde_json::from_slice(&fs::read(&man_path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("la lista de la versión nueva no se entiende: {e}"))?;
    let inst = &man["windows_installer"];
    let (size, sha) = match (inst["size"].as_u64(), inst["sha256"].as_str()) {
        (Some(s), Some(h)) if s > 0 && h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()) => (s, h.to_lowercase()),
        _ => return Err("la versión nueva todavía no tiene el instalador".into()),
    };
    // Con la huella en el nombre, un corte se retoma sin mezclar versiones
    let file = tmp.join(format!("instalador-{}.bin", &sha[..12]));
    let url = format!("{base}/LeonidaMap-Setup.exe");
    let mb = |b: u64| format!("{:.0}", b as f64 / 1_048_576.0);
    let mut last = String::new();
    for attempt in 0..4 {
        let have = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        if have != size {
            if have > size {
                let _ = fs::remove_file(&file);
            }
            if attempt > 0 {
                std::thread::sleep(Duration::from_secs(2));
            }
            let r = curl(&url, &file, true, |n| {
                emit(app, n.min(size) as f64 * 100.0 / size as f64, &format!("{} / {} MB", mb(n.min(size)), mb(size)), "down")
            });
            if let Err(e) = r {
                last = e;
                continue;
            }
        }
        if fs::metadata(&file).map(|m| m.len()).unwrap_or(0) == size
            && sha256_file(&file).map_err(|e| e.to_string())? == sha
            && find_payload_in(&file).map_err(|e| e.to_string())?.is_some()
        {
            *DOWNLOADED_VERSION.lock().unwrap() = man["version"].as_str().map(str::to_string);
            *DOWNLOADED.lock().unwrap() = Some(file);
            return Ok(());
        }
        let _ = fs::remove_file(&file);
        last = "el archivo descargado llegó dañado".into();
    }
    Err(last)
}

fn forget_download() {
    if DOWNLOADED.lock().unwrap().take().is_some() {
        let _ = fs::remove_dir_all(std::env::temp_dir().join("leonida-map-descarga"));
    }
}

// ---------------------------------------------------------------- utilidades de Windows
fn is_win11() -> bool {
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .and_then(|k| k.get_value::<String, _>("CurrentBuildNumber"))
        .ok()
        .and_then(|b| b.parse::<u32>().ok())
        .map(|b| b >= 22000)
        .unwrap_or(false)
}

fn default_dir() -> PathBuf {
    // Si ya está instalado, proponer la misma carpeta
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for key in [REG_KEY, OLD_INNO_KEY] {
        if let Ok(k) = hkcu.open_subkey(key) {
            if let Ok(loc) = k.get_value::<String, _>("InstallLocation") {
                let loc = loc.trim_end_matches('\\').to_string();
                if !loc.is_empty() {
                    return PathBuf::from(loc);
                }
            }
        }
    }
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from(r"C:\Leonida Map"))
        .join("Programs")
        .join(SHORT_NAME)
}

/// Siempre se instala dentro de una carpeta propia "Leonida Map",
/// así desinstalar nunca puede borrar otras cosas.
fn ensure_own_folder(p: PathBuf) -> PathBuf {
    let ends_ok = p
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case(SHORT_NAME))
        .unwrap_or(false);
    if ends_ok { p } else { p.join(SHORT_NAME) }
}

fn start_menu_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join(r"Microsoft\Windows\Start Menu\Programs").join(SHORT_NAME))
}

/// Cierra la app de la carpeta `dir` (con el nombre de siempre o el que le puso el usuario), no otras copias.
fn kill_app(dir: &Path) {
    let run_as = MODE.get().and_then(|m| m.run_as.clone()).unwrap_or_else(|| APP_EXE.to_string());
    let full = |n: &str| ps_quote(&dir.join(n).to_string_lossy());
    let script = format!(
        "Get-Process | Where-Object {{ $_.Path -eq {} -or $_.Path -eq {} }} | Stop-Process -Force",
        full(APP_EXE),
        full(&run_as)
    );
    let _ = powershell(&script);
}

fn powershell(script: &str) -> io::Result<std::process::ExitStatus> {
    // -EncodedCommand evita cualquier problema de comillas en las rutas
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    use base64::Engine;
    let enc = base64::engine::general_purpose::STANDARD.encode(utf16);
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &enc])
        .creation_flags(NO_WINDOW)
        .status()
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn create_shortcut(lnk: &Path, target: &Path, workdir: &Path, desc: &str) -> Result<(), String> {
    if let Some(parent) = lnk.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut({lnk});$s.TargetPath={t};$s.WorkingDirectory={w};$s.IconLocation={i};$s.Description={d};$s.Save()",
        lnk = ps_quote(&lnk.to_string_lossy()),
        t = ps_quote(&target.to_string_lossy()),
        w = ps_quote(&workdir.to_string_lossy()),
        i = ps_quote(&format!("{},0", target.to_string_lossy())),
        d = ps_quote(desc),
    );
    let st = powershell(&script).map_err(|e| e.to_string())?;
    if st.success() { Ok(()) } else { Err(format!("no se pudo crear el acceso directo {}", lnk.display())) }
}

#[derive(Serialize, serde::Deserialize, Default)]
struct InstallList {
    files: Vec<String>,
    shortcuts: Vec<String>,
    start_menu_dir: Option<String>,
}

#[derive(Clone, Serialize)]
struct Progress {
    pct: f64,
    file: String,
    step: String,
}

fn emit(app: Option<&tauri::AppHandle>, pct: f64, file: &str, step: &str) {
    let pct = match (BRIDGE.load(Ordering::Relaxed), step) {
        (true, "down") => pct * 0.7,
        (true, _) => 70.0 + pct * 0.3,
        _ => pct,
    };
    if let Some(app) = app {
        let _ = app.emit("progreso", Progress { pct, file: file.to_string(), step: step.to_string() });
    }
}

// ---------------------------------------------------------------- comandos para la ventana
#[derive(Serialize)]
struct Info {
    mode: String,
    dir: String,
    version: String,
    size_mb: u64,
    mica: bool,
}

#[tauri::command]
fn info() -> Info {
    let m = MODE.get().unwrap();
    let size = if m.uninstall {
        0
    } else {
        open_archive()
            .map(|mut a| (0..a.len()).filter_map(|i| a.by_index(i).ok().map(|f| f.size())).sum::<u64>())
            .unwrap_or(0)
    };
    let dir = m.dir.clone().unwrap_or_else(default_dir);
    Info {
        mode: if m.uninstall { "uninstall" } else if m.update { "update" } else { "install" }.into(),
        dir: dir.to_string_lossy().into(),
        version: VERSION.into(),
        size_mb: (size as f64 / 1_048_576.0).ceil() as u64,
        mica: is_win11(),
    }
}

#[tauri::command]
async fn pick_dir(current: String) -> Option<String> {
    let start = PathBuf::from(&current);
    let start = start.parent().map(Path::to_path_buf).unwrap_or(start);
    rfd::FileDialog::new()
        .set_directory(start)
        .pick_folder()
        .map(|p| ensure_own_folder(p).to_string_lossy().into())
}

#[tauri::command]
async fn install(app: tauri::AppHandle, dir: String, desktop: bool, start_menu: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || do_install(Some(&app), PathBuf::from(dir), desktop, start_menu))
        .await
        .map_err(|e| e.to_string())?
}

/// Actualiza la carpeta donde ya está la app, con los accesos directos que tenga.
#[tauri::command]
async fn update(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || do_update(Some(&app)))
        .await
        .map_err(|e| e.to_string())?
}

fn do_update(app: Option<&tauri::AppHandle>) -> Result<(), String> {
    let m = MODE.get().unwrap();
    let dir = m.dir.clone().ok_or("falta la carpeta de la app")?;
    let own_name = ensure_own_folder(dir.clone()) == dir;
    let by_inno = dir.join("unins000.exe").exists();
    if own_name && (dir.join(UNINST_LIST).exists() || by_inno) {
        // El instalador más viejo no dejó lista: se rehacen los accesos que existan
        let no_list = !dir.join(UNINST_LIST).exists();
        let desk = no_list && dirs::desktop_dir().is_some_and(|d| d.join(format!("{SHORT_NAME}.lnk")).exists());
        let menu = no_list && start_menu_dir().is_some_and(|d| d.exists());
        do_install(app, dir.clone(), desk, menu)?;
    } else {
        // Una carpeta suelta, sin instalar: solo se cambian los archivos
        ensure_payload(app)?;
        copy_files(app, &dir)?;
        emit(app, 100.0, "", "links");
    }
    // Quien le había cambiado el nombre al .exe lo sigue abriendo igual
    if let Some(name) = m.run_as.as_deref().filter(|n| !n.eq_ignore_ascii_case(APP_EXE)) {
        fs::copy(dir.join(APP_EXE), dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
    }
    forget_download();
    Ok(())
}

/// Copia los archivos del paquete en `dir`. Devuelve la lista y cuánto ocupan.
fn copy_files(app: Option<&tauri::AppHandle>, dir: &Path) -> Result<(Vec<String>, u64), String> {
    let mut archive = open_archive()?;
    let total: u64 = (0..archive.len()).filter_map(|i| archive.by_index(i).ok().map(|f| f.size())).sum::<u64>().max(1);
    let mut done: u64 = 0;
    let mut files = Vec::new();
    let mut last = Instant::now() - Duration::from_secs(1);
    let mut buf = vec![0u8; 256 * 1024];
    // El programa va último: si algo corta la copia, se puede volver a intentar
    let mut order: Vec<usize> = (0..archive.len()).collect();
    order.sort_by_key(|&i| archive.name_for_index(i) == Some(APP_EXE));

    for i in order {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let rel = match entry.enclosed_name() {
            Some(p) => p,
            None => continue, // ruta insegura: se ignora
        };
        let out = dir.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let shown = rel.to_string_lossy().to_string();
        if shown == APP_EXE {
            kill_app(dir); // por si lo abrieron mientras se copiaba
            std::thread::sleep(Duration::from_millis(300));
        }
        let mut f = File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        loop {
            let n = entry.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            f.write_all(&buf[..n]).map_err(|e| format!("{}: {e}", out.display()))?;
            done += n as u64;
            if last.elapsed() > Duration::from_millis(60) {
                emit(app, done as f64 * 96.0 / total as f64, &shown, "copy");
                last = Instant::now();
            }
        }
        files.push(shown);
    }
    Ok((files, total))
}

fn do_install(app: Option<&tauri::AppHandle>, dir: PathBuf, desktop: bool, start_menu: bool) -> Result<(), String> {
    let dir = ensure_own_folder(dir);
    ensure_payload(app)?;
    emit(app, 0.0, "", "prep");
    kill_app(&dir);
    std::thread::sleep(Duration::from_millis(300));
    fs::create_dir_all(&dir).map_err(|e| format!("no se pudo crear la carpeta: {e}"))?;
    let had_app = dir.join(APP_EXE).exists();
    let before: InstallList = fs::read(dir.join(UNINST_LIST))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();

    let (files, total) = copy_files(app, &dir)?;
    let mut list = InstallList { files, ..Default::default() };

    // Al actualizar: lo que la versión anterior instaló y esta ya no usa
    let same = |a: &str, b: &str| a.replace('/', "\\").eq_ignore_ascii_case(&b.replace('/', "\\"));
    for old in before.files.iter().filter(|o| !list.files.iter().any(|n| same(n, o))) {
        let rel = Path::new(old);
        if rel.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
            let _ = fs::remove_file(dir.join(rel));
        }
    }
    if had_app && !list.files.iter().any(|f| f.starts_with("data\\") || f.starts_with("data/")) {
        let _ = fs::remove_dir_all(dir.join("data")); // el mapa de la 2.x (acá se llama "datos")
    }

    // Desinstalador: el mismo .exe sin el paquete de archivos
    emit(app, 97.0, "", "links");
    let payload = find_payload().map_err(|e| e.to_string())?.ok_or("paquete no encontrado")?;
    let mut me = File::open(payload_file().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut stub = vec![0u8; payload.offset as usize];
    me.read_exact(&mut stub).map_err(|e| e.to_string())?;
    fs::write(dir.join(UNINST_EXE), &stub).map_err(|e| e.to_string())?;

    // Accesos directos
    let exe = dir.join(APP_EXE);
    let desc = "Mapa interactivo 3D de GTA VI (Leonida)";
    if desktop {
        if let Some(d) = dirs::desktop_dir() {
            let lnk = d.join(format!("{SHORT_NAME}.lnk"));
            create_shortcut(&lnk, &exe, &dir, desc)?;
            list.shortcuts.push(lnk.to_string_lossy().into());
        }
    }
    if start_menu {
        if let Some(sm) = start_menu_dir() {
            create_shortcut(&sm.join(format!("{APP_NAME}.lnk")), &exe, &dir, desc)?;
            create_shortcut(&sm.join(format!("Desinstalar {SHORT_NAME}.lnk")), &dir.join(UNINST_EXE), &dir, "Desinstalar Leonida Map")?;
            list.start_menu_dir = Some(sm.to_string_lossy().into());
        }
    }
    // Los accesos de una instalación anterior siguen siendo de la app
    for s in before.shortcuts {
        if !list.shortcuts.contains(&s) && Path::new(&s).exists() {
            list.shortcuts.push(s);
        }
    }
    list.start_menu_dir = list.start_menu_dir.or(before.start_menu_dir);
    fs::write(dir.join(UNINST_LIST), serde_json::to_vec_pretty(&list).unwrap()).map_err(|e| e.to_string())?;

    // Entrada en "Aplicaciones instaladas" de Windows
    {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (k, _) = hkcu.create_subkey(REG_KEY).map_err(|e| e.to_string())?;
        let d = dir.to_string_lossy().to_string();
        let _ = k.set_value("DisplayName", &APP_NAME.to_string());
        let _ = k.set_value("DisplayVersion", &DOWNLOADED_VERSION.lock().unwrap().clone().unwrap_or_else(|| VERSION.to_string()));
        let _ = k.set_value("Publisher", &"ShikoMT".to_string());
        let _ = k.set_value("DisplayIcon", &format!("{}\\{},0", d, APP_EXE));
        let _ = k.set_value("InstallLocation", &d);
        let _ = k.set_value("UninstallString", &format!("\"{}\\{}\"", d, UNINST_EXE));
        let _ = k.set_value("URLInfoAbout", &HOMEPAGE.to_string());
        let _ = k.set_value("EstimatedSize", &((total / 1024) as u32));
        let _ = k.set_value("NoModify", &1u32);
        let _ = k.set_value("NoRepair", &1u32);
        // Si estaba instalado con el instalador viejo (Inno Setup), se reemplaza su entrada
        let same_dir = hkcu
            .open_subkey(OLD_INNO_KEY)
            .and_then(|k| k.get_value::<String, _>("InstallLocation"))
            .map(|l| PathBuf::from(l.trim_end_matches('\\')) == dir)
            .unwrap_or(false);
        if same_dir {
            let _ = hkcu.delete_subkey_all(OLD_INNO_KEY);
            for f in ["unins000.exe", "unins000.dat"] {
                let _ = fs::remove_file(dir.join(f));
            }
        }
    }
    emit(app, 100.0, "", "links");
    forget_download();
    Ok(())
}

#[tauri::command]
async fn uninstall(app: tauri::AppHandle, dir: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || do_uninstall(Some(&app), PathBuf::from(dir)))
        .await
        .map_err(|e| e.to_string())?
}

fn do_uninstall(app: Option<&tauri::AppHandle>, dir: PathBuf) -> Result<(), String> {
    // Seguridad: solo se borra una carpeta "Leonida Map" que tenga la app instalada
    let is_ours = dir
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case(SHORT_NAME))
        .unwrap_or(false)
        && dir.join(APP_EXE).exists();
    if !is_ours {
        return Err(format!("{} no parece una instalación de Leonida Map", dir.display()));
    }
    emit(app, 0.0, "", "prep");
    kill_app(&dir);
    std::thread::sleep(Duration::from_millis(300));

    let saved: Option<InstallList> = fs::read(dir.join(UNINST_LIST))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    // Sin lista (instalador viejo) se buscan los accesos en los lugares de siempre
    let no_list = saved.is_none();
    let list = saved.unwrap_or_default();
    let n = list.files.len().max(1) as f64;
    for (i, f) in list.files.iter().enumerate() {
        let _ = fs::remove_file(dir.join(f));
        if i % 25 == 0 {
            emit(app, i as f64 * 80.0 / n, f, "remove");
        }
    }
    // La carpeta data puede tener archivos que bajó después el actualizador
    emit(app, 85.0, "data", "remove");
    for d in ["data", "datos", "licencias"] {
        let _ = fs::remove_dir_all(dir.join(d));
    }
    let _ = fs::remove_file(dir.join(APP_EXE));

    for s in &list.shortcuts {
        let _ = fs::remove_file(s);
    }
    if let Some(sm) = list.start_menu_dir.map(PathBuf::from).or_else(|| if no_list { start_menu_dir() } else { None }) {
        let _ = fs::remove_dir_all(sm);
    }
    // Acceso directo del instalador viejo en el Escritorio
    if let Some(d) = dirs::desktop_dir() {
        let old = d.join(format!("{SHORT_NAME}.lnk"));
        if no_list {
            let _ = fs::remove_file(old);
        }
    }
    {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(REG_KEY);
        let old_here = hkcu
            .open_subkey(OLD_INNO_KEY)
            .and_then(|k| k.get_value::<String, _>("InstallLocation"))
            .map(|l| PathBuf::from(l.trim_end_matches('\\')) == dir)
            .unwrap_or(false);
        if old_here {
            let _ = hkcu.delete_subkey_all(OLD_INNO_KEY);
        }
    }
    let _ = fs::remove_file(dir.join(UNINST_LIST));
    let _ = fs::remove_file(dir.join(UNINST_EXE));
    for f in ["unins000.exe", "unins000.dat", "LEEME.txt"] {
        let _ = fs::remove_file(dir.join(f));
    }
    let _ = fs::remove_dir(&dir); // solo si quedó vacía
    emit(app, 100.0, "", "done");
    Ok(())
}

#[tauri::command]
fn launch(dir: String) {
    let d = PathBuf::from(dir);
    let _ = Command::new(d.join(APP_EXE)).current_dir(&d).spawn();
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

// ---------------------------------------------------------------- arranque
/// Borra la copia temporal del desinstalador unos segundos después de cerrar.
fn delete_temp_copy() {
    if let Some(tmp) = MODE.get().and_then(|m| m.temp_copy.clone()) {
        let _ = Command::new("cmd")
            .args(["/C", "ping 127.0.0.1 -n 3 > nul & del /f /q"])
            .arg(&tmp)
            .creation_flags(NO_WINDOW)
            .spawn();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let exe = std::env::current_exe().unwrap_or_default();
    let named_uninstaller = exe
        .file_name()
        .map(|n| n.to_string_lossy().eq_ignore_ascii_case(UNINST_EXE))
        .unwrap_or(false);

    // El desinstalador no se puede borrar a sí mismo mientras corre:
    // se copia a la carpeta temporal y sigue desde ahí.
    if named_uninstaller && !args.iter().any(|a| a == "--from-temp") {
        let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        let tmp = std::env::temp_dir().join("leonida-map-desinstalar.exe");
        if fs::copy(&exe, &tmp).is_ok() {
            let mut c = Command::new(&tmp);
            c.args(["--uninstall", "--from-temp", "--dir"]).arg(&dir);
            if args.iter().any(|a| a == "--silent") {
                c.arg("--silent");
            }
            let _ = c.spawn();
            return;
        }
    }

    let is_uninstall = named_uninstaller || args.iter().any(|a| a == "--uninstall");
    // El puente no puede reemplazar su propio .exe: también sigue desde la carpeta temporal.
    let from_temp = args.iter().any(|a| a == "--from-temp");
    let is_bridge = !is_uninstall && matches!(find_payload(), Ok(None));
    if is_bridge && !from_temp {
        let home = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        let has_app = [r"data\manifest.json", r"datos\manifest.json", UNINST_LIST, "unins000.exe"].iter().any(|f| home.join(f).exists());
        let tmp = std::env::temp_dir().join(format!("leonida-map-actualizar-{}.exe", std::process::id()));
        if fs::copy(&exe, &tmp).is_ok() {
            let mut c = Command::new(&tmp);
            c.current_dir(std::env::temp_dir()).args(&args[1..]).arg("--from-temp");
            if has_app {
                c.args(["--update", "--dir"]).arg(&home);
                if let Some(n) = exe.file_name() {
                    c.arg("--run-as").arg(n);
                }
            }
            if c.spawn().is_ok() {
                return;
            }
            let _ = fs::remove_file(&tmp);
        }
    }
    let dir = arg_value(&args, "--dir").map(PathBuf::from).or_else(|| {
        if is_uninstall { exe.parent().map(Path::to_path_buf) } else { None }
    });
    let update_mode = args.iter().any(|a| a == "--update") && dir.is_some();
    let temp_copy = if from_temp { Some(exe.clone()) } else { None };
    let _ = MODE.set(Mode { uninstall: is_uninstall, update: update_mode, run_as: arg_value(&args, "--run-as"), dir: dir.clone(), temp_copy });

    // Modo silencioso (sin ventana), útil para pruebas o instalaciones automáticas:
    //   instalador.exe --silent [--dir <carpeta>] [--no-shortcuts]
    //   instalador.exe --silent --uninstall --dir <carpeta>
    if args.iter().any(|a| a == "--silent") {
        let target = dir.unwrap_or_else(default_dir);
        let shortcuts = !args.iter().any(|a| a == "--no-shortcuts");
        let r = if is_uninstall { do_uninstall(None, target) } else if update_mode { do_update(None) } else { do_install(None, target, shortcuts, shortcuts) };
        delete_temp_copy();
        if let Err(e) = r {
            let _ = fs::write(std::env::temp_dir().join("leonida-map-instalador-error.txt"), e);
            std::process::exit(1);
        }
        std::process::exit(0);
    }

    let app = tauri::Builder::default()
        .setup(|app| {
            use tauri::Manager;
            if let Some(w) = app.get_webview_window("main") {
                if is_win11() {
                    use tauri::window::{Effect, EffectState, EffectsBuilder};
                    let _ = w.set_effects(EffectsBuilder::new().effect(Effect::Mica).state(EffectState::Active).build());
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![info, pick_dir, install, update, uninstall, launch, quit])
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar el instalador");

    app.run(|_, event| {
        if let tauri::RunEvent::Exit = event {
            stop_curl();
            delete_temp_copy();
        }
    });
}
