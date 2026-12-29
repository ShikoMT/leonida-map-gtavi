//! Main Android application lifecycle & event loop (`winit 0.30` ApplicationHandler).
//! Wires Part A (inertial scroll/map, crisp idle MSAA 4x, honest dt, 20s filter bench),
//! Part B (complete visual design, splash, 3D cards, ES/EN, landscape layout), and
//! Part C (Portal/12 Mysteries, custom markers, street routing, photos/notes, SAF import/export,
//! haptics, counties, day/night/auto).

use crate::android_bridge;
use crate::assets::AssetStore;
use crate::bench::{BenchMode, BenchRunner, FilterBenchAction};
use crate::camera::{Camera, FOV_Y_DEG, Frustum, MIN_PITCH};
use crate::chains::ChainIndex;
use crate::gestures::{GestureAction, GestureEngine, TouchOwner};
use crate::i18n::{I18n, Lang, tr};
use crate::icons::{IconAtlas, PinShape};
use crate::lan::{self, LanClient, LanEvent, Mine};
use crate::update::{Notice, Step};
use crate::menu::{self, FilterState};
use crate::mobile_format::MobileManifest;
use crate::photos_mobile::MobilePhotoCache;
use crate::pois::PoiDatabase;
use crate::progress::{UserProgress, build_alias_map, resolve_found_with_aliases};
use crate::renderer_mobile::{MobileRenderer, PoiInstance, UiDrawData};
use crate::route::RouteWorker;
use crate::streaming::ChunkStreamer;
use crate::ui::markers::{
    CustomMarker, LocationInfoState, MARKER_COLORS, MarkerEditorState, WaypointState,
    load_markers_from_value, markers_to_value,
};
use crate::ui::{ActiveModal, ImeTarget, MobileUiState, SearchHit, TodMode, kit, news, splash};
use crate::world_data::{
    CountyData, LayerVisibility, MapLabel, StreetIndex, load_labels_from_str, nearest_neighborhood,
};
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{TouchPhase, WindowEvent};
#[cfg(target_os = "android")]
use winit::event_loop::EventLoop;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::{Window, WindowAttributes, WindowId};

#[derive(Debug, Clone, Copy)]
pub enum AppEvent {
    Wake,
}

struct WorldState {
    pois: PoiDatabase,
    filters: FilterState,
    chains: ChainIndex,
    i18n: I18n,
    atlas: IconAtlas,
    labels: Vec<MapLabel>,
    streets: StreetIndex,
    counties: CountyData,
    progress: UserProgress,
    progress_path: PathBuf,
    found_ids: HashSet<String>,
    markers: Vec<CustomMarker>,
    notes: HashMap<String, String>,
    waypoint: Option<WaypointState>,
    route_worker: RouteWorker,
    streamer: ChunkStreamer,
    photos: MobilePhotoCache,
}

impl WorldState {
    /// This phone's progress, as the PC keeps it
    fn mine(&self) -> Mine {
        Mine {
            found: self.found_ids.iter().cloned().collect(),
            notes: self
                .notes
                .iter()
                .filter(|(_, v)| !v.trim().is_empty())
                .map(|(k, v)| (k.clone(), v.clone().into()))
                .collect(),
            markers: self.markers.clone(),
        }
    }
}

pub struct LeonidaApp {
    assets: AssetStore,
    proxy: EventLoopProxy<AppEvent>,
    launch_time: Instant,
    first_map_visible_ms: Option<f32>,

    world: Option<WorldState>,
    window: Option<Arc<Window>>,
    renderer: Option<MobileRenderer>,
    labels_ctx: egui::Context,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,

    camera: Camera,
    gestures: GestureEngine,
    ui: MobileUiState,
    lan: LanClient,
    /// Turning on the live GPS waits for the PC to be found
    live_after_found: bool,
    was_following: bool,
    /// This phone's progress when it was last joined with the PC
    synced_print: u64,
    layers: LayerVisibility,
    /// The window is being pulled from its title: it closes even if its content is scrolled
    modal_grab_top: bool,
    day: f32,
    dusk: f32,
    pending_photo_poi: Option<String>,

    pois_dirty: bool,
    chains_dirty: bool,
    /// Dash length multiplier, in powers of two of the camera distance, so dashes look alike at any zoom.
    chain_scale: f32,
    priorities_dirty: bool,
    last_priority_pos: Vec3,
    last_priority_dist: f32,
    last_frame_time: Instant,
    needs_redraw: bool,
    update_checked: bool,
    suspended: bool,
    idle_redraw_count: u64,
    crisp_rendered: bool,
    stopped_moving_at: Option<Instant>,
    last_crisp_settle_ms: Option<f32>,

    bench: Option<BenchRunner>,
    saved_cats_before_bench: Option<(HashSet<String>, HashSet<String>, bool)>,
}

impl LeonidaApp {
    pub fn new(assets: AssetStore, proxy: EventLoopProxy<AppEvent>) -> Self {
        let p = proxy.clone();
        android_bridge::set_wake_callback(move || {
            let _ = p.send_event(AppEvent::Wake);
        });

        let p = proxy.clone();
        let lan = LanClient::start(move || {
            let _ = p.send_event(AppEvent::Wake);
        });

        Self {
            assets,
            proxy,
            lan,
            live_after_found: false,
            was_following: false,
            synced_print: 0,
            launch_time: Instant::now(),
            first_map_visible_ms: None,
            world: None,
            window: None,
            renderer: None,
            labels_ctx: egui::Context::default(),
            egui_ctx: egui::Context::default(),
            egui_state: None,
            camera: Camera::new(1080, 2400),
            gestures: GestureEngine::new(),
            ui: MobileUiState::default(),
            layers: LayerVisibility::default(),
            modal_grab_top: false,
            day: 0.0,
            dusk: 0.0,
            pending_photo_poi: None,
            pois_dirty: true,
            chains_dirty: true,
            chain_scale: 1.0,
            priorities_dirty: true,
            last_priority_pos: Vec3::splat(f32::INFINITY),
            last_priority_dist: -1.0,
            last_frame_time: Instant::now(),
            needs_redraw: true,
            update_checked: false,
            suspended: false,
            idle_redraw_count: 0,
            crisp_rendered: false,
            stopped_moving_at: None,
            last_crisp_settle_ms: None,
            bench: None,
            saved_cats_before_bench: None,
        }
    }

    fn compute_tod_lighting(&mut self) -> (u32, u32) {
        // With the game running, its clock rules. Paused, it stays still instead of jumping to the phone's
        let pc = &self.ui.pc;
        let hm = pc.clock.filter(|_| pc.live_on && pc.clock_at.is_some_and(|t| t.elapsed().as_secs() < 600)).unwrap_or_else(android_bridge::local_hour_minute);
        match self.ui.tod_mode {
            TodMode::Day => {
                self.day = 1.0;
                self.dusk = 0.0;
            }
            TodMode::Night => {
                self.day = 0.0;
                self.dusk = 0.0;
            }
            TodMode::Auto => {
                let h = hm.0 as f32 + hm.1 as f32 / 60.0;
                if (7.0..18.5).contains(&h) {
                    self.day = 1.0;
                    self.dusk = 0.0;
                } else if (5.5..7.0).contains(&h) {
                    let t = (h - 5.5) / 1.5;
                    self.day = t;
                    self.dusk = (t * std::f32::consts::PI).sin();
                } else if (18.5..20.0).contains(&h) {
                    let t = 1.0 - (h - 18.5) / 1.5;
                    self.day = t;
                    self.dusk = (t * std::f32::consts::PI).sin();
                } else {
                    self.day = 0.0;
                    self.dusk = 0.0;
                }
            }
        }
        hm
    }

    fn ensure_world_loaded(&mut self) -> Result<(), String> {
        if self.world.is_some() {
            return Ok(());
        }
        let t0 = Instant::now();
        let pois_txt = self.assets.read_string("pois.json")?;
        let pois = PoiDatabase::load_from_str(&pois_txt)?;
        let mut filters = FilterState::new(&pois);
        let chains = ChainIndex::build(&pois);

        let i18n_txt = self.assets.read_string("i18n_en.json").unwrap_or_default();
        let i18n = I18n::load_from_str(&i18n_txt);

        let labels_txt = self.assets.read_string("labels_es.json")?;
        let labels = load_labels_from_str(&labels_txt)?;
        let streets_txt = self.assets.read_string("streets.json")?;
        let streets = StreetIndex::load_from_str(&streets_txt)?;
        let counties_txt = self.assets.read_string("county_borders.json")?;
        let counties = CountyData::load_from_str(&counties_txt)?;

        let row_icons = filters.collect_all_row_icons();
        let icon_names = pois.collect_icon_names(&row_icons);
        let assets_ref = &self.assets;
        let atlas = IconAtlas::build_with_loader(&icon_names, |name| {
            assets_ref.read_bytes(&format!("icons/{name}")).ok()
        });

        let base_dir = android_bridge::files_dir()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let progress_name = android_bridge::progress_file_override()
            .unwrap_or_else(|| "progreso.json".to_string());
        let progress_path = base_dir.join(progress_name);
        let returning = progress_path.is_file(); // someone who already used the app
        let progress = UserProgress::load_safe(&progress_path, true);
        let alias_map = build_alias_map(&pois);
        let found_ids = resolve_found_with_aliases(&progress.found, &alias_map);
        let markers = load_markers_from_value(&progress.markers);
        let notes: HashMap<String, String> = progress
            .notes
            .as_object()
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                    .collect()
            })
            .unwrap_or_default();

        if !progress.cats.is_empty() {
            filters.enabled_cats = progress.cats.iter().cloned().collect();
            filters.off_sf = progress.sf_off.iter().cloned().collect();
        }
        filters.recount(&pois, &found_ids);

        self.ui.hide_found = progress.hide_found;
        self.ui.lang = Lang::from_code(&progress.lang);
        self.ui.tod_mode = TodMode::from_str(&progress.tod_mode);
        self.ui.splash_enabled = progress.splash_enabled();
        self.ui.perf_mode = progress.perf_mode();
        let seen = progress.extra.get("newsSeen").and_then(|v| v.as_str()) == Some(news::VERSION);
        self.ui.news_pending = returning && !seen;
        self.ui.gta.on = progress.gta_style();
        let flag = |k: &str| progress.extra.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        (self.ui.gta.dock_hidden, self.ui.gta.dock_tools) = (flag("dockHidden"), flag("dockTools"));
        if let Some([b, r, l, o]) = progress.map_layers() {
            self.layers = LayerVisibility { buildings: b, roads: r, labels: l, borders: o };
        }
        let saved = |k: &str| progress.extra.get(k);
        self.ui.trophy_cards.on = saved("trophyCard").and_then(|v| v.as_bool()).unwrap_or(true);
        self.ui.trophy_cards.style = saved("trophyCardStyle").and_then(|v| v.as_str()).and_then(crate::ui::trophy_card::Style::from_code).unwrap_or_default();
        self.ui.pc.address = saved("pcAddress").and_then(|v| v.as_str()).unwrap_or("").to_string();
        self.ui.pc.live_on = saved("pcLive").and_then(|v| v.as_bool()).unwrap_or(false);
        let _ = lan::DEVICE.set(android_bridge::device_name());
        self.lan.set_live(lan::parse_address(&self.ui.pc.address), self.ui.pc.live_on);
        self.compute_tod_lighting();

        let manifest_txt = self.assets.read_string("movil/manifest_mobile.json")?;
        let manifest: MobileManifest = serde_json::from_str(&manifest_txt)
            .map_err(|e| format!("Error parseando manifest_mobile.json: {e}"))?;

        let proxy_s = self.proxy.clone();
        let streamer = ChunkStreamer::start(self.assets.clone(), manifest, move || {
            let _ = proxy_s.send_event(AppEvent::Wake);
        });
        let proxy_r = self.proxy.clone();
        let route_worker = RouteWorker::start(streets_txt, move || {
            let _ = proxy_r.send_event(AppEvent::Wake);
        });
        let photos = MobilePhotoCache::new(self.assets.clone(), base_dir);

        // Install embedded 4-weight Montserrat fonts in both contexts
        kit::install_fonts(&self.labels_ctx);
        kit::install_fonts(&self.egui_ctx);

        // Start animated splash if enabled (skipped automatically when bench or screen preset intent is active)
        if self.ui.splash_enabled {
            self.ui.splash.start();
        }

        log::info!(
            "Datos base cargados en {:.0} ms ({} POIs, {} sub-zonas, {} marcadores)",
            t0.elapsed().as_secs_f32() * 1000.0,
            pois.items.len(),
            streamer.manifest.chunks.len(),
            markers.len()
        );

        self.world = Some(WorldState {
            pois,
            filters,
            chains,
            i18n,
            atlas,
            labels,
            streets,
            counties,
            progress,
            progress_path,
            found_ids,
            markers,
            notes,
            waypoint: None,
            route_worker,
            streamer,
            photos,
        });
        self.pois_dirty = true;
        self.chains_dirty = true;
        self.priorities_dirty = true;
        Ok(())
    }

    /// Replaces everything the user has with `imported` and saves it.
    fn adopt_progress(&mut self, imported: UserProgress) -> bool {
        if let Some(w) = &mut self.world {
            let alias_map = build_alias_map(&w.pois);
            w.found_ids = resolve_found_with_aliases(&imported.found, &alias_map);
            w.markers = load_markers_from_value(&imported.markers);
            w.notes = imported
                .notes
                .as_object()
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            if !imported.cats.is_empty() {
                w.filters.enabled_cats = imported.cats.iter().cloned().collect();
                w.filters.off_sf = imported.sf_off.iter().cloned().collect();
            }
            w.filters.recount(&w.pois, &w.found_ids);
            self.ui.hide_found = imported.hide_found;
            self.ui.lang = Lang::from_code(&imported.lang);
            self.ui.tod_mode = TodMode::from_str(&imported.tod_mode);
            self.ui.splash_enabled = imported.splash_enabled();
            self.ui.perf_mode = imported.perf_mode();
            if self.ui.pc.address.is_empty()
                && let Some(at) = imported.extra.get("pcAddress").and_then(|v| v.as_str())
                && lan::parse_address(at).is_some()
            {
                self.ui.pc.address = at.to_string();
            }
            w.progress = imported;
        }
        self.compute_tod_lighting();
        self.pois_dirty = true;
        self.chains_dirty = true;
        self.save_progress();
        self.world.as_ref().is_some_and(|w| {
            let saved = UserProgress::load_safe(&w.progress_path, true);
            w.found_ids.iter().all(|id| saved.found.contains(id))
        })
    }

    fn save_progress(&mut self) {
        if let Some(w) = &mut self.world {
            w.progress.sync_from_state(
                &w.found_ids,
                &w.filters.enabled_cats,
                &w.filters.off_sf,
                self.ui.hide_found,
                self.day,
            );
            w.progress.tod_mode = self.ui.tod_mode.as_str().to_string();
            w.progress.lang = self.ui.lang.code().to_string();
            w.progress.markers = markers_to_value(&w.markers);
            let mut notes_map = serde_json::Map::new();
            for (k, v) in &w.notes {
                if !v.trim().is_empty() {
                    notes_map.insert(k.clone(), serde_json::Value::String(v.clone()));
                }
            }
            w.progress.notes = serde_json::Value::Object(notes_map);
            w.progress.set_splash_enabled(self.ui.splash_enabled);
            w.progress.set_perf_mode(self.ui.perf_mode);
            if !self.ui.news_pending {
                w.progress.extra.insert("newsSeen".into(), news::VERSION.into());
            }
            w.progress.set_gta_style(self.ui.gta.on);
            w.progress.extra.insert("trophyCard".into(), self.ui.trophy_cards.on.into());
            w.progress.extra.insert("trophyCardStyle".into(), self.ui.trophy_cards.style.code().into());
            w.progress.extra.insert("dockHidden".into(), self.ui.gta.dock_hidden.into());
            w.progress.extra.insert("dockTools".into(), self.ui.gta.dock_tools.into());
            w.progress.extra.insert("pcAddress".into(), self.ui.pc.address.clone().into());
            w.progress.extra.insert("pcLive".into(), self.ui.pc.live_on.into());
            if self.ui.pc_synced && w.mine().print() != self.synced_print {
                self.ui.pc_synced = false;
                self.lan.watch_progress(None);
            }
            let l = self.layers;
            w.progress.set_map_layers([l.buildings, l.roads, l.labels, l.borders]);

            if let Err(e) = w.progress.save_atomic(&w.progress_path) {
                log::warn!("Error guardando progreso: {e}");
            } else {
                log::info!(
                    "LEONIDA_PROGRESS_SAVED found={} markers={} notes={} path={}",
                    w.found_ids.len(),
                    w.markers.len(),
                    w.notes.len(),
                    w.progress_path.display()
                );
            }
        }
    }

    fn rebuild_poi_instances(&mut self) {
        let (Some(w), Some(r)) = (&self.world, &mut self.renderer) else {
            return;
        };
        let mut instances = Vec::with_capacity(w.pois.items.len());
        let mut selected_inst: Option<PoiInstance> = None;
        // Steps of the visible routes carry a number instead of their icon
        let steps: HashSet<usize> = w
            .chains
            .visible_line_chains(&w.pois, &w.filters, self.ui.selected_poi)
            .iter()
            .flat_map(|(_, list, _)| list.iter().copied())
            .collect();

        for (idx, item) in w.pois.items.iter().enumerate() {
            if !w.filters.is_item_visible(item) {
                continue;
            }
            let is_sel = self.ui.selected_poi == Some(idx);
            let is_found = w.found_ids.contains(&item.id);
            if self.ui.hide_found && is_found && !is_sel {
                continue;
            }
            let Some(&cat_idx) = w.pois.cat_index.get(&item.c) else {
                continue;
            };
            let cat = &w.pois.categories[cat_idx];
            let shape = w.filters.shape_of(item);
            let icon_name = w.filters.icon_of(item, Some(cat));
            let (slot, is_sil) = w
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
            if steps.contains(&idx) {
                flags |= 64;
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
        r.update_poi_instances(&instances);
        self.pois_dirty = false;
    }

    fn rebuild_chain_lines(&mut self) {
        let (Some(w), Some(r)) = (&self.world, &mut self.renderer) else {
            return;
        };
        let visible = w
            .chains
            .visible_line_chains(&w.pois, &w.filters, self.ui.selected_poi);
        let mut batches = Vec::with_capacity(visible.len());
        for (key, list, color) in visible {
            // Portal: nearly continuous. Mysteries: clearly dashed.
            let (dash, gap) = if key == "portal" { (230.0, 26.0) } else { (52.0, 30.0) };
            let k = self.chain_scale;
            let verts = ChainIndex::build_dashed_line_verts(&w.pois, list, dash * k, gap * k);
            if !verts.is_empty() {
                batches.push((verts, color));
            }
        }
        r.update_chain_lines(&batches);
        self.chains_dirty = false;
    }

    fn pick_nearest_poi(&self, tap_px: Vec2, dpi: f32) -> Option<usize> {
        let w = self.world.as_ref()?;
        let max_dist_px = 28.0 * dpi.max(1.0);
        let max_d2 = max_dist_px * max_dist_px;
        let mut best: Option<(usize, f32)> = None;

        for (idx, item) in w.pois.items.iter().enumerate() {
            if !w.filters.is_item_visible(item) {
                continue;
            }
            if self.ui.hide_found
                && w.found_ids.contains(&item.id)
                && self.ui.selected_poi != Some(idx)
            {
                continue;
            }
            let Some(screen) = self.camera.world_to_screen(item.world_pos()) else {
                continue;
            };
            let d2 = (screen - tap_px).length_squared();
            if d2 <= max_d2 && best.map(|(_, bd)| d2 < bd).unwrap_or(true) {
                best = Some((idx, d2));
            }
        }
        best.map(|(i, _)| i)
    }

    fn focus_poi_card(&mut self, poi_idx: usize, dist: f32) {
        self.ui.pc.follow = false;
        if let Some(w) = &mut self.world {
            if let Some(item) = w.pois.items.get(poi_idx) {
                w.filters.show_poi(item);
                w.filters.recount(&w.pois, &w.found_ids);
                let pos = item.world_pos();
                self.camera.focus_world(pos, dist);
                self.ui.selected_poi = Some(poi_idx);
                self.ui.location_info = None;
                self.ui.drawer_open = false;
                self.ui.sheet_scroll.scroll_to(0.0);
                self.pois_dirty = true;
                self.chains_dirty = true;
                self.priorities_dirty = true;
            }
        }
    }

    fn check_bench_intent(&mut self) {
        let Some(mode_str) = android_bridge::take_bench_mode() else {
            return;
        };
        let Some(mode) = BenchMode::parse(&mode_str) else {
            log::warn!("Modo bench desconocido: {mode_str}");
            return;
        };
        self.ui.splash.started = None;
        self.ui.splash.fade_start = None;
        self.ui.news_pending = false;
        if let Some(w) = &mut self.world {
            if self.saved_cats_before_bench.is_none() {
                self.saved_cats_before_bench = Some((
                    w.filters.enabled_cats.clone(),
                    w.filters.off_sf.clone(),
                    self.ui.hide_found,
                ));
            }
            match mode {
                BenchMode::Normal | BenchMode::Soak10Min | BenchMode::Filters20s => {
                    w.filters.reset_defaults(&w.pois);
                    self.ui.hide_found = false;
                }
                BenchMode::AllPois => {
                    w.filters.set_all(&w.pois, true);
                    self.ui.hide_found = false;
                }
            }
            w.filters.recount(&w.pois, &w.found_ids);
            self.pois_dirty = true;
            self.chains_dirty = true;
        }
        self.ui.drawer_open = mode == BenchMode::Filters20s;
        self.ui.drawer_anim = if self.ui.drawer_open { 1.0 } else { 0.0 };
        // A long list: Oportunidades
        self.ui.gta.group = if mode == BenchMode::Filters20s { 5 } else { 0 };
        self.ui.selected_poi = None;
        self.ui.location_info = None;
        self.ui.active_modal = ActiveModal::None;
        self.ui.marker_editor = None;
        self.ui.search_active = false;
        android_bridge::hide_keyboard();
        log::info!("LEONIDA_BENCH_START mode={}", mode.name());
        self.bench = Some(BenchRunner::new(mode));
        self.crisp_rendered = false;
        self.stopped_moving_at = None;
        self.last_frame_time = Instant::now();
        self.needs_redraw = true;
    }

    /// Back to the whole map.
    fn pc_note(&mut self, ok: bool, es: impl Into<String>, en: impl Into<String>) {
        self.ui.pc.note = Some((ok, [es.into(), en.into()]));
    }

    fn pc_not_found(&mut self) {
        self.ui.pc.linked = false;
        self.pc_note(
            false,
            "No encontré la PC. Activá el Host Wi-Fi en Leonida Map y,\nsi sigue igual, tocá ahí Abrir puerto en Firewall.",
            "PC not found. Turn on Wi-Fi Host in Leonida Map and,\nif it stays the same, tap Open Firewall port there.",
        );
    }

    fn pc_connected(&mut self, at: std::net::SocketAddr) {
        self.ui.pc.linked = true;
        // Another PC: the green dot was about the previous one
        if lan::parse_address(&self.ui.pc.address) != Some(at) {
            self.ui.pc_synced = false;
            self.lan.watch_progress(None);
        }
        self.ui.pc.address = at.to_string();
        self.lan.set_live(Some(at), self.ui.pc.live_on);
        self.pc_note(true, format!("Conectado a la PC ({at})"), format!("Connected to the PC ({at})"));
    }

    fn open_pc_tab(&mut self) {
        if !matches!(self.ui.active_modal, ActiveModal::Settings(2)) {
            self.ui.active_modal = ActiveModal::Settings(2);
            self.ui.settings_pill_pos = 2.0;
            self.ui.modal_scroll.scroll_to(0.0);
        }
    }

    /// Answers and live position from the PC. Returns whether there is something new to draw.
    fn poll_pc(&mut self) -> bool {
        let events = self.lan.poll();
        let news = !events.is_empty();
        let lang = self.ui.lang;
        for ev in events {
            match ev {
                LanEvent::Tested(at, ans) => {
                    self.ui.pc.busy = false;
                    match ans {
                        Some(game) => {
                            self.pc_connected(at);
                            self.save_progress();
                            if game {
                                self.pc_note(true, "La PC responde y el juego está abierto.", "The PC answers and the game is running.");
                            } else {
                                self.pc_note(
                                    true,
                                    "La PC responde, pero no le llega tu posición. Abrí el juego y revisá VISE y el mod en la PC.",
                                    "The PC answers, but it is not getting your position. Open the game and check VISE and the mod on the PC.",
                                );
                            }
                        }
                        None => self.pc_not_found(),
                    }
                }
                LanEvent::Found(at) => {
                    self.ui.pc.busy = false;
                    let live = std::mem::take(&mut self.live_after_found);
                    match at {
                        Some(at) => {
                            self.ui.pc.live_on |= live;
                            self.ui.pc.follow |= live;
                            self.pc_connected(at);
                            self.save_progress();
                        }
                        None => self.pc_not_found(),
                    }
                }
                LanEvent::Synced(Ok((at, all))) => {
                    self.ui.pc.busy = false;
                    self.pc_connected(at);
                    let mut trophies = Vec::new();
                    if let Some(w) = &mut self.world {
                        let ids: Vec<String> = all.found.iter().cloned().collect();
                        let places = |ids: &HashSet<String>| ids.iter().filter(|id| !id.starts_with("trofeo:")).count();
                        let before = places(&w.found_ids);
                        let new_trophies = crate::trophies::known(ids.iter().filter(|id| !w.found_ids.contains(*id)));
                        // Added to what is here now: something may have been marked while it was travelling
                        w.found_ids.extend(resolve_found_with_aliases(&ids, &build_alias_map(&w.pois)));
                        for (k, v) in &all.notes {
                            if let Some(t) = v.as_str() {
                                w.notes.entry(k.clone()).or_insert_with(|| t.to_string());
                            }
                        }
                        // Not while one is open: its editor points to it by position
                        if self.ui.marker_editor.is_none() {
                            w.markers = all.markers.clone();
                        }
                        trophies = new_trophies;
                        w.filters.recount(&w.pois, &w.found_ids);
                        self.synced_print = w.mine().print();
                        let (new, total) = (places(&w.found_ids) - before, places(&w.found_ids));
                        self.ui.pc_synced = true;
                        self.lan.watch_progress(Some(&all));
                        self.pc_note(
                            true,
                            format!("Sincronizado: {total} encontrados en total.\nNuevos en el teléfono: {new}"),
                            format!("Synced: {total} found in total.\nNew on the phone: {new}"),
                        );
                    }
                    self.pois_dirty = true;
                    self.chains_dirty = true;
                    self.save_progress();
                    let mut msg = tr(lang, "Progreso sincronizado con la PC", "Progress synced with the PC").to_string();
                    // A few come with their card; the first time there may be dozens
                    if self.ui.trophy_cards.on && trophies.len() <= 3 {
                        trophies.iter().for_each(|id| self.ui.trophy_cards.push(id));
                    } else if !trophies.is_empty() {
                        let what = if trophies.len() == 1 { tr(lang, "trofeo", "trophy") } else { tr(lang, "trofeos", "trophies") };
                        msg = format!("{msg} · {} {what}", trophies.len());
                    }
                    self.ui.show_toast(msg);
                }
                LanEvent::Synced(Err(why)) => {
                    self.ui.pc.busy = false;
                    match why {
                        None => self.pc_not_found(),
                        Some(e) => {
                            log::warn!("Sync con la PC: {e}");
                            self.pc_note(false, "La PC no pudo sincronizar.\nTu progreso quedó como estaba.", "The PC could not sync.\nYour progress stayed as it was.");
                        }
                    }
                    self.open_pc_tab();
                }
                LanEvent::Waypoint(cleared, res) => {
                    let ok = res.is_ok();
                    if let Err(e) = res {
                        log::warn!("Destino a la PC: {e}");
                    }
                    self.ui.show_toast(match (cleared, ok) {
                        (false, true) => tr(lang, "Destino enviado al juego", "Destination sent to the game"),
                        (true, true) => tr(lang, "Destino quitado también en el juego", "Destination cleared in the game too"),
                        (_, false) => tr(lang, "El cambio quedó solo en el teléfono", "The change stayed on the phone only"),
                    });
                }
                LanEvent::Pos(p) => {
                    let pc = &mut self.ui.pc;
                    if !pc.linked || pc.live != p.live || pc.note.is_none() {
                        pc.note = Some((true, if p.live {
                            ["GPS en vivo: recibiendo la posición del juego.".into(), "Live GPS: receiving the game position.".into()]
                        } else {
                            ["Conectado. Esperando que abras el juego.".into(), "Connected. Waiting for the game.".into()]
                        }));
                    }
                    pc.linked = true;
                    pc.live = p.live;
                    if p.live {
                        pc.clock = p.clock;
                        pc.clock_at = Some(Instant::now());
                    }
                    if p.live && p.has_pos {
                        pc.player.push(p.x, p.y, p.z, p.heading);
                    }
                }
                LanEvent::Lost => {
                    self.ui.pc.live = false;
                    self.pc_not_found();
                    self.pc_note(false, "Se perdió la conexión con la PC.\nSigo intentando.", "Lost the connection with the PC.\nStill trying.");
                }
                LanEvent::Link(up) => {
                    self.ui.pc.linked = up;
                    if !self.ui.pc.busy {
                        if up {
                            self.pc_note(true, "Conectado a la PC.", "Connected to the PC.");
                        } else {
                            self.pc_note(false, "La PC no responde. Sigo intentando.", "The PC does not answer. Still trying.");
                        }
                    }
                }
                LanEvent::Differs => self.ui.pc_synced = false,
            }
        }
        news
    }

    fn center_map(&mut self) {
        self.ui.pc.follow = false;
        self.camera.center();
        self.ui.active_county_tab = None;
        if let Some(r) = &mut self.renderer {
            r.active_county_id = None;
        }
    }

    fn pc_for_waypoint(&self) -> Option<std::net::SocketAddr> {
        lan::parse_address(&self.ui.pc.address).filter(|_| self.ui.pc.linked)
    }

    /// Tries the address written in Settings.
    fn test_pc(&mut self) {
        match lan::parse_address(&self.ui.pc.address) {
            Some(at) => {
                self.ui.pc.busy = true;
                self.pc_note(true, "Probando…", "Testing…");
                self.lan.test(at);
            }
            None => self.pc_note(
                false,
                "Esa dirección no sirve. Es la que muestra la PC\nen Host Wi-Fi, por ejemplo 192.168.1.5",
                "That address is not valid. It is the one the PC\nshows in Wi-Fi Host, like 192.168.1.5",
            ),
        }
    }

    /// Deterministic screen preset switcher (`--es screen <name>`) for automated visual verification on device.
    fn check_screen_preset(&mut self) {
        let Some(preset) = android_bridge::take_screen_preset() else {
            return;
        };
        self.ui.splash.started = None;
        self.ui.splash.fade_start = None;
        self.ui.news_pending = false;
        self.ui.drawer_open = false;
        self.ui.drawer_anim = 0.0;
        self.ui.selected_poi = None;
        self.ui.location_info = None;
        self.ui.sheet_anim = 0.0;
        self.ui.active_modal = ActiveModal::None;
        self.ui.modal_anim = 0.0;
        self.ui.marker_editor = None;
        self.ui.search_active = false;
        self.ui.search_query.clear();
        self.ui.search_hits.clear();
        self.ui.lang = Lang::Es;
        self.ui.tod_mode = TodMode::Night;
        self.day = 0.0;
        self.dusk = 0.0;
        self.ui.active_county_tab = None;
        if let Some(r) = &mut self.renderer {
            r.active_county_id = None;
        }
        if let Some(w) = &mut self.world {
            w.filters.reset_defaults(&w.pois);
            // Desktop preview only: VISTA_CATS="a,b" picks the categories, VISTA_LANG=en the language
            #[cfg(not(target_os = "android"))]
            if let Ok(cats) = std::env::var("VISTA_CATS") {
                w.filters.enabled_cats = cats.split(',').map(str::to_owned).collect();
            }
            w.filters.recount(&w.pois, &w.found_ids);
        }
        #[cfg(not(target_os = "android"))]
        if std::env::var("VISTA_LANG").is_ok_and(|l| l == "en") {
            self.ui.lang = Lang::En;
        }

        let vp = self.camera.viewport;
        // `gta:<tab>[:<group or story>]` shows the GTA style; the rest of the presets, the classic one
        // (`clasico:` shows the same pages in the classic one)
        self.ui.gta.on = preset.starts_with("gta:");
        self.ui.gta.go(crate::ui::gta::GtaTab::Map);
        if let Some(rest) = preset.strip_prefix("gta:").or_else(|| preset.strip_prefix("clasico:")) {
            use crate::ui::gta::GtaTab;
            let (tab, arg) = rest.split_once(':').unwrap_or((rest, ""));
            self.camera.set_exact(Vec3::new(-3400.0, 0.0, -2100.0), 14500.0, 0.0, MIN_PITCH);
            let g = &mut self.ui.gta;
            let n = arg.parse::<usize>().ok();
            match tab {
                "panel" => {
                    g.group = n.unwrap_or(0).min(crate::menu::LM_GROUPS.len());
                    self.ui.drawer_open = true;
                    self.ui.drawer_anim = 1.0;
                }
                "barra" => {
                    g.dock_tools = n != Some(0);
                    g.dock_hidden = n == Some(9);
                }
                "condados" => {
                    g.go(GtaTab::Counties);
                    g.county = n;
                }
                "resumen" => {
                    g.go(GtaTab::Brief);
                    g.brief = (!arg.is_empty()).then(|| arg.to_owned());
                    g.brief_sel = None;
                }
                "tarjeta" => {
                    let cards = &mut self.ui.trophy_cards;
                    cards.style = crate::ui::trophy_card::Style::from_code(arg).unwrap_or_default();
                    cards.show_sample();
                    cards.fixed = Some(2.0);
                }
                "config" => {
                    self.ui.lang_menu = arg.ends_with('i');
                    let n = arg.trim_end_matches('i').parse::<usize>().ok();
                    self.ui.active_modal = ActiveModal::Settings(n.unwrap_or(0).min(3));
                    self.ui.settings_pill_pos = n.unwrap_or(0).min(3) as f32;
                }
                "progreso" => {
                    g.go(GtaTab::Progress);
                    g.prog_stats = arg == "stats";
                    g.prog_trophies = arg.starts_with("trofeo");
                    g.trophy_sel = arg.strip_prefix("trofeo-").and_then(crate::trophies::by_id).map(|t| t.id);
                    g.prog_group = n;
                }
                _ => {}
            }
        }
        match preset.as_str() {
            "01_general" | "clarity_leonida" => {
                self.camera.set_exact(Vec3::new(-3400.0, 0.0, -2100.0), 14500.0, 0.0, MIN_PITCH);
            }
            "clarity_county" => {
                if let Some(w) = &self.world {
                    if let Some((t, d)) = w.counties.frame_2d("vicedale", vp, 0.0, 300.0, FOV_Y_DEG.to_radians()) {
                        self.camera.set_exact(t, d, 0.0, MIN_PITCH);
                    }
                }
                self.ui.active_county_tab = Some("vicedale".to_string());
                if let Some(r) = &mut self.renderer {
                    r.active_county_id = Some("vicedale".to_string());
                }
            }
            "clarity_vice3d" => {
                self.camera.set_exact(Vec3::new(1150.0, 0.0, -650.0), 950.0, 0.35, 0.78);
            }
            "02_filtros" => {
                self.camera.set_exact(Vec3::new(-3400.0, 0.0, -2100.0), 14500.0, 0.0, MIN_PITCH);
                self.ui.drawer_open = true;
                self.ui.drawer_anim = 1.0;
                self.ui.gta.group = 0;
            }
            "03_filtros_abajo" => {
                self.camera.set_exact(Vec3::new(-3400.0, 0.0, -2100.0), 14500.0, 0.0, MIN_PITCH);
                self.ui.drawer_open = true;
                self.ui.drawer_anim = 1.0;
                self.ui.gta.group = 5;
            }
            "04_misterios" => {
                self.camera.set_exact(Vec3::new(-3400.0, 0.0, -2100.0), 14500.0, 0.0, MIN_PITCH);
                self.ui.drawer_open = true;
                self.ui.drawer_anim = 1.0;
                self.ui.gta.group = 3;
            }
            "05_capas" => {
                self.camera.set_exact(Vec3::new(-3400.0, 0.0, -2100.0), 14500.0, 0.0, MIN_PITCH);
                self.ui.active_modal = ActiveModal::Settings(1);
                self.ui.settings_pill_pos = 1.0;
                self.ui.modal_anim = 1.0;
            }
            "06_buscador" => {
                self.camera.set_exact(Vec3::new(-3400.0, 0.0, -2100.0), 14500.0, 0.0, MIN_PITCH);
                self.ui.search_active = true;
                self.ui.search_query = "pantera".to_string();
                if let Some(w) = &self.world {
                    self.ui.rebuild_search(&w.pois, &w.labels, &w.streets, &w.i18n);
                }
            }
            "07_ficha_foto" => {
                if let Some(w) = &mut self.world {
                    if let Some(i) = w.pois.items.iter().position(|p| p.img.is_some() && !crate::ui::card3d::is_card(p)) {
                        let pos = w.pois.items[i].world_pos();
                        w.filters.show_poi(&w.pois.items[i]);
                        self.camera.set_exact(Vec3::new(pos.x, 0.0, pos.z), 700.0, 0.0, 0.77);
                        self.ui.selected_poi = Some(i);
                        self.ui.sheet_anim = 1.0;
                    }
                }
            }
            "08_ficha_carta" => {
                if let Some(w) = &mut self.world {
                    if let Some(i) = w.pois.items.iter().position(|p| crate::ui::card3d::is_card(p)) {
                        let pos = w.pois.items[i].world_pos();
                        w.filters.show_poi(&w.pois.items[i]);
                        self.camera.set_exact(Vec3::new(pos.x, 0.0, pos.z), 700.0, 0.0, 0.77);
                        self.ui.selected_poi = Some(i);
                        self.ui.sheet_anim = 1.0;
                    }
                }
            }
            "09_ficha_clave" => {
                if let Some(w) = &mut self.world {
                    if let Some(i) = w.pois.items.iter().position(|p| p.code.is_some() && p.tier.is_some()) {
                        let pos = w.pois.items[i].world_pos();
                        w.filters.show_poi(&w.pois.items[i]);
                        self.camera.set_exact(Vec3::new(pos.x, 0.0, pos.z), 700.0, 0.0, 0.77);
                        self.ui.selected_poi = Some(i);
                        self.ui.sheet_anim = 1.0;
                    }
                }
            }
            "10_ficha_misterio" => {
                if let Some(w) = &mut self.world {
                    if let Some(i) = w.pois.items.iter().position(|p| p.c == "misterios" && p.sf.as_deref() == Some("karen") && p.step == Some(1)) {
                        let pos = w.pois.items[i].world_pos();
                        w.filters.show_poi(&w.pois.items[i]);
                        self.camera.set_exact(Vec3::new(pos.x, 0.0, pos.z), 700.0, 0.0, 0.77);
                        self.ui.selected_poi = Some(i);
                        self.ui.sheet_anim = 1.0;
                    }
                }
            }
            "11_marcador" => {
                self.camera.set_exact(Vec3::new(152.0, 0.0, -3382.0), 700.0, 0.0, 0.77);
                self.ui.marker_editor = Some(MarkerEditorState {
                    x: 152.0,
                    y: 3382.0,
                    idx: None,
                    is_wp: false,
                    name: String::new(),
                    color: MARKER_COLORS[0].to_string(),
                    editing_name: false,
                });
            }
            "12_config_idioma" => {
                self.ui.active_modal = ActiveModal::Settings(0);
                self.ui.modal_anim = 1.0;
                self.ui.settings_pill_pos = 0.0;
            }
            p if p.starts_with("actualizar:") => {
                self.ui.active_modal = ActiveModal::Settings(3);
                self.ui.modal_anim = 1.0;
                self.ui.settings_pill_pos = 3.0;
                self.ui.updates = crate::update::Updates { latest: Some("9.9.9".into()), ..Default::default() };
                match &p[11..] {
                    "bajando" => self.ui.updates.step = Step::Downloading(45),
                    "al_dia" => self.ui.updates.latest = Some(crate::update::VERSION.into()),
                    _ => {}
                }
            }
            "13_config_actualizaciones" | "16_conexion_pc" => {
                self.ui.active_modal = ActiveModal::Settings(3);
                self.ui.modal_anim = 1.0;
                self.ui.settings_pill_pos = 3.0;
            }
            "14_config_pc" => {
                self.ui.active_modal = ActiveModal::Settings(2);
                self.ui.modal_anim = 1.0;
                self.ui.settings_pill_pos = 2.0;
            }
            "15_guia" => {
                self.ui.active_modal = ActiveModal::Help(1);
                self.ui.modal_anim = 1.0;
                self.ui.help_pill_pos = 1.0;
            }
            "18_general_horizontal" => {
                self.camera.set_exact(Vec3::new(-350.0, 0.0, -200.0), 6200.0, 0.0, MIN_PITCH);
                self.ui.active_modal = ActiveModal::Settings(3);
                self.ui.modal_anim = 1.0;
                self.ui.settings_pill_pos = 3.0;
            }
            "19_filtros_horizontal" => {
                self.camera.set_exact(Vec3::new(-350.0, 0.0, -200.0), 6200.0, 0.0, MIN_PITCH);
                self.ui.drawer_open = true;
                self.ui.drawer_anim = 1.0;
            }
            "24_novedades" | "25_novedades_en" => {
                self.ui.lang = if preset == "24_novedades" { Lang::Es } else { Lang::En };
                self.ui.active_modal = ActiveModal::News;
                self.ui.modal_anim = 1.0;
            }
            "20_config_en" => {
                self.ui.lang = Lang::En;
                self.ui.active_modal = ActiveModal::Settings(0);
                self.ui.modal_anim = 1.0;
                self.ui.settings_pill_pos = 0.0;
            }
            "21_filtros_en" => {
                self.ui.lang = Lang::En;
                self.ui.drawer_open = true;
                self.ui.drawer_anim = 1.0;
            }
            _ => {}
        }
        self.pois_dirty = true;
        self.chains_dirty = true;
        self.priorities_dirty = true;
        self.crisp_rendered = false;
        self.needs_redraw = true;
        log::info!("LEONIDA_SCREEN_PRESET applied={preset}");
    }

    fn handle_back_press(&mut self) {
        // With the keyboard open, Back only puts the keyboard away
        if self.ui.ime_target.is_some() && android_bridge::current_insets().ime_visible {
            if matches!(self.ui.ime_target, Some(ImeTarget::PoiNote(_))) {
                self.save_progress();
            }
            if let Some(ed) = &mut self.ui.marker_editor {
                ed.editing_name = false;
            }
            self.ui.ime_target = None;
            android_bridge::hide_keyboard();
        } else if self.ui.marker_editor.is_some() {
            self.ui.marker_editor = None;
            self.ui.ime_target = None;
            android_bridge::hide_keyboard();
        } else if self.ui.active_modal.is_open() {
            self.ui.active_modal = ActiveModal::None;
        } else if self.ui.search_active || !self.ui.search_query.is_empty() {
            self.ui.search_active = false;
            self.ui.ime_target = None;
            self.ui.search_query.clear();
            self.ui.search_hits.clear();
            android_bridge::sync_keyboard_text("");
            android_bridge::hide_keyboard();
        } else if self.ui.selected_poi.is_some() || self.ui.location_info.is_some() {
            self.ui.selected_poi = None;
            self.ui.location_info = None;
            self.ui.ime_target = None;
            android_bridge::hide_keyboard();
            self.pois_dirty = true;
            self.chains_dirty = true;
        } else if self.ui.gta.page_open() {
            self.ui.gta.back();
        } else if self.ui.drawer_open {
            self.ui.drawer_open = false;
        }
        self.needs_redraw = true;
    }

    fn request_redraw_now(&self) {
        if !self.suspended {
            if let Some(win) = &self.window {
                win.request_redraw();
            }
        }
    }

    /// On rotation Android reports the new window size through `inner_size()` before winit
    /// delivers `Resized`. Drawing a frame in that gap (new size over the old surface) is a fatal
    /// wgpu validation error, so every frame starts by making surface and camera match the window.
    fn sync_surface_size(&mut self) {
        let Some(win) = &self.window else { return };
        let size = win.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let dpi = dpi_of(win);
        if let Some(r) = &mut self.renderer {
            if r.surface_size().is_some_and(|s| s != (size.width, size.height)) {
                self.camera.set_viewport(size.width, size.height);
                r.resize(size.width, size.height, dpi);
                self.priorities_dirty = true;
                self.crisp_rendered = false;
            }
        }
    }

    fn render_and_step(&mut self) {
        if self.suspended {
            return;
        }
        self.sync_surface_size();
        let now = Instant::now();
        let raw_dt = now.duration_since(self.last_frame_time).as_secs_f32();
        let dt = raw_dt.clamp(0.001, 0.1);
        let now_s = now.duration_since(self.launch_time).as_secs_f64();
        self.last_frame_time = now;

        self.check_bench_intent();
        self.check_screen_preset();

        // Process JNI bridge events
        if android_bridge::take_back_pressed() {
            self.handle_back_press();
        }
        let (ime_txt, ime_sub, ime_closed) = android_bridge::take_ime_events();
        if let Some(txt) = ime_txt {
            match self.ui.ime_target.clone() {
                Some(ImeTarget::PoiNote(poi_id)) => {
                    if let Some(w) = &mut self.world {
                        if txt.trim().is_empty() {
                            w.notes.remove(&poi_id);
                        } else {
                            w.notes.insert(poi_id, txt);
                        }
                    }
                    self.needs_redraw = true;
                }
                Some(ImeTarget::PcAddress) => {
                    self.ui.pc.address = txt.trim().to_string();
                    self.needs_redraw = true;
                }
                Some(ImeTarget::MarkerName) => {
                    if let Some(ed) = &mut self.ui.marker_editor {
                        ed.name = txt;
                    }
                    self.needs_redraw = true;
                }
                _ => {
                    self.ui.search_query = txt;
                    if let Some(w) = &self.world {
                        self.ui
                            .rebuild_search(&w.pois, &w.labels, &w.streets, &w.i18n);
                    }
                    self.needs_redraw = true;
                }
            }
        }
        if ime_sub {
            match self.ui.ime_target.clone() {
                Some(ImeTarget::PoiNote(_)) => {
                    self.save_progress();
                    self.ui.ime_target = None;
                    android_bridge::hide_keyboard();
                }
                Some(ImeTarget::MarkerName) => {
                    if let Some(ed) = &mut self.ui.marker_editor {
                        ed.editing_name = false;
                    }
                    self.ui.ime_target = None;
                    android_bridge::hide_keyboard();
                }
                Some(ImeTarget::PcAddress) => {
                    self.ui.ime_target = None;
                    android_bridge::hide_keyboard();
                    self.test_pc();
                }
                _ => {
                    if let Some(first) = self.ui.search_hits.first().cloned() {
                        self.apply_search_hit(first);
                        android_bridge::hide_keyboard();
                    }
                }
            }
        }
        if ime_closed {
            if matches!(self.ui.ime_target, Some(ImeTarget::PoiNote(_))) {
                self.save_progress();
            }
            if let Some(ed) = &mut self.ui.marker_editor {
                ed.editing_name = false;
            }
            self.ui.search_active = false;
            self.ui.ime_target = None;
            // Drops the focus too: otherwise Android reopens the keyboard when coming back to the app
            android_bridge::hide_keyboard();
            self.needs_redraw = true;
        }

        // Photo Picker result
        if let Some(bytes) = android_bridge::take_picked_photo() {
            if let Some(pid) = self.pending_photo_poi.take() {
                let lang = self.ui.lang;
                if let Some(w) = &mut self.world {
                    match w.photos.save_user_photo_bytes(&pid, &bytes) {
                        Ok(()) => {
                            self.ui.show_toast(tr(lang, "Captura guardada", "Screenshot saved"));
                        }
                        Err(e) => {
                            log::warn!("{e}");
                            self.ui.show_toast(tr(lang, "No se pudo guardar la foto", "Could not save photo"));
                        }
                    }
                }
                self.needs_redraw = true;
            }
        }

        // SAF Import JSON result -> open confirmation modal with exact counts!
        if let Some(json_txt) = android_bridge::take_import_json() {
            let lang = self.ui.lang;
            match serde_json::from_str::<UserProgress>(&json_txt) {
                Ok(prog) => {
                    self.ui.active_modal = ActiveModal::ImportConfirm(prog);
                    self.ui.modal_anim = 1.0;
                }
                Err(_) => {
                    self.ui.show_toast(tr(lang, "El archivo JSON no es válido", "Invalid progress JSON file"));
                }
            }
            self.needs_redraw = true;
        }

        // Progress of the previous (web) version, read once by MainActivity
        if self.world.is_some()
            && let Some(json_txt) = android_bridge::take_previous_json()
        {
            match serde_json::from_str::<UserProgress>(&json_txt) {
                Ok(old) => {
                    let now = self.world.as_ref().map(|w| w.progress.clone()).unwrap_or_default();
                    let all = old.with_newer(&now);
                    log::info!("LEONIDA_PREVIOUS_PROGRESS found={}", all.found.len());
                    self.ui.news_pending = true; // they come from the previous version
                    // Marked as done only once it is safely saved
                    if self.adopt_progress(all) {
                        android_bridge::previous_progress_done();
                    }
                    if let Some(w) = &mut self.world {
                        w.photos.reload_user_photos();
                    }
                    self.ui.show_toast(tr(self.ui.lang, "Recuperé tu progreso anterior", "Your previous progress is here"));
                }
                Err(e) => log::warn!("Progreso anterior ilegible: {e}"),
            }
            self.needs_redraw = true;
        }

        // Updates: one quiet check at the start, then whatever Updater.java reports
        if self.world.is_some() && !self.update_checked {
            self.update_checked = true;
            android_bridge::check_update();
        }
        for ev in android_bridge::take_updates() {
            let lang = self.ui.lang;
            let msg = match self.ui.updates.apply(ev) {
                Some(Notice::Available) => tr(lang, "Hay una versión nueva: Configuración → Actualizaciones", "New version available: Settings → Updates"),
                Some(Notice::UpToDate) => tr(lang, "Ya tenés la última versión", "You have the latest version"),
                Some(Notice::Offline) => tr(lang, "No se pudo buscar. Revisá tu conexión", "Could not check. Look at your connection"),
                Some(Notice::Failed) => tr(lang, "No se pudo actualizar. Probá de nuevo", "The update failed. Try again"),
                None => "",
            };
            if !msg.is_empty() {
                self.ui.show_toast(msg);
            }
            self.needs_redraw = true;
        }

        // SAF Export result
        if let Some(ok) = android_bridge::take_export_result() {
            let lang = self.ui.lang;
            if ok {
                self.ui.show_toast(tr(lang, "Progreso exportado", "Progress exported"));
            } else {
                self.ui.show_toast(tr(lang, "No se pudo exportar", "Export failed"));
            }
            self.needs_redraw = true;
        }

        if android_bridge::take_insets_dirty() {
            self.needs_redraw = true;
        }

        // Poll background street-route worker
        let mut route_updated = false;
        if let (Some(w), Some(r)) = (&mut self.world, &mut self.renderer) {
            if w.route_worker.poll() {
                let verts = w.route_worker.build_route_line_verts();
                r.update_route_lines(&verts);
                route_updated = true;
            }
        }

        // Advance camera / gestures / UI animations
        let mut keep_animating = route_updated | self.poll_pc();
        if self.ui.pc.player_on() {
            keep_animating |= self.ui.pc.player.step(dt);
        }
        let following = self.ui.pc.follow && self.ui.pc.live && self.ui.pc.player_on();
        if following {
            let at = Vec3::new(self.ui.pc.player.x, 0.0, -self.ui.pc.player.y);
            // With the whole map in view it does not show that it follows: gets closer
            if !self.was_following && self.camera.distance > 4000.0 {
                self.camera.focus_world(at, 1500.0);
            }
            self.camera.follow(at);
        }
        self.was_following = following;
        if let Some(bench) = &mut self.bench {
            bench.apply_camera(&mut self.camera);
            let f_acts = bench.poll_filter_actions();
            for act in f_acts {
                match act {
                    FilterBenchAction::OpenDrawer => {
                        self.ui.drawer_open = true;
                    }
                    FilterBenchAction::FlingDown(vel) => {
                        self.ui.gta.fling_panel(vel);
                    }
                    FilterBenchAction::FlingUp(vel) => {
                        self.ui.gta.fling_panel(-vel);
                    }
                    FilterBenchAction::OpenSubfilters(cat) => {
                        self.ui.gta.open_sf = Some(cat.to_string());
                    }
                    FilterBenchAction::CloseSubfilters => {
                        self.ui.gta.open_sf = None;
                    }
                    FilterBenchAction::ToggleCategory(cat) => {
                        if let Some(w) = &mut self.world {
                            if let Some(ridx) = w.filters.rows.iter().position(|r| r.key == cat) {
                                let cur = w.filters.is_row_on(ridx);
                                w.filters.set_row(ridx, !cur);
                                w.filters.recount(&w.pois, &w.found_ids);
                                self.pois_dirty = true;
                            }
                        }
                    }
                }
            }
            keep_animating = true;
        } else {
            let (inertia_delta, gest_anim) = self.gestures.step(dt);
            if let Some(delta_px) = inertia_delta {
                let center = self.camera.viewport * 0.5;
                self.camera.pan_drag(center, center + delta_px);
            }
            if gest_anim {
                keep_animating = true;
            }
            if self.camera.update(dt) {
                keep_animating = true;
            }
        }

        // Check long press while finger is held on map (Part C2!)
        if self.bench.is_none() {
            if let Some(pt) = self.gestures.poll_long_press() {
                self.camera.dragging = false;
                if let Some(g) = self.camera.screen_to_ground(pt, false) {
                    android_bridge::haptic(true);
                    self.ui.marker_editor = Some(MarkerEditorState {
                        x: g.x,
                        y: -g.z,
                        idx: None,
                        is_wp: false,
                        name: String::new(),
                        color: MARKER_COLORS[0].to_string(),
                        editing_name: false,
                    });
                    self.ui.location_info = None;
                    keep_animating = true;
                }
            }
            if self.gestures.awaiting_long_press() {
                keep_animating = true;
            }
        }

        let news_due = self.ui.news_pending;
        let animating = self.ui.step_animations(dt);
        if news_due && !self.ui.news_pending {
            self.save_progress(); // shown: it does not open by itself again
        }
        if animating {
            keep_animating = true;
        }

        // Streaming uploads (strictly budgeted)
        let mut uploaded_now = 0usize;
        let show_buildings = self.layers.buildings && !self.ui.perf_mode;
        if let (Some(w), Some(r)) = (&mut self.world, &mut self.renderer) {
            uploaded_now = r.upload_chunks_budgeted(&mut w.streamer);
            if uploaded_now > 0 {
                if self.first_map_visible_ms.is_none()
                    && (r.loaded_overview > 0 || r.loaded_base > 0)
                {
                    let ms = self.launch_time.elapsed().as_secs_f32() * 1000.0;
                    self.first_map_visible_ms = Some(ms);
                    log::info!("LEONIDA_FIRST_MAP_MS {:.1}", ms);
                }
                if w.streamer.has_pending() {
                    keep_animating = true;
                }
            }

            let moved = (self.camera.target - self.last_priority_pos).length_squared() > 250.0 * 250.0
                || (self.camera.distance - self.last_priority_dist).abs() > 180.0;
            if self.priorities_dirty || moved {
                let frustum = Frustum::from_view_proj(self.camera.view_proj_matrix());
                w.streamer.update_priorities(
                    &self.camera,
                    &frustum,
                    &r.loaded_ids,
                    show_buildings,
                );
                r.evict_if_over_budget(&self.camera, &frustum);
                self.last_priority_pos = self.camera.target;
                self.last_priority_dist = self.camera.distance;
                self.priorities_dirty = false;
            }

            if w.photos.poll_uploads(&self.egui_ctx) {
                keep_animating = true;
            }
        }

        if self.pois_dirty {
            self.rebuild_poi_instances();
        }
        let chain_scale = (self.camera.distance / 2000.0).log2().round().exp2().clamp(0.25, 16.0);
        if chain_scale != self.chain_scale {
            self.chain_scale = chain_scale;
            self.chains_dirty = true;
        }
        if self.chains_dirty {
            self.rebuild_chain_lines();
        }

        let clock_hm = self.compute_tod_lighting();
        let (Some(win), Some(r), Some(egui_state)) = (
            self.window.clone(),
            self.renderer.as_mut(),
            self.egui_state.as_mut(),
        ) else {
            return;
        };
        if !r.has_surface() {
            return;
        }

        let size = win.inner_size();
        let dpi = dpi_of(&win);
        let insets = android_bridge::current_insets();
        let mut raw_input = egui_state.take_egui_input(&win);
        // `egui_state` is recreated on every resume and its clock restarts at 0; with time going back,
        // panels opened before leaving the app stayed invisible
        raw_input.time = Some(now_s);
        if (dpi - win.scale_factor() as f32).abs() > 0.001 {
            raw_input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.width as f32, size.height as f32) / dpi));
            if let Some(v) = raw_input.viewports.get_mut(&raw_input.viewport_id) {
                v.native_pixels_per_point = Some(dpi);
            }
        }

        let mut names_prims = Vec::new();
        let mut names_textures = egui::TexturesDelta::default();
        let mut main_prims = Vec::new();
        let mut main_textures = egui::TexturesDelta::default();
        let mut ui_actions = crate::ui::UiActions::default();
        let mut splash_anim = false;
        let mut egui_wants_frame = false;
        let map_ready = self.first_map_visible_ms.is_some();

        if let Some(w) = &mut self.world {
            let bench_str = self.bench.as_ref().map(|b| {
                format!(
                    "BENCH {} {:.1}/{:.0}s | DPR {:.2} | {} POIs",
                    b.mode.name(),
                    b.elapsed_s,
                    b.mode.duration_secs(),
                    r.render_dpr,
                    r.poi_instance_count
                )
            });

            let proxy = self.proxy.clone();
            let wake_photo = move || {
                let _ = proxy.send_event(AppEvent::Wake);
            };
            let lang_now = self.ui.lang;
            let safe_bot_dp = insets.bottom / dpi.max(1.0);

            let main_out = self.egui_ctx.run(raw_input, |ctx| {
                let gta_on = self.ui.gta.on;
                let window_open = self.ui.active_modal.is_open() || self.ui.marker_editor.is_some();
                self.ui.modal_drag = if window_open { self.gestures.sheet_drag_dp } else { 0.0 };
                ui_actions = kit::skinned(gta_on, || self.ui.draw_main_ui(
                    ctx,
                    &self.camera,
                    &w.pois,
                    &mut w.filters,
                    &w.chains,
                    &w.atlas,
                    &self.assets,
                    &w.labels,
                    &w.streets,
                    &w.counties,
                    &w.found_ids,
                    &w.notes,
                    &w.markers,
                    w.waypoint.as_ref(),
                    &mut w.photos,
                    &mut self.layers,
                    &w.i18n,
                    self.day,
                    clock_hm,
                    insets,
                    dpi,
                    now_s,
                    self.gestures.drawer_drag_dp,
                    if window_open { 0.0 } else { self.gestures.sheet_drag_dp },
                    bench_str.as_deref(),
                    wake_photo.clone(),
                ));
                splash_anim = splash::show_splash(
                    ctx,
                    &mut self.ui.splash,
                    lang_now,
                    map_ready,
                    safe_bot_dp,
                    wake_photo.clone(),
                );
            });
            // egui hides a new area on its first frame and asks for another one right away
            egui_wants_frame = main_out
                .viewport_output
                .values()
                .any(|v| v.repaint_delay.is_zero());
            egui_state.handle_platform_output(&win, main_out.platform_output);
            main_prims = self.egui_ctx.tessellate(main_out.shapes, dpi);
            main_textures = main_out.textures_delta;

            // Under-POI map place labels pass
            self.labels_ctx.set_pixels_per_point(dpi.max(1.0));
            let mut lbl_input = egui::RawInput::default();
            lbl_input.screen_rect = Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(
                    size.width as f32 / dpi.max(1.0),
                    size.height as f32 / dpi.max(1.0),
                ),
            ));
            let labels_out = self.labels_ctx.run(lbl_input, |ctx| {
                self.ui
                    .draw_map_labels(ctx, &self.camera, &w.labels, self.layers, dpi, insets);
            });
            names_prims = self.labels_ctx.tessellate(labels_out.shapes, dpi.max(1.0));
            names_textures = labels_out.textures_delta;
        }

        if splash_anim {
            keep_animating = true;
        }

        let screen_desc = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.width.max(1), size.height.max(1)],
            pixels_per_point: dpi.max(1.0),
        };

        let is_moving = keep_animating
            || self.gestures.is_active()
            || self.bench.is_some()
            || uploaded_now > 0;
        let crisp_idle_now = if is_moving {
            self.crisp_rendered = false;
            self.stopped_moving_at = None;
            false
        } else {
            if self.stopped_moving_at.is_none() {
                self.stopped_moving_at = Some(now);
            }
            true
        };

        let mut render_layers = self.layers;
        if self.ui.perf_mode {
            render_layers.buildings = false;
        }

        let render_t0 = Instant::now();
        let draw_res = r.render_frame(
            &self.camera,
            self.day,
            self.dusk,
            render_layers,
            UiDrawData {
                names: names_prims,
                names_textures,
                main: main_prims,
                main_textures,
                screen: screen_desc,
            },
            crisp_idle_now,
        );
        let gpu_submit_ms = render_t0.elapsed().as_secs_f32() * 1000.0;

        if crisp_idle_now && !self.crisp_rendered {
            self.crisp_rendered = true;
            if let Some(t_stop) = self.stopped_moving_at.take() {
                let settle_ms = t_stop.elapsed().as_secs_f32() * 1000.0;
                self.last_crisp_settle_ms = Some(settle_ms);
                log::info!(
                    "LEONIDA_CRISP_SETTLE_MS {:.1} res={}x{} msaa4x={}",
                    settle_ms,
                    size.width,
                    size.height,
                    r.supports_msaa_4x
                );
            }
        }

        match draw_res {
            Ok(()) => {}
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                r.resize(size.width, size.height, dpi);
                keep_animating = true;
            }
            Err(wgpu::SurfaceError::Timeout) => log::warn!("Surface timeout"),
            Err(wgpu::SurfaceError::OutOfMemory) => log::error!("Surface OutOfMemory"),
            Err(wgpu::SurfaceError::Other) => log::warn!("Surface other error"),
        }

        let display_hz = android_bridge::display_hz();
        r.record_frame_time_for_scaling(raw_dt * 1000.0, gpu_submit_ms, display_hz, is_moving);

        // Benchmark recording with UNCLAMPED `raw_dt` (A3)
        let mut finished_bench = false;
        if let Some(bench) = &mut self.bench {
            if bench.record_frame(
                raw_dt,
                r.poi_instance_count,
                r.gpu_geom_mb(),
                r.render_dpr,
                r.use_msaa_4x,
            ) {
                finished_bench = true;
            }
        }
        if finished_bench {
            if let Some(bench) = self.bench.take() {
                let dir = android_bridge::files_dir()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."));
                let backend = self
                    .renderer
                    .as_ref()
                    .map(|r| r.adapter_name.clone())
                    .unwrap_or_default();
                let _ = bench.save_report(
                    &dir,
                    self.first_map_visible_ms,
                    self.last_crisp_settle_ms,
                    &backend,
                );
                if let (Some(w), Some((cats, sf_off, hf))) =
                    (&mut self.world, self.saved_cats_before_bench.take())
                {
                    w.filters.enabled_cats = cats;
                    w.filters.off_sf = sf_off;
                    self.ui.hide_found = hf;
                    self.ui.drawer_open = false;
                    self.ui.gta.open_sf = None;
                    self.pois_dirty = true;
                    self.chains_dirty = true;
                }
                self.crisp_rendered = false;
                keep_animating = true;
            }
        }

        // ---- Process UI Actions (Part B & C) ----
        let lang = self.ui.lang;
        if ui_actions.focus_search {
            self.ui.search_active = true;
            self.ui.ime_target = Some(ImeTarget::Search);
            self.ui.drawer_open = false;
            android_bridge::show_keyboard(&self.ui.search_query);
            keep_animating = true;
        }
        if ui_actions.clear_search {
            self.ui.search_query.clear();
            self.ui.search_hits.clear();
            android_bridge::sync_keyboard_text("");
            keep_animating = true;
        }
        if ui_actions.hide_keyboard {
            self.ui.search_active = false;
            self.ui.ime_target = None;
            android_bridge::hide_keyboard();
        }
        if let Some(hit) = ui_actions.select_hit {
            self.apply_search_hit(hit);
            keep_animating = true;
        }
        if ui_actions.toggle_2d_3d {
            self.camera.toggle_2d_3d();
            keep_animating = true;
        }
        if ui_actions.center_map || ui_actions.select_leonida_all {
            self.center_map();
            keep_animating = true;
        }
        if ui_actions.cycle_tod {
            self.ui.tod_mode = self.ui.tod_mode.next();
            self.compute_tod_lighting();
            self.save_progress();
            keep_animating = true;
        }
        if ui_actions.focus_pc_address {
            self.ui.ime_target = Some(ImeTarget::PcAddress);
            android_bridge::show_keyboard(&self.ui.pc.address);
            keep_animating = true;
        }
        if ui_actions.pc_test || ui_actions.pc_search || ui_actions.pc_sync || ui_actions.pc_toggle_live {
            self.ui.ime_target = None;
            android_bridge::hide_keyboard();
            keep_animating = true;
            let saved = lan::parse_address(&self.ui.pc.address);
            if ui_actions.pc_test {
                self.test_pc();
            } else if ui_actions.pc_toggle_live && self.ui.pc.live_on {
                self.ui.pc.live_on = false;
                self.ui.pc.live = false;
                self.ui.pc.player.active = false;
                self.ui.pc.note = None;
                self.lan.set_live(saved, false);
                self.save_progress();
            } else if !self.ui.pc.busy {
                self.ui.pc.busy = true;
                if ui_actions.pc_sync {
                    self.pc_note(true, "Sincronizando…", "Syncing…");
                    self.ui.show_toast(tr(lang, "Sincronizando con la PC…", "Syncing with the PC…"));
                    if let Some(w) = &self.world {
                        self.lan.sync(saved, w.mine());
                    }
                } else {
                    self.pc_note(true, "Buscando la PC en tu Wi-Fi…", "Looking for the PC on your Wi-Fi…");
                    self.live_after_found = ui_actions.pc_toggle_live;
                    if ui_actions.pc_search {
                        self.lan.search();
                    } else {
                        self.lan.reach(saved);
                    }
                }
            }
        }
        if ui_actions.toggle_follow {
            self.ui.pc.follow = !self.ui.pc.follow;
            keep_animating = true;
        }
        if let Some(cid) = ui_actions.select_county {
            self.ui.pc.follow = false;
            let topbar_px = self.ui.topbar_h(egui::vec2(size.width as f32, size.height as f32) / dpi) * dpi + insets.top;
            if let Some(w) = &self.world {
                if let Some((t, d)) = w.counties.frame_2d(&cid, self.camera.viewport, 0.0, topbar_px, FOV_Y_DEG.to_radians()) {
                    self.camera.force_2d = false;
                    self.camera.fly_to(t, d, Some(MIN_PITCH), 0.0, 0.65);
                }
            }
            self.ui.active_county_tab = Some(cid.clone());
            if let Some(r) = &mut self.renderer {
                r.active_county_id = Some(cid);
            }
            keep_animating = true;
        }
        if let Some((px, py, pd, cid)) = ui_actions.jump_county_place {
            self.ui.pc.follow = false;
            self.camera.focus_world(Vec3::new(px, 0.0, -py), pd);
            self.ui.active_county_tab = Some(cid.clone());
            if let Some(r) = &mut self.renderer {
                r.active_county_id = Some(cid);
            }
            keep_animating = true;
        }
        if let Some(poi_idx) = ui_actions.toggle_found_poi {
            android_bridge::haptic(false);
            if let Some(w) = &mut self.world {
                let id = w.pois.items[poi_idx].id.clone();
                if !w.found_ids.remove(&id) {
                    w.found_ids.insert(id);
                }
                w.filters.recount(&w.pois, &w.found_ids);
                self.pois_dirty = true;
            }
            self.save_progress();
            keep_animating = true;
        }
        if let Some(poi_idx) = ui_actions.zoom_3d_poi {
            if let Some(w) = &self.world {
                if let Some(item) = w.pois.items.get(poi_idx) {
                    self.camera.force_2d = false;
                    self.camera.fly_to(
                        Vec3::new(item.x, 0.0, -item.y),
                        650.0,
                        Some(0.78),
                        0.0,
                        0.65,
                    );
                }
            }
            keep_animating = true;
        }
        if let Some(step_idx) = ui_actions.select_poi_step {
            self.focus_poi_card(step_idx, 900.0);
            keep_animating = true;
        }
        if ui_actions.start_portal_tour {
            let mut target_idx = None;
            if let Some(w) = &mut self.world {
                w.filters.enabled_cats.insert("portal".to_string());
                if let Some(list) = w.chains.chains.get("portal") {
                    target_idx = list
                        .iter()
                        .copied()
                        .find(|&i| !w.found_ids.contains(&w.pois.items[i].id))
                        .or_else(|| list.first().copied());
                }
            }
            if let Some(idx) = target_idx {
                self.focus_poi_card(idx, 1000.0);
                self.save_progress();
            }
            keep_animating = true;
        }
        if let Some(sf_key) = ui_actions.start_mystery_tour {
            let mut target_idx = None;
            let chain_k = format!("misterios::{sf_key}");
            if let Some(w) = &mut self.world {
                if let Some(&ri) = w.filters.row_by_key.get(&chain_k) {
                    w.filters.set_row(ri, true);
                }
                if let Some(list) = w.chains.chains.get(&chain_k) {
                    target_idx = list
                        .iter()
                        .copied()
                        .find(|&i| !w.found_ids.contains(&w.pois.items[i].id))
                        .or_else(|| list.first().copied());
                }
            }
            if let Some(idx) = target_idx {
                self.focus_poi_card(idx, 1000.0);
                self.save_progress();
            }
            keep_animating = true;
        }
        if ui_actions.go_nearest_unfound {
            let cam_x = self.camera.target.x;
            let cam_y = -self.camera.target.z;
            let mut best_vis: Option<(usize, f32)> = None;
            let mut best_any: Option<(usize, f32)> = None;
            if let Some(w) = &self.world {
                for (i, item) in w.pois.items.iter().enumerate() {
                    let trackable = w
                        .pois
                        .cat_index
                        .get(&item.c)
                        .is_some_and(|&ci| w.pois.categories[ci].trackable);
                    if !trackable || w.found_ids.contains(&item.id) {
                        continue;
                    }
                    let d2 = (item.x - cam_x).powi(2) + (item.y - cam_y).powi(2);
                    if w.filters.is_item_visible(item)
                        && best_vis.map(|(_, bd)| d2 < bd).unwrap_or(true)
                    {
                        best_vis = Some((i, d2));
                    }
                    if best_any.map(|(_, bd)| d2 < bd).unwrap_or(true) {
                        best_any = Some((i, d2));
                    }
                }
            }
            if let Some((idx, _)) = best_vis.or(best_any) {
                self.focus_poi_card(idx, 1000.0);
            } else {
                self.ui.show_toast(tr(lang, "¡Encontraste todo!", "Everything found!"));
            }
            keep_animating = true;
        }
        if ui_actions.filters_changed || ui_actions.hide_found_changed {
            self.pois_dirty = true;
            self.chains_dirty = true;
            self.save_progress();
            keep_animating = true;
        }
        if ui_actions.layers_changed {
            self.priorities_dirty = true;
            self.save_progress();
            keep_animating = true;
        }
        if ui_actions.close_drawer {
            self.ui.drawer_open = false;
            keep_animating = true;
        }
        if ui_actions.close_sheet {
            self.ui.selected_poi = None;
            self.ui.location_info = None;
            self.pois_dirty = true;
            self.chains_dirty = true;
            keep_animating = true;
        }
        if let Some(new_lang) = ui_actions.set_lang {
            self.ui.lang = new_lang;
            self.save_progress();
            keep_animating = true;
        }
        if let Some(id) = ui_actions.toggle_trophy {
            android_bridge::haptic(false);
            if let Some(w) = &mut self.world {
                let key = crate::trophies::key(id);
                if !w.found_ids.remove(&key) {
                    w.found_ids.insert(key);
                }
            }
            self.save_progress();
            keep_animating = true;
        }
        if ui_actions.settings_changed {
            self.save_progress();
            keep_animating = true;
        }
        if ui_actions.toggle_splash {
            self.ui.splash_enabled = !self.ui.splash_enabled;
            self.save_progress();
            keep_animating = true;
        }
        if ui_actions.dock_changed {
            self.save_progress();
            keep_animating = true;
        }
        if ui_actions.toggle_gta {
            self.ui.gta.on = !self.ui.gta.on;
            self.ui.gta.go(crate::ui::gta::GtaTab::Map);
            self.save_progress();
            keep_animating = true;
        }
        if let Some(i) = ui_actions.select_poi {
            self.ui.selected_poi = Some(i);
            self.ui.location_info = None;
            self.ui.sheet_scroll.scroll_to(0.0);
            self.pois_dirty = true;
            self.chains_dirty = true;
            keep_animating = true;
        }
        if ui_actions.toggle_perf_mode {
            self.ui.perf_mode = !self.ui.perf_mode;
            self.priorities_dirty = true;
            self.save_progress();
            keep_animating = true;
        }
        if ui_actions.check_update {
            self.ui.updates.step = Step::Checking;
            self.ui.updates.asked = true;
            android_bridge::check_update();
            keep_animating = true;
        }
        if ui_actions.install_update {
            self.save_progress(); // Android closes the app to install
            self.ui.updates.step = Step::Downloading(0);
            android_bridge::install_update();
            keep_animating = true;
        }
        if let Some(url) = ui_actions.open_url {
            android_bridge::open_url(&url);
        }
        if let Some(txt) = ui_actions.copy_text {
            android_bridge::copy_to_clipboard(&txt);
            self.ui.show_toast(tr(lang, "Código copiado", "Code copied"));
            keep_animating = true;
        }
        if let Some(pid) = ui_actions.pick_user_photo_for_poi {
            self.pending_photo_poi = Some(pid);
            android_bridge::pick_photo();
        }
        if let Some(pid) = ui_actions.delete_user_photo_for_poi {
            if let Some(w) = &mut self.world {
                w.photos.delete_user_photo(&pid);
            }
            self.ui.show_toast(tr(lang, "Captura borrada", "Screenshot removed"));
            keep_animating = true;
        }
        if let Some((pid, cur_note)) = ui_actions.focus_poi_note {
            self.ui.ime_target = Some(ImeTarget::PoiNote(pid));
            android_bridge::show_keyboard(&cur_note);
            keep_animating = true;
        }
        if let Some(cur_name) = ui_actions.focus_marker_name {
            self.ui.ime_target = Some(ImeTarget::MarkerName);
            android_bridge::show_keyboard(&cur_name);
            keep_animating = true;
        }
        if let Some((mx, my)) = ui_actions.open_marker_editor_at {
            self.ui.location_info = None;
            self.ui.marker_editor = Some(MarkerEditorState {
                x: mx,
                y: my,
                idx: None,
                is_wp: false,
                name: String::new(),
                color: MARKER_COLORS[0].to_string(),
                editing_name: false,
            });
            keep_animating = true;
        }
        if let Some((idx_opt, mk)) = ui_actions.save_marker {
            if let Some(w) = &mut self.world {
                if let Some(idx) = idx_opt.filter(|&i| i < w.markers.len()) {
                    w.markers[idx] = mk;
                } else {
                    w.markers.push(mk);
                }
            }
            self.save_progress();
            self.ui.show_toast(tr(lang, "Marcador guardado", "Marker saved"));
            keep_animating = true;
        }
        if let Some(idx) = ui_actions.delete_marker {
            if let Some(w) = &mut self.world {
                if idx < w.markers.len() {
                    w.markers.remove(idx);
                }
            }
            self.save_progress();
            self.ui.show_toast(tr(lang, "Marcador eliminado", "Marker deleted"));
            keep_animating = true;
        }
        if let Some((wx, wy, label)) = ui_actions.set_waypoint {
            let cam_x = self.camera.target.x;
            let cam_y = -self.camera.target.z;
            let me = &self.ui.pc.player;
            let from = if self.ui.pc.player_on() { [me.x, me.y] } else { [cam_x, cam_y] };
            if let Some(at) = self.pc_for_waypoint() {
                self.lan.send_waypoint(at, Some((wx, wy, label.clone())));
            }
            if let Some(w) = &mut self.world {
                w.waypoint = Some(WaypointState {
                    x: wx,
                    y: wy,
                    label,
                });
                w.route_worker.request(from, [wx, wy]);
            }
            self.ui.show_toast(tr(lang, "Destino fijado · Calculando ruta...", "Destination set · Routing..."));
            keep_animating = true;
        }
        if ui_actions.clear_waypoint {
            if let Some(at) = self.pc_for_waypoint() {
                self.lan.send_waypoint(at, None);
            }
            if let Some(w) = &mut self.world {
                w.waypoint = None;
                w.route_worker.clear();
            }
            if let Some(r) = &mut self.renderer {
                r.update_route_lines(&[]);
            }
            self.ui.show_toast(tr(lang, "Destino quitado", "Destination cleared"));
            keep_animating = true;
        }
        if ui_actions.export_progress {
            self.save_progress();
            if let Some(w) = &self.world {
                // The home address stays out of a file that may be shared
                let mut out = w.progress.clone();
                out.extra.remove("pcAddress");
                out.extra.remove("pcLive");
                if let Ok(json) = serde_json::to_string_pretty(&out) {
                    android_bridge::export_progress_json(&json);
                }
            }
        }
        if ui_actions.start_import_progress {
            android_bridge::pick_import_json();
        }
        if let Some(imported) = ui_actions.confirm_import_progress {
            self.adopt_progress(imported);
            self.ui.show_toast(tr(self.ui.lang, "Progreso importado", "Progress imported"));
            keep_animating = true;
        }
        if ui_actions.confirm_reset_progress {
            if let Some(w) = &mut self.world {
                w.found_ids.clear();
                w.filters.recount(&w.pois, &w.found_ids);
            }
            self.pois_dirty = true;
            self.save_progress();
            self.ui.show_toast(tr(lang, "Progreso reiniciado", "Progress reset"));
            keep_animating = true;
        }
        if ui_actions.request_redraw || uploaded_now > 0 || egui_wants_frame {
            keep_animating = true;
        }

        android_bridge::set_has_open_overlay(self.ui.has_open_overlay());
        let need_crisp_pass = !keep_animating && !self.crisp_rendered && !self.gestures.is_active();
        if need_crisp_pass && self.stopped_moving_at.is_none() {
            self.stopped_moving_at = Some(Instant::now());
        }
        self.needs_redraw = keep_animating || need_crisp_pass;
        if self.needs_redraw {
            self.request_redraw_now();
        } else {
            self.idle_redraw_count += 1;
        }
    }

    fn apply_search_hit(&mut self, hit: SearchHit) {
        self.ui.pc.follow = false;
        self.ui.search_active = false;
        self.ui.ime_target = None;
        self.ui.search_query.clear();
        self.ui.search_hits.clear();
        android_bridge::sync_keyboard_text("");

        match hit {
            SearchHit::Zone(zi) => {
                if let Some(w) = &self.world {
                    if let Some(l) = w.labels.get(zi) {
                        self.camera.focus_world(l.world_pos, 1800.0);
                    }
                }
            }
            SearchHit::Street { gx, gy, .. } => {
                self.camera.focus_world(Vec3::new(gx, 0.0, -gy), 1100.0);
            }
            SearchHit::Poi(pi) => {
                self.focus_poi_card(pi, 1100.0);
            }
        }
        self.priorities_dirty = true;
    }
}

/// egui divides by the scale of the window, which on a tablet and in the desktop preview is not the
/// one being used.
fn for_egui(win: &Window, mut touch: winit::event::Touch) -> WindowEvent {
    let f = win.scale_factor() / dpi_of(win) as f64;
    touch.location.x *= f;
    touch.location.y *= f;
    WindowEvent::Touch(touch)
}

#[cfg(not(target_os = "android"))]
impl LeonidaApp {
    pub fn preview_window(&self) -> Option<Arc<Window>> {
        self.window.clone()
    }

    /// Two-finger gesture made with the mouse: only over the map.
    pub fn preview_two_finger(&mut self, at: Vec2, zoom: f32, turn: f32, tilt: f32) {
        let Some(win) = &self.window else { return };
        let dp = at / dpi_of(win);
        let free = !self.ui.active_modal.is_open() && !self.ui.splash.is_active() && self.ui.marker_editor.is_none();
        if free && !self.ui.hit_rects.contains_any_ui(egui::pos2(dp.x, dp.y)) {
            self.camera.touch_two_finger(at, at, zoom, turn, tilt);
            self.needs_redraw = true;
            self.request_redraw_now();
        }
    }
}

/// On a tablet everything is drawn a bit smaller, to show as much as the PC app.
const TABLET_ZOOM: f32 = 0.85;

/// Pixels per dp of the window (the desktop preview sets its own).
fn dpi_of(win: &Window) -> f32 {
    let k = win.scale_factor() as f32;
    #[cfg(not(target_os = "android"))]
    let k = crate::vista::scale().unwrap_or(k);
    let size = win.inner_size();
    let side = size.width.min(size.height) as f32 / k;
    if side >= crate::ui::TABLET_SIDE { (k * TABLET_ZOOM).max(1.0) } else { k }
}

impl ApplicationHandler<AppEvent> for LeonidaApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.suspended = false;
        if let Err(e) = self.ensure_world_loaded() {
            log::error!("Error cargando datos: {e}");
            return;
        }
        if let Some(w) = &self.world {
            w.streamer.set_paused(false);
        }
        self.lan.set_paused(false);

        let attrs = WindowAttributes::default().with_title("Leonida Map");
        #[cfg(not(target_os = "android"))]
        let attrs = crate::vista::window(attrs);
        let win = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                log::error!("Error creando ventana: {e}");
                return;
            }
        };
        let size = win.inner_size();
        let dpi = dpi_of(&win);
        self.camera.set_viewport(size.width, size.height);

        self.egui_state = Some(egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &*win,
            Some(dpi),
            None,
            None,
        ));

        if let Some(r) = &mut self.renderer {
            if let Err(e) = r.resume_surface(win.clone(), dpi) {
                log::error!("Error recreando surface: {e}");
            } else {
                log::info!(
                    "Surface recreada ({}x{}, dpr={:.2}), {} sub-zonas conservadas en GPU",
                    size.width,
                    size.height,
                    dpi,
                    r.chunks.len()
                );
            }
        } else if let Some(w) = &self.world {
            match MobileRenderer::new(win.clone(), &w.atlas, &w.counties, dpi) {
                Ok(r) => {
                    self.renderer = Some(r);
                    self.pois_dirty = true;
                    self.chains_dirty = true;
                }
                Err(e) => {
                    log::error!("Error inicializando MobileRenderer: {e}");
                }
            }
        }

        self.window = Some(win);
        self.priorities_dirty = true;
        self.crisp_rendered = false;
        self.needs_redraw = true;
        self.last_frame_time = Instant::now();
        self.request_redraw_now();
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        log::info!("App suspendida: liberando solo surface, 0 trabajo en segundo plano");
        self.suspended = true;
        self.needs_redraw = false;
        for id in self.gestures.forget_fingers() {
            if let (Some(win), Some(es)) = (&self.window, &mut self.egui_state) {
                let end = winit::event::Touch {
                    device_id: winit::event::DeviceId::dummy(),
                    phase: TouchPhase::Cancelled,
                    location: winit::dpi::PhysicalPosition::new(0.0, 0.0),
                    force: None,
                    id,
                };
                let _ = es.on_window_event(win, &for_egui(win, end));
            }
        }
        self.camera.dragging = false;
        if let Some(w) = &self.world {
            w.streamer.set_paused(true);
        }
        self.lan.set_paused(true);
        if let Some(r) = &mut self.renderer {
            r.suspend_surface();
        }
        self.window = None;
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: AppEvent) {
        if !self.suspended {
            self.needs_redraw = true;
            self.request_redraw_now();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.suspended {
            return;
        }
        let dpi = self
            .window
            .as_ref()
            .map(|w| dpi_of(w))
            .unwrap_or(2.0)
            .max(1.0);

        match &event {
            WindowEvent::CloseRequested => {
                self.save_progress();
                event_loop.exit();
                return;
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    self.camera.set_viewport(new_size.width, new_size.height);
                    if let Some(r) = &mut self.renderer {
                        r.resize(new_size.width, new_size.height, dpi);
                    }
                    self.priorities_dirty = true;
                    self.crisp_rendered = false;
                    self.needs_redraw = true;
                    self.request_redraw_now();
                }
            }
            WindowEvent::RedrawRequested => {
                self.render_and_step();
                return;
            }
            WindowEvent::Touch(touch) => {
                let pos_px = Vec2::new(touch.location.x as f32, touch.location.y as f32);
                let pos_dp = egui::Pos2::new(pos_px.x / dpi, pos_px.y / dpi);

                // If splash is active, any touch skips it immediately
                if self.ui.splash.is_active() {
                    if touch.phase == TouchPhase::Started {
                        self.ui.splash.skip();
                        self.needs_redraw = true;
                        self.request_redraw_now();
                    }
                    return;
                }

                match touch.phase {
                    TouchPhase::Started => {
                        let landscape = self.camera.viewport.x >= self.camera.viewport.y;
                        let tablet = crate::ui::is_tablet(egui::vec2(self.camera.viewport.x, self.camera.viewport.y) / dpi);
                        let rects = &self.ui.hit_rects;
                        let has = |r: Option<egui::Rect>| r.is_some_and(|r| r.contains(pos_dp));
                        // The edge arrow answers as soon as it is touched, still or sliding
                        if has(rects.fab_tab) && !self.ui.active_modal.is_open() {
                            self.ui.fab_shown_at = Some(Instant::now());
                        }
                        let rects = &self.ui.hit_rects;
                        let mut left_edge = false;
                        let free = !self.ui.active_modal.is_open() && self.ui.marker_editor.is_none();
                        let drawer_tab = free && has(rects.drawer_tab) && !has(rects.sheet);
                        let hit_owner = if drawer_tab {
                            // Like the right one: opens as soon as it is touched
                            if tablet {
                                self.ui.gta.dock_hidden = false;
                            } else {
                                self.ui.drawer_open = true;
                            }
                            TouchOwner::Ui
                        } else if self.ui.active_modal.is_open()
                            || self.ui.marker_editor.is_some()
                        {
                            let window = if self.ui.marker_editor.is_some() { rects.marker_editor } else { rects.modal };
                            if has(window) && !has(rects.modal_spin) {
                                TouchOwner::ModalSwipe
                            } else {
                                TouchOwner::Ui
                            }
                        } else if self
                            .ui
                            .hit_rects
                            .drawer
                            .is_some_and(|r| r.contains(pos_dp))
                        {
                            TouchOwner::DrawerSwipe
                        } else if self.ui.drawer_open && !landscape && !tablet {
                            TouchOwner::Ui
                        } else if has(rects.sheet) {
                            TouchOwner::SheetSwipe
                        } else if self.ui.hit_rects.contains_any_ui(pos_dp) {
                            TouchOwner::Ui
                        } else {
                            let inset = android_bridge::current_insets().left / dpi;
                            left_edge = !self.ui.drawer_open && pos_dp.x < inset + 28.0;
                            TouchOwner::Map
                        };

                        if hit_owner == TouchOwner::Map && self.ui.ime_target.is_some() {
                            self.ui.search_active = false;
                            self.ui.ime_target = None;
                            android_bridge::hide_keyboard();
                        }

                        let for_ui = hit_owner != TouchOwner::Map && !drawer_tab;
                        if for_ui && self.gestures.start_ui_finger(touch.id) {
                            if let (Some(win), Some(es)) = (&self.window, &mut self.egui_state) {
                                let _ = es.on_window_event(win, &for_egui(win, *touch));
                            }
                            self.needs_redraw = true;
                            self.request_redraw_now();
                            return;
                        }
                        self.gestures.on_touch_start(touch.id, pos_px, hit_owner);
                        if left_edge {
                            self.gestures.arm_edge();
                        }
                        if hit_owner == TouchOwner::ModalSwipe {
                            // From the title or a side column it always closes; from the content, only at its top
                            let m = self.ui.hit_rects.modal;
                            self.modal_grab_top = m.is_some_and(|m| {
                                pos_dp.y < m.min.y + 78.0 || landscape && !tablet && pos_dp.x < m.min.x + 194.0
                            }) || !self.ui.active_modal.scrolls();
                        }
                        // The edge arrow keeps its touch: the panel appears under the finger and must not take it
                        if for_ui {
                            if let (Some(win), Some(es)) = (&self.window, &mut self.egui_state) {
                                let _ = es.on_window_event(win, &for_egui(win, *touch));
                            }
                        } else if hit_owner == TouchOwner::Map {
                            self.camera.dragging = true;
                        }
                        self.needs_redraw = true;
                        self.request_redraw_now();
                        return;
                    }
                    TouchPhase::Moved => {
                        let modal = self.gestures.owner() == Some(TouchOwner::ModalSwipe);
                        let sheet_at_top = if modal {
                            self.modal_grab_top || self.ui.modal_scroll.is_at_top()
                        } else {
                            self.ui.hit_rects.sheet_scroll_at_top || self
                                .ui
                                .hit_rects
                                .sheet_handle
                                .is_some_and(|r| r.contains(pos_dp))
                        };
                        let was_dragging_panel =
                            self.gestures.drawer_dragging || self.gestures.sheet_dragging;
                        let (action, swallow) =
                            self.gestures.on_touch_move(touch.id, pos_px, dpi, sheet_at_top);
                        let now_dragging_panel =
                            self.gestures.drawer_dragging || self.gestures.sheet_dragging;
                        if !was_dragging_panel && now_dragging_panel {
                            if let (Some(win), Some(es)) = (&self.window, &mut self.egui_state) {
                                let mut cancel_t = *touch;
                                cancel_t.phase = TouchPhase::Cancelled;
                                let _ = es.on_window_event(win, &for_egui(win, cancel_t));
                            }
                        }
                        if let Some(act) = action {
                            if matches!(act, GestureAction::OpenDrawer) {
                                self.ui.drawer_open = true;
                            }
                            // Clear county highlight as soon as user pans/zooms the map manually
                            if self.ui.active_county_tab.is_some() {
                                self.ui.active_county_tab = None;
                                if let Some(r) = &mut self.renderer {
                                    r.active_county_id = None;
                                }
                            }
                            match act {
                                GestureAction::Pan { prev_px, curr_px } => {
                                    self.ui.pc.follow = false;
                                    self.camera.pan_drag(prev_px, curr_px);
                                }
                                GestureAction::TwoFinger {
                                    prev_mid,
                                    curr_mid,
                                    scale_ratio,
                                    angle_delta,
                                    tilt_delta_rad,
                                } => {
                                    self.camera.touch_two_finger(
                                        prev_mid,
                                        curr_mid,
                                        scale_ratio,
                                        angle_delta,
                                        tilt_delta_rad,
                                    );
                                }
                                _ => {}
                            }
                        }
                        if !swallow {
                            if let (Some(win), Some(es)) = (&self.window, &mut self.egui_state) {
                                let _ = es.on_window_event(win, &for_egui(win, *touch));
                            }
                        }
                        self.needs_redraw = true;
                        self.request_redraw_now();
                        return;
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        let was_map = self.gestures.owner() == Some(TouchOwner::Map);
                        let was_modal = self.gestures.owner() == Some(TouchOwner::ModalSwipe);
                        let cancelled = touch.phase == TouchPhase::Cancelled;
                        let (action, close_drawer, close_sheet) = self.gestures.on_touch_end(
                            touch.id,
                            dpi,
                            cancelled,
                            self.ui.hit_rects.drawer_width_dp.max(280.0),
                            self.ui.hit_rects.sheet_height_dp.max(260.0),
                        );
                        if was_map && self.gestures.owner().is_none() {
                            self.camera.dragging = false;
                        }
                        // egui forgets every other finger until this one ends
                        if self.gestures.end_ui_finger(touch.id)
                            && let (Some(win), Some(es)) = (&self.window, &mut self.egui_state)
                        {
                            let _ = es.on_window_event(win, &for_egui(win, *touch));
                        }
                        if close_drawer {
                            self.ui.drawer_open = false;
                            self.gestures.drawer_drag_dp = 0.0;
                        }
                        if close_sheet && was_modal {
                            if self.ui.ime_target.take().is_some() {
                                android_bridge::hide_keyboard();
                            }
                            if self.ui.marker_editor.is_some() {
                                self.ui.marker_editor = None;
                            } else {
                                self.ui.active_modal = ActiveModal::None;
                            }
                            self.gestures.sheet_drag_dp = 0.0;
                        } else if close_sheet {
                            self.ui.selected_poi = None;
                            self.ui.location_info = None;
                            self.gestures.sheet_drag_dp = 0.0;
                            self.pois_dirty = true;
                            self.chains_dirty = true;
                        }
                        if let Some(act) = action {
                            match act {
                                GestureAction::DoubleTap(_) => {
                                    // Same as the centre button: the whole map, as at the start
                                    self.center_map();
                                    if self.ui.selected_poi.take().is_some() | self.ui.location_info.take().is_some() {
                                        self.pois_dirty = true;
                                        self.chains_dirty = true;
                                    }
                                }
                                GestureAction::Tap(pt) => {
                                    if let Some(poi_idx) = self.pick_nearest_poi(pt, dpi) {
                                        self.ui.selected_poi = Some(poi_idx);
                                        self.ui.location_info = None;
                                        self.ui.drawer_open = false;
                                        self.ui.sheet_scroll.scroll_to(0.0);
                                        self.pois_dirty = true;
                                        self.chains_dirty = true;
                                    } else if self.ui.selected_poi.is_some()
                                        || self.ui.location_info.is_some()
                                    {
                                        self.ui.selected_poi = None;
                                        self.ui.location_info = None;
                                        self.pois_dirty = true;
                                        self.chains_dirty = true;
                                    } else if let Some(g) = self.camera.screen_to_ground(pt, false) {
                                        // Empty map tap -> Location Info Card + cyan beacon!
                                        let gx = g.x;
                                        let gy = -g.z;
                                        let (hood, st) = self
                                            .world
                                            .as_ref()
                                            .map(|w| {
                                                let h = nearest_neighborhood(&w.labels, gx, gy);
                                                let s = w.streets.nearest(gx, gy, 180.0).map(str::to_string);
                                                (h.to_string(), s)
                                            })
                                            .unwrap_or_else(|| ("Leonida".to_string(), None));
                                        self.ui.location_info = Some(LocationInfoState {
                                            x: gx,
                                            y: gy,
                                            neighborhood: hood,
                                            street: st,
                                        });
                                    }
                                }
                                _ => {}
                            }
                        }
                        self.needs_redraw = true;
                        self.request_redraw_now();
                        return;
                    }
                }
            }
            _ => {}
        }

        if let (Some(win), Some(es)) = (&self.window, &mut self.egui_state) {
            let resp = es.on_window_event(win, &event);
            if resp.repaint {
                self.needs_redraw = true;
                self.request_redraw_now();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // At rest nothing is drawn, so a timer is needed to hide the round buttons
        event_loop.set_control_flow(match self.ui.fab_hide_in() {
            Some(left) if !self.suspended && !left.is_zero() => ControlFlow::WaitUntil(Instant::now() + left),
            _ => ControlFlow::Wait,
        });
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        if matches!(cause, winit::event::StartCause::ResumeTimeReached { .. }) {
            self.needs_redraw = true;
            self.request_redraw_now();
        }
    }
}

#[cfg(target_os = "android")]
pub fn run_android_app(app: android_activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("LeonidaMap"),
    );
    log::info!("Iniciando Leonida Map (Rust nativo)");

    let assets = AssetStore::from_android(app.asset_manager());
    let event_loop = EventLoop::<AppEvent>::with_user_event()
        .with_android_app(app)
        .build()
        .expect("Error creando EventLoop Android");
    let proxy = event_loop.create_proxy();
    let mut handler = LeonidaApp::new(assets, proxy);
    if let Err(e) = event_loop.run_app(&mut handler) {
        log::error!("Error en EventLoop: {e}");
    }
}
