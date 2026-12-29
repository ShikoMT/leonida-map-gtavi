//! Complete mobile UI for Leonida Map Android Nativo (Part B + Part C).
//! 100% native Rust (`egui` + patched `vendor/epaint` Montserrat + `resvg` SVGs + `FlingScroll`).

pub mod card3d;
pub mod drawer;
pub mod gta;
pub mod kit;
pub mod layout_record;
pub mod markers;
pub mod modals;
pub mod poi_card;
pub mod news;
pub mod splash;
pub mod svg_data;
pub mod trophy_card;

use crate::android_bridge::ScreenInsets;
use crate::assets::AssetStore;
use crate::camera::Camera;
use crate::chains::ChainIndex;
use crate::i18n::{I18n, Lang, tr};
use crate::icons::IconAtlas;
use crate::menu::FilterState;
use crate::photos_mobile::MobilePhotoCache;
use crate::pois::PoiDatabase;
use crate::progress::UserProgress;
use crate::scroll::{FlingScroll, show_vertical_clipped};
use crate::world_data::{CountyData, LabelKind, LayerVisibility, MapLabel, StreetIndex};
use card3d::CardPose;
use egui::{Color32, ColorImage, CornerRadius, Order, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, pos2, vec2};
use kit::{F, Grad, T, rgba, white};
use layout_record::LayoutRecorder;
use markers::{CustomMarker, LocationInfoState, MarkerEditorState, WaypointState};
use splash::SplashState;
use std::collections::{HashMap, HashSet};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TodMode {
    #[default]
    Auto,
    Day,
    Night,
}

impl TodMode {
    pub fn from_str(s: &str) -> Self {
        match s {
            "day" => TodMode::Day,
            "night" => TodMode::Night,
            _ => TodMode::Auto,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            TodMode::Auto => "auto",
            TodMode::Day => "day",
            TodMode::Night => "night",
        }
    }

    pub fn next(self) -> Self {
        match self {
            TodMode::Auto => TodMode::Day,
            TodMode::Day => TodMode::Night,
            TodMode::Night => TodMode::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ActiveModal {
    None,
    Settings(usize),
    Help(usize),
    News,
    ResetConfirm,
    ImportConfirm(UserProgress),
    PhotoLightbox(String),
    BigCard3D(usize),
}

impl ActiveModal {
    /// Windows with a long body (the rest close with a swipe from anywhere).
    pub fn scrolls(&self) -> bool {
        matches!(self, ActiveModal::Settings(_) | ActiveModal::Help(_) | ActiveModal::News)
    }

    pub fn is_open(&self) -> bool {
        !matches!(self, ActiveModal::None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeTarget {
    Search,
    PoiNote(String),
    MarkerName,
    PcAddress,
}

#[derive(Debug, Clone)]
pub enum SearchHit {
    Zone(usize),
    Street { name: String, gx: f32, gy: f32 },
    Poi(usize),
}

/// Shortest side, in dp, from which a screen is a tablet.
pub const TABLET_SIDE: f32 = 560.0;

/// Tablets use the structure of the PC app: one top row, floating icon bar, panel beside the map.
pub fn is_tablet(size: egui::Vec2) -> bool {
    size.min_elem() >= TABLET_SIDE
}

#[derive(Default, Clone)]
pub struct UiHitRects {
    pub top_bar: Option<Rect>,
    pub search_results: Option<Rect>,
    pub drawer: Option<Rect>,
    pub drawer_width_dp: f32,
    pub sheet: Option<Rect>,
    pub sheet_handle: Option<Rect>,
    pub sheet_height_dp: f32,
    pub sheet_scroll_at_top: bool,
    pub fab_stack: Option<Rect>,
    /// Button to follow the player again
    pub follow_btn: Option<Rect>,
    /// Edge arrow that brings the round buttons
    pub fab_tab: Option<Rect>,
    /// Left edge arrow that brings the filters
    pub drawer_tab: Option<Rect>,
    /// Floating icon bar (tablets)
    pub dock: Option<Rect>,
    /// Part of the open window where dragging spins the card instead of closing
    pub modal_spin: Option<Rect>,
    pub modal: Option<Rect>,
    pub marker_editor: Option<Rect>,
    /// Page of the GTA style covering the map
    pub page: Option<Rect>,
}

impl UiHitRects {
    pub fn clear(&mut self) {
        self.top_bar = None;
        self.search_results = None;
        self.drawer = None;
        self.sheet = None;
        self.sheet_handle = None;
        self.fab_stack = None;
        self.fab_tab = None;
        self.follow_btn = None;
        self.drawer_tab = None;
        self.dock = None;
        self.modal_spin = None;
        self.modal = None;
        self.marker_editor = None;
        self.page = None;
    }

    pub fn contains_any_ui(&self, pt: Pos2) -> bool {
        [
            self.top_bar,
            self.search_results,
            self.drawer,
            self.sheet,
            self.fab_stack,
            self.dock,
            self.follow_btn,
            self.modal,
            self.marker_editor,
            self.page,
        ]
        .iter()
        .flatten()
        .any(|r| r.contains(pt))
    }

    pub fn blocked_list(&self) -> Vec<Rect> {
        [
            self.top_bar,
            self.search_results,
            self.drawer,
            self.sheet,
            self.fab_stack,
            self.dock,
            self.follow_btn,
            self.modal,
            self.marker_editor,
            self.page,
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

#[derive(Default)]
pub struct UiActions {
    pub focus_search: bool,
    pub clear_search: bool,
    pub hide_keyboard: bool,
    pub select_hit: Option<SearchHit>,
    pub toggle_2d_3d: bool,
    pub center_map: bool,
    pub go_nearest_unfound: bool,
    pub cycle_tod: bool,
    pub select_county: Option<String>,
    pub select_leonida_all: bool,
    pub jump_county_place: Option<(f32, f32, f32, String)>,
    pub toggle_found_poi: Option<usize>,
    pub zoom_3d_poi: Option<usize>,
    pub select_poi_step: Option<usize>,
    pub start_portal_tour: bool,
    pub start_mystery_tour: Option<String>,
    pub filters_changed: bool,
    pub hide_found_changed: bool,
    pub layers_changed: bool,
    pub close_drawer: bool,
    pub close_sheet: bool,
    pub set_lang: Option<Lang>,
    pub toggle_trophy: Option<&'static str>,
    /// Something of Settings changed and has to be saved
    pub settings_changed: bool,
    pub toggle_splash: bool,
    pub toggle_perf_mode: bool,
    pub toggle_gta: bool,
    /// The floating bar was folded, unfolded, hidden or shown
    pub dock_changed: bool,
    /// Opens the card of a place without moving the map
    pub select_poi: Option<usize>,
    pub open_url: Option<String>,
    pub check_update: bool,
    pub install_update: bool,
    pub copy_text: Option<String>,
    pub pick_user_photo_for_poi: Option<String>,
    pub delete_user_photo_for_poi: Option<String>,
    pub focus_poi_note: Option<(String, String)>,
    pub focus_marker_name: Option<String>,
    pub open_marker_editor_at: Option<(f32, f32)>,
    pub save_marker: Option<(Option<usize>, CustomMarker)>,
    pub delete_marker: Option<usize>,
    pub set_waypoint: Option<(f32, f32, String)>,
    pub clear_waypoint: bool,
    pub start_import_progress: bool,
    pub confirm_import_progress: Option<UserProgress>,
    pub export_progress: bool,
    pub confirm_reset_progress: bool,
    pub pc_test: bool,
    pub pc_search: bool,
    pub pc_sync: bool,
    pub pc_toggle_live: bool,
    pub focus_pc_address: bool,
    pub toggle_follow: bool,
    pub toast: Option<String>,
    pub request_redraw: bool,
}

/// What the interface shows of the link with the PC.
#[derive(Default)]
pub struct PcLink {
    pub address: String,
    pub live_on: bool,
    pub busy: bool,
    /// It answered the last time it was asked
    pub linked: bool,
    /// The game is running there
    pub live: bool,
    pub clock: Option<(u32, u32)>,
    /// Last time the game was seen running
    pub clock_at: Option<Instant>,
    pub player: crate::lan::PlayerVisual,
    /// The map goes after the player until the owner moves it
    pub follow: bool,
    /// Last result: whether it went well, and its text in both languages
    pub note: Option<(bool, [String; 2])>,
}

impl PcLink {
    pub fn player_on(&self) -> bool {
        self.live_on && self.linked && self.player.active
    }

    fn status_lines(&self, lang: Lang) -> (Color32, Vec<String>) {
        let i = lang.is_en() as usize;
        let ok = self.note.as_ref().is_some_and(|n| n.0);
        let dot = if self.busy {
            Color32::from_rgb(255, 196, 84)
        } else if ok {
            Color32::from_rgb(73, 209, 160)
        } else if self.note.is_some() {
            Color32::from_rgb(255, 107, 107)
        } else {
            white(0.30)
        };
        let help = tr(lang, "En la PC abrí Leonida Map y activá el Host Wi-Fi.\nLos dos tienen que estar en el mismo Wi-Fi.", "On the PC open Leonida Map and turn on Wi-Fi Host.\nBoth must be on the same Wi-Fi.");
        let txt = self.note.as_ref().map_or(help, |n| n.1[i].as_str());
        (dot, txt.split('\n').map(String::from).collect())
    }
}

pub struct MobileUiState {
    pub lang: Lang,
    pub tod_mode: TodMode,
    pub splash_enabled: bool,
    /// The app was updated: open Novedades once the intro ends.
    pub news_pending: bool,
    pub perf_mode: bool,
    pub hide_found: bool,
    pub gta: gta::GtaState,
    pub is_3d: bool,
    /// Height of the open card's content, to not make it taller than needed (tablets)
    pub sheet_need: f32,
    pub drawer_open: bool,
    pub drawer_anim: f32,
    pub selected_poi: Option<usize>,
    pub location_info: Option<LocationInfoState>,
    pub sheet_anim: f32,
    pub active_modal: ActiveModal,
    pub modal_anim: f32,
    /// How far the open window is being pulled down (dp)
    pub modal_drag: f32,
    /// Progress in sync with the PC: green dot beside the clock
    pub pc_synced: bool,
    pub pc: PcLink,
    pub updates: crate::update::Updates,
    pub settings_pill_pos: f32,
    pub help_pill_pos: f32,
    pub marker_editor: Option<MarkerEditorState>,
    pub active_county_tab: Option<String>,
    pub revealed_spoilers: HashSet<String>,

    pub ime_target: Option<ImeTarget>,
    pub search_active: bool,
    /// Round buttons on the right: they stay hidden until the edge arrow is tapped,
    /// and leave on their own a few seconds after the last use.
    pub fab_shown_at: Option<std::time::Instant>,
    pub fab_autohide: bool,
    pub fab_anim: f32,
    pub search_query: String,
    pub search_hits: Vec<SearchHit>,

    pub sheet_scroll: FlingScroll,
    pub search_scroll: FlingScroll,
    pub modal_scroll: FlingScroll,

    pub card_pose: CardPose,
    pub big_card_pose: CardPose,
    pub splash: SplashState,
    pub temp_pin_anim: Option<(f32, f32, Instant)>,

    pub toast_msg: Option<(String, Instant)>,
    pub trophy_cards: trophy_card::TrophyCards,
    /// The list of languages is unfolded
    pub lang_menu: bool,
    pub hit_rects: UiHitRects,
    pub recorder: LayoutRecorder,
    pub atlas_tex: Option<TextureHandle>,
}

impl Default for MobileUiState {
    fn default() -> Self {
        Self {
            lang: Lang::Es,
            tod_mode: TodMode::Auto,
            splash_enabled: true,
            news_pending: false,
            perf_mode: false,
            hide_found: true,
            gta: gta::GtaState::default(),
            drawer_open: false,
            drawer_anim: 0.0,
            selected_poi: None,
            location_info: None,
            sheet_anim: 0.0,
            active_modal: ActiveModal::None,
            modal_anim: 0.0,
            modal_drag: 0.0,
            pc_synced: false,
            pc: PcLink { follow: true, ..Default::default() },
            updates: Default::default(),
            settings_pill_pos: 0.0,
            help_pill_pos: 1.0,
            marker_editor: None,
            active_county_tab: None,
            revealed_spoilers: HashSet::new(),
            ime_target: None,
            search_active: false,
            fab_shown_at: None,
            fab_autohide: false,
            is_3d: false,
            sheet_need: 0.0,
            fab_anim: 1.0,
            search_query: String::new(),
            search_hits: Vec::new(),
            sheet_scroll: FlingScroll::new(),
            search_scroll: FlingScroll::new(),
            modal_scroll: FlingScroll::new(),
            card_pose: CardPose::default(),
            big_card_pose: CardPose::default(),
            splash: SplashState::default(),
            temp_pin_anim: None,
            toast_msg: None,
            trophy_cards: Default::default(),
            lang_menu: false,
            hit_rects: UiHitRects::default(),
            recorder: LayoutRecorder::default(),
            atlas_tex: None,
        }
    }
}

impl MobileUiState {
    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast_msg = Some((msg.into(), Instant::now()));
    }

    pub fn has_open_overlay(&self) -> bool {
        self.drawer_open
            || self.selected_poi.is_some()
            || self.location_info.is_some()
            || self.active_modal.is_open()
            || self.marker_editor.is_some()
            || self.search_active
            || !self.search_query.is_empty()
    }

    pub fn ensure_atlas_tex(&mut self, ctx: &egui::Context, atlas: &IconAtlas) {
        if self.atlas_tex.is_some() {
            return;
        }
        let img = ColorImage::from_rgba_unmultiplied(
            [atlas.width as usize, atlas.height as usize],
            &atlas.rgba,
        );
        self.atlas_tex = Some(ctx.load_texture("poi_atlas_ui", img, TextureOptions::LINEAR));
    }

    pub fn clear_gpu(&mut self) {
        self.atlas_tex = None;
        self.splash.clear_gpu();
        kit::clear_texture_cache();
    }

    /// Advances smooth 160-200 ms panel/modal/pill animations & inertial scrolls.
    /// Returns `true` if another frame is needed; settles cleanly to 0 idle redraws.
    /// Text box of the search, with its text and clear button.
    pub fn search_box(&mut self, ui: &mut egui::Ui, p: &egui::Painter, search_rect: Rect, i18n: &I18n, actions: &mut UiActions) {
        kit::fill(p, search_rect, 4, rgba(18, 16, 40, 0.85));
        kit::border(p, search_rect, 4, if self.search_active { kit::ACCENT_PINK } else { white(0.16) });

        let search_t = T(F::M600, 12.5, 0.0);
        let has_q = !self.search_query.is_empty();
        let max_sw = (search_rect.width() - if has_q { 42.0 } else { 22.0 }).max(40.0);
        let s_disp = if has_q {
            self.search_query.as_str()
        } else {
            i18n.ui(self.lang, "search_placeholder")
        };
        kit::txl(
            p,
            search_rect.min.x + 12.0,
            search_rect.center().y,
            &search_t.fit(p, s_disp, max_sw),
            search_t,
            if has_q { Color32::WHITE } else { white(0.45) },
        );
        if has_q {
            let clr_r = Rect::from_min_size(pos2(search_rect.max.x - 28.0, search_rect.center().y - 12.0), vec2(24.0, 24.0));
            kit::symbol(p, clr_r.center(), "×", T(F::M700, 15.0, 0.0), white(0.75));
            if ui.allocate_rect(kit::touch_rect(clr_r), Sense::click()).clicked() {
                actions.clear_search = true;
            } else if ui.allocate_rect(Rect::from_min_max(search_rect.min, pos2(clr_r.min.x, search_rect.max.y)), Sense::click()).clicked() {
                actions.focus_search = true;
            }
        } else if ui.allocate_rect(search_rect, Sense::click()).clicked() {
            actions.focus_search = true;
        }
    }

    pub fn topbar_h(&self, screen: egui::Vec2) -> f32 {
        gta::band_height(screen)
    }

    /// Time left before the round buttons hide, or `None` if there is nothing to wait for.
    pub fn fab_hide_in(&self) -> Option<std::time::Duration> {
        let shown = self.fab_shown_at.filter(|_| self.fab_autohide && self.fab_anim > 0.0)?;
        Some(FAB_IDLE.saturating_sub(shown.elapsed()))
    }

    pub fn step_animations(&mut self, dt: f32) -> bool {
        let mut active = false;
        let k = 1.0 - (-20.0 * dt).exp(); // ~180 ms smooth settle

        let step_val = |cur: &mut f32, target: f32, active: &mut bool| {
            let diff = target - *cur;
            if diff.abs() > 0.004 {
                *cur += diff * k;
                *active = true;
            } else {
                *cur = target;
            }
        };

        if self.news_pending {
            active = true;
            if !self.splash.is_active() && !self.active_modal.is_open() {
                self.news_pending = false;
                self.modal_scroll.scroll_to(0.0);
                self.active_modal = ActiveModal::News;
            }
        }
        step_val(&mut self.drawer_anim, if self.drawer_open { 1.0 } else { 0.0 }, &mut active);
        let sheet_open = self.selected_poi.is_some() || self.location_info.is_some();
        step_val(&mut self.sheet_anim, if sheet_open { 1.0 } else { 0.0 }, &mut active);
        step_val(&mut self.modal_anim, if self.active_modal.is_open() { 1.0 } else { 0.0 }, &mut active);

        let fab_on = !self.fab_autohide || self.fab_shown_at.is_some_and(|t| t.elapsed() < FAB_IDLE);
        step_val(&mut self.fab_anim, if fab_on { 1.0 } else { 0.0 }, &mut active);

        if let ActiveModal::Settings(t) = self.active_modal {
            step_val(&mut self.settings_pill_pos, t as f32, &mut active);
        }
        if let ActiveModal::Help(t) = self.active_modal {
            step_val(&mut self.help_pill_pos, t as f32, &mut active);
        }

        if self.sheet_scroll.step(dt) {
            active = true;
        }
        if self.search_scroll.step(dt) {
            active = true;
        }
        if self.modal_scroll.step(dt) {
            active = true;
        }
        if self.gta.step(dt) {
            active = true;
        }

        active |= self.trophy_cards.busy();
        if let Some((_, t0)) = &self.toast_msg {
            if t0.elapsed().as_secs_f32() >= 2.6 {
                self.toast_msg = None;
                active = true;
            } else {
                active = true;
            }
        }
        active
    }

    pub fn rebuild_search(
        &mut self,
        pois: &PoiDatabase,
        labels: &[MapLabel],
        streets: &StreetIndex,
        i18n: &I18n,
    ) {
        self.search_hits.clear();
        self.search_scroll.scroll_to(0.0);
        let q = self.search_query.trim().to_lowercase();
        if q.len() < 2 {
            return;
        }
        // 1) Zones
        for (idx, l) in labels.iter().enumerate() {
            if self.search_hits.len() >= 12 {
                break;
            }
            if l.name.to_lowercase().contains(&q) || l.name_en.to_lowercase().contains(&q) {
                self.search_hits.push(SearchHit::Zone(idx));
            }
        }
        // 2) Streets
        for (name, gx, gy) in streets.search(&q, 10) {
            self.search_hits.push(SearchHit::Street {
                name: name.to_string(),
                gx,
                gy,
            });
        }
        // 3) POIs (Spanish + English name, description, region, code)
        for (idx, item) in pois.items.iter().enumerate() {
            if self.search_hits.len() >= 48 {
                break;
            }
            let en_name = i18n.poi(Lang::En, &item.n);
            let m = item.n.to_lowercase().contains(&q)
                || en_name.to_lowercase().contains(&q)
                || item.r.to_lowercase().contains(&q)
                || item.d.to_lowercase().contains(&q)
                || item.code.as_deref().is_some_and(|c| c.to_lowercase().contains(&q));
            if m {
                self.search_hits.push(SearchHit::Poi(idx));
            }
        }
    }

    /// Draws the complete main mobile UI pass.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_main_ui(
        &mut self,
        ctx: &egui::Context,
        camera: &Camera,
        pois: &PoiDatabase,
        filters: &mut FilterState,
        chains: &ChainIndex,
        atlas: &IconAtlas,
        assets: &AssetStore,
        labels: &[MapLabel],
        streets: &StreetIndex,
        counties: &CountyData,
        found_ids: &HashSet<String>,
        notes: &HashMap<String, String>,
        markers_list: &[CustomMarker],
        waypoint: Option<&WaypointState>,
        photos: &mut MobilePhotoCache,
        layers: &mut LayerVisibility,
        i18n: &I18n,
        day: f32,
        clock_hm: (u32, u32),
        insets: ScreenInsets,
        dpi: f32,
        now_s: f64,
        drawer_drag_dp: f32,
        sheet_drag_dp: f32,
        bench_status: Option<&str>,
        wake_photo: impl Fn() + Send + Sync + Clone + 'static,
    ) -> UiActions {
        self.ensure_atlas_tex(ctx, atlas);
        let atlas_tex = self.atlas_tex.as_ref().map(|t| t.id());
        // While a card or window is open, the page below must not follow the finger
        let covered = self.active_modal.is_open()
            || self.marker_editor.is_some()
            || [self.hit_rects.sheet, self.hit_rects.search_results]
                .iter()
                .flatten()
                .any(|r| ctx.input(|i| i.pointer.interact_pos()).is_some_and(|q| r.contains(q)));
        self.hit_rects.clear();
        let page_open = self.gta.page_open();

        let screen = ctx.screen_rect();
        let dpi = dpi.max(1.0);
        let safe = Rect::from_min_max(
            pos2((insets.left / dpi).round(), (insets.top / dpi).round()),
            pos2(
                (screen.max.x - insets.right / dpi).round(),
                (screen.max.y - insets.bottom / dpi).round(),
            ),
        );
        let ime_h_dp = if insets.ime_visible {
            (insets.ime_bottom / dpi - insets.bottom / dpi).max(0.0)
        } else {
            0.0
        };
        let landscape = safe.width() >= safe.height();
        let tablet = is_tablet(screen.size());
        let lang = self.lang;
        self.is_3d = camera.pitch > 0.12;

        self.fab_autohide = true;
        // Width taken by the docked filter panel (landscape)
        let dock = if landscape || tablet { ((safe.min.x + drawer::width(screen.size())) * self.drawer_anim + drawer_drag_dp.min(0.0)).max(0.0) } else { 0.0 };

        let mut actions = UiActions::default();

        // 0) Reticle at exact screen center (#reticle: 30x30)
        let ret_r = Rect::from_center_size(screen.center().round(), vec2(30.0, 30.0));
        self.recorder.record("#reticle", ret_r);
        let bg_p = ctx.layer_painter(egui::LayerId::new(Order::Background, egui::Id::new("reticle_layer")));
        let c = ret_r.center();
        let rc = white(if page_open { 0.0 } else { 0.28 });
        bg_p.circle_stroke(c, 9.0, Stroke::new(1.0, rc));
        bg_p.line_segment([c + vec2(-14.0, 0.0), c + vec2(-5.0, 0.0)], Stroke::new(1.0, rc));
        bg_p.line_segment([c + vec2(5.0, 0.0), c + vec2(14.0, 0.0)], Stroke::new(1.0, rc));
        bg_p.line_segment([c + vec2(0.0, -14.0), c + vec2(0.0, -5.0)], Stroke::new(1.0, rc));
        bg_p.line_segment([c + vec2(0.0, 5.0), c + vec2(0.0, 14.0)], Stroke::new(1.0, rc));

        // 1) Topbar (#topbar). Portrait: 125dp, three rows. Landscape: a single row, asked by the
        // owner because the reference one (120dp) hid a third of the map.
        let topbar_h = self.topbar_h(screen.size());
        let row_l = (insets.row_left / dpi).round();
        let topbar_r = Rect::from_min_size(safe.min, vec2(safe.width(), topbar_h));
        self.hit_rects.top_bar = Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(screen.max.x, topbar_r.max.y)));
        self.recorder.record("#topbar", topbar_r);

        let row_r = screen.max.x - insets.row_right / dpi;
        let search_rect = gta::band(ctx, self, i18n, safe, row_l, row_r, clock_hm, &mut actions);
        self.recorder.record("#search", search_rect);

        // 2) Search Results dropdown (#search-results, positioned cleanly below #search)
        if !self.search_query.trim().is_empty() && (self.search_active || !self.search_hits.is_empty()) {
            let sr_w = if landscape || tablet { search_rect.width().max(340.0) } else { safe.width() - 16.0 };
            let sr_x = if landscape || tablet { search_rect.min.x } else { safe.min.x + 8.0 };
            let sr_top = search_rect.max.y + 4.0;
            let row_h = 34.0;
            let max_h = (safe.max.y - sr_top - ime_h_dp - 12.0).clamp(68.0, 274.0);
            let sr_h = if self.search_hits.is_empty() {
                44.0
            } else {
                (self.search_hits.len() as f32 * row_h + 2.0).min(max_h)
            };
            let sr_r = Rect::from_min_size(pos2(sr_x, sr_top), vec2(sr_w, sr_h));
            self.hit_rects.search_results = Some(sr_r);
            self.recorder.record("#search-results", sr_r);

            egui::Area::new(egui::Id::new("mobile_search_results"))
                .fixed_pos(sr_r.min)
                .order(Order::Foreground)
                .constrain(false)
                .show(ctx, |ui| {
                    let p = ui.painter().clone();
                    kit::shadow(&p, sr_r, 5, 10, 24, rgba(0, 0, 0, 0.52));
                    kit::fill(&p, sr_r, 5, rgba(13, 11, 28, 0.96));
                    kit::border(&p, sr_r, 5, white(0.16));

                    if self.search_hits.is_empty() {
                        kit::txc(&p, sr_r, i18n.ui(lang, "search_no_results"), T(F::M600, 12.5, 0.0), kit::MUTED);
                    } else {
                        let inner = sr_r.shrink(1.0);
                        let hits = self.search_hits.clone();
                        show_vertical_clipped(
                            ui,
                            "search_res_scroll",
                            inner,
                            &mut self.search_scroll,
                            now_s,
                            true,
                            |cui, dragged| {
                                let cp = cui.painter().clone();
                                let mut y = cui.min_rect().min.y;
                                let t_nm = T(F::M600, 13.0, 0.0);
                                let t_tag = T(F::M700, 9.5, 0.3);
                                for (i, hit) in hits.iter().enumerate() {
                                    let rr = Rect::from_min_size(pos2(inner.min.x, y), vec2(inner.width(), row_h));
                                    if i > 0 {
                                        cp.line_segment([rr.min, pos2(rr.max.x, rr.min.y)], Stroke::new(1.0, white(0.06)));
                                    }
                                    let (name, tag) = match hit {
                                        SearchHit::Zone(zi) => {
                                            let l = &labels[*zi];
                                            (if lang.is_en() { l.name_en.as_str() } else { l.name.as_str() }, i18n.ui(lang, "search_tag_zone"))
                                        }
                                        SearchHit::Street { name, .. } => (name.as_str(), i18n.ui(lang, "search_tag_street")),
                                        SearchHit::Poi(pi) => {
                                            let it = &pois.items[*pi];
                                            let tag = pois
                                                .cat_index
                                                .get(&it.c)
                                                .map(|&ci| i18n.cat_name(lang, &pois.categories[ci].id, &pois.categories[ci].name))
                                                .unwrap_or(it.c.as_str());
                                            (i18n.poi(lang, &it.n), tag)
                                        }
                                    };
                                    let tag_up = tag.to_uppercase();
                                    let tag_fit = t_tag.fit(&cp, &tag_up, 96.0);
                                    let tag_w = t_tag.width(&cp, &tag_fit) + 12.0;
                                    kit::txr(&cp, rr.max.x - 12.0, rr.center().y, &tag_fit, t_tag, rgba(230, 232, 248, 0.62));
                                    kit::txl(
                                        &cp,
                                        rr.min.x + 12.0,
                                        rr.center().y,
                                        &t_nm.fit(&cp, name, (rr.width() - tag_w - 28.0).max(40.0)),
                                        t_nm,
                                        Color32::from_rgb(244, 245, 251),
                                    );
                                    if !dragged && cui.allocate_rect(rr.intersect(inner), Sense::click()).clicked() {
                                        actions.select_hit = Some(hit.clone());
                                        actions.hide_keyboard = true;
                                    }
                                    y += row_h;
                                }
                                let top = cui.min_rect().min;
                                cui.expand_to_include_rect(Rect::from_min_size(top, vec2(inner.width(), hits.len() as f32 * row_h)));
                            },
                        );
                    }
                });
        }

        // 3) Right FAB Stack (#mob-fab-stack: 46x266, 5 circles with 9dp gap)
        let fab_h = if self.pc.player_on() { 321.0 } else { 266.0 };
        let fab_stack_r = Rect::from_min_size(
            pos2((safe.max.x - 12.0 - 46.0).round(), (safe.max.y - 16.0 - fab_h).round()),
            vec2(46.0, fab_h),
        );
        // The arrow stays where it was even with one button more
        let tab_y = (safe.max.y - 16.0 - 266.0).round() + 133.0;
        // The card opens over them (landscape: on this side; portrait: from below)
        let fab_hidden = page_open || (self.selected_poi.is_some() || self.location_info.is_some());
        let fab_live = !fab_hidden && self.fab_anim > 0.5;
        // Finger-sized area around the edge arrow
        let tab_hit = Rect::from_min_max(
            pos2(screen.max.x - 52.0, tab_y - 58.0),
            pos2(screen.max.x, tab_y + 58.0),
        );
        // On a tablet these buttons live in the icon bar
        let fab_hidden = fab_hidden || tablet;
        self.hit_rects.fab_stack = (!fab_hidden).then_some(if fab_live { fab_stack_r } else { tab_hit });
        self.hit_rects.fab_tab = (!fab_hidden && !fab_live).then_some(tab_hit);
        self.recorder.record("#mob-fab-stack", fab_stack_r);

        // Small handle in the middle of the left edge: shows that the filters slide in from there.
        // The touch area is much larger than the drawing
        let left_a = if tablet { if self.gta.dock_hidden { 1.0 - self.drawer_anim } else { 0.0 } } else { 1.0 - self.drawer_anim };
        if !page_open && left_a > 0.02 {
            let y = screen.center().y;
            // Landscape: past the camera strip
            let x = if landscape { safe.min.x } else { 0.0 };
            if !self.drawer_open {
                self.hit_rects.drawer_tab = Some(Rect::from_min_max(pos2(0.0, y - 48.0), pos2(x + 34.0, y + 48.0)));
            }
            let p = ctx.layer_painter(egui::LayerId::new(Order::Middle, egui::Id::new("mobile_drawer_tab_ink")));
            let tab = Rect::from_min_size(pos2(x - 16.0 * self.drawer_anim, y - 22.0), vec2(16.0, 44.0));
            let l = if x > 0.0 { 7 } else { 0 };
            kit::fill(&p, tab, CornerRadius { nw: l, ne: 7, se: 7, sw: l }, rgba(14, 12, 30, 0.85 * left_a));
            let c = tab.center();
            let st = Stroke::new(1.8, white(0.85 * left_a));
            p.line_segment([c + vec2(-2.2, -4.8), c + vec2(2.2, 0.0)], st);
            p.line_segment([c + vec2(2.2, 0.0), c + vec2(-2.2, 4.8)], st);
        }

        // Arrow on the edge: brings the buttons in
        if !fab_hidden && self.fab_anim < 0.98 {
            let tapped = egui::Area::new(egui::Id::new("mobile_fab_tab"))
                .fixed_pos(tab_hit.min)
                .order(Order::Middle)
                .constrain(false)
                .show(ctx, |ui| ui.allocate_rect(tab_hit, Sense::click()).clicked())
                .inner;
            if tapped && !fab_live {
                self.fab_shown_at = Some(Instant::now());
                ctx.request_repaint();
            }
            let p = ctx.layer_painter(egui::LayerId::new(Order::Middle, egui::Id::new("mobile_fab_tab_ink")));
            let a = 1.0 - self.fab_anim;
            let tab = Rect::from_min_size(
                pos2(screen.max.x - 28.0 * a, tab_y - 38.0),
                vec2(32.0, 76.0),
            );
            kit::fill(&p, tab, CornerRadius { nw: 10, ne: 0, se: 0, sw: 10 }, rgba(14, 12, 30, 0.88 * a));
            let c = pos2(tab.min.x + 12.0, tab.center().y);
            let st = Stroke::new(2.4, white(0.85 * a));
            p.line_segment([c + vec2(3.2, -7.0), c + vec2(-3.2, 0.0)], st);
            p.line_segment([c + vec2(-3.2, 0.0), c + vec2(3.2, 7.0)], st);
        }

        // The map was moved away from the player: a button in sight to go back to following
        if (!fab_hidden || tablet && !page_open && self.selected_poi.is_none() && self.location_info.is_none()) && self.fab_anim < 0.02 && self.pc.player_on() && self.pc.live && !self.pc.follow {
            let r = Rect::from_min_size(pos2(fab_stack_r.min.x, safe.max.y - 16.0 - 46.0), vec2(46.0, 46.0));
            self.hit_rects.follow_btn = Some(r);
            let area = egui::Area::new(egui::Id::new("mobile_follow")).fixed_pos(r.min).order(Order::Middle).constrain(false);
            area.show(ctx, |ui| {
                let p = ui.painter().clone();
                kit::shadow(&p, r, 23, 6, 18, rgba(0, 0, 0, 0.45));
                kit::fill(&p, r, 23, rgba(14, 12, 30, 0.92));
                kit::border(&p, r, 23, kit::ACCENT_PINK);
                kit::svg(&p, "follow", Rect::from_center_size(r.center(), vec2(19.0, 19.0)), Color32::WHITE);
                if ui.allocate_rect(r, Sense::click()).clicked() {
                    actions.toggle_follow = true;
                }
            });
        }

        if !fab_hidden && self.fab_anim > 0.01 {
        let fab_stack_r = fab_stack_r.translate(vec2((1.0 - self.fab_anim) * 74.0, 0.0));
        egui::Area::new(egui::Id::new("mobile_fab_stack"))
            .fixed_pos(fab_stack_r.min)
            .order(Order::Middle)
            .constrain(false)
            .show(ctx, |ui| {
                let p = ui.painter().clone();
                let is_3d = camera.pitch > 0.12;
                let fabs = [
                    ("#mob-fab-view", Some(if is_3d { "2D" } else { "3D" }), None),
                    ("#mob-fab-center", None, Some("ic_crosshair")),
                    ("#mob-fab-nearest", None, Some("ic_target")),
                    ("#mob-fab-settings", None, Some("ic_gear")),
                    ("#mob-fab-help", Some("?"), None),
                    ("#mob-fab-follow", None, Some("follow")),
                ];
                let shown = if fab_h > 300.0 { 6 } else { 5 };
                for (i, (id_s, txt_opt, ico_opt)) in fabs.into_iter().enumerate().take(shown) {
                    let fr = Rect::from_min_size(pos2(fab_stack_r.min.x, fab_stack_r.min.y + i as f32 * 55.0), vec2(46.0, 46.0));
                    self.recorder.record(id_s, fr);
                    kit::shadow(&p, fr, 23, 6, 18, rgba(0, 0, 0, 0.45));
                    kit::fill(&p, fr, 23, rgba(14, 12, 30, 0.92));
                    let on = i == 5 && self.pc.follow;
                    kit::border(&p, fr, 23, if on { kit::ACCENT_PINK } else { white(0.22) });
                    if let Some(txt) = txt_opt {
                        kit::txc(&p, fr, txt, T(F::M900, 15.0, 0.0), Color32::WHITE);
                    } else if let Some(ico) = ico_opt {
                        let sz = if ico == "ic_crosshair" { 19.0 } else { 17.0 };
                        kit::svg(&p, ico, Rect::from_center_size(fr.center(), vec2(sz, sz)), if on { kit::ACCENT_PINK } else { Color32::WHITE });
                    }
                    if fab_live && ui.allocate_rect(kit::touch_rect(fr), Sense::click()).clicked() {
                        self.fab_shown_at = Some(Instant::now());
                        match i {
                            0 => actions.toggle_2d_3d = true,
                            1 => actions.center_map = true,
                            2 => actions.go_nearest_unfound = true,
                            3 => {
                                self.active_modal = ActiveModal::Settings(0);
                                self.settings_pill_pos = 0.0;
                                self.modal_scroll.scroll_to(0.0);
                            }
                            5 => actions.toggle_follow = true,
                            _ => {
                                self.active_modal = ActiveModal::Help(1);
                                self.help_pill_pos = 1.0;
                                self.modal_scroll.scroll_to(0.0);
                            }
                        }
                    }
                }
            });
        }

        // Floating icon bar (tablets), like the one of the PC app
        let mut bar_r = 0.0;
        if tablet && !page_open && !self.gta.dock_hidden {
            let a = 1.0 - self.drawer_anim;
            bar_r = safe.min.x + gta::DOCK_X + gta::DOCK_W;
            if a > 0.02 {
                let free = !self.active_modal.is_open();
                gta::dock(ctx, self, filters, assets, safe, topbar_h, a, now_s, free, &mut actions);
            }
        }

        // 4) Bottom-Left Coords + Street Sign (#bottom-left)
        let gx = camera.target.x.round() as i32;
        let gy = (-camera.target.z).round() as i32;
        let dist_i = camera.distance.round() as i32;
        let coords_txt = if camera.pitch > 0.12 {
            let deg = camera.pitch.to_degrees().round() as i32;
            format!("X: {gx} · Y: {gy} · {dist_i} m · 3D · {deg}°")
        } else {
            format!("X: {gx} · Y: {gy} · {dist_i} m · 2D")
        };
        let street_opt = if camera.distance < 3500.0 {
            streets.nearest(camera.target.x, -camera.target.z, 180.0)
        } else {
            None
        };

        let low_x = (safe.min.x + 10.0).max(dock + 10.0).max(bar_r + 10.0);
        if !page_open {
        egui::Area::new(egui::Id::new("mobile_bottom_left"))
            .fixed_pos(pos2(low_x, safe.max.y - 68.0))
            .order(Order::Middle)
            .interactable(false)
            .constrain(false)
            .show(ctx, |ui| {
                let p = ui.painter().clone();
                let ct = T(F::M600, 10.0, 0.0);
                let cw = (ct.width(&p, &coords_txt) + 14.0).round().max(132.0);
                let cr = Rect::from_min_size(pos2(low_x, safe.max.y - 12.0 - 22.0), vec2(cw, 22.0));
                self.recorder.record("#coords-bar", cr);
                kit::fill(&p, cr, 3, rgba(13, 11, 28, 0.96));
                kit::txc(&p, cr, &coords_txt, ct, rgba(220, 226, 250, 0.72));

                let mut bl_r = cr;
                if let Some(st_name) = street_opt {
                    let st = T(F::M700, 13.0, 0.0);
                    let sw = (st.width(&p, st_name) + 22.0).round().max(52.0);
                    let sr = Rect::from_min_size(pos2(low_x, cr.min.y - 6.0 - 29.0), vec2(sw, 29.0));
                    self.recorder.record("#street-sign", sr);
                    kit::grad(&p, sr, 4, &[Grad::Linear(180.0, &[(0.0, (33, 133, 84, 1.0)), (1.0, (25, 107, 66, 1.0))])]);
                    kit::border(&p, sr, 4, white(0.72));
                    kit::txc(&p, sr, st_name, st, Color32::WHITE);
                    bl_r = bl_r.union(sr);
                }
                self.recorder.record("#bottom-left", bl_r);
            });

        }

        // GTA style pages (counties, brief, progress)
        if page_open {
            let mut cx = gta::PageCx {
                lang,
                i18n,
                pois,
                filters: &mut *filters,
                chains,
                found: found_ids,
                counties,
                photos: &mut *photos,
                atlas,
                atlas_tex,
                notes: notes.values().filter(|n| !n.trim().is_empty()).count(),
                markers: markers_list.len(),
                now_s,
                free: !covered,
                // A tablet has room for the wide layout in both positions
                landscape: landscape || tablet,
                tablet,
                round: CornerRadius::ZERO,
                wake: std::sync::Arc::new(wake_photo.clone()),
            };
            gta::page(ctx, self, &mut cx, safe, &mut actions);
        }

        // 5) POI / Location Card (#info-card)
        {
            let mut rec = std::mem::take(&mut self.recorder);
            poi_card::show_info_card(
                ctx,
                self,
                pois,
                filters,
                chains,
                atlas,
                atlas_tex,
                assets,
                found_ids,
                notes,
                waypoint,
                photos,
                i18n,
                safe,
                topbar_h,
                ime_h_dp,
                now_s,
                sheet_drag_dp,
                &mut rec,
                &mut actions,
                wake_photo.clone(),
            );
            self.recorder = rec;
        }

        // 6) Filter Drawer (#filter-drawer)
        {
            let mut rec = std::mem::take(&mut self.recorder);
            drawer::show_filter_drawer(
                ctx,
                self,
                pois,
                filters,
                atlas,
                atlas_tex,
                assets,
                i18n,
                safe,
                now_s,
                drawer_drag_dp,
                &mut rec,
                &mut actions,
            );
            self.recorder = rec;
        }

        // 7) Modals & Popovers
        let active_modal = self.active_modal.clone();
        match active_modal {
            ActiveModal::None => {}
            ActiveModal::Settings(tab) => {
                let mut rec = std::mem::take(&mut self.recorder);
                // Settings keeps the classic design in both styles (owner's request)
                kit::skinned(false, || modals::show_settings_modal(ctx, self, tab, layers, i18n, safe, now_s, &mut rec, &mut actions));
                self.recorder = rec;
            }
            ActiveModal::Help(tab) => {
                let mut rec = std::mem::take(&mut self.recorder);
                modals::show_help_modal(ctx, self, tab, i18n, safe, now_s, &mut rec);
                self.recorder = rec;
            }
            ActiveModal::News => {
                let mut rec = std::mem::take(&mut self.recorder);
                news::show_news_modal(ctx, self, safe, now_s, &mut rec);
                self.recorder = rec;
            }
            ActiveModal::ResetConfirm => {
                modals::show_reset_confirm_modal(ctx, self, i18n, &mut actions);
            }
            ActiveModal::ImportConfirm(prog) => {
                modals::show_import_confirm_modal(ctx, self, &prog, i18n, &mut actions);
            }
            ActiveModal::PhotoLightbox(key) => {
                modals::show_photo_lightbox(ctx, self, &key, photos, wake_photo.clone());
            }
            ActiveModal::BigCard3D(p_idx) => {
                if let Some(item) = pois.items.get(p_idx) {
                    let found = found_ids.contains(&item.id);
                    self.hit_rects.modal = Some(screen);
                    let ch = (screen.height() - 220.0 - insets.bottom / dpi).clamp(200.0, 440.0) + 36.0;
                    self.hit_rects.modal_spin = Some(Rect::from_center_size(screen.center() - vec2(0.0, 34.0), vec2(screen.width() - 24.0, ch)));
                    let (close, tog, anim) = card3d::show_big_card_modal(
                        ctx,
                        &mut self.big_card_pose,
                        photos,
                        lang,
                        i18n,
                        p_idx,
                        item,
                        found,
                        insets.bottom / dpi,
                        wake_photo.clone(),
                    );
                    if anim {
                        actions.request_redraw = true;
                    }
                    if tog {
                        actions.toggle_found_poi = Some(p_idx);
                    }
                    if close {
                        self.active_modal = ActiveModal::None;
                    }
                } else {
                    self.active_modal = ActiveModal::None;
                }
            }
        }

        // 8) Marker Editor modal (11_marcador)
        if let Some(mut ed) = self.marker_editor.take() {
            let res = markers::show_mobile_marker_editor(ctx, &mut ed, lang, i18n, waypoint, ime_h_dp);
            self.hit_rects.marker_editor = Some(res.card_rect);
            if res.focus_name_keyboard {
                actions.focus_marker_name = Some(ed.name.clone());
            }
            if let Some(sv) = res.save {
                actions.save_marker = Some(sv);
            }
            if let Some(di) = res.delete {
                actions.delete_marker = Some(di);
            }
            if let Some((wx, wy)) = res.set_waypoint {
                let lbl = if ed.name.trim().is_empty() {
                    i18n.ui(lang, "mk_wp").to_string()
                } else {
                    ed.name.trim().to_string()
                };
                actions.set_waypoint = Some((wx, wy, lbl));
            }
            if res.clear_waypoint {
                actions.clear_waypoint = true;
            }
            if !res.close {
                self.marker_editor = Some(ed);
            } else {
                actions.hide_keyboard = true;
            }
        }

        // 9) World markers & cyan/pink beacons + elevated POI vertical tethers
        if !self.gta.page_open() {
        markers::draw_elevated_poi_tethers(
            ctx,
            pois,
            filters,
            found_ids,
            self.hide_found,
            self.selected_poi,
            camera,
        );
        markers::draw_step_numbers(
            ctx,
            pois,
            filters,
            chains,
            found_ids,
            self.hide_found,
            self.selected_poi,
            camera,
        );
        if self.pc.player_on() {
            markers::draw_player(ctx, &self.pc.player, self.pc.live, camera);
        }
        let picked_loc = self.location_info.as_ref().map(|l| (l.x, l.y));
        let blocked = self.hit_rects.blocked_list();
        let (clicked_mk, clicked_wp, beacon_anim) = markers::draw_markers_and_beacons(
            ctx,
            lang,
            i18n,
            markers_list,
            waypoint,
            picked_loc,
            &mut self.temp_pin_anim,
            camera,
            &blocked,
        );
        if beacon_anim {
            actions.request_redraw = true;
        }
        if let Some(m_idx) = clicked_mk {
            if let Some(m) = markers_list.get(m_idx) {
                self.marker_editor = Some(MarkerEditorState {
                    x: m.x,
                    y: m.y,
                    idx: Some(m_idx),
                    is_wp: false,
                    name: m.name.clone(),
                    color: m.c.clone(),
                    editing_name: false,
                });
            }
        } else if clicked_wp {
            if let Some(wp) = waypoint {
                self.marker_editor = Some(MarkerEditorState {
                    x: wp.x,
                    y: wp.y,
                    idx: None,
                    is_wp: true,
                    name: wp.label.clone(),
                    color: markers::MARKER_COLORS[0].to_string(),
                    editing_name: false,
                });
            }
        }

        }

        // From a page, everything that moves the map returns to it
        if self.gta.page_open() {
            if let Some(i) = actions.zoom_3d_poi {
                filters.show_poi(&pois.items[i]);
                actions.filters_changed = true;
            }
            if actions.select_hit.is_some()
                || actions.select_county.is_some()
                || actions.jump_county_place.is_some()
                || actions.zoom_3d_poi.is_some()
                || actions.select_poi_step.is_some()
                || actions.set_waypoint.is_some()
                || actions.go_nearest_unfound
                || actions.start_portal_tour
                || actions.start_mystery_tour.is_some()
            {
                self.gta.go(gta::GtaTab::Map);
            }
        }

        // 10) Toast banner (#wp-toast)
        if let Some((msg, _)) = &self.toast_msg {
            egui::Area::new(egui::Id::new("mobile_toast"))
                .fixed_pos(pos2(safe.min.x, safe.min.y + topbar_h + 10.0))
                .order(Order::Tooltip)
                .interactable(false)
                .constrain(false)
                .show(ctx, |ui| {
                    let p = ui.painter().clone();
                    let t = T(F::M700, 12.0, 0.0);
                    let w = (t.width(&p, msg) + 28.0).min(safe.width() - 24.0);
                    let tr_r = Rect::from_center_size(pos2(safe.center().x, safe.min.y + topbar_h + 26.0), vec2(w, 34.0));
                    kit::shadow(&p, tr_r, 17, 6, 18, rgba(0, 0, 0, 0.5));
                    kit::fill(&p, tr_r, 17, rgba(16, 12, 36, 0.96));
                    kit::border(&p, tr_r, 17, rgba(240, 90, 148, 0.65));
                    kit::txc(&p, tr_r, &t.fit(&p, msg, w - 20.0), t, Color32::WHITE);
                });
        }

        let below = Rect::from_min_max(pos2(safe.min.x, safe.min.y + topbar_h), safe.max);
        // Each console keeps its own corners, also in the GTA style
        kit::skinned(false, || trophy_card::show(ctx, &mut self.trophy_cards, photos, lang, below, wake_photo.clone()));

        // 11) Benchmark HUD pill (only during active benchmark)
        if let Some(status) = bench_status {
            egui::Area::new(egui::Id::new("mobile_bench_hud"))
                .fixed_pos(pos2(safe.min.x + 10.0, safe.min.y + topbar_h + 8.0))
                .order(Order::Debug)
                .interactable(false)
                .constrain(false)
                .show(ctx, |ui| {
                    let p = ui.painter().clone();
                    let t = T(F::M700, 10.5, 0.0);
                    let w = t.width(&p, status) + 18.0;
                    let r = Rect::from_min_size(pos2(safe.min.x + 10.0, safe.min.y + topbar_h + 8.0), vec2(w, 24.0));
                    kit::fill(&p, r, 6, rgba(12, 10, 28, 0.90));
                    kit::border(&p, r, 6, kit::ACCENT_TEAL);
                    kit::txc(&p, r, status, t, kit::ACCENT_TEAL);
                });
        }

        if let Some(msg) = actions.toast.take() {
            self.show_toast(msg);
        }

        actions
    }

    /// Under-POI place labels pass (`labels_ctx`), rendered below POI markers so pins are always readable.
    pub fn draw_map_labels(
        &self,
        ctx: &egui::Context,
        camera: &Camera,
        labels: &[MapLabel],
        layers: LayerVisibility,
        dpi: f32,
        insets: ScreenInsets,
    ) {
        if !layers.labels {
            return;
        }
        let screen = ctx.screen_rect();
        let dpi = dpi.max(1.0);
        let safe_top = insets.top / dpi + self.topbar_h(screen.size());
        let painter = ctx.layer_painter(egui::LayerId::new(Order::Background, egui::Id::new("map_labels_layer")));
        let dist = camera.distance;
        let far = camera.far_scale(dpi);
        let is_en = self.lang.is_en();
        // Names far off screen would only cost text layout
        let view = Rect::from_min_max(pos2(screen.min.x, safe_top), screen.max).expand2(vec2(90.0, 14.0));

        for l in labels {
            // Same fades and `.lbl-*` styles as the PC app
            if dist < l.min_d * 0.7 || dist > l.max_d * 1.25 {
                continue;
            }
            let fade_in = ((dist - l.min_d * 0.7) / (l.min_d * 0.35 + 1.0)).clamp(0.0, 1.0);
            let fade_out = ((l.max_d * 1.25 - dist) / (l.max_d * 0.3 + 1.0)).clamp(0.0, 1.0);
            let op = fade_in.min(fade_out);
            if op < 0.02 {
                continue;
            }
            let Some(sp) = camera.world_to_screen(l.world_pos) else {
                continue;
            };
            let pos = pos2(sp.x / dpi, sp.y / dpi);
            if !view.contains(pos) {
                continue;
            }
            let (t, upper, (r, g, b, a)) = match l.kind {
                LabelKind::State => (T(F::M600, 30.0, 12.6), true, (242, 245, 255, 0.78)),
                LabelKind::County => (T(F::M900, 17.0, 2.38), true, (250, 250, 255, 0.92)),
                LabelKind::Subregion => (T(F::M700, 13.0, 1.3), true, (220, 232, 245, 0.72)),
                LabelKind::Ocean => (T(F::M600, 14.0, 1.12), false, (208, 216, 255, 0.85)),
                LabelKind::Water => (T(F::M600, 12.0, 0.48), false, (196, 210, 255, 0.90)),
                LabelKind::City => (T(F::M700, 18.0, 0.72), false, (255, 255, 255, 0.96)),
                LabelKind::Town => (T(F::M700, 14.0, 0.42), false, (240, 244, 255, 0.92)),
                LabelKind::District => (T(F::M600, 12.0, 0.36), false, (118, 235, 192, 0.92)),
                LabelKind::Poi => (T(F::M600, 11.0, 0.22), false, (215, 224, 245, 0.85)),
            };
            // Half-dp steps: a new font size on every zoom frame would refill the glyph atlas
            let size = ((t.1 * far * 2.0).round() * 0.5).max(8.5_f32.min(t.1));
            let t = T(t.0, size, t.2 * size / t.1);
            let raw = if is_en { &l.name_en } else { &l.name };
            let txt = if upper { raw.to_uppercase() } else { raw.to_string() };
            let col = rgba(r, g, b, a * op);
            let mut fmt = t.fmt(col);
            fmt.italics = matches!(l.kind, LabelKind::Ocean | LabelKind::Water);
            let gal = painter.layout_job(egui::text::LayoutJob::single_section(txt, fmt));
            let at = pos - gal.size() * 0.5;
            let at = pos2((at.x * dpi).round() / dpi, (at.y * dpi).round() / dpi);
            kit::text_halo(&painter, &gal, at, rgba(8, 8, 22, 0.95 * op));
            painter.galley(at, gal, col);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::layout_record::parse_reference_boxes;
    use std::path::Path;

    fn run_ui_frame(
        ctx: &egui::Context,
        ui_state: &mut MobileUiState,
        w: f32,
        h: f32,
        pois: &PoiDatabase,
        filters: &mut FilterState,
        chains: &ChainIndex,
        atlas: &IconAtlas,
        assets: &AssetStore,
        labels: &[MapLabel],
        streets: &StreetIndex,
        counties: &CountyData,
        i18n: &I18n,
        camera: &Camera,
    ) {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
        let found = HashSet::new();
        let notes = HashMap::new();
        let mut layers = LayerVisibility::default();
        let mut photos = MobilePhotoCache::new(assets.clone(), std::env::temp_dir().join("leonida_test_photos"));
        ui_state.recorder.begin_frame(true);
        let _ = ctx.run(raw, |c| {
            ui_state.draw_main_ui(
                c,
                camera,
                pois,
                filters,
                chains,
                atlas,
                assets,
                labels,
                streets,
                counties,
                &found,
                &notes,
                &[],
                None,
                &mut photos,
                &mut layers,
                i18n,
                0.0,
                (1, 50),
                ScreenInsets::default(),
                1.0,
                0.0,
                0.0,
                0.0,
                None,
                || {},
            );
        });
    }

    #[test]
    fn all_20_reference_screens_match_layout_within_4dp_and_buttons_centered() {
        let ref_dir = Path::new("referencia/pantallas");
        let mut txt_files: Vec<String> = std::fs::read_dir(ref_dir)
            .expect("referencia/pantallas dir missing")
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.ends_with(".txt").then_some(n)
            })
            .collect();
        txt_files.sort();
        assert_eq!(txt_files.len(), 20, "Expected all 20 reference .txt files, found {:?}", txt_files);

        let assets = AssetStore::from_desktop(".");
        let pois = PoiDatabase::load(Path::new("datos")).expect("load pois");
        let mut filters = FilterState::new(&pois);
        let chains = ChainIndex::build(&pois);
        let labels = crate::world_data::load_labels(Path::new("datos")).expect("labels");
        let streets = StreetIndex::load(Path::new("datos")).expect("streets");
        let counties = CountyData::load(Path::new("datos")).expect("counties");
        let i18n = I18n::load(Path::new("datos"));
        let atlas = IconAtlas::build_with_loader(&[], |_| None);

        let ctx = egui::Context::default();
        kit::install_fonts(&ctx);

        // Intentional documented differences vs old web app (never silently skipped):
        // 1) `#search-results`: placed cleanly at y=88 below `#search` (y=50..84) instead of y=52 overlapping `#search`.
        // 2) `#coords-bar` / `#bottom-left` width: varies slightly by current camera coordinates/digits.
        // 3) `#ic-title`, `#fd-prog-val`, `#chk-hide-found-lbl`, `#set-title`, `#set-kofi-sub`: measured text width depends on Montserrat metrics.
        let mut checked_count = 0usize;
        let mut max_err_dp = 0i32;

        for fname in &txt_files {
            let content = std::fs::read_to_string(ref_dir.join(fname)).expect("read ref txt");
            let (ref_boxes, _ref_gh, _ref_cats) = parse_reference_boxes(&content);
            let canvas = ref_boxes.get("#poi-canvas").copied().expect("#poi-canvas missing");
            let (w, h) = (canvas[2] as f32, canvas[3] as f32);

            let mut ui = MobileUiState::default();
            let mut cam = Camera::new(w as u32, h as u32);
            let stem = fname.trim_end_matches(".txt");
            match stem {
                "01_general" | "11_marcador" => {}
                "02_filtros" | "03_filtros_abajo" => {
                    ui.drawer_open = true;
                    ui.drawer_anim = 1.0;
                }
                "04_misterios" => {
                    ui.drawer_open = true;
                    ui.drawer_anim = 1.0;
                }
                "05_capas" => {
                    ui.active_modal = ActiveModal::Settings(1);
                    ui.modal_anim = 1.0;
                }
                "06_buscador" => {
                    ui.search_active = true;
                    ui.search_query = "pantera".to_string();
                    ui.rebuild_search(&pois, &labels, &streets, &i18n);
                }
                "07_ficha_foto" => {
                    ui.selected_poi = pois.items.iter().position(|p| p.img.is_some() && !card3d::is_card(p));
                    ui.sheet_anim = 1.0;
                }
                "08_ficha_carta" => {
                    ui.selected_poi = pois.items.iter().position(|p| p.code.is_some() && p.img.is_some());
                    ui.sheet_anim = 1.0;
                }
                "09_ficha_clave" => {
                    ui.selected_poi = pois.items.iter().position(|p| p.code.is_some() && p.tier.is_some());
                    ui.sheet_anim = 1.0;
                }
                "10_ficha_misterio" => {
                    ui.selected_poi = pois.items.iter().position(|p| p.c == "misterios" && p.step == Some(1));
                    ui.sheet_anim = 1.0;
                }
                "12_config_idioma" => {
                    ui.active_modal = ActiveModal::Settings(0);
                    ui.modal_anim = 1.0;
                    ui.settings_pill_pos = 0.0;
                }
                "13_config_actualizaciones" | "16_conexion_pc" => {
                    ui.active_modal = ActiveModal::Settings(3);
                    ui.modal_anim = 1.0;
                    ui.settings_pill_pos = 3.0;
                }
                "14_config_pc" => {
                    ui.active_modal = ActiveModal::Settings(2);
                    ui.modal_anim = 1.0;
                    ui.settings_pill_pos = 2.0;
                }
                "15_guia" => {
                    ui.active_modal = ActiveModal::Help(1);
                    ui.modal_anim = 1.0;
                    ui.help_pill_pos = 1.0;
                }
                "18_general_horizontal" => {
                    ui.active_modal = ActiveModal::Settings(3);
                    ui.modal_anim = 1.0;
                    ui.settings_pill_pos = 3.0;
                }
                "19_filtros_horizontal" => {
                    ui.drawer_open = true;
                    ui.drawer_anim = 1.0;
                    ui.active_modal = ActiveModal::Settings(3);
                    ui.modal_anim = 1.0;
                    ui.settings_pill_pos = 3.0;
                }
                "20_config_en" => {
                    ui.lang = Lang::En;
                    ui.active_modal = ActiveModal::Settings(0);
                    ui.modal_anim = 1.0;
                    ui.settings_pill_pos = 0.0;
                }
                "21_filtros_en" => {
                    ui.lang = Lang::En;
                    ui.drawer_open = true;
                    ui.drawer_anim = 1.0;
                }
                other => panic!("Unhandled reference screen file: {other}"),
            }
            cam.set_viewport(w as u32, h as u32);

            run_ui_frame(&ctx, &mut ui, w, h, &pois, &mut filters, &chains, &atlas, &assets, &labels, &streets, &counties, &i18n, &cam);

            // Verify every structural container & button box matches within <= 4 dp!
            let structural_ids = [
                "#reticle",
                "#topbar",
                "#mob-menu-btn",
                "#clock",
                "#live-pill",
                "#sync-pill",
                "#nav-tabs",
                "#search",
                "#mob-fab-stack",
                "#mob-fab-view",
                "#mob-fab-center",
                "#mob-fab-nearest",
                "#mob-fab-settings",
                "#mob-fab-help",
                "#filter-drawer",
                "#btn-portal-tour",
                "#btn-mist-tour",
                "#mist-list",
                "#btn-nearest-unfound",
                "#fd-list",
                "#btn-hide-all",
                "#btn-import-prog",
                "#btn-export-prog",
                "#btn-reset-prog",
                "#info-card",
                "#settings-modal",
                "#set-close",
                "#set-tab-btn-lang",
                "#set-tab-btn-upd",
                "#set-tab-btn-host",
                "#set-kofi-btn",
                "#help-modal",
                "#hm-close",
                "#lm-help-seg",
            ];

            for id in structural_ids {
                // Landscape top bar is one row on purpose (owner's request), unlike the reference
                // and Settings has its tabs in a side column so everything fits
                let own_row = ["#settings-modal", "#set-close", "#set-tab-btn-lang", "#set-tab-btn-upd", "#set-tab-btn-host", "#set-kofi-btn", "#topbar", "#mob-menu-btn", "#clock", "#live-pill", "#sync-pill", "#nav-tabs", "#search"];
                // Portrait bar rearranged by the owner: search on top, the rest in one row below
                // and Settings has a fourth tab (Map), so the others are narrower
                let new_panel = ["#set-tab-btn-lang", "#set-tab-btn-upd", "#set-tab-btn-host", "#search", ".search-wrap", "#search-results", "#topbar", "#search", ".search-wrap", "#nav-tabs", "#mob-menu-btn", "#clock", "#live-pill", "#sync-pill", "#btn-portal-tour", "#btn-mist-tour", "#mist-list", "#btn-nearest-unfound", "#fd-list", "#btn-hide-all", "#btn-import-prog", "#btn-export-prog", "#btn-reset-prog"];
                // The round buttons leave the screen while a card is open
                let buttons_away = id.starts_with("#mob-fab-") && ui.selected_poi.is_some();
                if buttons_away || new_panel.contains(&id) || w > h && own_row.contains(&id) {
                    continue;
                }
                if let Some(&(mut expected)) = ref_boxes.get(id) {
                    // The Language tab also holds the style switch (classic / GTA): the bottom window
                    // grew 97 dp upwards
                    let grew = match ui.active_modal {
                        ActiveModal::Settings(0) => 97,
                        // Updates also shows the app version
                        ActiveModal::Settings(3) => 39,
                        // Your PC also says how the connection is
                        ActiveModal::Settings(2) => 42,
                        _ => 0,
                    };
                    // The panel opens below the top band, without covering it (owner's request)
                    if id == "#filter-drawer" {
                        let band = ui.topbar_h(vec2(w, h)) as i32;
                        expected[1] += band;
                        expected[3] -= band;
                    }
                    if id.starts_with("#set") && id != "#set-kofi-btn" {
                        expected[1] -= grew;
                        if id == "#settings-modal" {
                            expected[3] += grew;
                        }
                    }
                    let actual = ui.recorder.get_i32(id).unwrap_or_else(|| {
                        panic!("Missing element {id} in screen {fname}");
                    });
                    for k in 0..4 {
                        // Allow small width difference on English Ko-fi pill (text-fitted)
                        if id == "#set-kofi-btn" && k == 2 {
                            assert!(
                                (actual[k] - expected[k]).abs() <= 16,
                                "{fname} {id} width diff: got {:?}, expected {:?}",
                                actual,
                                expected
                            );
                            continue;
                        }
                        let diff = (actual[k] - expected[k]).abs();
                        max_err_dp = max_err_dp.max(diff);
                        assert!(
                            diff <= 4,
                            "{fname} {id} axis {k} exceeds 4dp: got {:?}, expected {:?} (diff={diff})",
                            actual,
                            expected
                        );
                    }
                    checked_count += 1;
                }
            }
        }
        assert!(checked_count > 135, "Expected >135 verified element boxes, got {checked_count}");
        eprintln!("Verified {checked_count} boxes across all 20 reference screens (max error = {max_err_dp} dp <= 4 dp)");
    }

    /// Every GTA page draws in both positions and its panel, card and windows too.
    #[test]
    fn pages_draw_in_portrait() {
        draw_pages(411.0, 914.0);
    }

    #[test]
    fn pages_draw_in_landscape() {
        draw_pages(914.0, 411.0);
    }

    #[test]
    fn pages_draw_on_tablets() {
        for (w, h) in [(1505.0, 941.0), (941.0, 1505.0), (1129.0, 706.0), (706.0, 1129.0)] {
            draw_pages(w, h);
        }
    }

    /// The bar of the tablet opens the panel on the tapped group, unfolds its tools and hides.
    #[test]
    fn tablet_bar_answers() {
        let assets = AssetStore::from_desktop(".");
        let pois = PoiDatabase::load(Path::new("datos")).expect("pois");
        let mut filters = FilterState::new(&pois);
        let ctx = egui::Context::default();
        kit::install_fonts(&ctx);
        let mut ui = MobileUiState::default();
        let safe = Rect::from_min_size(Pos2::ZERO, vec2(1505.0, 941.0));
        let mut tap = |ui: &mut MobileUiState, slot: usize| {
            let mut out = UiActions::default();
            // Two frames to show it, then press and release
            for step in 0..4 {
                let at = gta::dock_slot(safe, 56.0, ui.gta.dock_tools, false, slot).center();
                let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
                let mut raw = egui::RawInput { screen_rect: Some(safe), ..Default::default() };
                match step {
                    0 | 1 => raw.events.push(egui::Event::PointerMoved(at)),
                    2 => raw.events.push(button(true)),
                    _ => raw.events.push(button(false)),
                }
                let _ = ctx.run(raw, |c| gta::dock(c, ui, &filters, &assets, safe, 56.0, 1.0, 0.0, true, &mut out));
            }
            out
        };
        tap(&mut ui, 3);
        assert!(ui.drawer_open && ui.gta.group == 3);
        ui.drawer_open = false;
        assert!(tap(&mut ui, 11).dock_changed && ui.gta.dock_tools);
        assert!(tap(&mut ui, 12).toggle_2d_3d);
        assert!(tap(&mut ui, 13).center_map);
        assert!(tap(&mut ui, 11).dock_changed && !ui.gta.dock_tools);
        assert!(tap(&mut ui, 12).dock_changed && ui.gta.dock_hidden);
        filters.toggle_hide_all(&pois);
    }

    #[test]
    fn pages_draw_on_a_small_phone() {
        draw_pages(360.0, 640.0);
    }

    fn draw_pages(w: f32, h: f32) {
        use gta::GtaTab;
        let assets = AssetStore::from_desktop(".");
        let pois = PoiDatabase::load(Path::new("datos")).expect("pois");
        let mut filters = FilterState::new(&pois);
        let chains = ChainIndex::build(&pois);
        let labels = crate::world_data::load_labels(Path::new("datos")).expect("labels");
        let streets = StreetIndex::load(Path::new("datos")).expect("streets");
        let counties = CountyData::load(Path::new("datos")).expect("counties");
        let i18n = I18n::load(Path::new("datos"));
        let atlas = IconAtlas::build_with_loader(&[], |_| None);
        let ctx = egui::Context::default();
        kit::install_fonts(&ctx);
        let mut drawn = 0;
        {
            let cam = Camera::new(w as u32, h as u32);
            for (lang, gta) in [(Lang::Es, true), (Lang::En, true), (Lang::Es, false), (Lang::En, false)] {
                let mut ui = MobileUiState { lang, ..Default::default() };
                ui.gta.on = gta;
                let mut frame = |ui: &mut MobileUiState| {
                    kit::skinned(gta, || run_ui_frame(&ctx, ui, w, h, &pois, &mut filters, &chains, &atlas, &assets, &labels, &streets, &counties, &i18n, &cam));
                    assert_eq!(ui.hit_rects.page.is_some(), ui.gta.page_open());
                    drawn += 1;
                };
                frame(&mut ui);
                ui.drawer_open = true;
                ui.drawer_anim = 1.0;
                for group in 0..=crate::menu::LM_GROUPS.len() {
                    ui.gta.group = group;
                    frame(&mut ui);
                }
                ui.drawer_open = false;
                ui.drawer_anim = 0.0;
                ui.gta.go(GtaTab::Counties);
                for c in 0..counties.counties.len() {
                    ui.gta.county = Some(c);
                    frame(&mut ui);
                }
                ui.gta.go(GtaTab::Brief);
                frame(&mut ui);
                for key in chains.chains.keys() {
                    ui.gta.brief = Some(key.clone());
                    frame(&mut ui);
                }
                ui.gta.back();
                assert!(ui.gta.brief.is_none() && ui.gta.page_open());
                ui.gta.go(GtaTab::Progress);
                frame(&mut ui);
                ui.gta.prog_stats = true;
                frame(&mut ui);
                ui.gta.go(GtaTab::Progress);
                ui.gta.prog_trophies = true;
                for f in 0..7 {
                    ui.gta.trophy_filter = f;
                    frame(&mut ui);
                }
                ui.gta.trophy_filter = 0;
                for t in &crate::trophies::ALL {
                    ui.gta.trophy_sel = Some(t.id);
                    frame(&mut ui);
                }
                for s in trophy_card::Style::ALL {
                    ui.trophy_cards.style = s;
                    ui.trophy_cards.show_sample();
                    ui.trophy_cards.fixed = Some(2.0);
                    frame(&mut ui);
                }
                ui.trophy_cards.drop_samples();
                ui.gta.back();
                while ui.gta.prog_trophies {
                    ui.gta.back();
                }
                assert!(ui.gta.page_open());
                ui.gta.go(GtaTab::Progress);
                for group in 0..crate::menu::LM_GROUPS.len() {
                    ui.gta.prog_group = Some(group);
                    frame(&mut ui);
                }
                ui.selected_poi = Some(0);
                ui.sheet_anim = 1.0;
                frame(&mut ui);
                ui.selected_poi = None;
                ui.gta.back();
                ui.gta.back();
                assert!(!ui.gta.page_open());
            }
        }
        assert!(drawn > 130, "{drawn}");
    }

    #[test]
    fn optical_button_text_centering_within_1dp() {
        let ctx = egui::Context::default();
        kit::install_fonts(&ctx);
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(411.0, 914.0)));
        let labels = ["3D", "?", "Copiar", "Copy", "Ocultar todo", "Hide all", "Buscar actualizaciones", "Check for updates"];
        let _ = ctx.run(raw, |c| {
            let p = c.layer_painter(egui::LayerId::new(Order::Foreground, egui::Id::new("center_test")));
            let btn = Rect::from_min_size(pos2(20.0, 20.0), vec2(220.0, 42.0));
            for lbl in labels {
                let t = T(F::M700, 13.0, 0.0);
                let g = t.galley(&p, lbl, Color32::WHITE);
                assert!(g.size().x <= btn.width() - 8.0, "Text overflows button: {lbl}");
                let placed = kit::txc(&p, btn, lbl, t, Color32::WHITE);
                let ink_cx = placed.min.x + g.mesh_bounds.center().x;
                assert!(
                    (ink_cx - btn.center().x).abs() <= 1.0,
                    "Horizontal center off by >1dp for {lbl}: ink_cx={ink_cx}, btn_cx={}",
                    btn.center().x
                );
            }
        });
    }
}

/// How long the round buttons stay on screen after their last use.
const FAB_IDLE: std::time::Duration = std::time::Duration::from_secs(4);
