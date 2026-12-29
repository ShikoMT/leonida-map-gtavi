pub mod card3d;
pub mod filters_panel;
pub mod gta;
pub mod icons_vec;
pub mod kit;
pub mod win;
pub mod layout_record;
pub mod markers;
pub mod minimap;
pub mod modals;
pub mod nav;
pub mod news;
pub mod splash;
pub mod overlays;
pub mod poi_card;
pub mod svg_data;
pub mod top_bar;
pub mod trophy_card;

pub use layout_record::LayoutRecorder;
pub use markers::{CustomMarker, LocationInfoState, MarkerEditorState, WaypointState};
pub use modals::{HelpTab, ModTab, SettingsTab};
pub use top_bar::TodMode;

use crate::camera::Camera;
use crate::chains::ChainIndex;
use crate::i18n::{I18n, Lang};
use crate::icons::IconAtlas;
use crate::menu::{FilterState, LM_GROUPS};
use crate::pacing::FpsLimit;
use crate::photos::PhotoCache;
use crate::pois::PoiDatabase;
use crate::world_data::{CountyData, LayerVisibility, MapLabel, StreetIndex};
use egui::{
    Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, Rect, Stroke,
    TextureHandle, TextureOptions, Vec2, pos2,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// CSS/sRGB-space premultiplied alpha color helper.
/// `egui::Color32::from_rgba_unmultiplied` premultiplies through a linear gamma curve,
/// which turns subtle `rgba(255, 255, 255, 0.04)` overlays into light grey (`57/255`) on
/// our sRGB-bypass egui render pass. Linear sRGB premultiplication matches CSS compositing
/// so dark violet panels stay deep dark violet.
#[inline]
pub const fn rgba_srgb(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let pm_r = ((r as u16 * a as u16 + 127) / 255) as u8;
    let pm_g = ((g as u16 * a as u16 + 127) / 255) as u8;
    let pm_b = ((b as u16 * a as u16 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(pm_r, pm_g, pm_b, a)
}

pub const BG_PANEL: Color32 = Color32::from_rgb(16, 14, 34);
pub const BG_CARD: Color32 = Color32::from_rgb(28, 22, 48);
pub const BORDER_VIOLET: Color32 = Color32::from_rgb(66, 48, 104);
pub const ACCENT_PINK: Color32 = Color32::from_rgb(240, 90, 148);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(139, 92, 246);
pub const ACCENT_TEAL_TEXT: Color32 = Color32::from_rgb(73, 209, 160);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(244, 245, 251);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(184, 186, 214);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(154, 146, 184);

pub struct UiState {
    pub search_query: String,
    /// La lupa abrió la caja de búsqueda, y falta darle el teclado
    pub search_open: bool,
    pub search_focus: bool,
    pub search_selected_idx: usize,
    pub show_categories: bool,
    pub show_mysteries_list: bool,
    pub show_markers: bool,
    pub follow_player: bool,
    pub show_trail: bool,
    pub radar_enabled: bool,
    pub is_floating: bool,
    pub float_opacity: f32,
    pub mini: minimap::MiniView,
    pub show_settings_modal: bool,
    pub settings_tab: SettingsTab,
    /// Lista de idiomas desplegada
    pub lang_menu: bool,
    pub show_help_modal: bool,
    /// Novedades de la versión (sola al actualizar, o desde Configuración)
    pub show_news: bool,
    pub help_tab: HelpTab,
    pub show_game_mods_modal: bool,
    /// Los filtros tienen apagado todo lo que se ve en el minimapa
    pub minimap_empty: bool,
    pub mod_tab: ModTab,
    pub show_play_setup_modal: bool,
    pub confirm_reset_progress: bool,

    pub splash_enabled: bool,
    pub splash_started: Option<std::time::Instant>,
    pub splash_fade_start: Option<std::time::Instant>,
    pub splash_play: Option<std::time::Instant>,
    pub splash_art: Option<splash::SplashArt>,
    /// Test captures: draws the intro frozen at this second.
    pub splash_fixed: Option<f32>,
    pub perf_mode: bool,
    pub logo_tex: Option<TextureHandle>,

    // Updates & Wi-Fi Host UI fields (wired in Pasos 7 & 8)
    pub upd_status_srv: String,
    pub upd_status_ver: String,
    pub upd_status_exe: String,
    /// Hay algo para actualizar: `None` = todavia no se comprobo.
    pub upd_data: Option<bool>,
    pub upd_exe: Option<bool>,
    /// Bajando el actualizador
    pub upd_busy: bool,
    /// Downloaded and total, while only what changed is coming
    pub upd_got: Option<(u64, u64)>,
    pub host_port_text: String,
    pub host_url_display: String,
    pub host_running: bool,
    /// Teléfono conectado ahora, con su nombre si lo dice
    pub host_phone: Option<String>,
    pub host_fw_open: bool,
    pub host_autostart: bool,

    pub tod_mode: TodMode,
    pub game_dock_expanded: bool,
    pub pin_game_dock_for_capture: bool,
    pub mod_status_label: String,
    pub mod_ready: bool,
    pub live_connected: bool,
    pub live_status_text: String,
    pub live_clock: Option<(u32, u32)>,

    pub thumb_atlas: Option<TextureHandle>,
    pub thumb_uvs: HashMap<String, Rect>,
    pub lightbox_photo: Option<String>,
    /// Carta ampliada en el centro
    pub card_big: Option<usize>,
    pub cards: [card3d::Pose; 3],
    pub card_fixed: Option<f32>,
    pub copied_poi_id: Option<String>,
    pub poi_notes_draft: HashMap<String, String>,
    pub marker_editor: Option<MarkerEditorState>,
    pub location_info: Option<LocationInfoState>,
    pub toast: Option<(String, bool, std::time::Instant)>,
    pub trophy_cards: trophy_card::TrophyCards,

    pub fps_limit: FpsLimit,
    pub show_fps_meter: bool,
    pub fps_resting: bool,
    /// (average FPS, average ms, worst ms of the last second)
    pub fps_values: (f32, f32, f32),
    pub monitor_hz: Option<f32>,

    pub gta: gta::GtaState,
    /// Punto elegido con un clic: (x, y, momento en que apareció)
    pub temp_pin: Option<(f32, f32, std::time::Instant)>,
    /// Hay un haz animado a la vista
    pub decor_active: bool,

    pub recorder: LayoutRecorder,
    /// Place names, drawn under the points of interest
    pub name_shapes: Vec<egui::epaint::ClippedShape>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            search_open: false,
            search_focus: false,
            search_selected_idx: 0,
            show_categories: true,
            show_mysteries_list: false,
            show_markers: true,
            follow_player: false,
            show_trail: true,
            radar_enabled: true,
            is_floating: false,
            float_opacity: 0.90,
            mini: Default::default(),
            show_settings_modal: false,
            settings_tab: SettingsTab::Lang,
            lang_menu: false,
            show_help_modal: false,
            show_news: false,
            help_tab: HelpTab::Features,
            show_game_mods_modal: false,
            minimap_empty: false,
            mod_tab: ModTab::Game,
            show_play_setup_modal: false,
            confirm_reset_progress: false,
            splash_enabled: true,
            splash_started: None,
            splash_fade_start: None,
            splash_play: None,
            splash_art: None,
            splash_fixed: None,
            perf_mode: false,
            logo_tex: None,
            upd_status_srv: String::new(),
            upd_status_ver: String::new(),
            upd_status_exe: String::new(),
            upd_data: None,
            upd_exe: None,
            upd_busy: false,
            upd_got: None,
            host_port_text: "8080".to_string(),
            host_url_display: "http://127.0.0.1:8080".to_string(),
            host_running: false,
            host_phone: None,
            host_fw_open: false,
            host_autostart: false,
            tod_mode: TodMode::Auto,
            game_dock_expanded: false,
            pin_game_dock_for_capture: false,
            mod_status_label: "CONFIGURAR MOD".to_string(),
            mod_ready: false,
            live_connected: false,
            live_status_text: "EN VIVO".to_string(),
            live_clock: None,
            thumb_atlas: None,
            thumb_uvs: HashMap::new(),
            lightbox_photo: None,
            card_big: None,
            cards: Default::default(),
            card_fixed: None,
            copied_poi_id: None,
            poi_notes_draft: HashMap::new(),
            marker_editor: None,
            location_info: None,
            toast: None,
            trophy_cards: Default::default(),
            fps_limit: FpsLimit::Monitor,
            show_fps_meter: false,
            fps_resting: false,
            fps_values: (0.0, 0.0, 0.0),
            monitor_hz: None,
            gta: gta::GtaState::default(),
            temp_pin: None,
            decor_active: false,
            recorder: LayoutRecorder::default(),
            name_shapes: Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct UiActions {
    pub pois_changed: bool,
    pub layers_changed: bool,
    pub select_poi: Option<usize>,
    pub close_poi: bool,
    pub fly_to_poi: Option<usize>,
    pub fly_to_world: Option<(glam::Vec3, f32)>,
    pub toggle_found_poi: Option<usize>,
    pub toggle_trophy: Option<&'static str>,
    pub toggle_hide_found: bool,
    pub find_nearest_unfound: bool,
    pub start_portal_tour: bool,
    pub open_mystery_chain: Option<String>,
    pub cycle_tod_mode: bool,
    pub toggle_2d_3d: bool,
    pub center_camera: bool,
    pub align_north: bool,
    pub jump_county: Option<String>,
    pub set_fps_limit: Option<FpsLimit>,
    pub fps_meter_changed: bool,
    pub set_lang: Option<Lang>,
    pub perf_mode_changed: bool,
    pub settings_changed: bool,
    pub check_updates: bool,
    pub install_update: bool,
    pub toggle_wifi_host: bool,
    pub open_firewall_port: bool,
    pub import_progress: bool,
    pub export_progress: bool,
    pub reset_progress: bool,
    pub open_add_marker: bool,
    pub open_add_marker_at: Option<(f32, f32)>,
    pub open_edit_marker: Option<usize>,
    pub open_edit_waypoint: bool,
    pub save_marker: Option<(Option<usize>, CustomMarker)>,
    pub delete_marker: Option<usize>,
    pub set_waypoint: Option<(f32, f32)>,
    pub clear_waypoint: bool,
    pub clear_trail: bool,
    pub center_on_player: bool,
    pub dismiss_radar: bool,
    pub attach_poi_photo: Option<String>,
    pub delete_poi_photo: Option<String>,
    pub note_changed: Option<(String, String)>,
    pub launch_game: bool,
    pub open_game_mods_modal: bool,
    pub pick_vise_folder: bool,
    pub pick_game_exe: bool,
    pub install_tracker_mod: bool,
    pub uninstall_tracker_mod: bool,
    pub toggle_trophies_mod: bool,
    pub toggle_collectibles_mod: bool,
    pub install_phone_mod: bool,
    pub uninstall_phone_mod: bool,
    pub toggle_floating: bool,
    pub set_float_opacity: Option<f32>,
    pub drag_window: bool,
    pub minimize_window: bool,
    pub toggle_maximize: bool,
    pub close_window: bool,
}

pub fn font_semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn font_bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn font_italic() -> FontFamily {
    FontFamily::Name("italic".into())
}

pub fn init_style_and_fonts(ctx: &egui::Context) {
    // Same look as the current Leonida Map: Segoe UI in several weights, read from
    // Windows at runtime (the font files are never copied into the project).
    let mut fonts = FontDefinitions::default();
    let mut fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    // Symbols (arrows, check marks…) come from the same font the browser falls back to
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisym.ttf") {
        fonts.font_data.insert("symbols".to_owned(), FontData::from_owned(bytes).into());
        fallback.insert(0, "symbols".to_owned());
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert("segoe".to_owned(), FontData::from_owned(bytes).into());
        fallback.insert(0, "segoe".to_owned());
    }
    fonts.families.insert(FontFamily::Proportional, fallback.clone());
    // Una sola copia en memoria para los dos pesos
    static VARIABLE: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    let variable = VARIABLE
        .get_or_init(|| std::fs::read(r"C:\Windows\Fonts\SegUIVar.ttf").ok())
        .as_deref();
    static CONDENSED: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    let condensed = CONDENSED
        .get_or_init(|| std::fs::read(r"C:\Windows\Fonts\bahnschrift.ttf").ok())
        .as_deref();
    for (font, name, file) in kit::F::ALL {
        let family = font.family();
        // The family is always registered, even if the file is missing: egui panics otherwise
        let mut list = fallback.clone();
        let data = match font.embedded() {
            Some(bytes) => Some(FontData::from_static(bytes)),
            None if name.starts_with("g@") => condensed.map(FontData::from_static),
            None if name.contains('@') => variable.map(FontData::from_static),
            None => std::fs::read(format!(r"C:\Windows\Fonts\{file}")).ok().map(FontData::from_owned),
        };
        if let Some(data) = data {
            fonts.font_data.insert(name.to_owned(), data.into());
            list.insert(0, name.to_owned());
        } else if matches!(font, kit::F::V600 | kit::F::V700 | kit::F::G600 | kit::F::G700) {
            // Windows 10 no trae la variable: Segoe UI Semibold / Bold
            let f = if font == kit::F::V600 { "seguisb.ttf" } else { "segoeuib.ttf" };
            if let Ok(b) = std::fs::read(format!(r"C:\Windows\Fonts\{f}")) {
                fonts.font_data.insert(f.to_owned(), FontData::from_owned(b).into());
                list.insert(0, f.to_owned());
            }
        }
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = BG_PANEL;
    style.visuals.window_fill = BG_PANEL;
    style.visuals.window_stroke = Stroke::new(1.0_f32, BORDER_VIOLET);
    style.visuals.window_corner_radius = CornerRadius::same(10);
    style.visuals.extreme_bg_color = Color32::from_rgb(14, 11, 26);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.inactive.bg_fill = BG_CARD;
    style.visuals.widgets.inactive.weak_bg_fill = BG_CARD;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_VIOLET);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(56, 38, 92);
    style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(56, 38, 92);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_PINK);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    style.visuals.widgets.active.bg_fill = ACCENT_VIOLET;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_PINK);
    style.visuals.selection.bg_fill = Color32::from_rgba_premultiplied(240, 90, 148, 95);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_PINK);
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    ctx.set_style(style);
}

fn ensure_row_thumbs(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    filters: &FilterState,
    pois: &PoiDatabase,
    atlas: &IconAtlas,
) {
    if ui_state.thumb_atlas.is_some() {
        return;
    }
    // Una miniatura por fila del menú y otra por cada lugar con ícono propio (`fila#ícono`)
    let mut list: Vec<(String, &str, usize)> = filters.rows.iter().enumerate().map(|(i, r)| (r.key.clone(), r.icon.as_str(), i)).collect();
    let mut own = std::collections::HashSet::new();
    for item in &pois.items {
        let Some(i) = filters.row_index_of(item) else { continue };
        let icon = filters.icon_of(item, pois.cat_index.get(&item.c).map(|&c| &pois.categories[c]));
        if item.ic.as_deref() == Some(icon) && icon != filters.rows[i].icon && own.insert((i, icon)) {
            list.push((format!("{}#{icon}", filters.rows[i].key), icon, i));
        }
    }
    let count = (list.len() + LM_GROUPS.len()).max(1);
    let cols = 10usize;
    let rows = count.div_ceil(cols).max(1);
    let cell = 32usize;
    let width = cols * cell;
    let height = rows * cell;
    let mut pixels = vec![0u8; width * height * 4];

    for (i, (key, icon, r)) in list.iter().enumerate() {
        let row = &filters.rows[*r];
        let thumb = atlas.compose_thumb_32(icon, row.color_rgb, row.shape);
        let gx = (i % cols) * cell;
        let gy = (i / cols) * cell;
        for y in 0..cell {
            let src = y * cell * 4;
            let dst = ((gy + y) * width + gx) * 4;
            pixels[dst..dst + cell * 4].copy_from_slice(&thumb[src..src + cell * 4]);
        }
        let u0 = gx as f32 / width as f32;
        let v0 = gy as f32 / height as f32;
        let u1 = (gx + cell) as f32 / width as f32;
        let v1 = (gy + cell) as f32 / height as f32;
        ui_state
            .thumb_uvs
            .insert(key.clone(), Rect::from_min_max(pos2(u0, v0), pos2(u1, v1)));
    }

    let base_idx = list.len();
    for (gi, grp) in LM_GROUPS.iter().enumerate() {
        let i = base_idx + gi;
        let thumb = atlas.compose_group_icon_32(grp.icon, [205, 214, 245]);
        let gx = (i % cols) * cell;
        let gy = (i / cols) * cell;
        for y in 0..cell {
            let src = y * cell * 4;
            let dst = ((gy + y) * width + gx) * 4;
            pixels[dst..dst + cell * 4].copy_from_slice(&thumb[src..src + cell * 4]);
        }
        let u0 = gx as f32 / width as f32;
        let v0 = gy as f32 / height as f32;
        let u1 = (gx + cell) as f32 / width as f32;
        let v1 = (gy + cell) as f32 / height as f32;
        ui_state.thumb_uvs.insert(
            format!("group:{}", grp.id),
            Rect::from_min_max(pos2(u0, v0), pos2(u1, v1)),
        );
    }

    let n = 40;
    for grp in LM_GROUPS {
        let px = atlas.group_icon(grp.icon, n);
        let ink = kit::ink_box(n, |i| px[i * 4 + 3]);
        let tex = ctx.load_texture("gta_group", ColorImage::from_rgba_unmultiplied([n, n], &px), TextureOptions::LINEAR);
        ui_state.gta.group_icons.push((tex, ink));
    }

    let img = ColorImage::from_rgba_unmultiplied([width, height], &pixels);
    let handle = ctx.load_texture("row_thumbs", img, TextureOptions::LINEAR);
    ui_state.thumb_atlas = Some(handle);
}

pub fn draw_thumb(ui: &mut egui::Ui, ui_state: &UiState, key: &str, size: f32, dimmed: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    if let (Some(tex), Some(&uv)) = (&ui_state.thumb_atlas, ui_state.thumb_uvs.get(key)) {
        let tint = if dimmed {
            Color32::from_rgba_unmultiplied(185, 180, 200, 115)
        } else {
            Color32::WHITE
        };
        ui.painter().image(tex.id(), rect, uv, tint);
    }
}

fn ensure_logo_texture(ctx: &egui::Context, ui_state: &mut UiState, datos_dir: &std::path::Path) {
    if ui_state.logo_tex.is_some() {
        return;
    }
    let path = datos_dir.join("icons").join("leonida_logo.png");
    if let Ok(img) = image::open(&path) {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        ui_state.logo_tex = Some(ctx.load_texture("leonida_logo", ci, TextureOptions::LINEAR));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_ui(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    datos_dir: &std::path::Path,
    lang: Lang,
    i18n: &I18n,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    chains: &ChainIndex,
    photo_cache: &mut PhotoCache,
    on_photo_ready: &Arc<dyn Fn() + Send + Sync>,
    found_ids: &HashSet<String>,
    hide_found: bool,
    atlas: &IconAtlas,
    labels: &[MapLabel],
    streets: &StreetIndex,
    counties: &CountyData,
    layers: &mut LayerVisibility,
    current_street: Option<&str>,
    selected_poi: Option<usize>,
    hovered_poi: Option<usize>,
    markers: &[CustomMarker],
    waypoint: Option<&WaypointState>,
    player_visual: &crate::live::PlayerVisual,
    radar_alert: Option<&crate::live::RadarAlert>,
    mod_status: &crate::mods::ModStatus,
    camera: &Camera,
    day: f32,
    is_maximized: bool,
    record_layout: bool,
    loaded_chunks: usize,
    total_chunks: usize,
    visible_pois: u32,
) -> UiActions {
    ui_state.decor_active = false;
    ui_state.mod_ready = mod_status.all_ready();
    ensure_row_thumbs(ctx, ui_state, filters, pois, atlas);
    ensure_logo_texture(ctx, ui_state, datos_dir);

    let screen = ctx.screen_rect();
    let mut blocked: Vec<Rect> = vec![
        Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(screen.width(), 58.0)),
        gta::side_rect(screen, ui_state.show_categories),
    ];
    if selected_poi.is_some() || ui_state.location_info.is_some() {
        blocked.push(Rect::from_min_size(
            pos2((screen.width() - 342.0).max(360.0), 76.0),
            egui::vec2(318.0, screen.height() - 140.0),
        ));
    }
    if let Some(ref ed) = ui_state.marker_editor {
        blocked.push(markers::marker_editor_rect(ctx, ed, camera).expand(6.0));
    }
    if ui_state.show_settings_modal
        || ui_state.show_help_modal
        || ui_state.show_news
        || ui_state.show_game_mods_modal
        || ui_state.show_play_setup_modal
    {
        blocked.push(screen);
    }

    if !ui_state.is_floating {
        markers::draw_elevated_poi_tethers(
            ctx,
            pois,
            filters,
            found_ids,
            hide_found,
            selected_poi,
            camera,
        );

        kit::DAY.store((day.clamp(0.0, 1.0) * 255.0) as u8, std::sync::atomic::Ordering::Relaxed);
        if layers.labels {
            ui_state.name_shapes = overlays::draw_map_labels(ctx, labels, lang, camera, day);
        }
        overlays::draw_step_badges(
            ctx,
            pois,
            filters,
            chains,
            found_ids,
            hide_found,
            selected_poi,
            camera,
        );
    }

    let mut recorder = LayoutRecorder::default();
    recorder.begin_frame(record_layout);
    let mut actions = UiActions::default();

    // Compact always-on-top Floating Window mode: hide full panels and show compact HUD bar
    if ui_state.is_floating {
        let near = radar_alert.and_then(|a| Some((a, pois.items.get(a.poi_idx)?)));
        minimap::show(ctx, ui_state, lang, player_visual, waypoint.map(|w| [w.x, w.y]), camera, day, current_street, near.is_some(), &mut actions);
        if let Some((a, it)) = near {
            minimap::nearby(ctx, a.dist_m, i18n.poi(lang, &it.n));
        }
        markers::show_toast(ctx, ui_state);
        ui_state.recorder = recorder;
        return actions;
    }

    overlays::draw_player_and_trail(
        ctx,
        player_visual,
        ui_state.live_connected,
        ui_state.show_trail,
        camera,
    );

    markers::draw_markers_and_waypoint(
        ctx,
        ui_state,
        lang,
        i18n,
        markers,
        waypoint,
        camera,
        &blocked,
        &mut recorder,
        &mut actions,
    );

    let classic = !ui_state.gta.on;
    kit::classic_look(classic, || top_bar::show_top_bar(
        ctx,
        ui_state,
        lang,
        i18n,
        pois,
        filters,
        labels,
        streets,
        is_maximized,
        &mut recorder,
        &mut actions,
    ));

    let skin = ui_state.gta.on;
    if let Some(c) = ui_state.gta.thumbs.as_mut() {
        c.poll_uploads(ctx);
    }
    filters_panel::reset_dialog(ctx, ui_state, lang, i18n, &mut actions);
    if ui_state.gta.page_open() {
        let data = gta::PageData { pois, chains, found: found_ids, counties, on_ready: on_photo_ready, markers: markers.len() };
        kit::classic_look(classic, || gta::page(ctx, ui_state, lang, i18n, filters, &data, &mut recorder, &mut actions));
        if actions.select_poi.is_some() || actions.jump_county.is_some() || actions.fly_to_world.is_some() {
            ui_state.gta.go(gta::GtaTab::Map);
        }
        kit::skinned(skin, || card3d::show_big(ctx, ui_state, lang, i18n, pois, found_ids, on_photo_ready, &mut actions));
        modals::show_settings_modal(ctx, ui_state, lang, i18n, layers, &mut recorder, &mut actions);
        modals::show_help_modal(ctx, ui_state, lang, i18n, &mut recorder);
        news::show_news_modal(ctx, ui_state, lang, &mut recorder);
        overlays::show_fps_meter(ctx, ui_state, false);
        markers::show_toast(ctx, ui_state);
        trophy_card::show(ctx, ui_state, lang, on_photo_ready);
        splash::show_splash_overlay(ctx, ui_state, lang, i18n, loaded_chunks, total_chunks);
        ui_state.recorder = recorder;
        return actions;
    }

    kit::classic_look(classic, || gta::side_bar(
        ctx, ui_state, lang, i18n, pois, filters, hide_found, visible_pois, &mut recorder, &mut actions,
    ));

    if selected_poi.is_some() {
        ui_state.location_info = None;
    }
    let live_pos = if ui_state.live_connected && player_visual.active {
        Some((player_visual.disp_x, player_visual.disp_y))
    } else {
        None
    };
    kit::skinned(skin, || poi_card::show_poi_card_and_lightbox(
        ctx,
        ui_state,
        datos_dir,
        lang,
        i18n,
        pois,
        filters,
        chains,
        photo_cache,
        on_photo_ready,
        found_ids,
        selected_poi,
        waypoint,
        live_pos,
        camera,
        &mut recorder,
        &mut actions,
    ));
    kit::skinned(skin, || card3d::show_big(ctx, ui_state, lang, i18n, pois, found_ids, on_photo_ready, &mut actions));
    if selected_poi.is_none() {
        kit::skinned(skin, || markers::show_location_info_card(
            ctx,
            ui_state,
            lang,
            i18n,
            live_pos,
            camera,
            waypoint,
            &mut recorder,
            &mut actions,
        ));
    }

    kit::skinned(skin, || markers::show_marker_editor(
        ctx,
        ui_state,
        lang,
        i18n,
        waypoint,
        camera,
        &mut recorder,
        &mut actions,
    ));

    let any_modal = ui_state.show_settings_modal
        || ui_state.show_help_modal
        || ui_state.show_news
        || ui_state.show_game_mods_modal
        || ui_state.show_play_setup_modal;
    if !any_modal {
        kit::skinned(skin, || markers::show_poi_hover_tooltip(
            ctx, ui_state, datos_dir, lang, i18n, pois, filters, photo_cache, found_ids, live_pos, camera, hovered_poi,
        ));
    }

    overlays::show_bottom_left_dock(
        ctx,
        ui_state,
        lang,
        i18n,
        &mut recorder,
        &mut actions,
    );

    let card_has_img = selected_poi.is_some_and(|idx| {
        pois.items
            .get(idx)
            .is_some_and(|it| it.img.is_some() || photo_cache.has_user_photo(&it.id))
    });
    // Si la ficha llega hasta los controles de abajo, no se dibujan encima
    let card_low = selected_poi.is_some()
        && ctx.data(|d| d.get_temp::<f32>(egui::Id::new("poi_card_bottom"))).unwrap_or(0.0) + 6.0
            > ctx.screen_rect().height() - if ui_state.gta.on { 243.0 } else { 227.0 };
    kit::skinned(skin, || overlays::show_bottom_right_controls(
        ctx,
        ui_state,
        lang,
        i18n,
        camera,
        card_has_img || card_low,
        loaded_chunks,
        total_chunks,
        &mut recorder,
        &mut actions,
    ));

    modals::show_settings_modal(ctx, ui_state, lang, i18n, layers, &mut recorder, &mut actions);
    modals::show_help_modal(ctx, ui_state, lang, i18n, &mut recorder);
    news::show_news_modal(ctx, ui_state, lang, &mut recorder);
    ui_state.minimap_empty = filters.minimap_empty();
    modals::show_game_mods_modal(ctx, ui_state, lang, mod_status, &mut recorder, &mut actions);
    modals::show_play_setup_modal(ctx, ui_state, lang, mod_status, &mut recorder, &mut actions);
    overlays::show_radar_banner(ctx, radar_alert, lang, i18n, pois, &mut actions);
    overlays::show_fps_meter(ctx, ui_state, radar_alert.is_some());
    markers::show_toast(ctx, ui_state);
    trophy_card::show(ctx, ui_state, lang, on_photo_ready);
    splash::show_splash_overlay(ctx, ui_state, lang, i18n, loaded_chunks, total_chunks);

    ui_state.recorder = recorder;
    actions
}

impl UiState {
    /// Estilo al arrancar. El de GTA arranca con la lista cerrada y las herramientas ocultas; el clásico, con todo a la vista.
    pub fn set_gta(&mut self, on: bool) {
        self.gta.on = on;
        self.gta.folded = on;
        self.show_categories = !on;
        // En el clásico WASD mueve el mapa desde el arranque, como siempre
        self.gta.map_keys = !on;
    }

    /// Pasa al otro estilo con la barra tal como estaba: abierta o cerrada, plegada o desplegada.
    pub fn switch_style(&mut self, on: bool) {
        self.gta.on = on;
        self.gta.map_keys = !on;
    }

    /// Hay datos o programa nuevos para bajar.
    pub fn has_update(&self) -> bool {
        self.upd_data == Some(true) || self.upd_exe == Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::UiState;

    /// Ir a un estilo y volver deja la barra como estaba.
    #[test]
    fn switching_style_keeps_the_bar() {
        for (folded, open) in [(true, true), (true, false), (false, true), (false, false)] {
            let mut s = UiState::default();
            s.set_gta(false);
            (s.gta.folded, s.show_categories) = (folded, open);
            for on in [true, false] {
                s.switch_style(on);
                assert_eq!((s.gta.on, s.gta.folded, s.show_categories), (on, folded, open));
            }
        }
    }
}
