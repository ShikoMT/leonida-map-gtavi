#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod blur;
mod camera;
mod cursor;
mod chains;
mod flicker;
mod i18n;
mod icons;
mod live;
mod manifest;
mod menu;
mod metrics;
mod mods;
mod pacing;
mod partes;
mod photos;
mod pois;
mod progress;
mod renderer;
mod route;
mod trophies;
mod ui;
mod updater;
mod user_data;
mod wifi_host;
mod win_native;
mod world_data;

use camera::{Camera, desired_auto_pitch};
use chains::ChainIndex;
use glam::Vec2;
use i18n::{I18n, Lang};
use icons::{IconAtlas, PinShape};
use manifest::{Manifest, ParsedChunk, start_background_loader};
use menu::FilterState;
use metrics::{BENCH_DURATION_SECS, MedicionReport, benchmark_pose, logical_cpus, process_cpu_secs};
use pacing::{FpsLimit, FpsMeter};
use photos::PhotoCache;
use pois::PoiDatabase;
use progress::{UserProgress, build_alias_map, resolve_found_with_aliases};
use renderer::{PoiInstance, Renderer};
use std::collections::HashSet;
use world_data::{CountyData, LayerVisibility, MapLabel, StreetIndex, load_labels};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use ui::UiState;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorIcon, ResizeDirection, Window, WindowId};

#[derive(Debug, Clone)]
enum AppEvent {
    ChunkReady,
    PhotoReady,
    LiveUpdate,
    HostProgressSynced,
    /// Teléfono conectado al Host Wi-Fi (su nombre, o vacío), o `None` si se fue
    HostPhone(Option<String>),
    /// El `bool` dice si la pidio el usuario (la del arranque no muestra avisos).
    UpdateCheckDone(Result<updater::ReleaseManifest, String>, bool),
    /// El actualizador ya se bajó y se comprobó (o por qué no se pudo)
    /// The full updater to open, or nothing when what changed is already in the folder
    UpdaterReady(Result<Option<PathBuf>, String>),
    UpdateGot(u64, u64),
    GlobalHotkeyToggle,
    IdleProbeFinish,
}

fn phone_events(proxy: &winit::event_loop::EventLoopProxy<AppEvent>) -> Arc<dyn Fn(Option<String>) + Send + Sync> {
    let proxy = proxy.clone();
    Arc::new(move |p| {
        let _ = proxy.send_event(AppEvent::HostPhone(p));
    })
}

struct CliOptions {
    bench_mode: bool,
    bench_output: Option<PathBuf>,
    idle_probe: bool,
    capture_path: Option<PathBuf>,
    day_override: Option<f32>,
    preset_3d_city: bool,
    preset_dist: Option<f32>,
    all_pois: bool,
    select_query: Option<String>,
    center_selected: bool,
    enable_rows: Vec<String>,
    preset_county: Option<String>,
    hover_county: Option<String>,
    hide_ui: bool,
    game_dir: Option<PathBuf>,
    user_dir: Option<PathBuf>,
    positions_path: Option<PathBuf>,
    win_width: u32,
    win_height: u32,
    open_mysteries: bool,
    /// `--gta [condados|mapa|informe|progreso] [grupo]`
    gta: Option<(bool, ui::gta::GtaTab, Option<usize>)>,
    gta_row: Option<String>,
    gta_trophies: bool,
    gta_folded: bool,
    /// `--tarjeta-trofeo ps5|xbox|steam|juego [segundo]`: para capturas
    trophy_card: Option<(String, Option<f32>)>,
    /// Giro fijo de la carta y si se muestra ampliada (capturas de prueba)
    card_yaw: Option<f32>,
    card_big: bool,
    pick_center: bool,
    pick_wp: bool,
    open_game_dock: bool,
    open_marker: bool,
    open_settings_tab: Option<ui::SettingsTab>,
    open_langs: bool,
    open_news: bool,
    /// `--simular-actualizacion datos|exe|ambos|nada`: para capturas
    fake_update: Option<(bool, bool)>,
    /// `--simular-host`: muestra el aviso del servidor sin prenderlo
    fake_host: bool,
    open_help_tab: Option<ui::HelpTab>,
    open_mod_tab: Option<ui::ModTab>,
    open_play_setup: bool,
    lang_override: Option<Lang>,
    initial_search: Option<String>,
    clean_profile: bool,
    import_progress: Option<Option<PathBuf>>,
    flicker_probe: bool,
    flicker_phase: String,
    flicker_captures: Option<PathBuf>,
    disable_flicker_fix: bool,
    simulate_live: bool,
    /// `--minimapa x,y,rumbo`: ventana flotante con el jugador quieto ahí (capturas)
    mini_at: Option<[f32; 3]>,
    /// `--destino x,y`
    dest_at: Option<[f32; 2]>,
    intro_ms: Option<f32>,
}

impl CliOptions {
    fn parse() -> Self {
        let mut bench_mode = false;
        let mut bench_output = None;
        let mut idle_probe = false;
        let mut capture_path = None;
        let mut day_override = None;
        let mut preset_3d_city = false;
        let mut preset_dist = None;
        let mut all_pois = false;
        let mut select_query = None;
        let mut center_selected = false;
        let mut enable_rows = Vec::new();
        let mut preset_county = None;
        let mut hover_county = None;
        let mut hide_ui = false;
        let mut game_dir = None;
        let mut user_dir = None;
        let mut positions_path = None;
        let mut win_width = 1600u32;
        let mut win_height = 900u32;
        let mut open_mysteries = false;
        let mut gta = None;
        let (mut gta_row, mut card_yaw, mut card_big) = (None, None, false);
        let mut gta_trophies = false;
        let mut gta_folded = false;
        let mut trophy_card = None;
        let mut pick_center = false;
        let mut pick_wp = false;
        let mut open_game_dock = false;
        let mut open_marker = false;
        let mut open_settings_tab = None;
        let mut open_langs = false;
        let mut open_news = false;
        let mut fake_update = None;
        let mut fake_host = false;
        let mut open_help_tab = None;
        let mut open_mod_tab = None;
        let mut open_play_setup = false;
        let mut lang_override = None;
        let mut initial_search = None;
        let mut clean_profile = false;
        let mut import_progress: Option<Option<PathBuf>> = None;
        let mut flicker_probe = false;
        let mut flicker_phase = "despues".to_string();
        let mut flicker_captures = None;
        let mut disable_flicker_fix = false;
        let mut simulate_live = false;
        let mut mini_at = None;
        let mut dest_at = None;
        let mut intro_ms = None;

        let args: Vec<String> = std::env::args().collect();
        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--medir" => bench_mode = true,
                "--salida" => {
                    if i + 1 < args.len() {
                        bench_output = Some(PathBuf::from(&args[i + 1]));
                        i += 1;
                    }
                }
                "--medir-reposo" => idle_probe = true,
                "--captura" => {
                    if i + 1 < args.len() {
                        capture_path = Some(PathBuf::from(&args[i + 1]));
                        i += 1;
                    }
                }
                // Congela la intro en ese milisegundo (con --captura)
                "--intro-ms" => {
                    if i + 1 < args.len() {
                        intro_ms = args[i + 1].parse::<f32>().ok();
                        i += 1;
                    }
                }
                "--noche" => day_override = Some(0.0),
                "--dia" => day_override = Some(1.0),
                "--vista-ciudad" => preset_3d_city = true,
                "--dist" => {
                    if i + 1 < args.len() {
                        preset_dist = args[i + 1].parse::<f32>().ok();
                        i += 1;
                    }
                }
                "--todos-pois" => all_pois = true,
                "--sin-ui" => hide_ui = true,
                // Mide el centrado de los botones (ver herramientas de prueba)
                "--sin-letras" => ui::kit::NO_INK.store(true, std::sync::atomic::Ordering::Relaxed),
                "--seleccionar" => {
                    if i + 1 < args.len() {
                        select_query = Some(args[i + 1].clone());
                        i += 1;
                    }
                }
                "--centrar-sel" => center_selected = true,
                "--prender" => {
                    if i + 1 < args.len() {
                        enable_rows.push(args[i + 1].clone());
                        i += 1;
                    }
                }
                // Como si el mouse estuviera sobre ese condado (para capturas)
                "--condado-mouse" if i + 1 < args.len() => {
                    hover_county = Some(args[i + 1].clone());
                    i += 1;
                }
                "--condado" => {
                    if i + 1 < args.len() {
                        preset_county = Some(args[i + 1].clone());
                        i += 1;
                    }
                }
                "--carpeta-juego" => {
                    if i + 1 < args.len() {
                        game_dir = Some(PathBuf::from(&args[i + 1]));
                        i += 1;
                    }
                }
                "--usuario" => {
                    if i + 1 < args.len() {
                        user_dir = Some(PathBuf::from(&args[i + 1]));
                        i += 1;
                    }
                }
                "--posiciones" => {
                    if i + 1 < args.len() {
                        positions_path = Some(PathBuf::from(&args[i + 1]));
                        if let Ok(mut m) = ui::kit::MEASURE.lock() {
                            *m = Some(Vec::new());
                        }
                        i += 1;
                    }
                }
                "--ancho" => {
                    if i + 1 < args.len() {
                        if let Ok(v) = args[i + 1].parse::<u32>() {
                            win_width = v.max(640);
                        }
                        i += 1;
                    }
                }
                "--alto" => {
                    if i + 1 < args.len() {
                        if let Ok(v) = args[i + 1].parse::<u32>() {
                            win_height = v.max(480);
                        }
                        i += 1;
                    }
                }
                "--abrir-capas" => open_settings_tab = Some(ui::SettingsTab::Map),
                "--abrir-misterios" => open_mysteries = true,
                "--elegir-centro" => pick_center = true,
                "--destino-centro" => pick_wp = true,
                "--gta" | "--clasico" => {
                    let skin = args[i] == "--gta";
                    use ui::gta::GtaTab as G;
                    let tab = match args.get(i + 1).map(|s| s.as_str()) {
                        Some("condados") => Some(G::Counties),
                        Some("mapa") => Some(G::Map),
                        Some("informe") => Some(G::Brief),
                        Some("progreso") => Some(G::Progress),
                        Some("trofeos") => {
                            gta_trophies = true;
                            Some(G::Progress)
                        }
                        _ => None,
                    };
                    i += tab.is_some() as usize;
                    let group = tab.and_then(|_| args.get(i + 1)).and_then(|s| s.parse().ok());
                    i += group.is_some() as usize;
                    gta = Some((skin, tab.unwrap_or_default(), group));
                }
                "--cerrada" => gta_folded = true,
                "--fila" => {
                    i += 1;
                    gta_row = args.get(i).cloned();
                }
                "--carta" => {
                    i += 1;
                    card_yaw = args.get(i).and_then(|s| s.parse().ok());
                }
                "--carta-grande" => card_big = true,
                "--tarjeta-trofeo" if i + 1 < args.len() => {
                    i += 1;
                    let at = args.get(i + 1).and_then(|s| s.parse::<f32>().ok());
                    trophy_card = Some((args[i].to_lowercase(), at));
                    i += at.is_some() as usize;
                }
                "--abrir-jugar" => open_game_dock = true,
                "--abrir-marcador" => open_marker = true,
                "--abrir-config" => {
                    let tab = if i + 1 < args.len() && !args[i + 1].starts_with("--") {
                        i += 1;
                        match args[i].to_lowercase().as_str() {
                            "actualizaciones" | "upd" | "updates" => ui::SettingsTab::Updates,
                            "idiomas" => {
                                open_langs = true;
                                ui::SettingsTab::Lang
                            }
                            "mapa" | "capas" | "map" => ui::SettingsTab::Map,
                            "celular" | "host" | "phone" => ui::SettingsTab::Host,
                            _ => ui::SettingsTab::Lang,
                        }
                    } else {
                        ui::SettingsTab::Lang
                    };
                    open_settings_tab = Some(tab);
                }
                "--abrir-novedades" => open_news = true,
                "--abrir-ayuda" => {
                    let tab = if i + 1 < args.len() && !args[i + 1].starts_with("--") {
                        i += 1;
                        match args[i].to_lowercase().as_str() {
                            "atajos" | "keys" | "shortcuts" => ui::HelpTab::Shortcuts,
                            _ => ui::HelpTab::Features,
                        }
                    } else {
                        ui::HelpTab::Features
                    };
                    open_help_tab = Some(tab);
                }
                "--abrir-mods" => {
                    let tab = if i + 1 < args.len() && !args[i + 1].starts_with("--") {
                        i += 1;
                        match args[i].to_lowercase().as_str() {
                            "mapa" | "tracker" | "vivo" => ui::ModTab::Tracker,
                            "telefono" | "phone" => ui::ModTab::Phone,
                            _ => ui::ModTab::Game,
                        }
                    } else {
                        ui::ModTab::Game
                    };
                    open_mod_tab = Some(tab);
                }
                "--abrir-configurar-jugar" => open_play_setup = true,
                "--idioma" => {
                    if i + 1 < args.len() {
                        lang_override = Some(Lang::from_code(&args[i + 1]));
                        i += 1;
                    }
                }
                "--buscar" => {
                    if i + 1 < args.len() {
                        initial_search = Some(args[i + 1].clone());
                        i += 1;
                    }
                }
                "--limpio" => clean_profile = true,
                "--simular-host" => fake_host = true,
                "--simular-actualizacion" if i + 1 < args.len() => {
                    let v = args[i + 1].as_str();
                    fake_update = Some((matches!(v, "datos" | "ambos"), matches!(v, "exe" | "ambos")));
                    i += 1;
                }
                "--importar-progreso" => {
                    if i + 1 < args.len() && !args[i + 1].starts_with("--") {
                        import_progress = Some(Some(PathBuf::from(&args[i + 1])));
                        i += 1;
                    } else {
                        import_progress = Some(None);
                    }
                }
                "--parpadeo" => {
                    flicker_probe = true;
                    hide_ui = true;
                }
                "--parpadeo-fase" => {
                    if i + 1 < args.len() {
                        flicker_phase = args[i + 1].clone();
                        i += 1;
                    }
                }
                "--parpadeo-capturas" => {
                    if i + 1 < args.len() {
                        flicker_captures = Some(PathBuf::from(&args[i + 1]));
                        i += 1;
                    }
                }
                "--sin-arreglo-parpadeo" => disable_flicker_fix = true,
                "--simular-vivo" => simulate_live = true,
                "--minimapa" | "--destino" if i + 1 < args.len() => {
                    let v: Vec<f32> = args[i + 1].split(',').filter_map(|n| n.parse().ok()).collect();
                    match (args[i].as_str(), v.as_slice()) {
                        ("--minimapa", &[x, y, h]) => mini_at = Some([x, y, h]),
                        ("--destino", &[x, y]) => dest_at = Some([x, y]),
                        _ => {}
                    }
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
        Self {
            bench_mode,
            bench_output,
            idle_probe,
            capture_path,
            intro_ms,
            day_override,
            preset_3d_city,
            preset_dist,
            all_pois,
            select_query,
            center_selected,
            enable_rows,
            preset_county,
            hover_county,
            hide_ui,
            game_dir,
            user_dir,
            positions_path,
            win_width,
            win_height,
            open_mysteries,
            gta,
            gta_row,
            gta_trophies,
            gta_folded,
            trophy_card,
            card_yaw,
            card_big,
            pick_center,
            pick_wp,
            open_game_dock,
            open_marker,
            open_settings_tab,
            open_langs,
            open_news,
            fake_update,
            fake_host,
            open_help_tab,
            open_mod_tab,
            open_play_setup,
            lang_override,
            initial_search,
            clean_profile,
            import_progress,
            flicker_probe,
            flicker_phase,
            flicker_captures,
            disable_flicker_fix,
            simulate_live,
            mini_at,
            dest_at,
        }
    }
}

struct BenchState {
    started_at: Option<Instant>,
    last_tick: Option<Instant>,
    frame_dts: Vec<f64>,
    finished: bool,
}

impl BenchState {
    fn new() -> Self {
        Self {
            started_at: None,
            last_tick: None,
            frame_dts: Vec::with_capacity(16384),
            finished: false,
        }
    }
}

struct IdleProbeState {
    armed: bool,
    start_wall: Option<Instant>,
    start_cpu_secs: f64,
    redraws_during_idle: u64,
}

impl IdleProbeState {
    fn new() -> Self {
        Self {
            armed: false,
            start_wall: None,
            start_cpu_secs: 0.0,
            redraws_during_idle: 0,
        }
    }
}

struct App {
    cli: CliOptions,
    gta_cursor: cursor::GtaCursor,
    ui_cursor: CursorIcon,
    proxy: EventLoopProxy<AppEvent>,
    data_dir: PathBuf,
    manifest: Manifest,
    pois: PoiDatabase,
    i18n: I18n,
    lang: Lang,
    chains: ChainIndex,
    photo_cache: PhotoCache,
    filters: FilterState,
    user_dir: PathBuf,
    progress_path: PathBuf,
    progress: UserProgress,
    game_cfg: mods::GameConfig,
    mod_status: mods::ModStatus,
    found_ids: HashSet<String>,
    hide_found: bool,
    persist_changes: bool,
    atlas: IconAtlas,
    labels: Vec<MapLabel>,
    streets: StreetIndex,
    counties: CountyData,
    layers: LayerVisibility,
    selected_county: Option<String>,
    /// Condado bajo el mouse: se ilumina igual que el elegido
    hovered_county: Option<String>,
    current_street: Option<String>,
    last_street_query_pos: Vec2,
    chunk_rx: Option<Receiver<ParsedChunk>>,

    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    egui_ctx: egui::Context,
    egui_winit: Option<egui_winit::State>,
    ui_state: UiState,
    camera: Camera,

    selected_poi: Option<usize>,
    hovered_poi: Option<usize>,
    poi_dirty: bool,
    markers: Vec<ui::CustomMarker>,
    waypoint: Option<ui::WaypointState>,

    // Live GTA VI tracking (vise.log), player trail & proximity radar
    live_tracker: live::LiveTracker,
    player_visual: live::PlayerVisual,
    was_following: bool,
    /// Desde cuándo el juego no avanza, con su última hora a la vista
    clock_stopped: Option<Instant>,
    radar: live::ProximityRadar,
    last_wp_ack_seq: Option<String>,
    sim_live_phase: f32,
    sim_live_accum: f32,

    // Wi-Fi Host, global hotkey & Floating Window saved normal geometry
    wifi_host: wifi_host::WifiHost,
    host_cfg: wifi_host::HostConfig,
    host_game_dir: Arc<std::sync::Mutex<PathBuf>>,
    _global_hotkey: Option<win_native::GlobalHotkey>,
    mini: Mini,
    saved_normal_geom: Option<(winit::dpi::PhysicalPosition<i32>, PhysicalSize<u32>, bool)>,

    // Input state
    cursor_px: Vec2,
    left_down: bool,
    left_press_px: Vec2,
    right_down: bool,
    ctrl_held: bool,
    shift_held: bool,
    keys_held: HashSet<KeyCode>,
    /// Última hora de Windows que se mostró
    clock_drawn: (u32, u32),

    // Day / night
    day: f32,
    target_day: f32,
    dusk: f32,

    // Timings & benchmark
    process_start: Instant,
    first_frame_ms: Option<f64>,
    full_load_ms: Option<f64>,
    last_frame: Instant,
    bench: BenchState,
    idle_probe: IdleProbeState,
    capture_frames_after_load: u32,
    capture_done: bool,
    needs_redraw: bool,

    // Frame pacing & meter
    /// The previous frame was followed by this one with no pause in between.
    continuous: bool,
    next_frame_due: Instant,
    meter: FpsMeter,
    /// One extra frame shortly after everything stops, so the meter can say so.
    meter_rest_at: Option<Instant>,
    /// Próximo cuadro del haz animado (30 por segundo, solo con la ventana en uso)
    decor_at: Option<Instant>,
    focused: bool,
}

impl App {
    fn new(
        cli: CliOptions,
        proxy: EventLoopProxy<AppEvent>,
        process_start: Instant,
    ) -> Result<Self, String> {
        let data_dir = resolve_data_dir()?;
        let root_dir = data_dir
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
        let user_dir = cli
            .user_dir
            .clone()
            .unwrap_or_else(|| user_data::user_dir(&root_dir, appdata.as_deref()));
        let progress_path = user_dir.join("progreso.json");
        let seed_path = data_dir.join("progreso_actual.json");

        let manifest = Manifest::load(&data_dir)?;
        let pois = PoiDatabase::load(&data_dir)?;
        let i18n = I18n::load(&data_dir);
        let chains = ChainIndex::build(&pois);
        let photo_cache = PhotoCache::new(data_dir.join("fotos"), user_dir.join("photos"));
        let labels = load_labels(&data_dir)?;
        let streets = StreetIndex::load(&data_dir)?;
        let counties = CountyData::load(&data_dir)?;
        let mut filters = FilterState::new(&pois);

        // Automated benchmark/capture runs don't overwrite the user's progress file
        let automated = cli.bench_mode
            || cli.idle_probe
            || cli.capture_path.is_some()
            || cli.positions_path.is_some()
            || cli.flicker_probe;
        let persist_changes = !automated;
        if persist_changes && cli.user_dir.is_none() && !cli.clean_profile {
            user_data::import_previous(&user_dir, appdata.as_deref());
        }

        let returning = progress_path.is_file(); // someone who already used the app
        // New profiles start empty with hide_found = true; only import seed if --importar-progreso is passed.
        let progress = if cli.clean_profile {
            UserProgress::default()
        } else if let Some(ref custom_import) = cli.import_progress {
            let src = custom_import.as_deref().unwrap_or(seed_path.as_path());
            UserProgress::load_or_import(&progress_path, src, !automated).unwrap_or_default()
        } else {
            UserProgress::load_safe(&progress_path, persist_changes)
        };
        let alias_map = build_alias_map(&pois);
        let found_ids = resolve_found_with_aliases(&progress.found, &alias_map);
        let hide_found = if cli.bench_mode {
            false
        } else {
            progress.hide_found
        };

        // Una lista guardada vacía es "ocultar todo", no un perfil nuevo
        let saved_filters = !progress.cats.is_empty()
            || (!cli.clean_profile
                && std::fs::read_to_string(&progress_path)
                    .ok()
                    .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                    .is_some_and(|v| v.get("cats").is_some()));

        // In normal interactive mode, apply saved categories & sfOff if present;
        // in benchmark mode, use deterministic default (base) or --todos-pois.
        if !cli.bench_mode && !cli.all_pois && cli.enable_rows.is_empty() && saved_filters
        {
            filters.enabled_cats.clear();
            for c in &progress.cats {
                if pois.cat_index.contains_key(c) {
                    filters.enabled_cats.insert(c.clone());
                }
            }
            filters.off_sf.clear();
            for sf in &progress.sf_off {
                filters.off_sf.insert(sf.clone());
            }
        }
        if cli.all_pois {
            filters.set_all(&pois, true);
        }
        for key in &cli.enable_rows {
            if let Some(&ridx) = filters.row_by_key.get(key) {
                filters.set_row(ridx, true);
            }
        }
        filters.recount(&pois, &found_ids);

        let mut extra_icons = filters.collect_all_row_icons();
        for g in menu::LM_GROUPS {
            extra_icons.push(g.icon.to_string());
        }
        let icon_names = pois.collect_icon_names(&extra_icons);
        let atlas = IconAtlas::build(&data_dir.join("icons"), &icon_names);

        let mut selected_poi = None;
        if let Some(ref q) = cli.select_query {
            let ql = q.to_lowercase();
            if let Some((idx, item)) = pois
                .items
                .iter()
                .enumerate()
                .find(|(_, it)| it.n.to_lowercase().contains(&ql) || it.id.to_lowercase() == ql)
            {
                filters.show_poi(item);
                selected_poi = Some(idx);
            }
        }

        let day = cli.day_override.unwrap_or_else(|| {
            if progress.tod_mode == "day" {
                1.0
            } else {
                0.0
            }
        });
        let mut camera = Camera::new(cli.win_width, cli.win_height);
        let mut selected_county = None;
        if let Some(ref cid) = cli.preset_county {
            if let Some(c) = counties.counties.iter().find(|c| c.id == *cid) {
                let (target, dist) = counties
                    .frame_2d(cid, camera.viewport, 0.0, 60.0, camera::FOV_Y_DEG.to_radians())
                    .unwrap_or((glam::Vec3::new(c.view.x, 0.0, -c.view.y), c.view.d));
                camera.set_exact(target, dist, 0.0, desired_auto_pitch(dist, false));
                selected_county = Some(c.id.clone());
            }
        } else if let Some(d) = cli.preset_dist {
            let p = desired_auto_pitch(d, false);
            let picked = selected_poi.filter(|_| cli.center_selected).map(|i| &pois.items[i]);
            let target = if let Some(it) = picked {
                glam::Vec3::new(it.x, 0.0, -it.y)
            } else if cli.preset_3d_city {
                glam::Vec3::new(1350.0, 0.0, -700.0)
            } else {
                glam::Vec3::new(-750.0, 0.0, -350.0)
            };
            camera.set_exact(target, d, 0.0, p);
        } else if cli.center_selected {
            if let Some(sel_idx) = selected_poi {
                let it = &pois.items[sel_idx];
                camera.set_exact(
                    glam::Vec3::new(it.x, 0.0, -it.y),
                    1350.0,
                    0.0,
                    desired_auto_pitch(1350.0, false),
                );
            }
        } else if cli.preset_3d_city {
            camera.set_exact(glam::Vec3::new(1350.0, 0.0, -700.0), 1350.0, -0.35, 0.78);
        }

        let lang = cli
            .lang_override
            .unwrap_or_else(|| Lang::from_code(&progress.lang));
        let mut ui_state = UiState::default();
        ui_state.splash_enabled = progress.splash_enabled();
        ui_state.perf_mode = progress.perf_mode();
        let news_seen = progress.extra.get("newsSeen").and_then(|v| v.as_str()) == Some(ui::news::VERSION);
        ui_state.show_news = cli.open_news || (!automated && returning && !news_seen);
        ui_state.set_gta(progress.extra.get("gtaStyle").and_then(|v| v.as_bool()).unwrap_or(false));
        let style = |k: &str| progress.extra.get(k).and_then(|v| v.as_str()).and_then(ui::trophy_card::Style::from_code);
        ui_state.trophy_cards.on = progress.extra.get("trophyCard").and_then(|v| v.as_bool()).unwrap_or(true);
        ui_state.trophy_cards.choice = style("trophyCardStyle");
        ui_state.trophy_cards.game = style("trophyGameStyle");
        if let Some((code, at)) = &cli.trophy_card {
            ui_state.trophy_cards.choice = ui::trophy_card::Style::from_code(code);
            ui_state.trophy_cards.fixed = *at;
            ui_state.trophy_cards.show_sample();
        }
        if let Some(f) = progress.extra.get("toolsFolded").and_then(|v| v.as_bool()) {
            ui_state.gta.folded = f;
        }
        ui_state.gta.thumbs = Some(PhotoCache::thumbs(data_dir.join("fotos"), user_dir.join("photos")));
        ui_state.gta.ask_row = cli.gta_row.clone();
        ui_state.gta.prog_folded = cli.gta_folded;
        ui_state.card_fixed = cli.card_yaw;
        if cli.card_big {
            ui_state.card_big = pois.items.iter().position(ui::card3d::is_card);
        }
        if let Some((skin, tab, group)) = cli.gta {
            ui_state.set_gta(skin);
            // Con un grupo pedido, la lista sale abierta
            ui_state.show_categories = group.is_some();
            ui_state.gta.tab = tab;
            ui_state.gta.group = group.unwrap_or(0).min(10);
            if tab == ui::gta::GtaTab::Progress {
                ui_state.gta.prog_group = group.filter(|g| (1..=10).contains(g)).map(|g| g - 1);
                ui_state.gta.prog_stats = group == Some(0);
                ui_state.gta.prog_trophies = cli.gta_trophies;
            }
        }
        if !automated && ui_state.splash_enabled {
            ui_state.splash_started = Some(Instant::now());
        }
        if let Some(ms) = cli.intro_ms {
            ui_state.splash_started = Some(Instant::now());
            ui_state.splash_fixed = Some(ms / 1000.0);
        }
        ui_state.follow_player = !automated;
        if !automated {
            let up_proxy = proxy.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                updater::clean_up();
                let res = updater::check_release_manifest(&updater::base_url());
                let _ = up_proxy.send_event(AppEvent::UpdateCheckDone(res, false));
            });
        }
        ui_state.host_running |= cli.fake_host;
        if let Some((data, exe)) = cli.fake_update {
            ui_state.upd_status_srv = i18n::tr(lang, "Conectado", "Connected").to_string();
            ui_state.upd_status_exe = "2.1.0".into();
            (ui_state.upd_data, ui_state.upd_exe) = (Some(data), Some(exe));
        }
        if let Some(tab) = cli.open_settings_tab {
            ui_state.show_settings_modal = true;
            ui_state.settings_tab = tab;
            ui_state.lang_menu = cli.open_langs;
        }
        if let Some(tab) = cli.open_help_tab {
            ui_state.show_help_modal = true;
            ui_state.help_tab = tab;
        }
        if let Some(tab) = cli.open_mod_tab {
            ui_state.show_game_mods_modal = true;
            ui_state.mod_tab = tab;
        }
        if cli.open_play_setup {
            ui_state.show_play_setup_modal = true;
        }
        // Hydrate saved user notes & custom markers from progreso.json
        if let Some(obj) = progress.notes.as_object() {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    if !s.trim().is_empty() {
                        ui_state.poi_notes_draft.insert(k.clone(), s.to_string());
                    }
                }
            }
        }
        let markers = ui::markers::load_markers_from_value(&progress.markers);

        let start_wp = cli.dest_at.map(|d| ui::WaypointState { x: d[0], y: d[1], label: String::new() });
        let start_wp = start_wp.or(cli.pick_wp.then(|| ui::WaypointState { x: camera.target.x, y: -camera.target.z, label: String::new() }));
        if cli.pick_center {
            ui_state.location_info = Some(ui::LocationInfoState {
                x: camera.target.x,
                y: -camera.target.z,
                neighborhood: world_data::nearest_neighborhood(&labels, camera.target.x, -camera.target.z).to_string(),
                street: None,
            });
        }
        if cli.open_mysteries {
            ui_state.show_mysteries_list = true;
        }
        if cli.open_game_dock {
            ui_state.game_dock_expanded = true;
            ui_state.pin_game_dock_for_capture = true;
        }
        if cli.open_marker {
            ui_state.marker_editor = Some(ui::MarkerEditorState {
                x: -3400.0,
                y: 2100.0,
                idx: None,
                is_wp: false,
                name: format!("Marcador {}", markers.len() + 1),
                color: ui::markers::MARKER_COLORS[0].to_string(),
                focus_input: false,
                pinned_center: true,
            });
        }
        if let Some(ref q) = cli.initial_search {
            ui_state.search_query = q.clone();
        }
        let mut game_cfg = mods::GameConfig::load(&user_dir);
        if let Some(ref gd) = cli.game_dir {
            game_cfg.vise_dir = gd.to_string_lossy().to_string();
        }
        let mod_status = mods::compute_status(&game_cfg, cli.game_dir.as_deref());
        ui_state.mod_status_label = if mod_status.all_ready() {
            i18n::tr(lang, "MOD LISTO", "MOD READY").to_string()
        } else {
            i18n::tr(lang, "CONFIGURAR MOD", "SETUP MOD").to_string()
        };

        let live_game_dir = if !mod_status.vise_dir.is_empty() {
            PathBuf::from(&mod_status.vise_dir)
        } else {
            PathBuf::new()
        };
        let host_game_dir = Arc::new(std::sync::Mutex::new(live_game_dir.clone()));
        let live_proxy = proxy.clone();
        let live_tracker = live::LiveTracker::start(
            live_game_dir,
            Arc::new(move || {
                let _ = live_proxy.send_event(AppEvent::LiveUpdate);
            }),
        );

        let host_cfg = wifi_host::HostConfig::load(&user_dir);
        let lan_ip = wifi_host::detect_lan_ip();
        ui_state.host_port_text = host_cfg.port.to_string();
        ui_state.host_autostart = host_cfg.auto_start;
        ui_state.host_url_display = format!("http://{lan_ip}:{}", host_cfg.port);
        ui_state.host_fw_open = if automated {
            false
        } else {
            wifi_host::check_firewall_rule(host_cfg.port)
        };

        let mut wifi_host = wifi_host::WifiHost::default();
        if host_cfg.auto_start && !automated {
            let sync_proxy = proxy.clone();
            if let Ok(actual_port) = wifi_host.start(
                "0.0.0.0",
                host_cfg.port,
                data_dir.clone(),
                user_dir.clone(),
                host_game_dir.clone(),
                live_tracker.shared_state.clone(),
                Arc::new(move || {
                    let _ = sync_proxy.send_event(AppEvent::HostProgressSynced);
                }),
                phone_events(&proxy),
            ) {
                ui_state.host_running = true;
                ui_state.host_url_display = format!("http://{lan_ip}:{actual_port}");
            }
        }

        let global_hotkey = if !automated {
            let hk_proxy = proxy.clone();
            win_native::GlobalHotkey::start(Arc::new(move || {
                let _ = hk_proxy.send_event(AppEvent::GlobalHotkeyToggle);
            }))
        } else {
            None
        };

        Ok(Self {
            hovered_county: cli.hover_county.clone(),
            cli,
            proxy,
            data_dir,
            manifest,
            pois,
            i18n,
            lang,
            chains,
            photo_cache,
            filters,
            user_dir,
            progress_path,
            progress,
            game_cfg,
            mod_status,
            found_ids,
            hide_found,
            persist_changes,
            atlas,
            labels,
            streets,
            counties,
            layers: LayerVisibility::default(),
            selected_county,
            current_street: None,
            last_street_query_pos: Vec2::splat(f32::INFINITY),
            chunk_rx: None,
            window: None,
            renderer: None,
            egui_ctx: {
                // Before the first frame: egui only applies new fonts on the next one
                let ctx = egui::Context::default();
                ui::init_style_and_fonts(&ctx);
                ctx
            },
            egui_winit: None,
            ui_state,
            camera,
            selected_poi,
            hovered_poi: None,
            poi_dirty: true,
            markers,
            waypoint: start_wp,
            live_tracker,
            player_visual: live::PlayerVisual::default(),
            was_following: false,
            clock_stopped: None,
            mini: Mini::default(),
            radar: live::ProximityRadar::default(),
            last_wp_ack_seq: None,
            sim_live_phase: 0.0,
            sim_live_accum: 0.0,
            wifi_host,
            host_cfg,
            host_game_dir,
            _global_hotkey: global_hotkey,
            saved_normal_geom: None,
            cursor_px: Vec2::new(800.0, 450.0),
            left_down: false,
            left_press_px: Vec2::ZERO,
            right_down: false,
            ctrl_held: false,
            shift_held: false,
            keys_held: HashSet::new(),
            clock_drawn: (99, 0),
            day,
            target_day: day,
            dusk: 0.0,
            process_start,
            first_frame_ms: None,
            full_load_ms: None,
            gta_cursor: Default::default(),
            ui_cursor: CursorIcon::Default,
            last_frame: Instant::now(),
            bench: BenchState::new(),
            idle_probe: IdleProbeState::new(),
            capture_frames_after_load: 0,
            capture_done: false,
            needs_redraw: true,
            continuous: false,
            next_frame_due: Instant::now(),
            meter: FpsMeter::default(),
            meter_rest_at: None,
            decor_at: None,
            focused: true,
        })
    }

    /// Only marks that a frame is needed: `about_to_wait` decides when, so mouse events
    /// can't exceed the FPS limit.
    fn request_redraw(&mut self) {
        self.needs_redraw = true;
    }

    fn apply_fps_limit(&mut self, limit: FpsLimit) {
        self.ui_state.fps_limit = limit;
        self.meter = FpsMeter::default();
        if let Some(r) = &mut self.renderer {
            r.set_vsync(limit == FpsLimit::Monitor);
        }
        self.request_redraw();
    }

    fn show_toast(&mut self, msg: impl Into<String>, is_err: bool) {
        self.ui_state.toast = Some((
            msg.into(),
            is_err,
            Instant::now() + Duration::from_millis(2400),
        ));
        self.request_redraw();
    }

    fn cursor_game_xy(&self) -> (f32, f32) {
        if let Some(pt) = self.camera.screen_to_ground(self.cursor_px, false) {
            (pt.x, -pt.z)
        } else {
            (self.camera.target.x, -self.camera.target.z)
        }
    }

    fn open_new_marker_editor(&mut self, gx: f32, gy: f32) {
        let street = self.streets.nearest(gx, gy, 70.0).map(|s| s.to_string());
        let def_name = street.unwrap_or_else(|| format!("Marcador {}", self.markers.len() + 1));
        self.selected_poi = None;
        self.ui_state.location_info = None;
        self.ui_state.marker_editor = Some(ui::MarkerEditorState {
            x: gx,
            y: gy,
            idx: None,
            is_wp: false,
            name: def_name,
            color: ui::markers::MARKER_COLORS[0].to_string(),
            focus_input: true,
            pinned_center: false,
        });
        self.poi_dirty = true;
        self.request_redraw();
    }

    fn try_paste_clipboard_photo(&mut self, poi_id: &str) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.get_image()) {
            Ok(img) => {
                let w = img.width as u32;
                let h = img.height as u32;
                let rgba = img.bytes.into_owned();
                let proxy = self.proxy.clone();
                self.photo_cache
                    .save_user_photo_from_rgba(poi_id, w, h, rgba, move || {
                        let _ = proxy.send_event(AppEvent::PhotoReady);
                    });
                self.show_toast("Captura pegada y guardada en este punto", false);
            }
            Err(_) => {
                // No image in clipboard; let normal text paste work quietly
            }
        }
    }

    /// Adds the notes and markers of `other` to the ones here.
    fn join_notes_and_markers(&mut self, other: &UserProgress) {
        for (k, v) in other.notes.as_object().into_iter().flatten() {
            if let Some(t) = v.as_str().filter(|t| !t.trim().is_empty()) {
                self.ui_state.poi_notes_draft.insert(k.clone(), t.to_string());
            }
        }
        for m in ui::markers::load_markers_from_value(&other.markers) {
            if !self.markers.iter().any(|o| o.same_place(&m)) {
                self.markers.push(m);
            }
        }
    }

    /// Baja el actualizador; cuando está listo, la app se cierra y él sigue.
    fn start_update(&mut self) {
        let Some(home) = updater::app_folder(&self.data_dir) else {
            // Carpeta protegida o de compilación: queda la descarga a mano
            ui::modals::open_external_url(updater::RELEASES_PAGE);
            let msg = i18n::tr(self.lang, "Esta carpeta no se puede actualizar sola: se abrió la página de descargas", "This folder cannot be updated by the app: the download page was opened");
            self.show_toast(msg, true);
            return;
        };
        self.ui_state.upd_busy = true;
        self.ui_state.upd_got = None;
        self.save_progress();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let base = updater::base_url();
            // Primero solo lo que cambió; si no se puede, la descarga completa de siempre
            let failed = std::env::args().any(|a| a == partes::FAILED);
            let mut last = Instant::now();
            let parts = if failed { Err("ya falló una vez".to_string()) } else {
                partes::prepare(&base, &home, |got, all| {
                    if got == all || last.elapsed() > Duration::from_millis(100) {
                        last = Instant::now();
                        let _ = proxy.send_event(AppEvent::UpdateGot(got, all));
                    }
                })
            };
            let res = match parts {
                Ok(()) => Ok(None),
                Err(e) => {
                    eprintln!("Actualización por partes: {e}");
                    updater::fetch_updater(&base, |_, _| {}).map(Some)
                }
            };
            let _ = proxy.send_event(AppEvent::UpdaterReady(res));
        });
    }

    fn save_progress(&mut self) {
        if !self.persist_changes {
            return;
        }
        self.progress.sync_from_state(
            &self.found_ids,
            &self.filters.enabled_cats,
            &self.filters.off_sf,
            self.hide_found,
            self.target_day,
        );
        if let Ok(v) = serde_json::to_value(&self.markers) {
            self.progress.markers = v;
        }
        let mut notes_map = serde_json::Map::new();
        for (k, v) in &self.ui_state.poi_notes_draft {
            if !v.trim().is_empty() {
                notes_map.insert(k.clone(), serde_json::Value::String(v.clone()));
            }
        }
        self.progress.notes = serde_json::Value::Object(notes_map);
        self.progress.lang = self.lang.code().to_string();
        self.progress.set_splash_enabled(self.ui_state.splash_enabled);
        self.progress.set_perf_mode(self.ui_state.perf_mode);
        if !self.ui_state.show_news {
            self.progress.extra.insert("newsSeen".to_string(), ui::news::VERSION.into());
        }
        self.progress.extra.insert("gtaStyle".to_string(), self.ui_state.gta.on.into());
        self.progress.extra.insert("toolsFolded".to_string(), self.ui_state.gta.folded.into());
        self.progress.extra.insert(
            "fpsLimit".to_string(),
            self.ui_state.fps_limit.to_saved().into(),
        );
        self.progress
            .extra
            .insert("fpsMeter".to_string(), self.ui_state.show_fps_meter.into());
        let cards = &self.ui_state.trophy_cards;
        let code = |s: Option<ui::trophy_card::Style>| s.map_or("", |s| s.code()).into();
        self.progress.extra.insert("trophyCard".to_string(), cards.on.into());
        self.progress.extra.insert("trophyCardStyle".to_string(), code(cards.choice));
        self.progress.extra.insert("trophyGameStyle".to_string(), code(cards.game));
        if let Err(e) = self.progress.save_atomic(&self.progress_path) {
            eprintln!("Error guardando progreso: {e}");
            let msg = i18n::tr(self.lang, "No se pudo guardar tu progreso", "Your progress could not be saved");
            self.show_toast(msg, true);
        }
        self.sync_to_game();
    }

    /// Le pasa a los mods lo encontrado, el idioma y las categorías apagadas en los filtros.
    fn sync_to_game(&self) {
        let gd = self.live_tracker.game_dir();
        if !self.persist_changes || !gd.is_dir() {
            return;
        }
        let shown: HashSet<&str> = self.pois.items.iter().filter(|i| self.filters.is_item_visible(i)).map(|i| i.c.as_str()).collect();
        let hide: Vec<&str> = self.pois.categories.iter().map(|c| c.id.as_str()).filter(|c| !shown.contains(c)).collect();
        live::write_phone_sync(&self.found_ids, self.lang.code(), &hide.join(","), self.progress.save_id(), &gd);
    }

    fn set_waypoint_at(&mut self, wx: f32, wy: f32, custom_label: Option<String>) {
        let lbl = custom_label.unwrap_or_else(|| {
            self.streets
                .nearest(wx, wy, 70.0)
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("X:{:.0} Y:{:.0}", wx, wy))
        });
        let gd = self.live_tracker.game_dir();
        if gd.join("scripts").is_dir() {
            let _ = live::write_waypoint_cmd(&gd, false, wx as f64, wy as f64, 12.0, &lbl);
        }
        self.waypoint = Some(ui::WaypointState {
            x: wx,
            y: wy,
            label: lbl,
        });
        self.show_toast(
            i18n::tr(self.lang, "Destino fijado", "Waypoint set"),
            false,
        );
    }

    fn clear_waypoint(&mut self) {
        let gd = self.live_tracker.game_dir();
        if gd.join("scripts").is_dir() {
            let _ = live::write_waypoint_cmd(&gd, true, 0.0, 0.0, 10.0, "");
        }
        self.waypoint = None;
        self.show_toast(
            i18n::tr(self.lang, "Destino quitado", "Waypoint cleared"),
            false,
        );
    }

    fn center_view(&mut self) {
        if self.ui_state.live_connected && self.player_visual.active {
            self.ui_state.follow_player = true;
            self.camera.focus_world(
                glam::Vec3::new(
                    self.player_visual.disp_x,
                    0.0,
                    -self.player_visual.disp_y,
                ),
                1200.0,
            );
        } else {
            self.selected_county = None;
            self.camera.center();
        }
    }

    fn toggle_found_item(&mut self, idx: usize) {
        if let Some(item) = self.pois.items.get(idx) {
            if !self.found_ids.remove(&item.id) {
                self.found_ids.insert(item.id.clone());
            }
            self.filters.recount(&self.pois, &self.found_ids);
            self.poi_dirty = true;
            self.save_progress();
        }
    }

    fn rebuild_poi_instances(&mut self) {
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let active_chains = self
            .chains
            .visible_line_chains(&self.pois, &self.filters, self.selected_poi);
        let mut active_step_set: HashSet<usize> = HashSet::new();
        for (_, list, _) in &active_chains {
            for &pi in *list {
                if self.pois.items[pi].step.is_some() {
                    active_step_set.insert(pi);
                }
            }
        }

        let mut instances = Vec::with_capacity(self.pois.items.len());
        let mut selected_inst: Option<PoiInstance> = None;

        for (idx, item) in self.pois.items.iter().enumerate() {
            if !self.filters.is_item_visible(item) {
                continue;
            }
            let is_sel = self.selected_poi == Some(idx);
            let is_hov = self.hovered_poi == Some(idx);
            let is_found = self.found_ids.contains(&item.id);
            if self.hide_found && is_found && !is_sel {
                continue;
            }
            let Some(&cat_idx) = self.pois.cat_index.get(&item.c) else {
                continue;
            };
            let cat = &self.pois.categories[cat_idx];
            let shape = self.filters.shape_of(item);
            let icon_name = self.filters.icon_of(item, Some(cat));
            let (slot, is_sil) = self
                .atlas
                .map
                .get(icon_name)
                .map(|e| {
                    let s = if shape == PinShape::Loose {
                        e.outlined_slot
                    } else {
                        e.slot
                    };
                    (s as f32, e.is_silhouette)
                })
                .unwrap_or((0.0, true));

            let is_dense = menu::is_dense_category(&item.c);
            let is_portal_step = active_step_set.contains(&idx);

            let mut flags = ((shape as u32) & 3) << 2;
            if is_sel {
                flags |= 1;
            }
            if is_sil {
                flags |= 2;
            }
            if is_found {
                flags |= 16;
            }
            if is_dense {
                flags |= 32;
            }
            if is_portal_step {
                flags |= 64;
            }
            if is_hov {
                flags |= 128;
            }
            let rgb = menu::pin_fill_rgb_for_item(item, Some(cat.color.as_str()));
            let inst = PoiInstance {
                world_pos: item.world_pos().to_array(),
                atlas_slot: slot,
                color_flags: [rgb[0], rgb[1], rgb[2], flags as f32],
            };
            if is_sel {
                selected_inst = Some(inst);
            } else {
                instances.push(inst);
            }
        }
        if let Some(sel) = selected_inst {
            instances.push(sel);
        }
        renderer.update_poi_instances(&instances);

        // Rebuild screen-space dashed chain lines for Portal and/or currently selected mystery
        let mut line_batches = Vec::with_capacity(active_chains.len());
        for (key, list, color) in active_chains {
            // Portal circuit is nearly continuous (long dashes, tiny gaps) matching reference
            let (dash, gap) = if key == "portal" {
                (280.0, 22.0)
            } else {
                (150.0, 48.0)
            };
            let verts = ChainIndex::build_dashed_line_verts(&self.pois, list, dash, gap);
            line_batches.push((color, verts));
        }
        renderer.update_chain_lines(&line_batches);

        self.poi_dirty = false;
    }

    fn pick_poi_at(&self, screen_px: Vec2) -> Option<usize> {
        let dpi = self
            .window
            .as_ref()
            .map(|w| w.scale_factor() as f32)
            .unwrap_or(1.0)
            .max(1.0);
        let shown = self.renderer.as_ref().map_or(0, |r| r.poi_instance_count);
        let [common, dense, _] = pois::icon_sizes(self.camera.distance, shown);

        let mut best: Option<(usize, f32)> = None;
        for (idx, item) in self.pois.items.iter().enumerate() {
            if !self.filters.is_item_visible(item) {
                continue;
            }
            if self.hide_found && self.found_ids.contains(&item.id) && self.selected_poi != Some(idx)
            {
                continue;
            }
            let shape = self.filters.shape_of(item);
            let is_dense = menu::is_dense_category(&item.c);
            let base_sz = if is_dense { dense } else { common };
            let box_sz = if shape == PinShape::Loose {
                (base_sz * 1.36).round()
            } else {
                base_sz + 5.0
            };
            let half = (box_sz * 0.56 * dpi).max(10.0);

            if let Some(sp) = self.camera.world_to_screen(item.world_pos()) {
                let dx = screen_px.x - sp.x;
                let dy = screen_px.y - sp.y;
                if dx.abs() <= half && dy.abs() <= half {
                    let dist2 = dx * dx + dy * dy;
                    if best.map(|(_, d)| dist2 < d).unwrap_or(true) {
                        best = Some((idx, dist2));
                    }
                }
            }
        }
        best.map(|(i, _)| i)
    }

    fn find_nearest_unfound_poi(&self) -> Option<usize> {
        let (cx, cz) = if self.ui_state.live_connected && self.player_visual.active {
            (self.player_visual.disp_x, -self.player_visual.disp_y)
        } else {
            (self.camera.target.x, self.camera.target.z)
        };
        let mut best: Option<(usize, f32)> = None;
        for (idx, item) in self.pois.items.iter().enumerate() {
            if !self.filters.is_item_visible(item) || self.found_ids.contains(&item.id) {
                continue;
            }
            let dx = item.x - cx;
            let dz = -item.y - cz;
            let d2 = dx * dx + dz * dz;
            if best.map(|(_, b)| d2 < b).unwrap_or(true) {
                best = Some((idx, d2));
            }
        }
        best.map(|(i, _)| i)
    }

    fn update_day_night(&mut self, dt: f32) -> bool {
        let diff = self.target_day - self.day;
        if diff.abs() < 1e-4 {
            if (self.day - self.target_day).abs() > 0.0 || self.dusk != 0.0 {
                self.day = self.target_day;
                self.dusk = 0.0;
                return true;
            }
            return false;
        }
        let step = dt.clamp(0.0, 0.1) * 1.15;
        if diff.abs() <= step {
            self.day = self.target_day;
        } else {
            self.day += diff.signum() * step;
        }
        let s = self.day.clamp(0.0, 1.0);
        self.dusk = (s * std::f32::consts::PI).sin();
        true
    }

    /// Busca el condado que está bajo el mouse; `None` con el mouse sobre un panel o fuera de la ventana.
    fn hover_county(&mut self, px: Option<Vec2>) {
        if self.cli.hover_county.is_some() {
            return; // captura: el mouse real no cuenta
        }
        let now = px
            .filter(|_| self.layers.borders)
            .and_then(|px| self.camera.screen_to_ground(px, false))
            .and_then(|g| self.counties.inside_at(g.x, -g.z));
        if now != self.hovered_county.as_deref() {
            self.hovered_county = now.map(str::to_owned);
            self.request_redraw();
        }
    }

    /// El condado elegido queda iluminado solo mientras el mapa viaja hasta él.
    fn release_county(&mut self) {
        if self.selected_county.is_some() && !self.camera.flying() {
            self.selected_county = None;
            self.request_redraw();
        }
    }

    /// Clic derecho en las páginas del estilo GTA: vuelve atrás, como en el juego.
    fn gta_back_with_mouse(&mut self) -> bool {
        let s = &mut self.ui_state;
        if s.show_settings_modal || s.show_help_modal || s.show_news || s.confirm_reset_progress || s.splash_started.is_some() {
            return false;
        }
        if s.card_big.take().is_some() {
            return true;
        }
        if s.gta.page_open() {
            s.gta.back();
            return true;
        }
        false
    }

    fn drain_loaded_chunks(&mut self) -> bool {
        let (Some(rx), Some(renderer)) = (&self.chunk_rx, &mut self.renderer) else {
            return false;
        };
        // Upload up to 8 chunks per frame to stay responsive during background load
        let mut uploaded = 0usize;
        // The intro has to run smoothly meanwhile: a few milliseconds of each frame at most
        let intro = self.ui_state.splash_started.is_some() && self.ui_state.splash_fixed.is_none();
        let began = Instant::now();
        while uploaded < 8 && !(intro && uploaded > 0 && began.elapsed().as_millis() >= 3) {
            match rx.try_recv() {
                Ok(parsed) => {
                    renderer.upload_chunk(parsed);
                    uploaded += 1;
                }
                Err(_) => break,
            }
        }
        if uploaded > 0 {
            let total = self.manifest.total_chunks();
            let loaded = renderer.chunks.len();
            if loaded >= total && self.full_load_ms.is_none() {
                let ms = self.process_start.elapsed().as_secs_f64() * 1000.0;
                self.full_load_ms = Some(ms);
                println!(
                    "Todas las zonas cargadas ({} base, {} bld) en {:.1} ms — GPU: {}",
                    renderer.loaded_base, renderer.loaded_bld, ms, renderer.adapter_name
                );
            }
            return true;
        }
        false
    }

    fn maybe_arm_idle_probe(&mut self) {
        if !self.cli.idle_probe || self.idle_probe.armed || self.full_load_ms.is_none() {
            return;
        }
        self.idle_probe.armed = true;
        self.idle_probe.start_wall = Some(Instant::now());
        self.idle_probe.start_cpu_secs = process_cpu_secs();
        self.idle_probe.redraws_during_idle = 0;

        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(10));
            let _ = proxy.send_event(AppEvent::IdleProbeFinish);
        });
        println!("Reposo iniciado: midiendo CPU y redibujos durante 10 segundos sin interacción...");
    }

    fn toggle_floating_window(&mut self) {
        let Some(win) = self.window.clone() else {
            return;
        };
        if !self.ui_state.is_floating {
            let pos = win
                .outer_position()
                .unwrap_or(winit::dpi::PhysicalPosition::new(80, 60));
            let size = win.inner_size();
            let maxd = win.is_maximized();
            self.saved_normal_geom = Some((pos, size, maxd));
            if maxd {
                win.set_maximized(false);
            }
            let scale = win.scale_factor();
            // La forma del minimapa del juego
            let fw = (440.0 * scale).round() as u32;
            let fh = (250.0 * scale).round() as u32;
            let margin = (24.0 * scale).round() as i32;
            let (tx, ty) = if let Some(mon) = win.current_monitor() {
                let mp = mon.position();
                let ms = mon.size();
                (mp.x + ms.width as i32 - fw as i32 - margin, mp.y + margin)
            } else {
                (900, 32)
            };
            let _ = win.request_inner_size(PhysicalSize::new(fw, fh));
            win.set_outer_position(winit::dpi::PhysicalPosition::new(tx, ty));
            win.set_window_level(winit::window::WindowLevel::AlwaysOnTop);
            win_native::set_window_opacity(&win, self.ui_state.float_opacity);
            win_native::set_rounded(&win, true);
            self.ui_state.is_floating = true;
            self.mini = Mini { saved: Some(self.camera.clone()), roads: self.mini.roads.take(), ..Default::default() };
        } else {
            win.set_window_level(winit::window::WindowLevel::Normal);
            win_native::set_window_opacity(&win, 1.0);
            win_native::set_rounded(&win, false);
            if let Some(mut cam) = self.mini.saved.take() {
                cam.set_viewport(self.camera.viewport.x as u32, self.camera.viewport.y as u32);
                self.camera = cam;
            }
            if let Some((pos, size, maxd)) = self.saved_normal_geom.take() {
                let _ = win.request_inner_size(size);
                win.set_outer_position(pos);
                if maxd {
                    win.set_maximized(true);
                }
            }
            self.ui_state.is_floating = false;
        }
        self.request_redraw();
    }
}

/// Estado de la ventana flotante con forma de minimapa.
#[derive(Default)]
struct Mini {
    /// El usuario movió el mapa: la cámara deja de ir detrás del jugador
    free: bool,
    dist: f32,
    goal_dist: f32,
    yaw: Option<f32>,
    /// Cámara del mapa grande, para volver igual
    saved: Option<Camera>,
    roads: Option<route::RoadGraph>,
    route: Vec<route::P>,
    dest: Option<route::P>,
    asked: Option<Instant>,
}

impl App {
    /// Cámara detrás del jugador, girada con él, y camino hasta el destino.
    fn update_minimap(&mut self, dt: f32) -> bool {
        if let Some([x, y, h]) = self.cli.mini_at {
            self.ui_state.is_floating = true;
            self.ui_state.live_connected = true;
            self.player_visual.push_sample(x, y, 8.0, h, true);
        }
        if !self.ui_state.is_floating {
            return false;
        }
        // La intro no se dibuja acá: si quedó a medias, se da por terminada
        self.ui_state.splash_started = None;
        let live = self.ui_state.live_connected && self.player_visual.active;
        if self.right_down || (self.left_down && (self.cursor_px - self.left_press_px).length() > 6.0) {
            self.mini.free = true;
        }
        let follow = live && !self.mini.free;
        self.ui_state.mini.following = follow;
        let m = &mut self.mini;
        if m.goal_dist < 1.0 {
            m.goal_dist = 300.0;
            m.dist = 300.0;
        }
        let me = [self.player_visual.disp_x, self.player_visual.disp_y];
        let mut moving = false;
        if follow {
            let to = self.player_visual.disp_heading_deg.to_radians();
            // El rumbo crece hacia la derecha y el giro de la cámara hacia la izquierda
            let from = m.yaw.unwrap_or(-to);
            let turn = (-to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let zoom = m.goal_dist - m.dist;
            moving = turn.abs() > 0.002 || zoom.abs() > 0.5;
            let yaw = if moving { from + turn * (1.0 - (-dt * 5.0).exp()) } else { -to };
            m.dist = if moving { m.dist + zoom * (1.0 - (-dt * 9.0).exp()) } else { m.goal_dist };
            m.yaw = Some(yaw);
            // El jugador queda en el tercio de abajo, con más calle por delante
            let ahead = m.dist * 0.24;
            let target = glam::Vec3::new(me[0] - yaw.sin() * ahead, self.player_visual.disp_z.max(0.0), -me[1] - yaw.cos() * ahead);
            // Sin esto la cámara busca su inclinación normal y nunca descansa
            self.camera.manual_pitch = true;
            self.camera.set_exact(target, m.dist, yaw, 0.94);
        } else {
            m.yaw = None;
        }

        let dest = self.waypoint.as_ref().map(|w| [w.x, w.y]);
        let from = if live { me } else { [self.camera.target.x, -self.camera.target.z] };
        let (mut rest, mut away) = route::remaining(&m.route, from);
        let waited = m.asked.is_none_or(|t| t.elapsed() > Duration::from_millis(1500));
        if let Some(d) = dest.filter(|_| live)
            && (m.dest != dest || (away > 45.0 && waited))
        {
            // Destino nuevo o el jugador se fue de la ruta
            if m.roads.is_none() {
                m.roads = route::RoadGraph::load(&self.data_dir);
            }
            m.route = m.roads.as_ref().and_then(|g| g.find(from, d)).unwrap_or_default();
            m.asked = Some(Instant::now());
            (rest, away) = route::remaining(&m.route, from);
        }
        m.dest = dest.filter(|_| live);
        let view = &mut self.ui_state.mini;
        view.meters = match dest {
            Some(_) if !rest.is_empty() => away + route::length(&rest),
            Some(d) if live => (d[0] - from[0]).hypot(d[1] - from[1]),
            _ => 0.0,
        };
        view.route = if m.dest.is_some() { rest } else { Vec::new() };
        moving
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("Leonida Map - Mapa Interactivo")
            .with_window_icon(app_icon())
            .with_decorations(false)
            .with_inner_size(PhysicalSize::new(self.cli.win_width, self.cli.win_height));
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("No se pudo crear la ventana"),
        );
        let size = window.inner_size();
        self.camera.set_viewport(size.width, size.height);
        if self.ui_state.splash_started.is_some() {
            // Its drawings get ready while the graphics card starts up
            let ppp = window.scale_factor() as f32;
            let w = ui::splash::emblem_width(size.width as f32 / ppp, size.height as f32 / ppp);
            self.ui_state.splash_art = Some(ui::splash::SplashArt::new(w, ppp, self.lang == Lang::En));
        }

        let mut renderer =
            Renderer::new(window.clone(), &self.atlas, &self.counties, self.cli.bench_mode)
                .expect("Error iniciando wgpu");
        renderer.disable_flicker_fix = self.cli.disable_flicker_fix;
        let egui_winit = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        let proxy = self.proxy.clone();
        self.chunk_rx = Some(start_background_loader(
            self.data_dir.clone(),
            &self.manifest,
            !self.cli.disable_flicker_fix,
            move || {
                let _ = proxy.send_event(AppEvent::ChunkReady);
            },
        ));

        self.window = Some(window.clone());
        self.renderer = Some(renderer);
        self.egui_winit = Some(egui_winit);
        self.poi_dirty = true;
        if !self.cli.bench_mode {
            let saved = |k: &str| self.progress.extra.get(k).cloned();
            let limit = saved("fpsLimit").and_then(|v| v.as_i64()).unwrap_or(-1);
            self.ui_state.show_fps_meter = saved("fpsMeter")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            self.apply_fps_limit(FpsLimit::from_saved(limit));
        }
        self.request_redraw();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::ChunkReady | AppEvent::PhotoReady | AppEvent::LiveUpdate => {
                self.request_redraw()
            }
            AppEvent::HostPhone(phone) => {
                self.ui_state.host_phone = phone.filter(|_| self.wifi_host.is_running());
                self.request_redraw();
            }
            AppEvent::HostProgressSynced => {
                if let Ok(text) = std::fs::read_to_string(&self.progress_path) {
                    if let Ok(loaded) = serde_json::from_str::<UserProgress>(&text) {
                        let amap = build_alias_map(&self.pois);
                        self.found_ids = resolve_found_with_aliases(&loaded.found, &amap);
                        // Notes and markers too: the next save writes what is in memory
                        self.join_notes_and_markers(&loaded);
                        self.progress = loaded;
                        self.filters.recount(&self.pois, &self.found_ids);
                        self.poi_dirty = true;
                        self.show_toast(
                            i18n::tr(self.lang, "Progreso sincronizado con el celular", "Progress synced with phone"),
                            false,
                        );
                    }
                }
                self.request_redraw();
            }
            AppEvent::UpdateCheckDone(res, asked) => {
                match res {
                    Ok(man) => {
                        self.ui_state.upd_status_srv = i18n::tr(self.lang, "Conectado", "Connected").to_string();
                        self.ui_state.upd_exe = Some(updater::is_newer(&man.version, ui::modals::APP_VERSION));
                        // Sin version local guardada no se puede comparar: no se marca nada.
                        self.ui_state.upd_data = updater::local_data_version(&self.data_dir)
                            .filter(|_| !man.data_version.is_empty())
                            .map(|v| v != man.data_version);
                        self.ui_state.upd_status_ver = man.data_version;
                        self.ui_state.upd_status_exe = man.version;
                        // Prueba de punta a punta, solo contra un servidor en esta misma PC
                        if std::env::var_os("LEONIDA_PRUEBA_ACTUALIZAR").is_some()
                            && updater::base_url() != updater::DEFAULT_UPDATE_BASE_URL
                            && self.ui_state.has_update()
                            && !self.ui_state.upd_busy
                        {
                            self.start_update();
                        }
                        if asked {
                            let msg = if self.ui_state.has_update() {
                                i18n::tr(self.lang, "Hay una actualización: mirá el puntito amarillo", "Update available: look for the yellow dot")
                            } else {
                                i18n::tr(self.lang, "Comprobación de actualizaciones completa", "Update check complete")
                            };
                            self.show_toast(msg, false);
                        }
                    }
                    Err(_) if !asked => {}
                    Err(e) => {
                        self.ui_state.upd_status_srv = i18n::tr(self.lang, "Sin conexión", "Offline").to_string();
                        self.show_toast(&e, true);
                    }
                }
                self.request_redraw();
            }
            AppEvent::UpdateGot(got, all) => {
                self.ui_state.upd_got = Some((got, all));
                self.request_redraw();
            }
            AppEvent::UpdaterReady(res) => {
                let home = updater::app_folder(&self.data_dir).ok_or_else(String::new);
                match res.and_then(|exe| home.and_then(|h| exe.map_or_else(|| partes::run_apply(&h), |exe| updater::run_updater(&exe, &h)))) {
                    Ok(()) => {
                        self.save_progress();
                        event_loop.exit();
                    }
                    Err(e) => {
                        eprintln!("Actualización: {e}");
                        self.ui_state.upd_busy = false;
                        self.ui_state.upd_got = None;
                        let msg = i18n::tr(self.lang, "No se pudo bajar la actualización. Revisá tu conexión y probá de nuevo", "The update could not be downloaded. Check your connection and try again");
                        self.show_toast(msg, true);
                        self.request_redraw();
                    }
                }
            }
            AppEvent::GlobalHotkeyToggle => {
                if let Some(win) = self.window.clone() {
                    if win.is_minimized().unwrap_or(false) {
                        win.set_minimized(false);
                        win.focus_window();
                    } else if !self.ui_state.is_floating {
                        self.toggle_floating_window();
                        win.focus_window();
                    } else {
                        self.toggle_floating_window();
                    }
                }
            }
            AppEvent::IdleProbeFinish => {
                if let Some(start_wall) = self.idle_probe.start_wall {
                    let wall_s = start_wall.elapsed().as_secs_f64();
                    let cpu_delta = process_cpu_secs() - self.idle_probe.start_cpu_secs;
                    let cpus = logical_cpus() as f64;
                    let cpu_pct_total = (cpu_delta / wall_s) * 100.0 / cpus;
                    let cpu_pct_one_core = (cpu_delta / wall_s) * 100.0;
                    println!(
                        "REPOSO ({:.2}s): redibujos={}, cpu_total={:.4}% (1_nucleo={:.4}%, hilos_logicos={})",
                        wall_s,
                        self.idle_probe.redraws_during_idle,
                        cpu_pct_total,
                        cpu_pct_one_core,
                        cpus as usize
                    );
                }
                event_loop.exit();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(w) = &self.window else { return };
        if self.cli.bench_mode {
            if !self.bench.finished {
                w.request_redraw();
            }
            return;
        }
        let now = Instant::now();
        let mut flow = ControlFlow::Wait;
        if self.needs_redraw {
            if self.ui_state.fps_limit.interval().is_some() && now < self.next_frame_due {
                flow = ControlFlow::WaitUntil(self.next_frame_due);
            } else {
                w.request_redraw();
            }
        } else if let Some(at) = self.meter_rest_at {
            if now >= at {
                w.request_redraw();
            } else {
                flow = ControlFlow::WaitUntil(at);
            }
        } else if let Some(at) = self.decor_at {
            if now >= at {
                w.request_redraw();
            } else {
                flow = ControlFlow::WaitUntil(at);
            }
        } else if let Some(exp) = [self.ui_state.toast.as_ref().map(|t| t.2), self.ui_state.trophy_cards.wake_at()].into_iter().flatten().min() {
            if now >= exp {
                w.request_redraw();
            } else {
                flow = ControlFlow::WaitUntil(exp);
            }
        }
        // El reloj de Windows avanza aunque no haya nada más que dibujar
        if flow == ControlFlow::Wait && self.ui_state.live_clock.is_none() && !self.cli.idle_probe {
            flow = ControlFlow::WaitUntil(now + Duration::from_secs(5));
            let hm = ui::top_bar::local_hm();
            if self.clock_drawn != hm {
                self.clock_drawn = hm;
                w.request_redraw();
            }
        }
        event_loop.set_control_flow(flow);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let mut egui_consumed = false;
        if !self.cli.hide_ui
            && !self.cli.bench_mode
            && !matches!(event, WindowEvent::RedrawRequested)
        {
            if let (Some(win), Some(ew)) = (&self.window, &mut self.egui_winit) {
                let resp = ew.on_window_event(win, &event);
                egui_consumed = resp.consumed;
                if resp.repaint {
                    self.request_redraw();
                }
            }
        }

        let pointer_over_ui = !self.cli.hide_ui
            && !self.cli.bench_mode
            && (egui_consumed
                || self.egui_ctx.is_pointer_over_area()
                || self.egui_ctx.wants_pointer_input());
        let keyboard_over_ui =
            !self.cli.hide_ui && !self.cli.bench_mode && self.egui_ctx.wants_keyboard_input();

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(new_size.width, new_size.height);
                }
                self.camera.set_viewport(new_size.width, new_size.height);
                self.request_redraw();
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.ctrl_held = mods.state().control_key();
                self.shift_held = mods.state().shift_key();
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.cli.bench_mode {
                    return;
                }
                let new_px = Vec2::new(position.x as f32, position.y as f32);
                let delta = new_px - self.cursor_px;
                if delta.length() >= 1.0 {
                    self.release_county();
                    if ui::nav::mouse_moved() {
                        self.request_redraw();
                    }
                }
                if self.right_down || (self.left_down && self.ctrl_held) {
                    self.camera.orbit_drag(delta);
                    self.request_redraw();
                } else if self.left_down {
                    if (new_px - self.left_press_px).length() > 6.0 {
                        // Al arrastrar deja de seguir; G, el botón o Centrar lo retoman
                        self.ui_state.follow_player = false;
                    }
                    self.camera.pan_drag(self.cursor_px, new_px);
                    self.request_redraw();
                } else {
                    // POI hover tooltip & pin highlight when not over UI
                    let new_hov = if pointer_over_ui {
                        None
                    } else {
                        self.pick_poi_at(new_px)
                    };
                    self.hover_county((!pointer_over_ui).then_some(new_px));
                    if new_hov != self.hovered_poi {
                        self.hovered_poi = new_hov;
                        self.poi_dirty = true;
                        self.request_redraw();
                    }
                    if let Some(win) = &self.window {
                        // Frameless edge resize cursor hint
                        let sz = win.inner_size();
                        let edge = (!win.is_maximized())
                            .then(|| resize_edge_at(new_px, sz.width as f32, sz.height as f32))
                            .flatten();
                        let icon = edge.map_or(self.ui_cursor, resize_cursor);
                        self.gta_cursor.apply(event_loop, win, self.ui_state.gta.on && !pointer_over_ui, icon, self.hovered_poi.is_some());
                    }
                }
                self.cursor_px = new_px;
            }
            WindowEvent::CursorLeft { .. } => self.hover_county(None),
            WindowEvent::MouseInput { state, button, .. } => {
                if self.cli.bench_mode {
                    return;
                }
                let pressed = state == ElementState::Pressed;
                if pressed {
                    self.release_county();
                }
                match button {
                    MouseButton::Left => {
                        if pressed {
                            // Frameless window border resize
                            if let Some(win) = &self.window {
                                if !win.is_maximized() {
                                    let sz = win.inner_size();
                                    if let Some(dir) =
                                        resize_edge_at(self.cursor_px, sz.width as f32, sz.height as f32)
                                    {
                                        let _ = win.drag_resize_window(dir);
                                        return;
                                    }
                                }
                            }
                            if !pointer_over_ui {
                                self.camera.cancel_anim();
                                if self.ctrl_held {
                                    self.camera.manual_pitch = true;
                                }
                                self.left_press_px = self.cursor_px;
                                self.left_down = true;
                                // Desde acá las flechas y WASD mueven el mapa
                                self.ui_state.gta.map_keys = true;
                            }
                        } else {
                            if self.left_down
                                && !pointer_over_ui
                                && !self.ctrl_held
                                && (self.cursor_px - self.left_press_px).length() < 5.0
                            {
                                if let Some(hit_poi) = self.pick_poi_at(self.cursor_px) {
                                    self.selected_poi = Some(hit_poi);
                                    self.ui_state.location_info = None;
                                    self.ui_state.marker_editor = None;
                                } else {
                                    // Empty map click -> open Location Info Card (neighborhood + street + coords)
                                    self.selected_poi = None;
                                    self.ui_state.marker_editor = None;
                                    let (gx, gy) = self.cursor_game_xy();
                                    let neighborhood =
                                        world_data::nearest_neighborhood(&self.labels, gx, gy)
                                            .to_string();
                                    let street =
                                        self.streets.nearest(gx, gy, 70.0).map(|s| s.to_string());
                                    self.ui_state.location_info = Some(ui::LocationInfoState {
                                        x: gx,
                                        y: gy,
                                        neighborhood,
                                        street,
                                    });
                                }
                                self.poi_dirty = true;
                                self.request_redraw();
                            }
                            self.left_down = false;
                        }
                    }
                    MouseButton::Right if pressed && self.gta_back_with_mouse() => self.request_redraw(),
                    MouseButton::Right => {
                        if pressed {
                            if !pointer_over_ui {
                                self.camera.cancel_anim();
                                self.camera.manual_pitch = true;
                                self.right_down = true;
                            }
                        } else {
                            self.right_down = false;
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::Focused(on) => {
                self.focused = on;
                self.request_redraw();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if self.cli.bench_mode {
                    return;
                }
                if !pointer_over_ui {
                    let steps = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(pos) => (pos.y as f32) / 48.0,
                    };
                    if steps.abs() > 1e-4 {
                        self.release_county();
                        if self.ui_state.is_floating && self.ui_state.mini.following {
                            self.mini.goal_dist = (self.mini.goal_dist * 0.86_f32.powf(steps)).clamp(150.0, 2600.0);
                        } else {
                            self.camera.zoom_at_cursor(steps, self.cursor_px);
                        }
                        self.request_redraw();
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if self.cli.bench_mode {
                    return;
                }
                if let PhysicalKey::Code(code) = event.physical_key {
                    if event.state == ElementState::Released {
                        self.keys_held.remove(&code);
                        return;
                    }
                    // While the intro covers the map, keys only skip it
                    if self.ui_state.splash_started.is_some() && self.ui_state.splash_fade_start.is_none() {
                        if matches!(code, KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space) {
                            ui::splash::skip(&mut self.ui_state);
                            self.request_redraw();
                        }
                        return;
                    }
                    // Ctrl+V screenshot paste into open POI card (works even if note box isn't focused)
                    if self.ctrl_held && code == KeyCode::KeyV && !event.repeat {
                        if let Some(sel_idx) = self.selected_poi {
                            if let Some(id) = self.pois.items.get(sel_idx).map(|p| p.id.clone()) {
                                self.try_paste_clipboard_photo(&id);
                            }
                        }
                        return;
                    }
                    // Escape always closes topmost popup even if a text box inside it has focus
                    if code == KeyCode::Escape && !event.repeat {
                        if self.ui_state.card_big.take().is_some() {
                        } else if self.ui_state.search_open {
                            self.ui_state.search_open = false;
                            self.ui_state.search_query.clear();
                        } else if self.ui_state.lightbox_photo.is_some() {
                            self.ui_state.lightbox_photo = None;
                        } else if self.ui_state.marker_editor.is_some() {
                            self.ui_state.marker_editor = None;
                        } else if self.ui_state.show_news {
                            self.ui_state.show_news = false;
                            self.save_progress();
                        } else if self.ui_state.show_settings_modal && self.ui_state.lang_menu {
                            self.ui_state.lang_menu = false;
                        } else if self.ui_state.show_settings_modal {
                            self.ui_state.show_settings_modal = false;
                        } else if self.ui_state.show_help_modal {
                            self.ui_state.show_help_modal = false;
                        } else if self.ui_state.show_game_mods_modal {
                            self.ui_state.show_game_mods_modal = false;
                        } else if self.ui_state.show_play_setup_modal {
                            self.ui_state.show_play_setup_modal = false;
                        } else if self.ui_state.is_floating {
                            self.toggle_floating_window();
                        } else if self.ui_state.gta.page_open() {
                            self.ui_state.gta.back();
                        } else if self.selected_poi.is_some() {
                            self.selected_poi = None;
                            self.poi_dirty = true;
                        } else if self.ui_state.location_info.is_some() {
                            self.ui_state.location_info = None;
                        } else if self.ui_state.gta.on && self.ui_state.gta.map_keys {
                            self.ui_state.gta.map_keys = false;
                        }
                        self.request_redraw();
                        return;
                    }
                    if keyboard_over_ui {
                        return;
                    }
                    if !self.ui_state.is_floating && !event.repeat && matches!(code, KeyCode::KeyQ | KeyCode::KeyE) {
                        let to = self.ui_state.gta.tab.step(if code == KeyCode::KeyQ { -1 } else { 1 });
                        self.ui_state.gta.go(to);
                        self.request_redraw();
                        return;
                    }
                    // Flechas, WASD y Enter recorren el menú hasta que se toca el mapa
                    let s = &self.ui_state;
                    if !s.is_floating && (s.gta.page_open() || !s.gta.map_keys) {
                        use ui::nav::Key;
                        let key = match code {
                            KeyCode::KeyW | KeyCode::ArrowUp => Some(Key::Up),
                            KeyCode::KeyS | KeyCode::ArrowDown => Some(Key::Down),
                            KeyCode::KeyA | KeyCode::ArrowLeft => Some(Key::Left),
                            KeyCode::KeyD | KeyCode::ArrowRight => Some(Key::Right),
                            KeyCode::Enter | KeyCode::NumpadEnter if !event.repeat => Some(Key::Ok),
                            _ => None,
                        };
                        if let Some(key) = key {
                            let busy = s.show_settings_modal
                                || s.show_help_modal
                                || s.show_news
                                || s.show_game_mods_modal
                                || s.show_play_setup_modal
                                || s.confirm_reset_progress
                                || s.card_big.is_some()
                                || s.lightbox_photo.is_some();
                            if !busy {
                                ui::nav::press(key);
                                self.request_redraw();
                            }
                            return;
                        }
                    }
                    // Con una página abierta el mapa no recibe teclas
                    if self.ui_state.gta.page_open() && code != KeyCode::Comma {
                        return;
                    }
                    // Track WASD / arrow keys for smooth continuous pan
                    if matches!(
                        code,
                        KeyCode::KeyW
                            | KeyCode::KeyA
                            | KeyCode::KeyS
                            | KeyCode::KeyD
                            | KeyCode::ArrowUp
                            | KeyCode::ArrowDown
                            | KeyCode::ArrowLeft
                            | KeyCode::ArrowRight
                    ) {
                        self.keys_held.insert(code);
                        self.request_redraw();
                        return;
                    }
                    if !event.repeat {
                        // Logical '?' key (works across ES and EN keyboard layouts)
                        if matches!(event.logical_key.as_ref(), winit::keyboard::Key::Character("?")) {
                            self.ui_state.show_help_modal = !self.ui_state.show_help_modal;
                            self.ui_state.show_settings_modal = false;
                            self.request_redraw();
                            return;
                        }
                        match code {
                            KeyCode::Space => {
                                self.camera.toggle_2d_3d();
                                self.request_redraw();
                            }
                            KeyCode::KeyC => {
                                self.center_view();
                                self.request_redraw();
                            }
                            KeyCode::KeyN => {
                                // N = align North (day/night is toggled on the clock)
                                self.camera.fly_to(
                                    self.camera.target,
                                    self.camera.distance,
                                    None,
                                    0.0,
                                    0.45,
                                );
                                self.request_redraw();
                            }
                            KeyCode::KeyL => {
                                self.ui_state.show_categories = !self.ui_state.show_categories;
                                self.ui_state.gta.map_keys &= !self.ui_state.show_categories || !self.ui_state.gta.on;
                                self.request_redraw();
                            }
                            KeyCode::KeyH => {
                                self.hide_found = !self.hide_found;
                                self.poi_dirty = true;
                                self.save_progress();
                                self.request_redraw();
                            }
                            KeyCode::KeyG => {
                                self.ui_state.follow_player = !self.ui_state.follow_player;
                                self.request_redraw();
                            }
                            KeyCode::KeyT => {
                                self.ui_state.show_trail = !self.ui_state.show_trail;
                                self.request_redraw();
                            }
                            KeyCode::KeyM => {
                                let (gx, gy) = self.cursor_game_xy();
                                self.open_new_marker_editor(gx, gy);
                            }
                            KeyCode::KeyF => {
                                if self.shift_held {
                                    self.clear_waypoint();
                                } else {
                                    let (gx, gy, lbl) = if let Some(sel_idx) = self.selected_poi {
                                        let it = &self.pois.items[sel_idx];
                                        (it.x, it.y, Some(it.n.clone()))
                                    } else {
                                        let (x, y) = self.cursor_game_xy();
                                        (x, y, None)
                                    };
                                    self.set_waypoint_at(gx, gy, lbl);
                                }
                                self.request_redraw();
                            }
                            KeyCode::Comma => {
                                self.ui_state.show_settings_modal =
                                    !self.ui_state.show_settings_modal;
                                self.ui_state.show_help_modal = false;
                                self.request_redraw();
                            }
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt_f64 = (now - self.last_frame).as_secs_f64();
                // After a pause the elapsed time is not movement time: counting it made every
                // zoom or drag start with a jump of up to 0.1 s
                let dt = if self.continuous {
                    dt_f64 as f32
                } else {
                    (dt_f64 as f32).min(1.0 / 60.0)
                };
                self.last_frame = now;
                if let Some(iv) = self.ui_state.fps_limit.interval() {
                    self.next_frame_due = pacing::next_due(self.next_frame_due, now, iv);
                }
                if self.continuous {
                    self.meter.push(dt_f64 as f32);
                }
                let resting = !self.needs_redraw && self.meter_rest_at.is_some();
                self.meter_rest_at = None;
                self.decor_at = None;
                self.ui_state.fps_resting = resting;
                self.ui_state.fps_values = (self.meter.fps, self.meter.ms, self.meter.worst_ms);
                if self.ui_state.show_fps_meter {
                    self.ui_state.monitor_hz = self
                        .window
                        .as_ref()
                        .and_then(|w| w.current_monitor())
                        .and_then(|m| m.refresh_rate_millihertz())
                        .map(|mhz| mhz as f32 / 1000.0);
                }
                self.camera.dragging = self.left_down || self.right_down;

                if self.idle_probe.armed {
                    self.idle_probe.redraws_during_idle += 1;
                }

                let uploaded_any = self.drain_loaded_chunks();
                let photo_uploaded = self.photo_cache.poll_uploads(&self.egui_ctx);
                if let Some(t) = self.ui_state.gta.thumbs.as_mut().filter(|_| photo_uploaded) {
                    t.sync_user(&self.photo_cache);
                }
                if self.poi_dirty {
                    self.rebuild_poi_instances();
                }
                // Vistas del mapa para los lugares sin foto propia: dos por cuadro
                // (cuando ya están todos los edificios)
                let mut wanted = std::mem::take(&mut self.ui_state.gta.views_wanted);
                if self.full_load_ms.is_none() {
                    self.needs_redraw |= !wanted.is_empty();
                    wanted.clear();
                }
                if let (Some(r), Some(cache)) = (&mut self.renderer, &mut self.ui_state.gta.thumbs) {
                    let n = if self.cli.capture_path.is_some() { 40 } else { 2 };
                    for idx in wanted.into_iter().take(n) {
                        let it = &self.pois.items[idx];
                        // Las de Resumen se ven grandes
                        let (w, h) = if matches!(it.c.as_str(), "misterios" | "portal" | "perdibles") { (1120, 628) } else { (560, 314) };
                        let mut cam = self.camera.clone();
                        cam.set_viewport(w, h);
                        let dist = if it.c == "submarino" { 1100.0 } else { 250.0 };
                        cam.set_exact(glam::Vec3::new(it.x, it.z.max(0.0), -it.y), dist, -0.45, 0.92);
                        if let Ok(px) = r.render_map_offscreen_rgba(w, h, &cam, 1.0, 0.0, LayerVisibility::default(), true) {
                            cache.put(&self.egui_ctx, ui::gta::view_key(idx), [w as usize, h as usize], &px);
                        }
                        self.needs_redraw = true;
                    }
                }

                // Poll live vise.log telemetry events
                let mut live_moved = false;
                let mut new_trophies: Vec<&'static str> = Vec::new();
                for ev in self.live_tracker.poll_events() {
                    match ev {
                        live::LiveEvent::State(st) => {
                            live_moved |= self.ui_state.live_connected != st.live;
                            self.ui_state.live_connected = st.live;
                            let clock_before = self.ui_state.live_clock;
                            // Con el juego cerrado el registro conserva la última hora: no sirve
                            if let (true, Some(h), Some(m)) = (st.live, st.game_hour, st.game_min) {
                                self.ui_state.live_clock = Some((h, m));
                                if self.ui_state.tod_mode == ui::TodMode::Auto {
                                    self.target_day = if (6..20).contains(&h) { 1.0 } else { 0.0 };
                                }
                            } else if !st.live && clock_before.is_some() && self.clock_stopped.is_none() {
                                // Juego en pausa: su hora queda quieta un rato, no salta a la de la PC
                                self.clock_stopped = Some(Instant::now());
                            }
                            if st.live {
                                self.clock_stopped = None;
                            }
                            live_moved |= clock_before != self.ui_state.live_clock;
                            if let Some((seq, mode)) = st.wp_ack {
                                if self.last_wp_ack_seq.as_deref() != Some(seq.as_str()) {
                                    self.last_wp_ack_seq = Some(seq);
                                    let msg = if mode.eq_ignore_ascii_case("CLEAR") {
                                        i18n::tr(self.lang, "Destino quitado en GTA VI", "Waypoint cleared in GTA VI")
                                    } else {
                                        i18n::tr(self.lang, "Destino confirmado en GTA VI", "Waypoint set in GTA VI")
                                    };
                                    self.show_toast(msg, false);
                                }
                            }
                            if st.has_pos {
                                live_moved |= self.player_visual.push_sample(
                                    st.x,
                                    st.y,
                                    st.z,
                                    st.heading_deg,
                                    st.teleported,
                                );
                                let hood = world_data::nearest_neighborhood(&self.labels, st.x, st.y);
                                let status = if st.speed_kmh >= 2.0 {
                                    format!("{} · {:.0} km/h", hood.to_uppercase(), st.speed_kmh)
                                } else {
                                    hood.to_uppercase()
                                };
                                live_moved |= status != self.ui_state.live_status_text;
                                self.ui_state.live_status_text = status;
                                let radar_before = self.radar.current.as_ref().map(|r| r.poi_idx);
                                if st.live {
                                    self.radar.update(
                                        st.x,
                                        st.y,
                                        &self.pois,
                                        &self.found_ids,
                                        self.ui_state.radar_enabled,
                                        !self.cli.bench_mode,
                                    );
                                }
                                live_moved |= radar_before != self.radar.current.as_ref().map(|r| r.poi_idx);
                            }
                        }
                        live::LiveEvent::Trophy(id) => {
                            if self.found_ids.insert(trophies::key(id)) {
                                new_trophies.push(id);
                            }
                        }
                        live::LiveEvent::NewTrophy(id) => {
                            // En el minimapa no: flota sobre el juego, que ya muestra la suya
                            if self.ui_state.trophy_cards.on && !self.ui_state.is_floating {
                                if self.found_ids.insert(trophies::key(id)) {
                                    self.save_progress();
                                }
                                self.ui_state.trophy_cards.push(id);
                                live_moved = true;
                            }
                        }
                        live::LiveEvent::TrophyStyle(code) => {
                            let style = ui::trophy_card::Style::from_code(&code);
                            if style.is_some() && style != self.ui_state.trophy_cards.game {
                                self.ui_state.trophy_cards.game = style;
                                self.save_progress();
                                live_moved = true;
                            }
                        }
                        live::LiveEvent::Save(id) => {
                            use progress::SaveChange as S;
                            let msg = match self.progress.enter_save(&id, &mut self.found_ids) {
                                S::New => Some(i18n::tr(self.lang, "Partida nueva: sus coleccionables van aparte", "New save: its collectibles are kept separately")),
                                S::Back => Some(i18n::tr(self.lang, "Coleccionables de la partida cargada", "Showing the loaded save's collectibles")),
                                S::Same | S::First => None,
                            };
                            if let Some(m) = msg {
                                self.show_toast(m, false);
                            }
                            self.filters.recount(&self.pois, &self.found_ids);
                            self.poi_dirty = true;
                            // También si es la misma: el mod espera la lista
                            self.save_progress();
                            live_moved = true;
                        }
                        live::LiveEvent::PhoneFound { id, found } => {
                            if found {
                                self.found_ids.insert(id);
                            } else {
                                self.found_ids.remove(&id);
                            }
                            self.filters.recount(&self.pois, &self.found_ids);
                            self.poi_dirty = true;
                            self.save_progress();
                            live_moved = true;
                        }
                    }
                }

                if let Some(last) = new_trophies.last() {
                    self.save_progress();
                    let name = trophies::ALL.iter().find(|t| t.id == *last).map_or("", |t| t.name(self.lang));
                    let msg = match new_trophies.len() {
                        1 => format!("{}: {name}", i18n::tr(self.lang, "Trofeo ganado", "Trophy earned")),
                        n => format!("{n} {}", i18n::tr(self.lang, "trofeos marcados desde el juego", "trophies marked from the game")),
                    };
                    self.show_toast(msg, false);
                    live_moved = true;
                }

                // Simulated live telemetry for `--simular-vivo` benchmark (10 Hz Vice City loop)
                if self.cli.simulate_live {
                    self.sim_live_accum += dt;
                    if self.sim_live_accum >= 0.10 {
                        self.sim_live_accum -= 0.10;
                        self.sim_live_phase += 0.08;
                        let px = -1400.0 + self.sim_live_phase.cos() * 480.0;
                        let py = 650.0 + self.sim_live_phase.sin() * 420.0;
                        let hdg = (-self.sim_live_phase.to_degrees()).rem_euclid(360.0);
                        self.ui_state.live_connected = true;
                        self.ui_state.live_clock = Some((15, 20));
                        self.ui_state.live_status_text = "VICE CITY · 64 KM/H".to_string();
                        self.player_visual.push_sample(px, py, 8.0, hdg, false);
                        self.radar.update(
                            px,
                            py,
                            &self.pois,
                            &self.found_ids,
                            self.ui_state.radar_enabled,
                            false,
                        );
                    }
                }

                let player_interp_moving = self.player_visual.step_interp(dt);
                let following = self.ui_state.follow_player
                    && self.ui_state.live_connected
                    && self.player_visual.active
                    && !self.ui_state.is_floating;
                if following && !self.was_following && self.camera.distance > 4000.0 {
                    // Con todo el mapa a la vista no se nota que lo sigue: se acerca
                    self.camera.focus_world(
                        glam::Vec3::new(self.player_visual.disp_x, 0.0, -self.player_visual.disp_y),
                        1500.0,
                    );
                }
                self.was_following = following;
                if self.clock_stopped.is_some_and(|t| t.elapsed() > Duration::from_secs(600)) {
                    self.clock_stopped = None;
                    self.ui_state.live_clock = None;
                    if self.ui_state.tod_mode == ui::TodMode::Auto {
                        let (h, _) = ui::top_bar::local_hm();
                        self.target_day = if (6..20).contains(&h) { 1.0 } else { 0.0 };
                    }
                }
                if following {
                    self.camera.follow(glam::Vec3::new(
                        self.player_visual.disp_x,
                        0.0,
                        -self.player_visual.disp_y,
                    ));
                }

                let (cam_moving, tod_moving) = if self.cli.bench_mode {
                    if self.full_load_ms.is_some() {
                        let start = *self.bench.started_at.get_or_insert(now);
                        if let Some(prev) = self.bench.last_tick {
                            self.bench.frame_dts.push((now - prev).as_secs_f64());
                        }
                        self.bench.last_tick = Some(now);

                        let elapsed = (now - start).as_secs_f64();
                        let pose = benchmark_pose(elapsed);
                        self.camera
                            .set_exact(pose.target, pose.distance, pose.yaw, pose.pitch);
                        self.day = pose.day;
                        self.dusk = pose.dusk;

                        if elapsed >= BENCH_DURATION_SECS && !self.bench.finished {
                            self.bench.finished = true;
                            if let Some(renderer) = &self.renderer {
                                let report_path = self
                                    .cli
                                    .bench_output
                                    .clone()
                                    .unwrap_or_else(|| PathBuf::from("resultados/medicion.json"));
                                match MedicionReport::compute_and_save(
                                    &report_path,
                                    renderer.config.width,
                                    renderer.config.height,
                                    renderer.adapter_name.clone(),
                                    renderer.present_mode_name.clone(),
                                    elapsed,
                                    &self.bench.frame_dts,
                                    self.first_frame_ms.unwrap_or(0.0),
                                    self.full_load_ms.unwrap_or(0.0),
                                    self.manifest.total_chunks(),
                                    renderer.poi_instance_count,
                                ) {
                                    Ok(rep) => {
                                        println!(
                                            "Medición guardada en {}: avg={:.2} FPS, 1%_low={:.2} FPS, primer_cuadro={:.1} ms, carga_total={:.1} ms, mem={:.1} MB (pico {:.1} MB), GPU={}",
                                            report_path.display(),
                                            rep.fps_promedio,
                                            rep.fps_1_porciento_mas_lento,
                                            rep.tiempo_primer_cuadro_ms,
                                            rep.tiempo_carga_completa_ms,
                                            rep.memoria_proceso_mb,
                                            rep.memoria_pico_mb,
                                            rep.gpu
                                        );
                                    }
                                    Err(e) => eprintln!("Error guardando medicion.json: {e}"),
                                }
                            }
                            event_loop.exit();
                            return;
                        }
                    }
                    (true, true)
                } else {
                    let fwd = (if self.keys_held.contains(&KeyCode::KeyW)
                        || self.keys_held.contains(&KeyCode::ArrowUp)
                    {
                        1.0
                    } else {
                        0.0
                    }) - (if self.keys_held.contains(&KeyCode::KeyS)
                        || self.keys_held.contains(&KeyCode::ArrowDown)
                    {
                        1.0
                    } else {
                        0.0
                    });
                    let rgt = (if self.keys_held.contains(&KeyCode::KeyD)
                        || self.keys_held.contains(&KeyCode::ArrowRight)
                    {
                        1.0
                    } else {
                        0.0
                    }) - (if self.keys_held.contains(&KeyCode::KeyA)
                        || self.keys_held.contains(&KeyCode::ArrowLeft)
                    {
                        1.0
                    } else {
                        0.0
                    });
                    let wasd_moved = self.camera.pan_wasd(fwd, rgt, dt);
                    let cam_moved = self.camera.update(dt) || wasd_moved;
                    (cam_moved, self.update_day_night(dt))
                };

                let cam_moving = self.update_minimap(dt) || cam_moving;

                // Update nearest street label when zoomed below 3200m and camera moved > 3m
                if self.camera.distance < 3200.0 && self.layers.roads {
                    let cur_xy = if self.ui_state.is_floating && self.ui_state.mini.following {
                        // En el minimapa vale la calle del jugador, no la del centro
                        Vec2::new(self.player_visual.disp_x, self.player_visual.disp_y)
                    } else {
                        Vec2::new(self.camera.target.x, -self.camera.target.z)
                    };
                    if (cur_xy - self.last_street_query_pos).length_squared() > 9.0 {
                        self.last_street_query_pos = cur_xy;
                        let max_d = (self.camera.distance * 0.06 + 22.0).min(90.0);
                        self.current_street = self
                            .streets
                            .nearest(cur_xy.x, cur_xy.y, max_d)
                            .map(|s| s.to_string());
                    }
                } else {
                    self.current_street = None;
                    self.last_street_query_pos = Vec2::splat(f32::INFINITY);
                }

                // Update county shade smooth fade (time-based)
                let shade_animating = if let Some(renderer) = &mut self.renderer {
                    renderer.update_county_shade(
                        dt,
                        self.camera.distance,
                        self.selected_county.as_deref(),
                        self.hovered_county.as_deref(),
                        self.layers.borders,
                    )
                } else {
                    false
                };

                // Run egui pass if UI is visible
                let mut ui_repaint = false;
                let egui_frame_data = if !self.cli.hide_ui {
                    if let (Some(win), Some(ew), Some(renderer)) =
                        (&self.window, &mut self.egui_winit, &self.renderer)
                    {
                        let raw_input = ew.take_egui_input(win);
                        let loaded = renderer.chunks.len();
                        let total = self.manifest.total_chunks();
                        let vis_pois = renderer.poi_instance_count;
                        let mut actions = ui::UiActions::default();
                        let news_open = self.ui_state.show_news;

                        let proxy_for_photo = self.proxy.clone();
                        let on_photo_ready: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                            let _ = proxy_for_photo.send_event(AppEvent::PhotoReady);
                        });
                        let is_maximized = win.is_maximized();
                        let record_layout = self.cli.positions_path.is_some();
                        if let Ok(mut m) = ui::kit::MEASURE.lock()
                            && let Some(v) = m.as_mut()
                        {
                            v.clear();
                        }
                        let full_output = self.egui_ctx.run(raw_input, |ctx| {
                            actions = ui::build_ui(
                                ctx,
                                &mut self.ui_state,
                                &self.data_dir,
                                self.lang,
                                &self.i18n,
                                &self.pois,
                                &mut self.filters,
                                &self.chains,
                                &mut self.photo_cache,
                                &on_photo_ready,
                                &self.found_ids,
                                self.hide_found,
                                &self.atlas,
                                &self.labels,
                                &self.streets,
                                &self.counties,
                                &mut self.layers,
                                self.current_street.as_deref(),
                                self.selected_poi,
                                self.hovered_poi,
                                &self.markers,
                                self.waypoint.as_ref(),
                                &self.player_visual,
                                self.radar.current.as_ref(),
                                &self.mod_status,
                                &self.camera,
                                self.day,
                                is_maximized,
                                record_layout,
                                loaded,
                                total,
                                vis_pois,
                            );
                        });

                        let icon = match full_output.platform_output.cursor_icon {
                            egui::CursorIcon::PointingHand => CursorIcon::Pointer,
                            egui::CursorIcon::Text => CursorIcon::Text,
                            egui::CursorIcon::ZoomIn => CursorIcon::ZoomIn,
                            egui::CursorIcon::ZoomOut => CursorIcon::ZoomOut,
                            egui::CursorIcon::Grab => CursorIcon::Grab,
                            egui::CursorIcon::Grabbing => CursorIcon::Grabbing,
                            _ => CursorIcon::Default,
                        };
                        // egui solo guarda el pedido: el cursor lo pone siempre `gta_cursor`
                        let mut platform = full_output.platform_output;
                        platform.cursor_icon = egui::CursorIcon::Default;
                        ew.handle_platform_output(win, platform);
                        self.ui_cursor = icon;
                        // egui repone la flecha cada vez que el mouse entra a la ventana
                        self.gta_cursor.forget();
                        let sz = win.inner_size();
                        if win.is_maximized() || resize_edge_at(self.cursor_px, sz.width as f32, sz.height as f32).is_none() {
                            self.gta_cursor.apply(event_loop, win, self.ui_state.gta.on && !self.egui_ctx.is_pointer_over_area(), icon, self.hovered_poi.is_some());
                        }
                        // egui is still animating something (e.g. the smooth panel scroll)
                        if full_output
                            .viewport_output
                            .get(&egui::ViewportId::ROOT)
                            .is_some_and(|v| v.repaint_delay.is_zero())
                        {
                            ui_repaint = true;
                        }
                        let ppp = full_output.pixels_per_point;
                        let names = self.egui_ctx.tessellate(std::mem::take(&mut self.ui_state.name_shapes), ppp);
                        let mut below = full_output.shapes;
                        let cut = below
                            .iter()
                            .position(|c| ui::kit::is_backdrop(&c.shape))
                            .unwrap_or(below.len());
                        let above = below.split_off(cut);
                        let main_tris = self.egui_ctx.tessellate(below, ppp);
                        let over = self.egui_ctx.tessellate(above, ppp);
                        let size = win.inner_size();
                        let screen_desc = egui_wgpu::ScreenDescriptor {
                            size_in_pixels: [size.width.max(1), size.height.max(1)],
                            pixels_per_point: ppp,
                        };

                        if let Some(cid) = actions.jump_county {
                            if let Some(c) = self.counties.counties.iter().find(|c| c.id == cid) {
                                // Always flat and facing north, with the whole county in view:
                                // 3D only appears when the user zooms in
                                let scale = self
                                    .window
                                    .as_ref()
                                    .map(|w| w.scale_factor() as f32)
                                    .unwrap_or(1.0);
                                let left = if self.ui_state.show_categories { ui::gta::PANEL_R } else { 0.0 };
                                let (target, dist) = self
                                    .counties
                                    .frame_2d(
                                        &cid,
                                        self.camera.viewport,
                                        left * scale,
                                        60.0 * scale,
                                        camera::FOV_Y_DEG.to_radians(),
                                    )
                                    .unwrap_or((
                                        glam::Vec3::new(c.view.x, 0.0, -c.view.y),
                                        c.view.d,
                                    ));
                                self.camera.force_2d = false;
                                self.ui_state.follow_player = false;
                                self.camera.fly_to(target, dist, None, 0.0, 0.72);
                                self.selected_county = Some(cid);
                                ui_repaint = true;
                            }
                        }
                        if news_open && !self.ui_state.show_news {
                            self.save_progress(); // vistas: no se abren más solas
                        }
                        if let Some(limit) = actions.set_fps_limit {
                            // `renderer` is not borrowed here; takes effect on this same frame
                            self.apply_fps_limit(limit);
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if let Some(new_lang) = actions.set_lang {
                            self.lang = new_lang;
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if actions.toggle_wifi_host {
                            if self.wifi_host.is_running() {
                                self.wifi_host.stop();
                                self.ui_state.host_running = false;
                                self.ui_state.host_phone = None;
                                self.show_toast(
                                    i18n::tr(self.lang, "Host Wi-Fi detenido", "Wi-Fi Host stopped"),
                                    false,
                                );
                            } else {
                                let port = self
                                    .ui_state
                                    .host_port_text
                                    .trim()
                                    .parse::<u16>()
                                    .ok()
                                    .filter(|&p| p >= 1024)
                                    .unwrap_or(8787);
                                self.host_cfg.port = port;
                                self.host_cfg.auto_start = self.ui_state.host_autostart;
                                if self.persist_changes {
                                    self.host_cfg.save(&self.user_dir);
                                }
                                let sync_proxy = self.proxy.clone();
                                match self.wifi_host.start(
                                    "0.0.0.0",
                                    port,
                                    self.data_dir.clone(),
                                    self.user_dir.clone(),
                                    self.host_game_dir.clone(),
                                    self.live_tracker.shared_state.clone(),
                                    Arc::new(move || {
                                        let _ = sync_proxy.send_event(AppEvent::HostProgressSynced);
                                    }),
                                    phone_events(&self.proxy),
                                ) {
                                    Ok(actual_port) => {
                                        let ip = wifi_host::detect_lan_ip();
                                        self.ui_state.host_running = true;
                                        self.ui_state.host_url_display =
                                            format!("http://{ip}:{actual_port}");
                                        self.show_toast(
                                            &format!(
                                                "{} http://{ip}:{actual_port}",
                                                i18n::tr(self.lang, "Host Wi-Fi activo en", "Wi-Fi Host active at")
                                            ),
                                            false,
                                        );
                                    }
                                    Err(e) => self.show_toast(&e, true),
                                }
                            }
                            ui_repaint = true;
                        }
                        if actions.open_firewall_port {
                            let port = self
                                .ui_state
                                .host_port_text
                                .trim()
                                .parse::<u16>()
                                .unwrap_or(self.host_cfg.port);
                            match wifi_host::request_open_firewall_port(port) {
                                Ok(()) => self.show_toast(
                                    i18n::tr(
                                        self.lang,
                                        "Se abrió la solicitud de permisos de Windows Firewall",
                                        "Windows Firewall elevation prompt opened",
                                    ),
                                    false,
                                ),
                                Err(e) => self.show_toast(&e, true),
                            }
                            ui_repaint = true;
                        }
                        if actions.check_updates {
                            self.ui_state.upd_status_srv =
                                i18n::tr(self.lang, "Comprobando...", "Checking...").to_string();
                            let up_proxy = self.proxy.clone();
                            std::thread::spawn(move || {
                                let res = updater::check_release_manifest(&updater::base_url());
                                let _ = up_proxy.send_event(AppEvent::UpdateCheckDone(res, true));
                            });
                            ui_repaint = true;
                        }
                        if actions.install_update && !self.ui_state.upd_busy {
                            self.start_update();
                            ui_repaint = true;
                        }
                        if actions.toggle_floating {
                            self.toggle_floating_window();
                            ui_repaint = true;
                        }
                        if let Some(op) = actions.set_float_opacity {
                            if let Some(ref w) = self.window {
                                win_native::set_window_opacity(w, op);
                            }
                            ui_repaint = true;
                        }
                        if actions.settings_changed {
                            self.host_cfg.auto_start = self.ui_state.host_autostart;
                            if self.persist_changes {
                                self.host_cfg.save(&self.user_dir);
                            }
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if actions.fps_meter_changed {
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if actions.layers_changed {
                            ui_repaint = true;
                        }
                        if actions.pois_changed {
                            self.poi_dirty = true;
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if let Some(idx) = actions.toggle_found_poi {
                            self.toggle_found_item(idx);
                            ui_repaint = true;
                        }
                        if let Some(id) = actions.toggle_trophy {
                            let key = trophies::key(id);
                            if !self.found_ids.remove(&key) {
                                self.found_ids.insert(key);
                            }
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if actions.toggle_hide_found {
                            self.hide_found = !self.hide_found;
                            self.poi_dirty = true;
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if let Some(idx) = actions.select_poi {
                            self.selected_poi = Some(idx);
                            self.poi_dirty = true;
                            ui_repaint = true;
                        }
                        if actions.close_poi {
                            self.selected_poi = None;
                            self.poi_dirty = true;
                            ui_repaint = true;
                        }
                        if let Some(idx) = actions.fly_to_poi {
                            if let Some(item) = self.pois.items.get(idx) {
                                self.ui_state.follow_player = false;
                                self.camera.focus_world(item.world_pos(), 750.0);
                                ui_repaint = true;
                            }
                        }
                        if let Some((wp, dist)) = actions.fly_to_world {
                            self.ui_state.follow_player = false;
                            self.camera.focus_world(wp, dist);
                            ui_repaint = true;
                        }
                        if actions.start_portal_tour {
                            if let Some(list) = self.chains.chains.get("portal") {
                                let target_idx = list
                                    .iter()
                                    .copied()
                                    .find(|&i| !self.found_ids.contains(&self.pois.items[i].id))
                                    .or_else(|| list.first().copied());
                                if let Some(idx) = target_idx {
                                    self.selected_poi = Some(idx);
                                    self.poi_dirty = true;
                                    let wp = self.pois.items[idx].world_pos();
                                    self.ui_state.follow_player = false;
                                    self.camera.focus_world(wp, 1650.0);
                                    ui_repaint = true;
                                }
                            }
                        }
                        if let Some(mkey) = actions.open_mystery_chain {
                            if let Some(list) = self.chains.chains.get(&mkey) {
                                let target_idx = list
                                    .iter()
                                    .copied()
                                    .find(|&i| !self.found_ids.contains(&self.pois.items[i].id))
                                    .or_else(|| list.first().copied());
                                if let Some(idx) = target_idx {
                                    self.filters.show_poi(&self.pois.items[idx]);
                                    self.selected_poi = Some(idx);
                                    self.poi_dirty = true;
                                    let wp = self.pois.items[idx].world_pos();
                                    self.ui_state.follow_player = false;
                                    self.camera.focus_world(wp, 1350.0);
                                    self.save_progress();
                                    ui_repaint = true;
                                }
                            }
                        }
                        if actions.find_nearest_unfound {
                            if let Some(idx) = self.find_nearest_unfound_poi() {
                                self.selected_poi = Some(idx);
                                self.poi_dirty = true;
                                let wp = self.pois.items[idx].world_pos();
                                self.ui_state.follow_player = false;
                                self.camera.focus_world(wp, 1000.0);
                                ui_repaint = true;
                            }
                        }
                        if actions.cycle_tod_mode {
                            use ui::TodMode;
                            self.ui_state.tod_mode = match self.ui_state.tod_mode {
                                TodMode::Auto => TodMode::Day,
                                TodMode::Day => TodMode::Night,
                                TodMode::Night => TodMode::Auto,
                            };
                            self.target_day = match self.ui_state.tod_mode {
                                TodMode::Day => 1.0,
                                TodMode::Night => 0.0,
                                TodMode::Auto => {
                                    let (hh, _) = ui::top_bar::local_hm();
                                    if (6..20).contains(&hh) { 1.0 } else { 0.0 }
                                }
                            };
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if actions.align_north {
                            self.camera.fly_to(
                                self.camera.target,
                                self.camera.distance,
                                None,
                                0.0,
                                0.45,
                            );
                            ui_repaint = true;
                        }
                        if actions.import_progress {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Progreso JSON", &["json"])
                                .pick_file()
                            {
                                if let Ok(text) = std::fs::read_to_string(&path) {
                                    if let Some(loaded_p) = UserProgress::from_text(&text) {
                                        // Added to what is here: importing never takes anything away
                                        let amap = build_alias_map(&self.pois);
                                        self.found_ids
                                            .extend(resolve_found_with_aliases(&loaded_p.found, &amap));
                                        self.join_notes_and_markers(&loaded_p);
                                        self.filters.recount(&self.pois, &self.found_ids);
                                        self.poi_dirty = true;
                                        self.save_progress();
                                        ui_repaint = true;
                                    }
                                }
                            }
                        }
                        if actions.export_progress {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_file_name("leonida_progreso.json")
                                .add_filter("Progreso JSON", &["json"])
                                .save_file()
                            {
                                self.progress.sync_from_state(
                                    &self.found_ids,
                                    &self.filters.enabled_cats,
                                    &self.filters.off_sf,
                                    self.hide_found,
                                    self.target_day,
                                );
                                let _ = self.progress.save_atomic(&path);
                            }
                        }
                        if actions.reset_progress {
                            self.found_ids.clear();
                            self.filters.recount(&self.pois, &self.found_ids);
                            self.poi_dirty = true;
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if actions.drag_window {
                            if let Some(w) = &self.window {
                                let _ = w.drag_window();
                            }
                        }
                        if actions.minimize_window {
                            if let Some(w) = &self.window {
                                w.set_minimized(true);
                            }
                        }
                        if actions.toggle_maximize {
                            if let Some(w) = &self.window {
                                w.set_maximized(!w.is_maximized());
                            }
                        }
                        if actions.close_window {
                            event_loop.exit();
                            return;
                        }
                        if actions.toggle_2d_3d {
                            self.camera.toggle_2d_3d();
                            ui_repaint = true;
                        }
                        if actions.center_camera {
                            self.center_view();
                            ui_repaint = true;
                        }
                        if actions.open_add_marker {
                            let (gx, gy) = (self.camera.target.x, -self.camera.target.z);
                            self.open_new_marker_editor(gx, gy);
                            ui_repaint = true;
                        }
                        if let Some((gx, gy)) = actions.open_add_marker_at {
                            self.open_new_marker_editor(gx, gy);
                            ui_repaint = true;
                        }
                        if let Some(idx) = actions.open_edit_marker {
                            if let Some(m) = self.markers.get(idx).cloned() {
                                self.selected_poi = None;
                                self.ui_state.location_info = None;
                                self.ui_state.marker_editor = Some(ui::MarkerEditorState {
                                    x: m.x,
                                    y: m.y,
                                    idx: Some(idx),
                                    is_wp: false,
                                    name: m.name,
                                    color: m.c,
                                    focus_input: true,
                                    pinned_center: false,
                                });
                                ui_repaint = true;
                            }
                        }
                        if actions.open_edit_waypoint {
                            if let Some(wp) = self.waypoint.clone() {
                                self.selected_poi = None;
                                self.ui_state.location_info = None;
                                self.ui_state.marker_editor = Some(ui::MarkerEditorState {
                                    x: wp.x,
                                    y: wp.y,
                                    idx: None,
                                    is_wp: true,
                                    name: wp.label,
                                    color: ui::markers::MARKER_COLORS[0].to_string(),
                                    focus_input: false,
                                    pinned_center: false,
                                });
                                ui_repaint = true;
                            }
                        }
                        if let Some((idx_opt, mk)) = actions.save_marker {
                            if let Some(i) = idx_opt {
                                if i < self.markers.len() {
                                    self.markers[i] = mk;
                                }
                            } else {
                                self.markers.push(mk);
                            }
                            self.ui_state.show_markers = true;
                            self.save_progress();
                            self.show_toast("Marcador guardado", false);
                            ui_repaint = true;
                        }
                        if let Some(i) = actions.delete_marker {
                            if i < self.markers.len() {
                                self.markers.remove(i);
                                self.save_progress();
                                self.show_toast("Marcador borrado", false);
                                ui_repaint = true;
                            }
                        }
                        if let Some((wx, wy)) = actions.set_waypoint {
                            self.set_waypoint_at(wx, wy, None);
                            ui_repaint = true;
                        }
                        if actions.clear_waypoint {
                            self.clear_waypoint();
                            ui_repaint = true;
                        }
                        if actions.clear_trail {
                            self.player_visual.clear_trail();
                            self.show_toast(
                                i18n::tr(self.lang, "Estela borrada", "Trail cleared"),
                                false,
                            );
                            ui_repaint = true;
                        }
                        if actions.center_on_player && self.ui_state.is_floating {
                            self.mini.free = false;
                            ui_repaint = true;
                        } else if actions.center_on_player && self.player_visual.active {
                            self.ui_state.follow_player = true;
                            self.camera.focus_world(
                                glam::Vec3::new(
                                    self.player_visual.disp_x,
                                    0.0,
                                    -self.player_visual.disp_y,
                                ),
                                1200.0,
                            );
                            ui_repaint = true;
                        }
                        if actions.dismiss_radar {
                            self.radar.dismiss_current(&self.pois);
                            ui_repaint = true;
                        }
                        if actions.open_game_mods_modal {
                            self.mod_status = mods::compute_status(&self.game_cfg, None);
                            self.ui_state.show_game_mods_modal = true;
                            ui_repaint = true;
                        }
                        if actions.pick_vise_folder {
                            let mut dlg = rfd::FileDialog::new()
                                .set_title("Elegí la carpeta de VISE / GTA VI (ej. vodka-win64)");
                            let cur = PathBuf::from(&self.game_cfg.vise_dir);
                            if cur.is_dir() {
                                dlg = dlg.set_directory(&cur);
                            }
                            if let Some(chosen) = dlg.pick_folder() {
                                self.game_cfg.vise_dir = chosen.to_string_lossy().to_string();
                                if self.persist_changes {
                                    let _ = self.game_cfg.save(&self.user_dir);
                                }
                                *self.host_game_dir.lock().unwrap() = chosen.clone();
                                self.live_tracker.set_game_dir(chosen);
                                self.mod_status = mods::compute_status(&self.game_cfg, None);
                                self.ui_state.mod_status_label = if self.mod_status.all_ready() {
                                    i18n::tr(self.lang, "MOD LISTO", "MOD READY").to_string()
                                } else {
                                    i18n::tr(self.lang, "CONFIGURAR MOD", "SETUP MOD").to_string()
                                };
                                self.show_toast(
                                    i18n::tr(self.lang, "Carpeta del juego actualizada", "Game folder updated"),
                                    false,
                                );
                                ui_repaint = true;
                            }
                        }
                        if actions.pick_game_exe {
                            let mut dlg = rfd::FileDialog::new()
                                .set_title("Elegí el .exe de GTA VI o del launcher")
                                .add_filter("Programa (.exe)", &["exe"]);
                            let cur = PathBuf::from(&self.game_cfg.vise_dir);
                            if cur.is_dir() {
                                dlg = dlg.set_directory(&cur);
                            }
                            if let Some(chosen) = dlg.pick_file() {
                                self.game_cfg.game_exe = chosen.to_string_lossy().to_string();
                                if self.persist_changes {
                                    let _ = self.game_cfg.save(&self.user_dir);
                                }
                                self.mod_status = mods::compute_status(&self.game_cfg, None);
                                self.show_toast(
                                    i18n::tr(self.lang, "Programa del juego guardado", "Game executable saved"),
                                    false,
                                );
                                ui_repaint = true;
                            }
                        }
                        if actions.launch_game {
                            let dir = PathBuf::from(&self.mod_status.vise_dir);
                            if let Some(exe) = mods::resolve_game_exe(&self.game_cfg, &dir) {
                                match mods::launch_game(&exe) {
                                    Ok(name) => {
                                        self.ui_state.show_play_setup_modal = false;
                                        self.show_toast(
                                            &format!("{} {name}", i18n::tr(self.lang, "Abriendo", "Launching")),
                                            false,
                                        );
                                    }
                                    Err(e) => self.show_toast(&e, true),
                                }
                            } else {
                                self.ui_state.show_play_setup_modal = true;
                            }
                            ui_repaint = true;
                        }
                        if actions.install_tracker_mod {
                            let dir = PathBuf::from(&self.mod_status.vise_dir);
                            let pics = self.data_dir.join("mod_trofeos");
                            let (photo_dir, names) = (self.data_dir.join("fotos"), self.pois.phone_photos());
                            let photos = mods::PhonePhotos { dir: &photo_dir, names: &names };
                            let done = mods::install_tracker_mod(&dir, &self.found_ids, self.lang.code(), photos).and_then(|()| {
                                if self.game_cfg.trophies { mods::install_trophies_mod(&dir, &pics) } else { Ok(()) }
                            }).and_then(|()| {
                                if self.game_cfg.collectibles { mods::install_collectibles_mod(&dir) } else { Ok(()) }
                            });
                            match done {
                                Ok(()) => {
                                    self.live_tracker.set_game_dir(dir);
                                    self.sync_to_game();
                                    self.mod_status = mods::compute_status(&self.game_cfg, None);
                                    self.ui_state.mod_status_label = if self.mod_status.all_ready() {
                                        i18n::tr(self.lang, "MOD LISTO", "MOD READY").to_string()
                                    } else {
                                        i18n::tr(self.lang, "CONFIGURAR MOD", "SETUP MOD").to_string()
                                    };
                                    self.show_toast(
                                        i18n::tr(self.lang, "Mapa en vivo instalado", "Live map installed"),
                                        false,
                                    );
                                }
                                Err(e) => self.show_toast(&e, true),
                            }
                            ui_repaint = true;
                        }
                        if actions.toggle_trophies_mod {
                            let dir = PathBuf::from(&self.mod_status.vise_dir);
                            let pics = self.data_dir.join("mod_trofeos");
                            let on = !self.game_cfg.trophies;
                            // Sin el mapa en vivo puesto, solo queda elegido para cuando se instale
                            let done = if !on {
                                mods::uninstall_trophies_mod(&dir, &pics)
                            } else if self.mod_status.mod_installed {
                                mods::install_trophies_mod(&dir, &pics)
                            } else {
                                Ok(())
                            };
                            match done {
                                Ok(()) => {
                                    self.game_cfg.trophies = on;
                                    if self.persist_changes {
                                        let _ = self.game_cfg.save(&self.user_dir);
                                    }
                                    self.mod_status = mods::compute_status(&self.game_cfg, None);
                                    self.ui_state.mod_status_label = if self.mod_status.all_ready() {
                                        i18n::tr(self.lang, "MOD LISTO", "MOD READY").to_string()
                                    } else {
                                        i18n::tr(self.lang, "CONFIGURAR MOD", "SETUP MOD").to_string()
                                    };
                                    if self.mod_status.mod_installed {
                                        self.show_toast(
                                            if on {
                                                i18n::tr(self.lang, "Avisos de trofeos activados. Si el juego está abierto, reinicialo", "Trophy alerts on. If the game is open, restart it")
                                            } else {
                                                i18n::tr(self.lang, "Avisos de trofeos desactivados. Si el juego está abierto, reinicialo", "Trophy alerts off. If the game is open, restart it")
                                            },
                                            false,
                                        );
                                    }
                                }
                                Err(e) => self.show_toast(&e, true),
                            }
                            ui_repaint = true;
                        }
                        if actions.toggle_collectibles_mod {
                            let dir = PathBuf::from(&self.mod_status.vise_dir);
                            let on = !self.game_cfg.collectibles;
                            let done = if !on {
                                mods::uninstall_collectibles_mod(&dir)
                            } else if self.mod_status.mod_installed {
                                mods::install_collectibles_mod(&dir)
                            } else {
                                Ok(())
                            };
                            match done {
                                Ok(()) => {
                                    self.game_cfg.collectibles = on;
                                    if self.persist_changes {
                                        let _ = self.game_cfg.save(&self.user_dir);
                                    }
                                    self.sync_to_game();
                                    self.mod_status = mods::compute_status(&self.game_cfg, None);
                                    self.ui_state.mod_status_label = if self.mod_status.all_ready() {
                                        i18n::tr(self.lang, "MOD LISTO", "MOD READY").to_string()
                                    } else {
                                        i18n::tr(self.lang, "CONFIGURAR MOD", "SETUP MOD").to_string()
                                    };
                                    if self.mod_status.mod_installed {
                                        let msg = if on {
                                            i18n::tr(self.lang, "Coleccionables en el minimapa activados. Si el juego está abierto, reinicialo", "Minimap collectibles on. If the game is open, restart it")
                                        } else {
                                            i18n::tr(self.lang, "Coleccionables en el minimapa desactivados. Si el juego está abierto, reinicialo", "Minimap collectibles off. If the game is open, restart it")
                                        };
                                        self.show_toast(msg, false);
                                    }
                                }
                                Err(e) => self.show_toast(&e, true),
                            }
                            ui_repaint = true;
                        }
                        if actions.uninstall_tracker_mod {
                            let dir = PathBuf::from(&self.mod_status.vise_dir);
                            let pics = self.data_dir.join("mod_trofeos");
                            match mods::uninstall_tracker_mod(&dir).and_then(|()| mods::uninstall_trophies_mod(&dir, &pics)).and_then(|()| mods::uninstall_collectibles_mod(&dir)) {
                                Ok(()) => {
                                    self.mod_status = mods::compute_status(&self.game_cfg, None);
                                    self.ui_state.mod_status_label = i18n::tr(self.lang, "CONFIGURAR MOD", "SETUP MOD").to_string();
                                    self.show_toast(
                                        i18n::tr(self.lang, "Mod desinstalado", "Mod uninstalled"),
                                        false,
                                    );
                                }
                                Err(e) => self.show_toast(&e, true),
                            }
                            ui_repaint = true;
                        }
                        if actions.install_phone_mod {
                            let dir = PathBuf::from(&self.mod_status.vise_dir);
                            let (photo_dir, names) = (self.data_dir.join("fotos"), self.pois.phone_photos());
                            let photos = mods::PhonePhotos { dir: &photo_dir, names: &names };
                            match mods::install_phone_mod(&dir, &self.found_ids, self.lang.code(), photos) {
                                Ok(()) => {
                                    self.sync_to_game();
                                    self.mod_status = mods::compute_status(&self.game_cfg, None);
                                    self.show_toast(
                                        i18n::tr(self.lang, "App del teléfono instalada", "Phone app installed"),
                                        false,
                                    );
                                }
                                Err(e) => self.show_toast(&e, true),
                            }
                            ui_repaint = true;
                        }
                        if actions.uninstall_phone_mod {
                            let dir = PathBuf::from(&self.mod_status.vise_dir);
                            match mods::uninstall_phone_mod(&dir) {
                                Ok(()) => {
                                    self.mod_status = mods::compute_status(&self.game_cfg, None);
                                    self.show_toast(
                                        i18n::tr(self.lang, "App del teléfono desinstalada", "Phone app uninstalled"),
                                        false,
                                    );
                                }
                                Err(e) => self.show_toast(&e, true),
                            }
                            ui_repaint = true;
                        }
                        if let Some((poi_id, note_txt)) = actions.note_changed {
                            self.ui_state.poi_notes_draft.insert(poi_id, note_txt);
                            self.save_progress();
                            ui_repaint = true;
                        }
                        if let Some(poi_id) = actions.attach_poi_photo {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Imagen", &["png", "jpg", "jpeg", "webp", "bmp"])
                                .pick_file()
                            {
                                let proxy = self.proxy.clone();
                                self.photo_cache.save_user_photo_from_file(
                                    &poi_id,
                                    path,
                                    move || {
                                        let _ = proxy.send_event(AppEvent::PhotoReady);
                                    },
                                );
                                self.show_toast("Foto de referencia guardada", false);
                                ui_repaint = true;
                            }
                        }
                        if let Some(poi_id) = actions.delete_poi_photo {
                            if self.photo_cache.delete_user_photo(&poi_id).is_ok() {
                                if let Some(t) = self.ui_state.gta.thumbs.as_mut() {
                                    t.sync_user(&self.photo_cache);
                                }
                                self.show_toast("Captura borrada", false);
                            }
                            ui_repaint = true;
                        }

                        Some(renderer::UiFrame {
                            names,
                            main: main_tris,
                            over,
                            textures: full_output.textures_delta,
                            screen: screen_desc,
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };

                if self.poi_dirty {
                    self.rebuild_poi_instances();
                }

                let dpi_scale = self
                    .window
                    .as_ref()
                    .map(|w| w.scale_factor() as f32)
                    .unwrap_or(1.0);
                let layers = if self.ui_state.is_floating {
                    LayerVisibility { buildings: false, borders: false, ..self.layers }
                } else {
                    self.layers
                };
                if let Some(renderer) = &mut self.renderer {
                    renderer.mini = self.ui_state.is_floating;
                    match renderer.render(
                        &self.camera,
                        self.day,
                        self.dusk,
                        layers,
                        dpi_scale,
                        egui_frame_data.as_ref(),
                    ) {
                        Ok(()) => {
                            if self.first_frame_ms.is_none() {
                                self.first_frame_ms =
                                    Some(self.process_start.elapsed().as_secs_f64() * 1000.0);
                            }
                        }
                        Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                            let size = self.window.as_ref().unwrap().inner_size();
                            renderer.resize(size.width, size.height);
                        }
                        Err(e) => eprintln!("Error render: {e:?}"),
                    }

                    if self.full_load_ms.is_some() && !self.capture_done {
                        if self.cli.flicker_probe {
                            self.capture_done = true;
                            let report_path = self
                                .cli
                                .bench_output
                                .clone()
                                .unwrap_or_else(|| PathBuf::from("resultados/parpadeo.json"));
                            if let Err(e) = flicker::run_flicker_suite(
                                renderer,
                                &self.cli.flicker_phase,
                                self.cli.flicker_captures.as_deref(),
                                &report_path,
                            ) {
                                eprintln!("Error en --parpadeo: {e}");
                            }
                            event_loop.exit();
                            return;
                        }
                        let wants_capture =
                            self.cli.capture_path.is_some() || self.cli.positions_path.is_some();
                        if wants_capture {
                            let waiting_photo = self.photo_cache.is_loading_any();
                            if !waiting_photo {
                                self.capture_frames_after_load += 1;
                            }
                            let needed = if self.cli.preset_county.is_some() || self.cli.hover_county.is_some() { 25 } else { 3 };
                            if !waiting_photo && self.capture_frames_after_load >= needed {
                                if let Some(ref pos_path) = self.cli.positions_path {
                                    if let Ok(m) = ui::kit::MEASURE.lock()
                                        && let Some(v) = m.as_ref()
                                    {
                                        let t: String = v
                                            .iter()
                                            .map(|(r, s)| format!("{} {} {} {}\t{s}\n", r.min.x, r.min.y, r.width(), r.height()))
                                            .collect();
                                        let _ = std::fs::write(pos_path.with_extension("botones.txt"), t);
                                    }
                                    match self.ui_state.recorder.save_to_file(pos_path) {
                                        Ok(()) => println!(
                                            "Posiciones guardadas en {} ({} elementos)",
                                            pos_path.display(),
                                            self.ui_state.recorder.items.len()
                                        ),
                                        Err(e) => eprintln!("Error guardando posiciones: {e}"),
                                    }
                                }
                                if let Some(ref cap_path) = self.cli.capture_path {
                                    match renderer.capture_png(
                                        cap_path,
                                        &self.camera,
                                        self.day,
                                        self.dusk,
                                        layers,
                                        dpi_scale,
                                        egui_frame_data.as_ref(),
                                    ) {
                                        Ok(()) => println!(
                                            "Captura guardada en {} (POIs: {}, zonas visibles: {}/{})",
                                            cap_path.display(),
                                            renderer.poi_instance_count,
                                            renderer.visible_chunks_last,
                                            renderer.chunks.len()
                                        ),
                                        Err(e) => eprintln!("Error guardando captura: {e}"),
                                    }
                                }
                                self.capture_done = true;
                                event_loop.exit();
                                return;
                            }
                            ui_repaint = true;
                        }
                    }
                }

                let still_loading = self
                    .renderer
                    .as_ref()
                    .map(|r| r.chunks.len() < self.manifest.total_chunks())
                    .unwrap_or(false);

                let splash_active = self.ui_state.splash_started.is_some();

                self.needs_redraw = self.cli.bench_mode
                    || uploaded_any
                    || photo_uploaded
                    || live_moved
                    || player_interp_moving
                    || cam_moving
                    || tod_moving
                    || shade_animating
                    || still_loading
                    || splash_active
                    || !self.keys_held.is_empty()
                    || ui_repaint;

                self.continuous = self.needs_redraw;
                if !self.needs_redraw {
                    if self.ui_state.show_fps_meter && !resting {
                        self.meter_rest_at = Some(Instant::now() + Duration::from_millis(400));
                    }
                    if self.ui_state.decor_active && self.focused && self.persist_changes {
                        self.decor_at = Some(Instant::now() + Duration::from_millis(33));
                    }
                    // Truly idle: arm idle CPU measurement if requested
                    self.maybe_arm_idle_probe();
                }
            }
            _ => {}
        }
    }
}

fn resize_edge_at(pos: Vec2, w: f32, h: f32) -> Option<ResizeDirection> {
    const B: f32 = 6.0;
    let left = pos.x <= B;
    let right = pos.x >= w - B;
    let top = pos.y <= B;
    let bottom = pos.y >= h - B;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(ResizeDirection::NorthWest),
        (_, true, true, _) => Some(ResizeDirection::NorthEast),
        (true, _, _, true) => Some(ResizeDirection::SouthWest),
        (_, true, _, true) => Some(ResizeDirection::SouthEast),
        (true, _, _, _) => Some(ResizeDirection::West),
        (_, true, _, _) => Some(ResizeDirection::East),
        (_, _, true, _) => Some(ResizeDirection::North),
        (_, _, _, true) => Some(ResizeDirection::South),
        _ => None,
    }
}

fn resize_cursor(dir: ResizeDirection) -> CursorIcon {
    match dir {
        ResizeDirection::North | ResizeDirection::South => CursorIcon::NsResize,
        ResizeDirection::East | ResizeDirection::West => CursorIcon::EwResize,
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::NwseResize,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::NeswResize,
    }
}

#[cfg(windows)]
fn app_icon() -> Option<winit::window::Icon> {
    use winit::platform::windows::IconExtWindows;
    winit::window::Icon::from_resource(1, None).ok()
}

#[cfg(not(windows))]
fn app_icon() -> Option<winit::window::Icon> {
    None
}

/// Without a console, a failure at start would be silent: it is shown in a message.
fn show_failures() {
    let normal = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        normal(info);
        #[cfg(windows)]
        if std::thread::current().name() == Some("main") && !cfg!(debug_assertions) {
            #[link(name = "user32")]
            unsafe extern "system" {
                fn MessageBoxW(hwnd: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
            }
            let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
            let text = wide(&format!("Leonida Map se cerró por un error.\n\n{info}"));
            let title = wide("Leonida Map");
            unsafe { MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10) };
        }
    }));
}

fn resolve_data_dir() -> Result<PathBuf, String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            for ancestor in parent.ancestors().take(4) {
                let candidate = ancestor.join("datos");
                if candidate.join("manifest.json").exists() {
                    return Ok(candidate);
                }
            }
        }
    }
    let here = std::env::current_dir().map_err(|e| e.to_string())?.join("datos");
    if here.join("manifest.json").exists() {
        return Ok(here);
    }
    Err("No se encontró la carpeta \"datos\" al lado del programa".to_string())
}

fn main() {
    let process_start = Instant::now();
    if partes::helper_main() {
        return;
    }
    if let Some(home) = std::env::current_exe().ok().as_deref().and_then(std::path::Path::parent) {
        partes::recover(home, ui::modals::APP_VERSION);
    }
    show_failures();
    let cli = CliOptions::parse();
    let event_loop = EventLoop::<AppEvent>::with_user_event()
        .build()
        .expect("No se pudo crear el event loop");
    if cli.bench_mode {
        event_loop.set_control_flow(ControlFlow::Poll);
    } else {
        event_loop.set_control_flow(ControlFlow::Wait);
    }
    let proxy = event_loop.create_proxy();

    let mut app = App::new(cli, proxy, process_start).expect("Error inicializando la app");
    event_loop.run_app(&mut app).expect("Error corriendo la app");
}
