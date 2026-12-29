//! Optional "GTA" style, ported from `ui/gta.rs` of the PC app and laid out for fingers:
//! top band with four tabs, filter panel with an icon column, and the pages
//! Counties, Brief and Progress.
mod trophies;
pub(super) use trophies::{color as tier_color, cup};
use super::drawer::{self, draw_pin_icon};
use super::kit::{self, F, Grad, T, rgba, white};
use super::{ActiveModal, MobileUiState, TodMode, UiActions, card3d};
use crate::assets::AssetStore;
use crate::chains::ChainIndex;
use crate::i18n::{I18n, Lang, tr};
use crate::icons::IconAtlas;
use crate::menu::{FilterState, LM_GROUPS};
use crate::photos_mobile::{MobilePhotoCache, PhotoStatus, safe_id};
use crate::pois::{PoiDatabase, PoiItem};
use crate::scroll::FlingScroll;
use crate::world_data::CountyData;
use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Sense, Stroke, TextureId, Ui, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const PINK: Color32 = Color32::from_rgb(243, 122, 184);
const INK: Color32 = Color32::from_rgb(22, 27, 38);
const TEXT: Color32 = Color32::from_rgb(236, 240, 248);
const VIOLET: Color32 = Color32::from_rgb(198, 156, 246);
const TEAL: Color32 = Color32::from_rgb(120, 236, 196);
/// Width of the icon column inside the filter panel
const COL_W: f32 = 52.0;
// Corners of the pages in the classic style (the GTA skin squares them)
const ALL: CornerRadius = CornerRadius::same(12);
const TOP: CornerRadius = CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 };
const LOW: CornerRadius = CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 };
const SMALL: CornerRadius = CornerRadius::same(8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GtaTab {
    Counties,
    #[default]
    Map,
    Brief,
    Progress,
}

impl GtaTab {
    pub const ALL: [GtaTab; 4] = [GtaTab::Counties, GtaTab::Map, GtaTab::Brief, GtaTab::Progress];

    fn name(self, lang: Lang) -> &'static str {
        match self {
            GtaTab::Counties => tr(lang, "CONDADOS", "COUNTIES"),
            GtaTab::Map => tr(lang, "MAPA", "MAP"),
            GtaTab::Brief => tr(lang, "RESUMEN", "BRIEF"),
            GtaTab::Progress => tr(lang, "PROGRESO", "PROGRESS"),
        }
    }
}

/// Scrollable zone that remembers where it was for each content `key`.
#[derive(Default)]
struct Region {
    sc: FlingScroll,
    key: String,
    saved: HashMap<String, f32>,
}

impl Region {
    /// Returns (offset, finger is dragging).
    fn run(&mut self, ui: &Ui, key: &str, vp: Rect, len: f32, horizontal: bool, now_s: f64, free: bool) -> (f32, bool) {
        let extent = if horizontal { vp.width() } else { vp.height() };
        if self.key != key {
            let old = std::mem::replace(&mut self.key, key.to_owned());
            self.saved.insert(old, self.sc.offset);
            self.sc.stop();
            self.sc.set_bounds(len, extent);
            self.sc.scroll_to(self.saved.get(key).copied().unwrap_or(0.0));
        } else {
            self.sc.set_bounds(len, extent);
        }
        let dragged = self.sc.handle_egui_input(ui.ctx(), vp, horizontal, now_s, free);
        (self.sc.offset, dragged)
    }
}

/// State of the GTA style (only `on` and the icon bar are saved).
#[derive(Default)]
pub struct GtaState {
    pub on: bool,
    pub tab: GtaTab,
    /// 0 = general, 1..=10 = group of `LM_GROUPS`
    pub group: usize,
    pub open_sf: Option<String>,
    pub county: Option<usize>,
    pub prog_group: Option<usize>,
    pub prog_stats: bool,
    pub prog_trophies: bool,
    /// Filter of the trophies: 0 all, 1 earned, 2 still to get, 3.. by tier
    pub trophy_filter: usize,
    pub trophy_sel: Option<&'static str>,
    /// Hidden ones already uncovered
    trophy_open: HashSet<&'static str>,
    /// The chosen trophy fills the page (there is no room beside the grid)
    trophy_full: bool,
    prog_row: Option<usize>,
    prog_type: Option<String>,
    /// Story open in Brief and the step on screen
    pub brief: Option<String>,
    pub brief_sel: Option<usize>,
    shown_hints: HashSet<usize>,
    items: Option<(usize, Vec<usize>)>,
    county_of: Option<Vec<u8>>,
    main: Region,
    side: Region,
    strip: Region,
    strip2: Region,
    column: Region,
    county_sc: Vec<Region>,
    /// Icon bar of the tablets: tools unfolded, and the whole bar out of sight
    pub dock_tools: bool,
    pub dock_hidden: bool,
}

impl GtaState {
    pub fn page_open(&self) -> bool {
        self.tab != GtaTab::Map
    }

    pub fn go(&mut self, tab: GtaTab) {
        if self.tab == tab {
            self.brief = None;
        }
        self.tab = tab;
        self.prog_group = None;
        self.prog_stats = false;
        self.prog_trophies = false;
        self.trophy_sel = None;
    }

    pub fn fling_panel(&mut self, vel: f32) {
        self.side.sc.apply_impulse(vel);
    }

    /// Back: leaves the subpage first, then returns to the map.
    pub fn back(&mut self) {
        if self.tab == GtaTab::Progress && self.prog_trophies && self.trophy_full && self.trophy_sel.is_some() {
            self.trophy_sel = None;
        } else if self.tab == GtaTab::Progress && (self.prog_group.is_some() || self.prog_stats || self.prog_trophies) {
            self.go(GtaTab::Progress);
        } else if self.tab == GtaTab::Brief && self.brief.is_some() {
            self.brief = None;
        } else {
            self.go(GtaTab::Map);
        }
    }

    pub fn step(&mut self, dt: f32) -> bool {
        [&mut self.main, &mut self.side, &mut self.strip, &mut self.strip2, &mut self.column]
            .into_iter()
            .fold(false, |a, r| r.sc.step(dt) || a)
    }
}

// ---------------------------------------------------------------- drawing helpers

/// (tapped, finger on it)
pub fn tap(ui: &mut Ui, r: Rect, clip: Rect, dragged: bool) -> (bool, bool) {
    let v = r.intersect(clip);
    if v.width() < 2.0 || v.height() < 2.0 {
        return (false, false);
    }
    let resp = ui.allocate_rect(v, Sense::click());
    (resp.clicked() && !dragged, resp.is_pointer_button_down_on() && !dragged)
}

/// Horizontal gradient as a mesh: thin lines would vanish as a texture.
fn hgrad(p: &Painter, r: Rect, stops: &[(f32, Color32)]) {
    let ppp = p.ctx().pixels_per_point();
    let y0 = (r.min.y * ppp).round() / ppp;
    let y1 = y0 + (r.height() * ppp).round().max(1.0) / ppp;
    let mut m = egui::Mesh::default();
    for (i, (t, c)) in stops.iter().enumerate() {
        let x = r.min.x + r.width() * t;
        m.colored_vertex(pos2(x, y0), *c);
        m.colored_vertex(pos2(x, y1), *c);
        if i > 0 {
            let k = i as u32 * 2;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k + 1, k);
        }
    }
    p.add(m);
}

fn line_fade(p: &Painter, x0: f32, x1: f32, y: f32) {
    let c = rgba(226, 232, 244, 0.20);
    hgrad(p, Rect::from_min_max(pos2(x0, y), pos2(x1, y + 1.0)), &[(0.0, c), (0.54, c), (1.0, Color32::TRANSPARENT)]);
}

fn line_pink(p: &Painter, x0: f32, x1: f32, y: f32) {
    hgrad(p, Rect::from_min_max(pos2(x0, y), pos2(x1, y + 2.0)), &[(0.0, PINK), (0.4, PINK), (1.0, Color32::TRANSPARENT)]);
}

fn pressed(p: &Painter, r: Rect) {
    if !kit::skin() {
        kit::fill(p, r, SMALL, white(0.10));
        return;
    }
    hgrad(p, r, &[(0.0, white(0.20)), (0.6, white(0.13)), (1.0, white(0.03))]);
}

fn check(p: &Painter, c: Pos2, k: f32, col: Color32) {
    let pts = vec![c + vec2(-3.6, 0.2) * k, c + vec2(-1.1, 2.8) * k, c + vec2(3.7, -2.7) * k];
    p.add(egui::Shape::line(pts, Stroke::new(1.8 * k, col)));
}

/// Arrow: `a` = 0 points right, 1 down, 2 left, -1 up.
pub fn chevron(p: &Painter, c: Pos2, r: f32, a: f32, w: f32, col: Color32) {
    let (s, k) = (a * std::f32::consts::FRAC_PI_2).sin_cos();
    let at = |x: f32, y: f32| c + vec2(x * k - y * s, x * s + y * k) * r;
    p.add(egui::Shape::line(vec![at(-0.45, -0.95), at(0.5, 0.0), at(-0.45, 0.95)], Stroke::new(w, col)));
}

fn done_mark(p: &Painter, c: Pos2, r: f32, got: bool) {
    let pts = vec![c + vec2(0.0, -r), c + vec2(r, 0.0), c + vec2(0.0, r), c + vec2(-r, 0.0)];
    if got {
        p.add(egui::Shape::convex_polygon(pts, TEAL, Stroke::NONE));
        check(p, c, r * 0.095, INK);
    } else {
        p.add(egui::Shape::convex_polygon(pts, rgba(20, 18, 30, 0.45), Stroke::new(1.3_f32, white(0.65))));
    }
}

fn meter(p: &Painter, r: Rect, f: f32) {
    p.rect_filled(r, 0.0, white(0.16));
    if f > 0.0 {
        p.rect_filled(Rect::from_min_size(r.min, vec2((r.width() * f.clamp(0.0, 1.0)).max(2.0), r.height())), 0.0, PINK);
    }
}

/// Progress line along the bottom of a card.
fn foot_meter(p: &Painter, r: Rect, f: f32) {
    let (dx, dy) = if kit::skin() { (0.0, 0.0) } else { (10.0, 5.0) };
    meter(p, Rect::from_min_max(pos2(r.min.x + dx, r.max.y - 3.0 - dy), pos2(r.max.x - dx, r.max.y - dy)), f);
}

/// White frame of the chosen or pressed card.
fn chosen(p: &Painter, r: Rect) {
    let cr = if kit::skin() { CornerRadius::ZERO } else { ALL };
    p.rect_stroke(r, cr, Stroke::new(2.0_f32, Color32::WHITE), egui::StrokeKind::Inside);
}

/// Fill of the selected chip or main button and the colour of its text.
fn accent(p: &Painter, r: Rect, gta: Color32) -> Color32 {
    if kit::skin() {
        p.rect_filled(r, 0.0, gta);
        INK
    } else {
        kit::grad(p, r, SMALL, &[Grad::Linear(100.0, kit::PRI)]);
        Color32::WHITE
    }
}

fn ring(p: &Painter, c: Pos2, r: f32, w: f32, f: f32) {
    let arc = |a: f32, col: Color32| {
        let n = (96.0 * a).ceil().max(2.0) as usize;
        let pts = (0..=n)
            .map(|i| {
                let t = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * a * i as f32 / n as f32;
                c + vec2(t.cos(), t.sin()) * r
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(w, col)));
    };
    arc(1.0, white(0.15));
    if f > 0.0 {
        arc(f.clamp(0.004, 1.0), PINK);
    }
}

fn num(n: usize) -> String {
    if n < 1000 { n.to_string() } else { format!("{}.{:03}", n / 1000, n % 1000) }
}

fn frac(a: usize, b: usize) -> f32 {
    if b == 0 { 0.0 } else { a as f32 / b as f32 }
}

fn button(ui: &mut Ui, p: &Painter, r: Rect, clip: Rect, dragged: bool, label: &str, main: bool) -> bool {
    let (hit, down) = tap(ui, r, clip, dragged);
    let mut ink = Color32::WHITE;
    if main && !down {
        ink = accent(p, r, PINK);
    } else {
        kit::fill(p, r, SMALL, if down { Color32::WHITE } else { white(0.13) });
    }
    if down {
        ink = INK;
    }
    let t = T(F::G700, 16.0, 0.3);
    let t = T(t.0, t.1 * ((r.width() - 12.0) / t.width(p, label)).min(1.0), t.2);
    kit::txc(p, r, label, t, ink);
    hit
}

/// Rows of text that shrink a little before being cut.
fn fit_row(p: &Painter, x: f32, cy: f32, s: &str, t: T, room: f32, min: f32, col: Color32) {
    // The space between letters does not shrink with the size, so one step may fall short
    let mut t = t;
    for _ in 0..4 {
        let w = t.width(p, s).max(1.0);
        if w <= room || t.1 <= min {
            break;
        }
        t = T(t.0, (t.1 * (room / w) * 0.995).max(min), t.2);
    }
    kit::txl(p, x, cy, &t.fit(p, s, room + 0.5), t, col);
}

/// Title of a tile: when one line would need letters that are too small, it goes in two.
fn fit_title(p: &Painter, x: f32, cy: f32, s: &str, room: f32) {
    let t = T(F::G700, 18.0, 0.3);
    let small = T(t.0, 12.0, t.2);
    if small.width(p, s) <= room || !s.contains(' ') {
        return fit_row(p, x, cy, s, t, room, 10.5, Color32::WHITE);
    }
    // The cut that leaves both halves most alike
    let widest = |i: usize| small.width(p, &s[..i]).max(small.width(p, &s[i + 1..]));
    let cut = s.match_indices(' ').map(|(i, _)| i).min_by(|&a, &b| widest(a).total_cmp(&widest(b))).unwrap_or(0);
    let k = (room / widest(cut).max(1.0) * 0.98).min(1.0);
    let t = T(t.0, (12.0 * k).max(10.0), t.2);
    fit_row(p, x, cy - 6.5, &s[..cut], t, room, 9.5, Color32::WHITE);
    fit_row(p, x, cy + 5.0, &s[cut + 1..], t, room, 9.5, Color32::WHITE);
}

fn pick<'a>(lang: Lang, es: &'a str, en: &'a str) -> &'a str {
    if lang.is_en() { en } else { es }
}

fn trackable(pois: &PoiDatabase, cat: &str) -> bool {
    pois.cat_index.get(cat).is_some_and(|&c| pois.categories[c].trackable)
}

/// (found, total) of a group, counting only what can be marked.
fn group_progress(pois: &PoiDatabase, f: &FilterState, gid: &str) -> (usize, usize) {
    f.rows
        .iter()
        .filter(|r| r.group == gid && trackable(pois, &r.cat))
        .fold((0, 0), |a, r| (a.0 + r.found, a.1 + r.count))
}

fn total_progress(pois: &PoiDatabase, f: &FilterState) -> (usize, usize) {
    LM_GROUPS.iter().fold((0, 0), |a, g| {
        let (x, y) = group_progress(pois, f, g.id);
        (a.0 + x, a.1 + y)
    })
}

/// Title that separates the rows inside a group.
fn section(key: &str, lang: Lang) -> &'static str {
    match key.split("::").next().unwrap_or(key) {
        "saltos" | "vuelo" | "saltos_base" | "puentes" => tr(lang, "ACROBACIAS", "STUNTS"),
        "pesca_caza" => tr(lang, "PESCA Y CAZA", "FISHING & HUNTING"),
        "carreras" | "drones" => tr(lang, "CARRERAS", "RACES"),
        "tiro" => tr(lang, "TIRO", "SHOOTING"),
        "aros" | "golf" | "billar" | "meditacion" => tr(lang, "DEPORTE Y RELAX", "SPORTS & RELAX"),
        "waink" => "WAiNK",
        "hospitales" | "bomberos" | "policia" => tr(lang, "SERVICIOS", "SERVICES"),
        "aeropuertos" | "helipuertos" | "trenes" | "colectivo" | "ferry" => tr(lang, "TRANSPORTE", "TRANSPORT"),
        "chalecos" | "paracaidas" => tr(lang, "PARA AGARRAR", "PICKUPS"),
        "gimnasios" | "arcades" | "clubes" => tr(lang, "OCIO", "LEISURE"),
        "submarino" => tr(lang, "SUBMARINO", "UNDERWATER"),
        "secretos" | "lugares" | "zonas_poi" => tr(lang, "PUNTOS DE INTERÉS", "POINTS OF INTEREST"),
        "pistas" if key.ends_with("acertijos") || key.ends_with("alijos") => tr(lang, "PUNTOS DE INTERÉS", "POINTS OF INTEREST"),
        "cartas" | "doblones" | "listas" | "libros" | "revistas" | "estilo" | "relojes" | "botellas" | "wyman" | "flamencos" | "ahol" | "pistas" => {
            tr(lang, "COLECCIONABLES", "COLLECTIBLES")
        }
        "atms" | "bancos" | "empeno" | "peristas" => tr(lang, "ROBOS", "ROBBERIES"),
        "cajas_fuertes" => tr(lang, "CAJAS FUERTES", "SAFES"),
        "scoop_contenedor" | "scoop_cajon" | "guaridas" | "laboratorios" | "pedidos" => tr(lang, "BOTINES", "LOOT"),
        "veh_raros" => tr(lang, "COLECCIÓN", "COLLECTION"),
        "aparicion" => tr(lang, "DÓNDE APARECEN", "WHERE THEY SPAWN"),
        "talleres" | "concesionarios" | "alquiler" | "estacionamientos" => tr(lang, "TALLERES Y SERVICIOS", "SHOPS & SERVICES"),
        "combustible" => tr(lang, "COMBUSTIBLE", "FUEL"),
        "botes" => tr(lang, "MUELLES Y DEPÓSITOS", "DOCKS & IMPOUNDS"),
        _ => "",
    }
}

// ---------------------------------------------------------------- top band

const BAND_MAP: Color32 = Color32::from_rgb(32, 35, 49);

pub fn band_height(screen: egui::Vec2) -> f32 {
    if super::is_tablet(screen) {
        44.0
    } else if screen.x >= screen.y {
        46.0
    } else {
        88.0
    }
}

/// Counties, Map, Brief and Progress, evenly spread between `x0` and `x1`.
#[allow(clippy::too_many_arguments)]
pub fn tab_row(ui: &mut Ui, p: &Painter, s: &mut MobileUiState, x0: f32, x1: f32, cy: f32, landscape: bool, actions: &mut UiActions) {
    let gta = kit::skin();
    let names = GtaTab::ALL.map(|g| g.name(s.lang));
    let sum = |t: T| names.iter().map(|n| t.width(p, n)).sum::<f32>();
    let room = x1 - x0;
    let t = if gta { T(F::G700, 20.0, 0.3) } else { T(F::M800, 13.5, 0.3) };
    let least = if gta { 48.0 } else { 36.0 };
    let t = T(t.0, t.1 * ((room - least) / sum(t)).clamp(0.55, 1.0), t.2);
    // Equal space around every name; in landscape they do not spread too far
    let gap = ((room - sum(t)) / 4.0).clamp(8.0, if landscape { 44.0 } else { 60.0 });
    let mut x = x0 + (room - sum(t) - gap * 4.0) * 0.5;
    for (g, n) in GtaTab::ALL.into_iter().zip(names) {
        let w = t.width(p, n) + gap;
        let r = Rect::from_min_size(pos2(x, cy - 20.0), vec2(w, 40.0));
        x += w;
        if tap(ui, r, r, false).0 {
            s.gta.go(g);
            s.drawer_open &= g == GtaTab::Map;
            s.active_modal = ActiveModal::None;
            s.selected_poi = None;
            s.location_info = None;
            actions.close_sheet = true;
        }
        let on = s.gta.tab == g;
        let col = match (gta, on) {
            (true, true) => PINK,
            (true, false) => rgba(236, 234, 242, 0.88),
            (false, true) => Color32::WHITE,
            (false, false) => rgba(230, 232, 248, 0.68),
        };
        kit::txc(p, r, n, t, col);
        if on {
            let pad = (gap * 0.5 - 6.0).max(1.0);
            let u = Rect::from_min_max(pos2(r.min.x + pad, cy + 14.0), pos2(r.max.x - pad, cy + 16.0));
            if gta {
                let no = Color32::TRANSPARENT;
                hgrad(p, u, &[(0.0, no), (0.4, PINK), (0.6, PINK), (1.0, no)]);
            } else {
                kit::grad(p, u, 1, &[Grad::Linear(90.0, kit::PINK_VIOLET)]);
            }
        }
    }
}

/// Top band of both styles: clock and magnifier, with the tabs below (or between, in landscape).
/// `row_l` is where the row starts in landscape. Returns the search box (or its button).
#[allow(clippy::too_many_arguments)]
pub fn band(
    ctx: &egui::Context,
    s: &mut MobileUiState,
    i18n: &I18n,
    safe: Rect,
    row_l: f32,
    row_r: f32,
    (hh, mm): (u32, u32),
    actions: &mut UiActions,
) -> Rect {
    let screen = ctx.screen_rect();
    let tablet = super::is_tablet(screen.size());
    // One row: always on tablets
    let landscape = safe.width() >= safe.height() || tablet;
    let page = s.gta.page_open();
    let h = band_height(screen.size());
    let cy = safe.min.y + if tablet { 22.0 } else if landscape { 23.0 } else { 24.0 };
    let search_open = s.search_active || !s.search_query.is_empty();
    egui::Area::new(egui::Id::new("gta_band"))
        .fixed_pos(pos2(0.0, 0.0))
        .order(egui::Order::Middle)
        .constrain(false)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            let bg = Rect::from_min_max(pos2(0.0, 0.0), pos2(screen.max.x, safe.min.y + h));
            let gta = kit::skin();
            if !gta {
                p.rect_filled(bg, 0.0, rgba(13, 11, 28, 0.96));
                p.line_segment([bg.left_bottom(), bg.right_bottom()], Stroke::new(1.0_f32, white(0.08)));
            } else if page {
                let c = |r, g, b| Color32::from_rgb(r, g, b);
                hgrad(&p, bg, &[(0.0, c(46, 35, 56)), (0.5, c(55, 38, 62)), (1.0, c(63, 41, 66))]);
            } else {
                p.rect_filled(bg, 0.0, BAND_MAP);
            }

            let left = if landscape { row_l + 12.0 } else { safe.min.x + 8.0 };
            let right = if landscape { row_r - 12.0 } else { safe.max.x - 8.0 };
            let cell = |x: f32| Rect::from_center_size(pos2(x + 19.0, cy), vec2(38.0, 38.0));

            // Left: the clock (the filters open with the edge arrow); on a page, the back arrow first
            let mut x_l = left + 4.0;
            if page {
                // Only the icon, without a box, like the magnifier
                let r = cell(left);
                let (hit, down) = tap(ui, kit::touch_rect(r), screen, false);
                chevron(&p, r.center() - vec2(1.0, 0.0), 8.5, 2.0, 2.4, if down { PINK } else { Color32::WHITE });
                if hit {
                    s.gta.back();
                }
                x_l = left + 44.0;
            }

            // Search: only the magnifier
            let find = cell(right - 38.0);
            // Clock: big and thin; the icon appears when day or night is forced
            let time = format!("{hh:02}:{mm:02}");
            let ct = T(F::V300, 20.0, 0.2);
            let tw = ct.width(&p, &time);
            let forced = match s.tod_mode {
                TodMode::Auto => None,
                TodMode::Day => Some("sun"),
                TodMode::Night => Some("ic_moon"),
            };
            let cw = tw + if forced.is_some() { 20.0 } else { 0.0 };
            let clock = Rect::from_min_size(pos2(x_l, cy - 17.0), vec2(cw, 34.0));
            if s.pc_synced {
                p.circle_filled(pos2(clock.max.x + 8.0, cy), 3.0, Color32::from_rgb(73, 209, 160));
            }
            kit::txl(&p, clock.min.x, cy, &time, ct, TEXT);
            if let Some(ic) = forced {
                kit::svg(&p, ic, Rect::from_center_size(pos2(clock.max.x - 7.0, cy), vec2(14.0, 14.0)), PINK);
            }
            if tap(ui, clock.expand2(vec2(6.0, 4.0)), screen, false).0 {
                actions.cycle_tod = true;
            }

            // The four tabs
            let (tx0, tx1, ty) = if landscape {
                // In the exact middle of the screen
                let (a, b) = (clock.max.x + 18.0, find.min.x - 10.0);
                let c = screen.center().x;
                let half = (c - a).min(b - c);
                (c - half, c + half, cy)
            } else {
                (safe.min.x + 8.0, safe.max.x - 8.0, safe.min.y + 66.0)
            };
            tab_row(ui, &p, s, tx0, tx1, ty, landscape, actions);

            // The magnifier opens the search, and tapping it again closes it
            let glass = Rect::from_center_size(find.center(), vec2(22.0, 22.0));
            let (hit, down) = tap(ui, find.expand(5.0), screen, false);
            if !search_open {
                kit::svg(&p, "search", glass, if down { PINK } else { Color32::WHITE });
                actions.focus_search |= hit;
                return find;
            }
            if hit {
                actions.clear_search = true;
                actions.hide_keyboard = true;
            }
            let x0 = if landscape { (find.max.x - 340.0).max(clock.max.x + 10.0) } else { clock.max.x + 10.0 };
            let r = Rect::from_min_max(pos2(x0, find.min.y), pos2(find.min.x - 2.0, find.max.y));
            // Covers the clock, and in landscape the tabs, behind it
            p.rect_filled(Rect::from_min_max(r.min, find.max), 0.0, if gta { BAND_MAP } else { Color32::from_rgb(13, 11, 28) });
            kit::svg(&p, "search", glass, PINK);
            kit::fill(&p, r, 4, if gta { Color32::from_rgb(24, 24, 36) } else { Color32::from_rgb(13, 11, 28) });
            s.search_box(ui, &p, r, i18n, actions);
            r
        })
        .inner
}

// ---------------------------------------------------------------- filter panel

/// Content of the filter panel: icon column on the left and the list of the chosen group.
#[allow(clippy::too_many_arguments)]
pub fn side_panel(
    ui: &mut Ui,
    p: &Painter,
    s: &mut MobileUiState,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    atlas: &IconAtlas,
    atlas_tex: Option<TextureId>,
    assets: &AssetStore,
    i18n: &I18n,
    r: Rect,
    now_s: f64,
    free: bool,
    actions: &mut UiActions,
) {
    if super::is_tablet(ui.ctx().screen_rect().size()) {
        tablet_panel(ui, p, s, pois, filters, atlas, atlas_tex, assets, i18n, r, now_s, free, actions);
        return;
    }
    let mut g = std::mem::take(&mut s.gta);
    let lang = s.lang;

    // ---- icon column
    let col = Rect::from_min_size(r.min, vec2(COL_W, r.height()));
    p.rect_filled(col, 0.0, rgba(0, 0, 0, 0.22));
    let n = LM_GROUPS.len() + 1;
    let pitch = ((col.height() - 12.0) / n as f32).clamp(44.0, 56.0);
    let (off, drag) = g.column.run(ui, "col", col, pitch * n as f32 + 12.0, false, now_s, free);
    let q = p.with_clip_rect(col);
    for i in 0..n {
        let sr = Rect::from_min_size(pos2(col.min.x, col.min.y + 6.0 - off + i as f32 * pitch), vec2(COL_W, pitch));
        let b = Rect::from_center_size(sr.center() + vec2(1.0, 0.0), vec2(38.0, 38.0));
        let sel = g.group == i;
        let (hit, down) = tap(ui, sr, col, drag);
        if sel && !kit::skin() {
            accent(&q, b, PINK);
        } else if sel {
            let stops = [(0.0, (252, 252, 255, 1.0)), (0.52, (248, 248, 252, 1.0)), (1.0, (74, 76, 92, 1.0))];
            kit::grad(&q, b, 0, &[Grad::Linear(112.0, &stops)]);
            q.rect_stroke(b, 0.0, Stroke::new(1.4_f32, Color32::WHITE), egui::StrokeKind::Inside);
        } else if down {
            kit::fill(&q, b, SMALL, white(0.18));
        }
        let ink = if sel && kit::skin() { Color32::from_rgb(18, 18, 24) } else { white(0.94) };
        let ir = Rect::from_center_size(b.center(), vec2(22.0, 22.0));
        if i == 0 {
            kit::svg(&q, "filters", ir, ink);
        } else {
            let grp = &LM_GROUPS[i - 1];
            kit::white_icon_asset(&q, assets, grp.icon, ir, ink);
            if filters.rows.iter().enumerate().any(|(k, row)| row.group == grp.id && row.count > 0 && filters.is_row_on(k)) {
                q.rect_filled(Rect::from_min_size(pos2(sr.min.x + 2.0, b.min.y), vec2(3.0, b.height())), 0.0, VIOLET);
            }
        }
        if hit {
            g.group = i;
            g.open_sf = None;
        }
    }

    // ---- title
    let body = Rect::from_min_max(pos2(col.max.x + 10.0, r.min.y), pos2(r.max.x - 6.0, r.max.y));
    let title = match g.group {
        0 => "LEONIDA".to_owned(),
        i => tr(lang, LM_GROUPS[i - 1].name_es, LM_GROUPS[i - 1].name_en).to_uppercase(),
    };
    let close = Rect::from_center_size(pos2(body.max.x - 14.0, r.min.y + 26.0), vec2(30.0, 30.0));
    fit_row(p, body.min.x + 2.0, r.min.y + 26.0, &title, T(F::G700, 32.0, 0.3), close.min.x - body.min.x - 8.0, 18.0, Color32::WHITE);
    chevron(p, close.center(), 8.0, 2.0, 2.2, white(0.7));
    if tap(ui, close.expand(7.0), r, false).0 {
        actions.close_drawer = true;
    }

    // PC and style buttons under the title. Landscape is short, so there only in the first page
    let mut top = r.min.y + 50.0;
    s.gta = g;
    if r.height() > 500.0 || s.gta.group == 0 {
        let w = body.width() - 4.0;
        let b = Rect::from_min_size(pos2(body.min.x, top), vec2((w * 0.63).floor(), 34.0));
        let c = Rect::from_min_max(pos2(b.max.x + 6.0, top), pos2(body.min.x + w, b.max.y));
        drawer::pc_button(ui, p, b, tr(lang, "Sincronizar con PC", "Sync with PC"), r, !free, actions);
        drawer::style_button(ui, p, c, if kit::skin() { tr(lang, "Clásico", "Classic") } else { "GTA" }, r, !free, actions);
        top += 44.0;
    }
    let mut g = std::mem::take(&mut s.gta);
    let list = Rect::from_min_max(pos2(body.min.x, top), body.max);
    if g.group == 0 {
        general_list(ui, p, &mut g, s, pois, filters, i18n, list, now_s, free, actions);
    } else {
        group_list(ui, p, &mut g, pois, filters, atlas, atlas_tex, lang, i18n, list, now_s, free, actions);
    }
    s.gta = g;
}

// ---------------------------------------------------------------- tablets: icon bar and panel of the PC app

/// Left edge and width of the icon bar
pub const DOCK_X: f32 = 16.0;
pub const DOCK_W: f32 = 58.0;
/// Groups, with the general page first
const GROUPS: usize = LM_GROUPS.len() + 1;

fn dock_tools_n(player: bool) -> usize {
    if player { 6 } else { 5 }
}

/// Icons of the bar: groups, fold arrow, tools and the arrow that hides it.
fn dock_len(tools: bool, player: bool) -> usize {
    GROUPS + 2 + if tools { dock_tools_n(player) } else { 0 }
}

/// Frame of the floating bar and height of each icon.
fn dock_rect(safe: Rect, band: f32, tools: bool, player: bool) -> (Rect, f32) {
    let top = safe.min.y + band + 14.0;
    let n = dock_len(tools, player) as f32;
    let room = safe.max.y - 14.0 - top;
    let pitch = ((room - 12.0) / n).clamp(38.0, 46.0);
    (Rect::from_min_size(pos2(safe.min.x + DOCK_X, top), vec2(DOCK_W, (n * pitch + 12.0).min(room))), pitch)
}

#[cfg(test)]
pub fn dock_slot(safe: Rect, band: f32, tools: bool, player: bool, i: usize) -> Rect {
    let (r, pitch) = dock_rect(safe, band, tools, player);
    Rect::from_min_size(r.min + vec2(0.0, 6.0 + i as f32 * pitch), vec2(DOCK_W, pitch))
}

/// The floating bar over the map; `a` is its opacity while the panel opens.
#[allow(clippy::too_many_arguments)]
pub fn dock(
    ctx: &egui::Context,
    s: &mut MobileUiState,
    filters: &FilterState,
    assets: &AssetStore,
    safe: Rect,
    band: f32,
    a: f32,
    now_s: f64,
    free: bool,
    actions: &mut UiActions,
) {
    let (r, pitch) = dock_rect(safe, band, s.gta.dock_tools, s.pc.player_on());
    s.hit_rects.dock = Some(r);
    egui::Area::new(egui::Id::new("tablet_dock")).fixed_pos(r.min).order(egui::Order::Middle).constrain(false).show(ctx, |ui| {
        ui.multiply_opacity(a);
        let p = ui.painter().clone();
        kit::shadow(&p, r, if kit::skin() { 0 } else { 12 }, 6, 20, rgba(0, 0, 0, 0.40));
        if kit::skin() {
            p.rect_filled(r, 0.0, rgba(32, 32, 44, 0.95));
        } else {
            kit::fill(&p, r, ALL, rgba(13, 11, 28, 0.95));
            kit::border(&p, r, ALL, white(0.12));
        }
        icon_column(ui, &p, s, filters, assets, r, pitch, true, now_s, free, actions);
    });
}

/// Icons of the bar, floating or inside the open panel.
#[allow(clippy::too_many_arguments)]
fn icon_column(
    ui: &mut Ui,
    p: &Painter,
    s: &mut MobileUiState,
    filters: &FilterState,
    assets: &AssetStore,
    col: Rect,
    pitch: f32,
    floating: bool,
    now_s: f64,
    free: bool,
    actions: &mut UiActions,
) {
    let player = s.pc.player_on();
    let open = s.gta.dock_tools;
    let mut n = dock_len(open, player);
    if !floating {
        // The panel has its own arrow to close
        n -= 1;
    }
    let (off, drag) = s.gta.column.run(ui, "dock", col, pitch * n as f32 + 12.0, false, now_s, free);
    let q = p.with_clip_rect(col.intersect(p.clip_rect()));
    let tools = [
        if s.is_3d { "2D" } else { "3D" },
        "ic_crosshair",
        "ic_target",
        "ic_gear",
        "?",
        "follow",
    ];
    let line = |i: usize| {
        let y = (col.min.y + 6.0 - off + i as f32 * pitch).round();
        q.rect_filled(Rect::from_min_size(pos2(col.min.x + 11.0, y - 0.5), vec2(col.width() - 22.0, 1.0)), 0.0, white(0.20));
    };
    for i in 0..n {
        let sr = Rect::from_min_size(pos2(col.min.x, col.min.y + 6.0 - off + i as f32 * pitch), vec2(col.width(), pitch));
        if sr.max.y < col.min.y || sr.min.y > col.max.y {
            continue;
        }
        let side = (pitch - 3.0).min(42.0);
        let b = Rect::from_center_size(sr.center(), vec2(side, side));
        let ir = Rect::from_center_size(b.center(), vec2(22.0, 22.0));
        let sel = i < GROUPS && s.gta.group == i;
        let (hit, down) = tap(ui, sr, col, drag);
        if sel && !kit::skin() {
            accent(&q, b, PINK);
        } else if sel {
            let stops = [(0.0, (252, 252, 255, 1.0)), (0.52, (248, 248, 252, 1.0)), (1.0, (74, 76, 92, 1.0))];
            kit::grad(&q, b, 0, &[Grad::Linear(112.0, &stops)]);
            q.rect_stroke(b, 0.0, Stroke::new(1.4_f32, Color32::WHITE), egui::StrokeKind::Inside);
        } else if down {
            kit::fill(&q, b, SMALL, white(0.18));
        }
        let ink = if sel && kit::skin() { Color32::from_rgb(18, 18, 24) } else { white(0.94) };
        let mark = |on: bool| {
            if on {
                q.rect_filled(Rect::from_min_size(pos2(sr.min.x + 1.0, b.min.y), vec2(4.0, b.height())), 0.0, VIOLET);
            }
        };
        if i < GROUPS {
            if i == 0 {
                kit::svg(&q, "filters", ir, ink);
            } else {
                let grp = &LM_GROUPS[i - 1];
                kit::white_icon_asset(&q, assets, grp.icon, ir, ink);
                mark(filters.rows.iter().enumerate().any(|(k, row)| row.group == grp.id && row.count > 0 && filters.is_row_on(k)));
            }
            if hit {
                // Like on the PC: the same icon again closes the panel
                s.drawer_open = floating || !sel;
                s.gta.group = i;
                s.gta.open_sf = None;
            }
        } else if i == GROUPS {
            line(i);
            chevron(&q, b.center(), 10.0, if open { -1.0 } else { 1.0 }, 2.2, ink);
            if hit {
                s.gta.dock_tools = !open;
                actions.dock_changed = true;
            }
        } else if floating && i + 1 == n {
            line(i);
            chevron(&q, b.center(), 9.0, 2.0, 2.2, white(0.75));
            if hit {
                s.gta.dock_hidden = true;
                actions.dock_changed = true;
            }
        } else {
            let k = i - GROUPS - 1;
            match tools[k] {
                t if t.len() <= 2 => {
                    kit::txc(&q, b, t, T(F::M900, 15.0, 0.0), ink);
                }
                ic => kit::svg(&q, ic, Rect::from_center_size(b.center(), vec2(20.0, 20.0)), ink),
            }
            mark(k == 5 && s.pc.follow);
            if hit {
                match k {
                    0 => actions.toggle_2d_3d = true,
                    1 => actions.center_map = true,
                    2 => actions.go_nearest_unfound = true,
                    3 => {
                        s.active_modal = ActiveModal::Settings(0);
                        s.settings_pill_pos = 0.0;
                        s.modal_scroll.scroll_to(0.0);
                    }
                    4 => {
                        s.active_modal = ActiveModal::Help(1);
                        s.help_pill_pos = 1.0;
                        s.modal_scroll.scroll_to(0.0);
                    }
                    _ => actions.toggle_follow = true,
                }
            }
        }
    }
    // Short screens: shows that there are more icons below
    s.gta.column.sc.paint_scrollbar(ui, col.shrink2(vec2(0.0, 8.0)), false);
}

/// The filter panel as on the PC: title and buttons on one line, icons and list below.
#[allow(clippy::too_many_arguments)]
fn tablet_panel(
    ui: &mut Ui,
    p: &Painter,
    s: &mut MobileUiState,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    atlas: &IconAtlas,
    atlas_tex: Option<TextureId>,
    assets: &AssetStore,
    i18n: &I18n,
    r: Rect,
    now_s: f64,
    free: bool,
    actions: &mut UiActions,
) {
    let lang = s.lang;
    let cy = r.min.y + 40.0;
    let top = r.min.y + 74.0;
    let left = r.min.x + DOCK_X;
    let right = r.max.x - 8.0;
    p.rect_filled(Rect::from_min_max(r.min, pos2(left + DOCK_W + 3.0, r.max.y)), 0.0, rgba(0, 0, 0, 0.22));

    // ---- title, and in the first page the PC and style buttons beside it
    let close = Rect::from_center_size(pos2(right - 12.0, cy), vec2(30.0, 30.0));
    let mut edge = close.min.x - 4.0;
    if s.gta.group == 0 {
        let c = Rect::from_min_size(pos2(edge - 80.0, cy - 15.0), vec2(80.0, 30.0));
        let b = Rect::from_min_size(pos2(c.min.x - 66.0, cy - 15.0), vec2(60.0, 30.0));
        drawer::pc_button(ui, p, b, "PC", r, !free, actions);
        drawer::style_button(ui, p, c, if kit::skin() { tr(lang, "Clásico", "Classic") } else { "GTA" }, r, !free, actions);
        edge = b.min.x;
    }
    let title = match s.gta.group {
        0 => "LEONIDA".to_owned(),
        i => tr(lang, LM_GROUPS[i - 1].name_es, LM_GROUPS[i - 1].name_en).to_uppercase(),
    };
    fit_row(p, left + 9.0, cy, &title, T(F::G700, 36.0, 0.3), edge - left - 19.0, 18.0, Color32::WHITE);
    chevron(p, close.center(), 8.0, 2.0, 2.2, white(0.7));
    if tap(ui, close.expand(7.0), r, false).0 {
        actions.close_drawer = true;
    }

    // ---- icons, and the list of the chosen group
    let n = dock_len(s.gta.dock_tools, s.pc.player_on()) - 1;
    let col = Rect::from_min_max(pos2(left, top), pos2(left + DOCK_W, r.max.y - 6.0));
    let pitch = ((col.height() - 12.0) / n as f32).clamp(38.0, 46.0);
    icon_column(ui, p, s, filters, assets, col, pitch, false, now_s, free, actions);
    let list = Rect::from_min_max(pos2(col.max.x + 10.0, top + 4.0), pos2(right, r.max.y));
    let mut g = std::mem::take(&mut s.gta);
    if g.group == 0 {
        general_list(ui, p, &mut g, s, pois, filters, i18n, list, now_s, free, actions);
    } else {
        group_list(ui, p, &mut g, pois, filters, atlas, atlas_tex, lang, i18n, list, now_s, free, actions);
    }
    s.gta = g;
}

#[allow(clippy::too_many_arguments)]
fn general_list(
    ui: &mut Ui,
    p: &Painter,
    g: &mut GtaState,
    s: &mut MobileUiState,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    i18n: &I18n,
    list: Rect,
    now_s: f64,
    free: bool,
    actions: &mut UiActions,
) {
    let lang = s.lang;
    let (f, t) = total_progress(pois, filters);
    let any = filters.any_on();
    let gta = kit::skin();
    let rows: [(&str, &str, Option<bool>, bool); 6] = [
        ("g_near", tr(lang, "Más cercano sin encontrar", "Nearest not found"), None, true),
        ("g_found", i18n.ui(lang, "fd_hide_found"), Some(s.hide_found), false),
        (if any { "g_eye_off" } else { "g_eye" }, if any { tr(lang, "Ocultar todo", "Hide all") } else { tr(lang, "Mostrar todo", "Show all") }, None, false),
        ("g_import", tr(lang, "Importar progreso", "Import progress"), None, false),
        ("g_export", tr(lang, "Exportar progreso", "Export progress"), None, false),
        ("g_reset", tr(lang, "Reiniciar progreso", "Reset progress"), None, false),
    ];
    // Classic: "nearest" lives in the round buttons
    let shown = |i: &usize| gta || *i != 0;
    let order: Vec<usize> = (0..rows.len()).filter(shown).collect();
    let (head, rh) = (56.0, 46.0);
    let (off, drag) = g.side.run(ui, "general", list, head + order.len() as f32 * rh + 12.0, false, now_s, free);
    let q = p.with_clip_rect(list);
    let y0 = list.min.y - off;
    kit::txl(&q, list.min.x + 2.0, y0 + 13.0, tr(lang, "Progreso total", "Total progress"), T(F::V400, 15.0, 0.0), TEXT);
    let pct = format!("{} / {}  {:.1} %", num(f), num(t), frac(f, t) * 100.0);
    kit::txr(&q, list.max.x - 6.0, y0 + 13.0, &pct, T(F::V600, 12.5, 0.0), PINK);
    meter(&q, Rect::from_min_size(pos2(list.min.x + 2.0, y0 + 30.0), vec2(list.width() - 8.0, 5.0)), frac(f, t));
    line_fade(&q, list.min.x, list.max.x, y0 + 55.0);
    for (at, i) in order.into_iter().enumerate() {
        let (icon, label, sw, arrow) = rows[i];
        let r = Rect::from_min_size(pos2(list.min.x, y0 + 56.0 + at as f32 * rh), vec2(list.width(), rh - 1.0));
        let (hit, down) = tap(ui, r, list, drag);
        if down {
            pressed(&q, r);
        }
        let ink = TEXT;
        kit::svg(&q, icon, Rect::from_center_size(pos2(r.min.x + 14.0, r.center().y), vec2(20.0, 20.0)), ink);
        fit_row(&q, r.min.x + 34.0, r.center().y, label, T(F::V400, 16.0, 0.0), r.width() - 66.0, 12.0, ink);
        if let Some(on) = sw {
            let b = Rect::from_center_size(pos2(r.max.x - 18.0, r.center().y), vec2(18.0, 18.0));
            q.rect_stroke(b, 2.0, Stroke::new(1.6_f32, TEXT), egui::StrokeKind::Inside);
            if on {
                check(&q, b.center(), 1.1, PINK);
            }
        } else if arrow {
            chevron(&q, pos2(r.max.x - 18.0, r.center().y), 7.0, 0.0, 2.0, TEXT);
        }
        line_fade(&q, r.min.x, r.max.x, r.max.y);
        if !hit {
            continue;
        }
        match i {
            0 => actions.go_nearest_unfound = true,
            1 => {
                s.hide_found = !s.hide_found;
                actions.hide_found_changed = true;
            }
            2 => {
                filters.toggle_hide_all(pois);
                actions.filters_changed = true;
            }
            3 => actions.start_import_progress = true,
            4 => actions.export_progress = true,
            _ => s.active_modal = ActiveModal::ResetConfirm,
        }
    }
    g.side.sc.paint_scrollbar(ui, list.expand2(vec2(5.0, 0.0)), false);
}

#[allow(clippy::too_many_arguments)]
fn group_list(
    ui: &mut Ui,
    p: &Painter,
    g: &mut GtaState,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    atlas: &IconAtlas,
    atlas_tex: Option<TextureId>,
    lang: Lang,
    i18n: &I18n,
    list: Rect,
    now_s: f64,
    free: bool,
    actions: &mut UiActions,
) {
    let gid = LM_GROUPS[g.group - 1].id;
    let rows: Vec<usize> = filters.rows.iter().enumerate().filter(|(_, r)| r.group == gid && r.count > 0).map(|(k, _)| k).collect();
    let (rh, chip_h, sec_h, head) = (46.0, 32.0, 44.0, 40.0);
    let chip_t = T(F::V600, 12.5, 0.0);

    // Open subfilter tray, measured before scrolling
    let mut chips: Vec<(Option<String>, String, Rect)> = Vec::new();
    let mut tray_h = 0.0;
    let open_row = rows.iter().copied().find(|&k| filters.rows[k].sf.is_none() && Some(&filters.rows[k].cat) == g.open_sf.as_ref());
    if let Some(k) = open_row {
        let cat = &pois.categories[pois.cat_index[&filters.rows[k].cat]];
        let all = [(None, i18n.ui(lang, "fd_all").to_owned(), cat.count)];
        let subs = cat.subfilters.iter().map(|f| (Some(f.id.clone()), i18n.sf_label(lang, &f.id, &f.label).to_owned(), f.count));
        let (mut x, mut y, max) = (0.0_f32, 6.0_f32, list.width() - 6.0);
        for (id, l, n) in all.into_iter().chain(subs) {
            let text = chip_t.fit(p, &format!("{l}  {n}"), max - 18.0);
            let w = chip_t.width(p, &text).round() + 18.0;
            if x > 0.0 && x + w > max {
                x = 0.0;
                y += chip_h + 5.0;
            }
            chips.push((id, text, Rect::from_min_size(pos2(x, y), vec2(w, chip_h))));
            x += w + 5.0;
        }
        tray_h = y + chip_h + 8.0;
    }
    // Section titles only when the group has more than one
    let sec: Vec<&str> = rows.iter().map(|&k| section(&filters.rows[k].key, lang)).collect();
    let many = sec.windows(2).any(|w| w[0] != w[1]);
    let starts = |n: usize| many && !sec[n].is_empty() && (n == 0 || sec[n] != sec[n - 1]);
    let secs = (0..rows.len()).filter(|&n| starts(n)).count() as f32;

    let total = head + rows.len() as f32 * rh + secs * sec_h + tray_h + 14.0;
    let (off, drag) = g.side.run(ui, gid, list, total, false, now_s, free);
    let q = p.with_clip_rect(list);
    let mut y = list.min.y - off;

    let (f, t) = group_progress(pois, filters, gid);
    let shown = if t > 0 { format!("{} / {}", num(f), num(t)) } else { num(rows.iter().map(|&k| filters.rows[k].count).sum()) };
    kit::txl(&q, list.min.x + 2.0, y + 17.0, &shown, T(F::V600, 14.0, 0.0), PINK);
    let mut right = list.max.x - 4.0;
    for (label, on) in [(i18n.ui(lang, "fd_none"), false), (i18n.ui(lang, "fd_all"), true)] {
        let w = chip_t.width(&q, label).round() + 20.0;
        let r = Rect::from_min_size(pos2(right - w, y + 3.0), vec2(w, 28.0));
        right -= w + 5.0;
        let (hit, down) = tap(ui, r.expand2(vec2(2.0, 5.0)), list, drag);
        kit::fill(&q, r, SMALL, white(if down { 0.30 } else { 0.10 }));
        kit::txc(&q, r, label, chip_t, TEXT);
        if hit {
            for &k in &rows {
                filters.set_row(k, on);
            }
            actions.filters_changed = true;
        }
    }
    line_fade(&q, list.min.x, list.max.x, y + head - 1.0);
    y += head;

    for (n, k) in rows.into_iter().enumerate() {
        if starts(n) {
            kit::txl(&q, list.min.x + 1.0, y + sec_h * 0.56, sec[n], T(F::G700, 21.0, 0.3), Color32::WHITE);
            y += sec_h;
        }
        let on = filters.is_row_on(k);
        let row = &filters.rows[k];
        let cat = row.cat.clone();
        let r = Rect::from_min_size(pos2(list.min.x, y), vec2(list.width(), rh - 1.0));
        y += rh;
        if r.max.y > list.min.y && r.min.y < list.max.y {
            let subs = if row.sf.is_none() { pois.categories[pois.cat_index[&cat]].subfilters.len() } else { 0 };
            let tour = cat == "misterios" || cat == "portal";
            // The arrow is its own button: opens the subfilters or the tour
            let extra = (tour || subs > 1).then(|| Rect::from_min_size(pos2(r.max.x - 40.0, r.min.y), vec2(40.0, r.height())));
            let main_r = Rect::from_min_max(r.min, pos2(extra.map_or(r.max.x, |e| e.min.x), r.max.y));
            let (hit, down) = tap(ui, main_r, list, drag);
            let extra_hit = extra.is_some_and(|e| tap(ui, e, list, drag).0);
            if down {
                pressed(&q, r);
            }
            if on {
                q.rect_filled(Rect::from_min_size(r.min + vec2(-3.0, 6.0), vec2(3.0, r.height() - 12.0)), 0.0, VIOLET);
            }
            let ink = if on { Color32::WHITE } else { rgba(226, 226, 236, 0.60) };
            let pin = Rect::from_center_size(pos2(r.min.x + 19.0, r.center().y), vec2(28.0, 28.0));
            draw_pin_icon(&q, atlas, atlas_tex, &row.icon, row.shape, row.color_rgb, pin, if on { 1.0 } else { 0.48 });
            let cy = r.center().y;
            let count = if trackable(pois, &cat) { format!("{}/{}", row.found, row.count) } else { num(row.count) };
            let cnt = kit::txr(&q, main_r.max.x - 6.0, cy, &count, T(F::V400, 13.0, 0.0), white(if on { 0.75 } else { 0.45 }));
            let lx = r.min.x + 41.0;
            fit_row(&q, lx, cy, pick(lang, &row.label, &row.label_en), T(F::V400, 16.0, 0.0), cnt.min.x - 6.0 - lx, 12.5, ink);
            if let Some(e) = extra {
                chevron(&q, e.center(), 7.0, if open_row == Some(k) { 1.0 } else { 0.0 }, 2.0, ink);
            }
            line_fade(&q, r.min.x, r.max.x, r.max.y);
            if extra_hit {
                if cat == "portal" {
                    actions.start_portal_tour = true;
                } else if tour {
                    actions.start_mystery_tour = row.sf.clone();
                } else {
                    g.open_sf = if open_row == Some(k) { None } else { Some(cat.clone()) };
                }
            } else if hit {
                filters.set_row(k, !on);
                actions.filters_changed = true;
            }
        }
        if open_row == Some(k) {
            for (id, text, cr) in &chips {
                let c = cr.translate(vec2(list.min.x + 2.0, y));
                let (hit, down) = tap(ui, c, list, drag);
                let sel = filters.is_row_on(k)
                    && match id {
                        Some(v) => filters.sub_on(&cat, v),
                        None => !filters.active_subfilter.contains_key(&cat),
                    };
                let mut ink = TEXT;
                if sel {
                    ink = accent(&q, c, PINK);
                } else {
                    kit::fill(&q, c, SMALL, white(if down { 0.28 } else { 0.10 }));
                }
                kit::txc(&q, c, text, chip_t, ink);
                if hit {
                    filters.toggle_sub(&pois.categories[pois.cat_index[&cat]], id.as_deref());
                    actions.filters_changed = true;
                }
            }
            y += tray_h;
        }
    }
    g.side.sc.paint_scrollbar(ui, list.expand2(vec2(5.0, 0.0)), false);
}

// ---------------------------------------------------------------- pages

pub struct PageCx<'a> {
    pub lang: Lang,
    pub i18n: &'a I18n,
    pub pois: &'a PoiDatabase,
    pub filters: &'a mut FilterState,
    pub chains: &'a ChainIndex,
    pub found: &'a HashSet<String>,
    pub counties: &'a CountyData,
    pub photos: &'a mut MobilePhotoCache,
    pub atlas: &'a IconAtlas,
    pub atlas_tex: Option<TextureId>,
    pub notes: usize,
    pub markers: usize,
    pub now_s: f64,
    /// `false` while a card or window covers the page
    pub free: bool,
    pub landscape: bool,
    pub tablet: bool,
    /// Corners of the pictures being drawn
    pub round: CornerRadius,
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl PageCx<'_> {
    fn got(&self, i: usize) -> bool {
        self.found.contains(&self.pois.items[i].id)
    }

    /// Small picture filling the box. Returns whether it was drawn.
    fn cover(&mut self, p: &Painter, key: &str, r: Rect, tint: Color32) -> bool {
        let w = self.wake.clone();
        let Some((id, sz)) = self.photos.mini(key, move || w()) else { return false };
        fill_image(p, id, sz, r, 0.5, tint, self.round);
        true
    }

    fn pin(&self, p: &Painter, it: &PoiItem, r: Rect, a: f32) {
        if let Some(row) = self.filters.row_of(it) {
            let cat = self.pois.cat_index.get(&it.c).map(|&c| &self.pois.categories[c]);
            draw_pin_icon(p, self.atlas, self.atlas_tex, self.filters.icon_of(it, cat), row.shape, row.color_rgb, r, a);
        }
    }

    /// Picture of a place (the user's own first) or its icon on a dark box.
    fn place(&mut self, p: &Painter, i: usize, r: Rect, tint: Color32, big: bool) {
        let it = &self.pois.items[i];
        let mine = self.photos.has_user_photo(&it.id);
        let key = if mine { Some(format!("user:{}", it.id)) } else { it.img.clone() };
        kit::grad(p, r, self.round, &[Grad::Linear(155.0, &[(0.0, (72, 48, 88, 1.0)), (1.0, (38, 33, 54, 1.0))])]);
        let mut drawn = false;
        if let Some(k) = &key {
            drawn = self.cover(p, k, r, tint);
            if big {
                let w = self.wake.clone();
                let st = if mine { self.photos.get_or_request_user(&it.id, move || w()) } else { self.photos.get_or_request(k, move || w()) };
                if let PhotoStatus::Ready(t, sz) = st {
                    fill_image(p, t.id(), sz, r, 0.5, tint, self.round);
                    drawn = true;
                }
            }
        }
        if !drawn {
            let m = (r.height() * 0.42).clamp(22.0, 56.0);
            self.pin(p, it, Rect::from_center_size(r.center(), vec2(m, m)), 0.85);
        }
    }

    /// Margins of the pages.
    fn inner(&self, area: Rect) -> Rect {
        area.shrink2(vec2(if self.tablet { 28.0 } else if self.landscape { 18.0 } else { 12.0 }, 0.0))
    }
}

/// Draws the image cropped to fill `r`; `at` is the part of the leftover height that stays above.
fn fill_image(p: &Painter, id: TextureId, sz: [usize; 2], r: Rect, at: f32, tint: Color32, round: CornerRadius) {
    let round = if kit::skin() { CornerRadius::ZERO } else { round };
    let (iw, ih) = (sz[0].max(1) as f32, sz[1].max(1) as f32);
    let k = (r.width() / iw).max(r.height() / ih);
    let (u, v) = (r.width() / (iw * k), r.height() / (ih * k));
    kit::image_rect(p, r, round, id, Rect::from_min_size(pos2((1.0 - u) * 0.5, (1.0 - v) * at), vec2(u, v)), tint);
}

/// Violet background, with the colours measured at the corners of the game's menu.
fn page_bg(p: &Painter, r: Rect) {
    const C: [[(f32, f32, f32); 3]; 2] = [[(91., 59., 100.), (125., 71., 122.), (143., 79., 133.)], [(66., 42., 78.), (79., 49., 90.), (103., 63., 109.)]];
    if !kit::skin() {
        kit::grad(p, r, 0, &[Grad::Linear(165.0, &[(0.0, (24, 17, 48, 1.0)), (0.5, (15, 12, 32, 1.0)), (1.0, (12, 10, 26, 1.0))])]);
        return;
    }
    let mix = |a: (f32, f32, f32), b: (f32, f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t);
    let mut m = egui::Mesh::default();
    const N: u32 = 12;
    for y in 0..=N {
        for x in 0..=N {
            let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
            let row = |k: usize| if u < 0.5 { mix(C[k][0], C[k][1], u * 2.0) } else { mix(C[k][1], C[k][2], u * 2.0 - 1.0) };
            let c = mix(row(0), row(1), v);
            m.colored_vertex(r.min + r.size() * vec2(u, v), Color32::from_rgb(c.0 as u8, c.1 as u8, c.2 as u8));
            if x > 0 && y > 0 {
                let i = y * (N + 1) + x;
                m.add_triangle(i - N - 2, i - N - 1, i);
                m.add_triangle(i - N - 2, i, i - 1);
            }
        }
    }
    p.add(m);
}

/// Counties, Brief and Progress: they cover the map below the band.
pub fn page(ctx: &egui::Context, s: &mut MobileUiState, c: &mut PageCx, safe: Rect, actions: &mut UiActions) {
    let screen = ctx.screen_rect();
    let top = safe.min.y + s.topbar_h(screen.size());
    let full = Rect::from_min_max(pos2(screen.min.x, top), screen.max);
    s.hit_rects.page = Some(full);
    let mut g = std::mem::take(&mut s.gta);
    egui::Area::new(egui::Id::new("gta_page"))
        .fixed_pos(full.min)
        .order(egui::Order::Background)
        .constrain(false)
        .show(ctx, |ui| {
            let p = ui.painter().clone();
            page_bg(&p, full);
            let area = c.inner(Rect::from_min_max(pos2(safe.min.x, top), pos2(safe.max.x, screen.max.y)));
            let low = screen.max.y - safe.max.y;
            match g.tab {
                GtaTab::Counties => counties_page(ui, &p, &mut g, c, area, low, actions),
                GtaTab::Brief => brief_page(ui, &p, &mut g, c, area, low, actions),
                _ if g.prog_trophies => trophies::page(ui, &p, &mut g, c, area, low, actions),
                _ if g.prog_stats => stats_page(ui, &p, &mut g, c, area, low),
                _ => match g.prog_group {
                    Some(i) => grid_page(ui, &p, &mut g, c, i, area, low, actions),
                    None => tiles_page(ui, &p, &mut g, c, area, low),
                },
            }
        });
    s.gta = g;
}

/// Picture of a place in each county (all of them already ship with the app).
const COUNTY_IMG: [(&str, &str); 5] = [
    ("vicedale", "c194f51b16c0b6e2.jpg"),
    ("kelly", "860a0c404d91801d.jpg"),
    ("lummox", "7ef80f4e1f124566.jpg"),
    ("leonard", "8e254aaaa49767d5.jpg"),
    ("mariana", "5f74e238517d0540.jpg"),
];

/// Columns of about `least` that fit the page (tablets).
fn columns(area: Rect, least: f32) -> usize {
    ((area.width() / least) as usize).max(2)
}

/// Counties as on the PC: a tall card each, with its places below the picture.
fn counties_tablet(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, area: Rect, low: f32, of: &[u8], actions: &mut UiActions) {
    let n = c.counties.counties.len().max(1);
    let gap = 10.0;
    let cols = if area.width() / n as f32 >= 190.0 { n } else { 3 };
    let rows = n.div_ceil(cols);
    let w = ((area.width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let room = area.height() - low - 40.0 - gap * (rows as f32 - 1.0);
    let h = (room / rows as f32).min(760.0).floor();
    let y0 = (area.min.y + 20.0 + (room - h * rows as f32) * 0.5).round();
    g.county_sc.resize_with(n, Region::default);
    for ci in 0..n {
        let co = &c.counties.counties[ci];
        let r = Rect::from_min_size(pos2((area.min.x + (ci % cols) as f32 * (w + gap)).round(), y0 + (ci / cols) as f32 * (h + gap)), vec2(w, h));
        let (mut f, mut t) = (0, 0);
        for (it, &k) in c.pois.items.iter().zip(of) {
            if k as usize == ci && trackable(c.pois, &it.c) {
                t += 1;
                f += c.found.contains(&it.id) as usize;
            }
        }
        let photo = Rect::from_min_size(r.min, vec2(w, (h * 0.38).round()));
        kit::fill(p, r, ALL, if kit::skin() { rgba(20, 25, 38, 0.80) } else { rgba(40, 32, 70, 0.92) });
        let (hit, down) = tap(ui, photo, area, false);
        if let Some(img) = COUNTY_IMG.iter().find(|v| v.0 == co.id) {
            c.round = TOP;
            // The large picture replaces the small one when it arrives
            c.cover(p, img.1, photo, Color32::WHITE);
            let wake = c.wake.clone();
            if let PhotoStatus::Ready(t, sz) = c.photos.get_or_request(img.1, move || wake()) {
                fill_image(p, t.id(), sz, photo, 0.5, Color32::WHITE, TOP);
            }
        }
        let b = Rect::from_min_max(pos2(r.min.x, photo.max.y - 54.0), photo.max);
        kit::grad(p, b, 0, &[Grad::Linear(90.0, &[(0.0, (22, 27, 40, 0.94)), (0.34, (22, 27, 40, 0.94)), (1.0, (22, 27, 40, 0.62))])]);
        fit_row(p, r.min.x + 14.0, b.min.y + 18.0, &c.i18n.poi(c.lang, &co.short).to_uppercase(), T(F::G700, 25.0, 0.3), w - 24.0, 15.0, Color32::WHITE);
        kit::txl(p, r.min.x + 14.0, b.min.y + 38.0, &format!("{} / {}", num(f), num(t)), T(F::V600, 12.5, 0.0), PINK);
        meter(p, Rect::from_min_max(pos2(r.min.x, photo.max.y - 4.0), photo.max), frac(f, t));

        let list = Rect::from_min_max(pos2(r.min.x, photo.max.y + 2.0), pos2(r.max.x, r.max.y - 4.0));
        let rh = 38.0;
        let (off, drag) = g.county_sc[ci].run(ui, "lugares", list, co.places.len() as f32 * rh, false, c.now_s, c.free);
        let q = p.with_clip_rect(list);
        for (i, pl) in co.places.iter().enumerate() {
            let row = Rect::from_min_size(pos2(list.min.x + 4.0, list.min.y - off + i as f32 * rh), vec2(w - 8.0, rh - 1.0));
            if !row.intersects(list) {
                continue;
            }
            let (hit, down) = tap(ui, row, list, drag);
            if down {
                pressed(&q, row);
            }
            fit_row(&q, r.min.x + 14.0, row.center().y, c.i18n.poi(c.lang, &pl.name), T(F::V400, 14.0, 0.0), w - 28.0, 11.5, TEXT);
            line_fade(&q, row.min.x, row.max.x, row.max.y);
            if hit {
                actions.jump_county_place = Some((pl.x, pl.y, pl.d, co.id.clone()));
            }
        }
        g.county_sc[ci].sc.paint_scrollbar(ui, list, false);
        if down {
            chosen(p, r);
        }
        if hit {
            actions.select_county = Some(co.id.clone());
        }
    }
}

fn counties_page(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, area: Rect, low: f32, actions: &mut UiActions) {
    c.round = ALL;
    let of = g.county_of.take().unwrap_or_else(|| {
        c.pois.items.iter().map(|i| c.counties.index_at(i.x, i.y).map_or(255, |c| c as u8)).collect()
    });
    if c.tablet {
        counties_tablet(ui, p, g, c, area, low, &of, actions);
        g.county_of = Some(of);
        return;
    }
    let n = c.counties.counties.len().max(1);
    let gap = 8.0;
    let land = c.landscape;
    let (cols, card_h) = if land { (n, 128.0) } else { (1, ((area.height() - low - 12.0) / n as f32 - gap).clamp(104.0, 150.0)) };
    let w = ((area.width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let pcols = if land { 4 } else { 2 };
    let rh = 44.0;
    let open = g.county.filter(|&i| i < n);
    // Places of the open county: "whole county" first
    let open_h = open.map_or(0.0, |i| (c.counties.counties[i].places.len() + 1).div_ceil(pcols) as f32 * rh + 10.0);
    let total = 12.0 + n.div_ceil(cols) as f32 * (card_h + gap) + open_h + low + 8.0;
    let (off, drag) = g.main.run(ui, "condados", area, total, false, c.now_s, c.free);
    let q = p.with_clip_rect(area.expand2(vec2(4.0, 0.0)));
    let mut y = area.min.y + 12.0 - off;
    for ci in 0..n {
        let co = &c.counties.counties[ci];
        let x = area.min.x + (ci % cols) as f32 * (w + gap);
        let r = Rect::from_min_size(pos2(x.round(), y.round()), vec2(w, card_h));
        let (mut f, mut t) = (0, 0);
        for (it, &k) in c.pois.items.iter().zip(&of) {
            if k as usize == ci && trackable(c.pois, &it.c) {
                t += 1;
                f += c.found.contains(&it.id) as usize;
            }
        }
        let sel = open == Some(ci);
        let (hit, down) = tap(ui, r, area, drag);
        kit::fill(&q, r, ALL, rgba(44, 50, 72, 0.85));
        if let Some(img) = COUNTY_IMG.iter().find(|v| v.0 == co.id) {
            c.cover(&q, img.1, r, Color32::WHITE);
        }
        let bh = 50.0;
        let b = Rect::from_min_max(pos2(r.min.x, r.max.y - bh), r.max);
        kit::grad(&q, b, LOW, &[Grad::Linear(90.0, &[(0.0, (22, 27, 40, 0.94)), (0.34, (22, 27, 40, 0.94)), (1.0, (22, 27, 40, 0.62))])]);
        fit_row(&q, r.min.x + 12.0, b.min.y + 17.0, &c.i18n.poi(c.lang, &co.short).to_uppercase(), T(F::G700, 23.0, 0.3), w - 44.0, 15.0, Color32::WHITE);
        kit::txl(&q, r.min.x + 12.0, b.min.y + 35.0, &format!("{} / {}", num(f), num(t)), T(F::V600, 12.0, 0.0), PINK);
        chevron(&q, pos2(r.max.x - 18.0, b.center().y - 2.0), 7.0, if sel { -1.0 } else { 1.0 }, 2.0, Color32::WHITE);
        foot_meter(&q, r, frac(f, t));
        if sel || down {
            chosen(&q, r);
        }
        if hit {
            g.county = if sel { None } else { Some(ci) };
        }
        if (ci + 1) % cols == 0 || ci + 1 == n {
            y += card_h + gap;
            let first = ci + 1 - (ci % cols + 1);
            if let Some(oi) = open.filter(|&o| o >= first && o <= ci) {
                let co = &c.counties.counties[oi];
                let pw = area.width() / pcols as f32;
                for k in 0..=co.places.len() {
                    let r = Rect::from_min_size(
                        pos2(area.min.x + (k % pcols) as f32 * pw, y + (k / pcols) as f32 * rh),
                        vec2(pw - 6.0, rh - 4.0),
                    );
                    if r.max.y < area.min.y || r.min.y > area.max.y {
                        continue;
                    }
                    let (hit, down) = tap(ui, r, area, drag);
                    let all = k == 0;
                    let mut ink = TEXT;
                    if all && !down {
                        ink = accent(&q, r, PINK);
                    } else {
                        kit::fill(&q, r, SMALL, if down { white(0.30) } else { rgba(20, 25, 38, 0.62) });
                    }
                    let label = if all { c.i18n.ui(c.lang, "county_view_all") } else { c.i18n.poi(c.lang, &co.places[k - 1].name) };
                    let t = if all { T(F::V600, 13.5, 0.0) } else { T(F::V400, 14.0, 0.0) };
                    fit_row(&q, r.min.x + 11.0, r.center().y, label, t, r.width() - 20.0, 11.5, ink);
                    if hit && all {
                        actions.select_county = Some(co.id.clone());
                    } else if hit {
                        let pl = &co.places[k - 1];
                        actions.jump_county_place = Some((pl.x, pl.y, pl.d, co.id.clone()));
                    }
                }
                y += open_h;
            }
        }
    }
    g.main.sc.paint_scrollbar(ui, area.expand2(vec2(8.0, 0.0)), false);
    g.county_of = Some(of);
}

/// Picture of each big card: those of the game's Progress menu (they come squashed sideways: their
/// real shape is 2:3) and, for Mysteries, a night sign.
fn tile_image(p: &Painter, c: &mut PageCx, gid: &str, r: Rect) -> bool {
    let (img, natural) = match gid {
        "story" => ("a03ed4cc18740231.jpg", false),
        "activities" => ("d849462bf54211db.jpg", false),
        "mysteries" => ("7ef80f4e1f124566.jpg", true),
        "exploration" => ("18c0f60e28e0cfee.jpg", false),
        "opportunities" => ("ee500b63568f2389.jpg", false),
        "vehicles" => ("e6d0bb82025f66e8.jpg", false),
        "weapons" => ("9c9437c0b7fc643a.jpg", false),
        "customization" => ("c61d96a4f463c5ce.jpg", false),
        _ => ("62c08037bc75cc6c.jpg", false),
    };
    let w = c.wake.clone();
    let Some((id, sz)) = c.photos.mini(img, move || w()) else { return false };
    if natural {
        let u = (r.aspect_ratio() * sz[1] as f32 / sz[0].max(1) as f32).min(1.0);
        let round = if kit::skin() { CornerRadius::ZERO } else { c.round };
        kit::image_rect(p, r, round, id, Rect::from_center_size(pos2(0.66_f32.min(1.0 - u * 0.5), 0.5), vec2(u, 1.0)), Color32::WHITE);
    } else {
        fill_image(p, id, [400, 601], r, 0.32, Color32::WHITE, c.round);
    }
    true
}

/// Title of a page, with the way back above it. Returns where the content starts.
fn header(ui: &mut Ui, p: &Painter, g: &mut GtaState, area: Rect, crumb: &str, title: &str, room: f32) -> f32 {
    let cy = area.min.y + 25.0;
    let t = T(F::G600, 17.0, 0.3);
    let w = t.width(p, crumb);
    let r = Rect::from_min_size(pos2(area.min.x, cy - 18.0), vec2(w + 24.0, 36.0));
    let (hit, down) = tap(ui, r, area, false);
    let col = if down { PINK } else { white(0.65) };
    chevron(p, pos2(r.min.x + 5.0, cy), 5.0, 2.0, 1.8, col);
    kit::txl(p, r.min.x + 14.0, cy, crumb, t, col);
    fit_row(p, r.max.x + 4.0, cy, title, T(F::G700, 27.0, 0.3), room - r.width() - 4.0, 15.0, Color32::WHITE);
    if hit {
        g.back();
    }
    area.min.y + 48.0
}

fn tiles_page(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, area: Rect, low: f32) {
    let groups: Vec<(usize, usize, usize)> = LM_GROUPS
        .iter()
        .enumerate()
        .map(|(i, grp)| {
            let (f, t) = group_progress(c.pois, c.filters, grp.id);
            (i, f, t)
        })
        .filter(|v| v.2 > 0)
        .collect();
    c.round = ALL;
    let gap = 8.0;
    let wide = c.landscape && !c.tablet;
    let cols = if c.tablet { if area.width() >= 860.0 { 4 } else { 3 } } else if wide { 4 } else { 2 };
    let w = ((area.width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let h = if c.tablet {
        // The whole page in sight, within the shape of the pictures
        let rows = (groups.len() + 2).div_ceil(cols) as f32;
        ((area.height() - low - 24.0) / rows - gap).clamp(w * 1.0, w * 1.5).floor()
    } else if wide {
        (w * 0.86).round()
    } else {
        (w * 1.16).round()
    };
    let total = 24.0 + (groups.len() + 2).div_ceil(cols) as f32 * (h + gap) + low;
    let (off, drag) = g.main.run(ui, "progreso", area, total, false, c.now_s, c.free);
    let q = p.with_clip_rect(area.expand2(vec2(4.0, 0.0)));
    let (f_all, t_all) = total_progress(c.pois, c.filters);
    for n in 0..groups.len() + 2 {
        let at = pos2(area.min.x + (n % cols) as f32 * (w + gap), (area.min.y + 12.0 + (n / cols) as f32 * (h + gap) - off).round());
        let r = Rect::from_min_size(at, vec2(w, h));
        if r.max.y < area.min.y || r.min.y > area.max.y {
            continue;
        }
        let (hit, down) = tap(ui, r, area, drag);
        kit::grad(&q, r, ALL, &[Grad::Linear(155.0, &[(0.0, (72, 48, 88, 1.0)), (1.0, (38, 33, 54, 1.0))])]);
        let (title, f, t) = if n == 0 {
            let free = h - if wide { 40.0 } else { 50.0 };
            let rad = (free * 0.34).min(w * 0.32);
            let m = pos2(r.center().x, r.min.y + free * 0.5);
            ring(&q, m, rad, 6.0, frac(f_all, t_all));
            kit::txc(&q, Rect::from_center_size(m, vec2(rad * 2.0, 40.0)), &format!("{:.1}%", frac(f_all, t_all) * 100.0), T(F::G700, rad * 0.62, 0.0), Color32::WHITE);
            (tr(c.lang, "Estadísticas", "Stats"), f_all, t_all)
        } else if n == 1 {
            trophies::tile(&q, c, r, if wide { 40.0 } else { 50.0 });
            (tr(c.lang, "Trofeos", "Trophies"), crate::trophies::earned(c.found), crate::trophies::ALL.len())
        } else {
            let (i, f, t) = groups[n - 2];
            tile_image(&q, c, LM_GROUPS[i].id, r);
            (tr(c.lang, LM_GROUPS[i].name_es, LM_GROUPS[i].name_en), f, t)
        };
        let two = !wide;
        let b = Rect::from_min_max(pos2(r.min.x, r.max.y - if two { 50.0 } else { 40.0 }), r.max);
        kit::fill(&q, b, LOW, rgba(24, 23, 38, 0.88));
        let cy = b.center().y - 1.5;
        let count = format!("{} / {}", num(f), num(t));
        let ct = T(F::V400, 12.0, 0.0);
        let (cy, left) = if two {
            kit::txl(&q, r.min.x + 10.0, cy + 12.0, &count, ct, white(0.8));
            (cy - 7.0, r.max.x)
        } else {
            (cy, kit::txr(&q, r.max.x - 9.0, cy, &count, ct, white(0.8)).min.x)
        };
        fit_row(&q, r.min.x + 10.0, cy, &title.to_uppercase(), T(F::G700, 20.0, 0.3), left - 7.0 - r.min.x - 10.0, 12.0, Color32::WHITE);
        foot_meter(&q, r, frac(f, t));
        if down {
            chosen(&q, r);
        }
        if hit {
            if n == 0 {
                g.prog_stats = true;
            } else if n == 1 {
                g.prog_trophies = true;
            } else {
                g.prog_group = Some(groups[n - 2].0);
                g.prog_row = None;
                g.prog_type = None;
            }
        }
    }
    g.main.sc.paint_scrollbar(ui, area.expand2(vec2(8.0, 0.0)), false);
}

fn stats_page(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, area: Rect, low: f32) {
    let y0 = header(ui, p, g, area, tr(c.lang, "PROGRESO", "PROGRESS"), tr(c.lang, "ESTADÍSTICAS", "STATS"), area.width());
    let (f, t) = total_progress(c.pois, c.filters);
    let facts = [
        (tr(c.lang, "Encontrados", "Found"), num(f)),
        (tr(c.lang, "Te faltan", "Still to find"), num(t - f)),
        (tr(c.lang, "Marcadores propios", "Your own markers"), num(c.markers)),
        (tr(c.lang, "Notas", "Notes"), num(c.notes)),
        (tr(c.lang, "Lugares en el mapa", "Places on the map"), num(c.pois.items.len())),
    ];
    let rows: Vec<usize> = LM_GROUPS
        .iter()
        .flat_map(|grp| c.filters.rows.iter().enumerate().filter(move |(_, r)| r.group == grp.id))
        .filter(|(_, r)| r.count > 0 && trackable(c.pois, &r.cat))
        .map(|(i, _)| i)
        .collect();
    let body = Rect::from_min_max(pos2(area.min.x, y0), area.max);
    let (rad, fh, rh) = if c.landscape { (56.0, 30.0, 46.0) } else { (70.0, 34.0, 46.0) };
    let summary_h = rad * 2.0 + 28.0 + facts.len() as f32 * fh + 14.0;
    // Landscape: the summary stays on the left and only the bars move
    let sum_w = if c.landscape { 250.0 } else { body.width() };
    let list = if c.landscape { Rect::from_min_max(pos2(body.min.x + sum_w + 26.0, y0), body.max) } else { body };
    let lead = if c.landscape { 0.0 } else { summary_h };
    let (off, _) = g.main.run(ui, "stats", list, lead + rows.len() as f32 * rh + low + 14.0, false, c.now_s, c.free);
    let q = p.with_clip_rect(body);
    let sy = if c.landscape { y0 } else { y0 - off };
    let m = pos2(body.min.x + sum_w * 0.5, sy + rad + 8.0);
    ring(&q, m, rad, 7.0, frac(f, t));
    kit::txc(&q, Rect::from_center_size(m, vec2(rad * 2.0, 50.0)), &format!("{:.1}%", frac(f, t) * 100.0), T(F::G700, rad * 0.56, 0.0), Color32::WHITE);
    for (i, (l, v)) in facts.iter().enumerate() {
        let cy = sy + rad * 2.0 + 26.0 + (i as f32 + 0.5) * fh;
        kit::txl(&q, body.min.x + 2.0, cy, l, T(F::V400, 14.5, 0.0), TEXT);
        kit::txr(&q, body.min.x + sum_w - 4.0, cy, v, T(F::V600, 14.5, 0.0), PINK);
        line_fade(&q, body.min.x, body.min.x + sum_w, (cy + fh * 0.5).round());
    }
    for (n, i) in rows.into_iter().enumerate() {
        let y = list.min.y + lead - off + n as f32 * rh;
        if y > list.max.y || y + rh < list.min.y {
            continue;
        }
        let row = &c.filters.rows[i];
        let cy = y + rh * 0.42;
        draw_pin_icon(&q, c.atlas, c.atlas_tex, &row.icon, row.shape, row.color_rgb, Rect::from_center_size(pos2(list.min.x + 14.0, cy + 3.0), vec2(26.0, 26.0)), 1.0);
        let col = if row.found == row.count { TEAL } else { white(0.75) };
        let vx = kit::txr(&q, list.max.x - 4.0, cy, &format!("{} / {}", num(row.found), num(row.count)), T(F::V400, 13.0, 0.0), col).min.x;
        fit_row(&q, list.min.x + 36.0, cy, pick(c.lang, &row.label, &row.label_en), T(F::V400, 15.0, 0.0), vx - list.min.x - 46.0, 12.0, TEXT);
        meter(&q, Rect::from_min_max(pos2(list.min.x + 36.0, y + rh - 9.0), pos2(list.max.x - 4.0, y + rh - 6.0)), frac(row.found, row.count));
    }
    g.main.sc.paint_scrollbar(ui, list.expand2(vec2(8.0, 0.0)), false);
}

/// Types of weapons and vehicles, in display order.
const TYPES: [(&str, &str, &str); 23] = [
    ("pistola", "Pistolas", "Pistols"),
    ("revolver", "Revólveres", "Revolvers"),
    ("subfusil", "Subfusiles", "SMGs"),
    ("escopeta", "Escopetas", "Shotguns"),
    ("asalto", "Rifles de asalto", "Assault rifles"),
    ("tactico", "Rifles tácticos", "Tactical rifles"),
    ("franco", "Francotiradores", "Sniper rifles"),
    ("cuchillo", "Cuchillos", "Knives"),
    ("sup", "Superdeportivos", "Super cars"),
    ("dep", "Deportivos", "Sports cars"),
    ("mus", "Muscle y clásicos", "Muscle & classics"),
    ("cup", "Cupés", "Coupes"),
    ("sed", "Sedanes", "Sedans"),
    ("suv", "Camionetas SUV", "SUVs"),
    ("pic", "Pickups", "Pickups"),
    ("tod", "Todoterreno", "Off-road"),
    ("fur", "Furgonetas", "Vans"),
    ("cam", "Camiones", "Trucks"),
    ("uti", "Carritos y utilitarios", "Carts & utility"),
    ("mot", "Motos y cuatriciclos", "Motorcycles & quads"),
    ("bic", "Bicicletas", "Bicycles"),
    ("bar", "Barcos", "Boats"),
    ("aer", "Aviones y helicópteros", "Planes & helicopters"),
];

/// Row of tabs that slides sideways. Returns the tapped one.
#[allow(clippy::too_many_arguments)]
fn strip(ui: &mut Ui, p: &Painter, reg: &mut Region, key: &str, r: Rect, items: &[(String, String)], sel: Option<usize>, now_s: f64, free: bool) -> Option<usize> {
    let (t, v) = (T(F::V600, 13.5, 0.0), T(F::V400, 12.0, 0.0));
    let ws: Vec<f32> = items.iter().map(|(a, b)| (t.width(p, a) + v.width(p, b) + 28.0).round()).collect();
    let total = ws.iter().sum::<f32>() + ws.len().saturating_sub(1) as f32 * 6.0;
    let (off, drag) = reg.run(ui, key, r, total, true, now_s, free);
    let q = p.with_clip_rect(r);
    let mut x = r.min.x - off;
    let mut out = None;
    for (i, ((a, b), w)) in items.iter().zip(ws).enumerate() {
        let c = Rect::from_min_size(pos2(x, r.min.y), vec2(w, r.height()));
        x += w + 6.0;
        let (hit, down) = tap(ui, c, r, drag);
        let on = sel == Some(i);
        let mut ink = TEXT;
        if on {
            ink = accent(&q, c, Color32::from_rgb(246, 247, 252));
            if kit::skin() {
                q.rect_filled(Rect::from_min_size(c.min, vec2(3.0, c.height())), 0.0, PINK);
            }
        } else {
            kit::fill(&q, c, SMALL, if down { white(0.28) } else if kit::skin() { rgba(20, 25, 38, 0.55) } else { white(0.07) });
        }
        kit::txl(&q, c.min.x + 11.0, c.center().y, a, t, ink);
        kit::txr(&q, c.max.x - 10.0, c.center().y, b, v, if on { ink } else { white(0.6) });
        if hit {
            out = Some(i);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn grid_page(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, group: usize, area: Rect, low: f32, actions: &mut UiActions) {
    let grp = &LM_GROUPS[group];
    let title = tr(c.lang, grp.name_es, grp.name_en).to_uppercase();
    // Landscape: title and tabs share the line
    let one_line = c.landscape && !(c.tablet && area.width() < 800.0);
    let room = if one_line { 330.0_f32.min(area.width() * 0.42) } else { area.width() };
    let mut y = header(ui, p, g, area, tr(c.lang, "PROGRESO", "PROGRESS"), &title, room);
    let rows: Vec<usize> = (0..c.filters.rows.len())
        .filter(|&i| {
            let r = &c.filters.rows[i];
            r.group == grp.id && r.count > 0 && trackable(c.pois, &r.cat)
        })
        .collect();
    let Some(&first) = rows.first() else { return };
    let cur = g.prog_row.filter(|r| rows.contains(r)).unwrap_or(first);
    if rows.len() > 1 {
        let tabs: Vec<(String, String)> = rows
            .iter()
            .map(|&i| {
                let r = &c.filters.rows[i];
                (pick(c.lang, &r.label, &r.label_en).to_owned(), format!("{}/{}", r.found, r.count))
            })
            .collect();
        let r = if one_line {
            Rect::from_min_max(pos2(area.min.x + room + 8.0, area.min.y + 7.0), pos2(area.max.x, area.min.y + 43.0))
        } else {
            y += 44.0;
            Rect::from_min_size(pos2(area.min.x, y - 44.0), vec2(area.width(), 38.0))
        };
        if let Some(i) = strip(ui, p, &mut g.strip, grp.id, r, &tabs, rows.iter().position(|&i| i == cur), c.now_s, c.free) {
            g.prog_row = Some(rows[i]);
            g.prog_type = None;
        }
    }
    if g.items.as_ref().map(|v| v.0) != Some(cur) {
        let v = (0..c.pois.items.len()).filter(|&i| c.filters.row_index_of(&c.pois.items[i]) == Some(cur)).collect();
        g.items = Some((cur, v));
    }
    let all = g.items.take().map(|v| v.1).unwrap_or_default();

    // Inside the row: types of weapon or vehicle, or the subfilters of the category
    let whole = c.filters.rows[cur].sf.is_none();
    let kind = |i: usize| {
        let it = &c.pois.items[i];
        it.ty.as_deref().or(if whole { it.sf.as_deref() } else { None })
    };
    let count = |t: &str| {
        all.iter().filter(|&&i| kind(i) == Some(t)).fold((0, 0), |a, &i| (a.0 + c.got(i) as usize, a.1 + 1))
    };
    let cat = &c.pois.categories[c.pois.cat_index[&c.filters.rows[cur].cat]];
    let mut kinds: Vec<(String, String, (usize, usize))> = if all.iter().any(|&i| c.pois.items[i].ty.is_some()) {
        TYPES.iter().map(|t| (t.0.to_owned(), tr(c.lang, t.1, t.2).to_owned(), count(t.0))).collect()
    } else {
        cat.subfilters.iter().map(|f| (f.id.clone(), c.i18n.sf_label(c.lang, &f.id, &f.label).to_owned(), count(&f.id))).collect()
    };
    kinds.retain(|v| v.2.1 > 0);
    let ty = g.prog_type.clone().filter(|t| kinds.iter().any(|v| v.0 == *t));
    if kinds.len() > 1 {
        let got = all.iter().filter(|&&i| c.got(i)).count();
        let mut tabs = vec![(c.i18n.ui(c.lang, "fd_all").to_owned(), format!("{got}/{}", all.len()))];
        tabs.extend(kinds.iter().map(|k| (k.1.clone(), format!("{}/{}", k.2.0, k.2.1))));
        let sel = ty.as_ref().and_then(|t| kinds.iter().position(|k| k.0 == *t)).map_or(0, |i| i + 1);
        let r = Rect::from_min_size(pos2(area.min.x, y), vec2(area.width(), 34.0));
        if let Some(i) = strip(ui, p, &mut g.strip2, &format!("tipos {cur}"), r, &tabs, Some(sel), c.now_s, c.free) {
            g.prog_type = i.checked_sub(1).map(|i| kinds[i].0.clone());
        }
        y += 40.0;
    }
    let items: Vec<usize> = match &ty {
        Some(t) => all.iter().copied().filter(|&i| kind(i) == Some(t.as_str())).collect(),
        None => all.clone(),
    };
    // Repeated names also carry the area
    let mut seen: HashMap<&str, usize> = Default::default();
    for &i in &all {
        *seen.entry(c.pois.items[i].n.as_str()).or_default() += 1;
    }

    let grid = Rect::from_min_max(pos2(area.min.x, y), area.max);
    let cards = items.first().is_some_and(|&i| card3d::is_card(&c.pois.items[i]));
    c.round = if cards { CornerRadius::same(6) } else { ALL };
    let gap = if cards { 10.0 } else { 7.0 };
    let cols: usize = match (cards, c.landscape) {
        _ if c.tablet => columns(area, if cards { 150.0 } else { 205.0 }).max(3),
        (true, true) => 7,
        (true, false) => 3,
        (false, true) => 4,
        (false, false) => 2,
    };
    let w = ((grid.width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let name_h = 22.0;
    let h = if cards { (w / card3d::ASPECT).round() + name_h } else { (w * 0.62).round() };
    let n_rows = items.len().div_ceil(cols);
    let key = format!("grid {cur} {}", ty.as_deref().unwrap_or(""));
    let (off, drag) = g.main.run(ui, &key, grid, n_rows as f32 * (h + gap) + low + 14.0, false, c.now_s, c.free);
    let q = p.with_clip_rect(grid);
    let from = (off / (h + gap)).floor() as usize;
    let to = ((off + grid.height()) / (h + gap)).ceil() as usize;
    for n in from * cols..(to * cols).min(items.len()) {
        let idx = items[n];
        let it = &c.pois.items[idx];
        let got = c.got(idx);
        let at = pos2(grid.min.x + (n % cols) as f32 * (w + gap), (grid.min.y + (n / cols) as f32 * (h + gap) - off).round());
        let r = Rect::from_min_size(at, vec2(w, h));
        let (hit, down) = tap(ui, r, grid, drag);
        if hit {
            actions.select_poi = Some(idx);
        }
        let full = c.i18n.poi(c.lang, &it.n);
        if cards {
            let cr = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - name_h));
            let img = it.img.clone().map(|m| if got { format!("cara:{m}") } else { format!("cara:gris:{m}") });
            if !img.is_some_and(|m| c.cover(&q, &m, cr, Color32::WHITE)) {
                kit::fill(&q, cr, 0, white(0.08));
            }
            let t = T(F::V600, 11.0, 0.0);
            let name = full.split_once(": ").map_or(full, |v| v.1);
            kit::txc(&q, Rect::from_min_max(pos2(r.min.x, cr.max.y + 1.0), r.max), &t.fit(&q, name, w), t, white(if got { 1.0 } else { 0.66 }));
        } else {
            c.place(&q, idx, r, if got { Color32::WHITE } else { Color32::from_gray(176) }, false);
            let b = Rect::from_min_max(pos2(r.min.x, r.max.y - 26.0), r.max);
            kit::grad(&q, b, LOW, &[Grad::Linear(90.0, &[(0.0, (22, 27, 40, 0.94)), (0.34, (22, 27, 40, 0.94)), (1.0, (22, 27, 40, 0.66))])]);
            let t = T(F::V600, 11.5, 0.0);
            let mut name = full.to_owned();
            if seen[it.n.as_str()] > 1 && !it.r.is_empty() {
                // The area is what tells them apart: shorten the name, not the area
                let tail = format!(" · {}", c.i18n.poi(c.lang, &it.r));
                name = format!("{}{tail}", t.fit(&q, full, (w - 16.0 - t.width(&q, &tail)).max(40.0)));
            }
            kit::txl(&q, b.min.x + 8.0, b.center().y, &t.fit(&q, &name, w - 16.0), t, white(if got { 1.0 } else { 0.8 }));
            done_mark(&q, pos2(r.max.x - 15.0, r.min.y + 15.0), 10.0, got);
        }
        if down {
            chosen(&q, r);
        }
    }
    g.main.sc.paint_scrollbar(ui, grid.expand2(vec2(8.0, 0.0)), false);
    if g.prog_row.is_none_or(|r| r == cur) {
        g.items = Some((cur, all));
    }
}

// ---------------------------------------------------------------- Brief

type Story = (String, String, Vec<usize>);

/// Name of a step without the mystery's own name, which is already in the title.
fn step_name(it: &PoiItem, lang: Lang, i18n: &I18n) -> String {
    let n = i18n.poi(lang, &it.n).trim_start_matches(['⚠', '\u{fe0f}', ' ']);
    let n = match it.c.as_str() {
        "misterios" => n.split_once(": ").map_or(n, |v| v.1),
        "portal" => n.split_once(" — ").map_or(n, |v| v.0),
        _ => n,
    };
    let mut c = n.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn brief_page(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, area: Rect, low: f32, actions: &mut UiActions) {
    let mut list: Vec<Story> = Vec::new();
    for r in &c.filters.rows {
        let steps = if r.cat == "misterios" || r.cat == "portal" {
            c.chains.chains.get(&r.key).cloned().unwrap_or_default()
        } else if r.cat == "perdibles" {
            // One story per chapter, in the order of the data
            for (i, it) in c.pois.items.iter().enumerate().filter(|(_, it)| it.c == "perdibles") {
                let ch = it.sf.as_deref().unwrap_or("");
                let key = format!("perdibles::{ch}");
                match list.iter_mut().find(|l| l.0 == key) {
                    Some(l) => l.2.push(i),
                    None => list.push((key, c.i18n.poi(c.lang, ch).replace("Cap. ", tr(c.lang, "Capítulo ", "Chapter ")), vec![i])),
                }
            }
            continue;
        } else {
            Vec::new()
        };
        if !steps.is_empty() {
            list.push((r.key.clone(), pick(c.lang, &r.label, &r.label_en).to_owned(), steps));
        }
    }
    match g.brief.clone().and_then(|b| list.iter().find(|l| l.0 == b)) {
        Some(story) => story_page(ui, p, g, c, story, area, low, actions),
        None => stories_page(ui, p, g, c, &list, area, low),
    }
}

fn missable(key: &str) -> bool {
    key.starts_with("perdibles::")
}

fn stories_page(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, list: &[Story], area: Rect, low: f32) {
    c.round = TOP;
    let gap = 8.0;
    let cols = if c.tablet { columns(area, 205.0).clamp(3, 6) } else if c.landscape { 4 } else { 2 };
    let w = ((area.width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let bh = 48.0;
    let h = (w * 0.60).round() + bh;
    let hh = 42.0;
    let split = list.iter().take_while(|l| missable(&l.0)).count();
    let block = |n: usize| if n == 0 { 0.0 } else { hh + n.div_ceil(cols) as f32 * (h + gap) };
    let first = block(split);
    let total = first + block(list.len() - split) + low + 14.0;
    let (off, drag) = g.main.run(ui, "historias", area, total, false, c.now_s, c.free);
    let q = p.with_clip_rect(area.expand2(vec2(4.0, 0.0)));
    for (y, n, title) in [
        (0.0, split, tr(c.lang, "PERDIBLES POR CAPÍTULO", "MISSABLES BY CHAPTER")),
        (first, list.len() - split, tr(c.lang, "MISTERIOS Y MISIONES SECRETAS", "MYSTERIES AND SECRET MISSIONS")),
    ] {
        if n > 0 {
            let cy = area.min.y + y - off + hh * 0.52;
            let t = T(F::G700, 20.0, 0.4);
            let t = T(t.0, t.1 * (area.width() / t.width(&q, title).max(1.0) * 0.98).min(1.0), t.2);
            kit::txl(&q, area.min.x, cy, title, t, Color32::WHITE);
            let from = area.min.x + t.width(&q, title) + 12.0;
            if from + 16.0 < area.max.x {
                line_pink(&q, from, area.max.x, cy);
            }
        }
    }
    for (n, (key, name, steps)) in list.iter().enumerate() {
        let (n, top) = if n < split { (n, hh) } else { (n - split, first + hh) };
        let at = pos2(area.min.x + (n % cols) as f32 * (w + gap), (area.min.y + top + (n / cols) as f32 * (h + gap) - off).round());
        let r = Rect::from_min_size(at, vec2(w, h));
        if !r.intersects(area) {
            continue;
        }
        let (hit, down) = tap(ui, r, area, drag);
        let done = steps.iter().filter(|&&i| c.got(i)).count();
        let next = steps.iter().copied().find(|&i| !c.got(i));
        // The cover is the next step's picture; without one, the first available
        let own = |i: &usize| {
            let it = &c.pois.items[*i];
            it.img.is_some() || c.photos.has_user_photo(&it.id)
        };
        let face = next.filter(own).or_else(|| steps.iter().copied().find(|i| own(i))).unwrap_or(steps[0]);
        let pr = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - bh));
        let art = safe_id(key);
        if !c.photos.has_cover(&art) || !c.cover(&q, &format!("portada:{art}"), pr, Color32::WHITE) {
            c.place(&q, face, pr, Color32::WHITE, false);
        }
        let b = Rect::from_min_max(pos2(r.min.x, pr.max.y), r.max);
        let plain = if kit::skin() { rgba(24, 23, 38, 0.94) } else { Color32::from_rgb(35, 30, 60) };
        kit::fill(&q, b, LOW, if down { Color32::from_rgb(64, 54, 86) } else { plain });
        let (y1, y2) = (b.min.y + 16.0, b.min.y + 33.0);
        let left = kit::txr(&q, r.max.x - 9.0, y2, &format!("{done} / {}", steps.len()), T(F::V400, 12.0, 0.0), white(0.8)).min.x;
        fit_title(&q, r.min.x + 10.0, y1, &name.to_uppercase(), w - 20.0);
        let (sub, col) = match next {
            None => (tr(c.lang, "Completo", "Complete").to_owned(), TEAL),
            Some(i) => {
                let v = if missable(key) { tr(c.lang, "Falta", "Missing") } else if done == 0 { tr(c.lang, "Empieza", "Starts") } else { tr(c.lang, "Sigue", "Next") };
                (format!("{v}: {}", step_name(&c.pois.items[i], c.lang, c.i18n)), white(0.68))
            }
        };
        let st = T(F::V400, 11.5, 0.0);
        kit::txl(&q, r.min.x + 10.0, y2, &st.fit(&q, &sub, left - 7.0 - r.min.x - 10.0), st, col);
        foot_meter(&q, r, frac(done, steps.len()));
        if next.is_none() {
            done_mark(&q, pos2(r.max.x - 16.0, r.min.y + 16.0), 11.0, true);
        }
        if hit {
            g.brief = Some(key.clone());
            g.brief_sel = None;
        }
    }
    g.main.sc.paint_scrollbar(ui, area.expand2(vec2(8.0, 0.0)), false);
}

#[allow(clippy::too_many_arguments)]
fn story_page(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, (key, name, steps): &Story, area: Rect, low: f32, actions: &mut UiActions) {
    let miss = missable(key);
    let title = if miss { format!("{} · {name}", tr(c.lang, "Perdibles", "Missables")) } else { name.clone() };
    let y0 = header(ui, p, g, area, tr(c.lang, "RESUMEN", "BRIEF"), &title.to_uppercase(), area.width());
    // Opens on the first one still to do
    let cur = g.brief_sel.filter(|i| steps.contains(i)).unwrap_or_else(|| steps.iter().copied().find(|&i| !c.got(i)).unwrap_or(steps[0]));
    g.brief_sel = Some(cur);
    let pos = steps.iter().position(|&i| i == cur).unwrap_or(0);
    let it = &c.pois.items[cur];
    let land = c.landscape;
    let body = Rect::from_min_max(pos2(area.min.x, y0), area.max);
    let rh = 58.0;

    // Landscape: steps on the left and the chosen one on the right. Portrait: everything in one column
    let steps_r = Rect::from_min_max(body.min, pos2(body.min.x + 292.0, body.max.y));
    let det = if land { Rect::from_min_max(pos2(steps_r.max.x + 14.0, y0), body.max) } else { body };

    // Measure the chosen step
    let pad = 14.0;
    let bw = det.width() - pad * 2.0;
    let photo = it.img.is_some() || c.photos.has_user_photo(&it.id);
    let ph = if !photo { 128.0 } else if land { (det.width() * 0.42).min(det.height() * 0.62).round() } else { (det.width() * 0.56).round() };
    let hint = c.i18n.poi(c.lang, &it.h);
    let hidden = it.spo != 0 && !c.got(cur) && !g.shown_hints.contains(&cur) && !hint.is_empty();
    let txt = T(F::V400, 14.5, 0.0);
    let mut spans = vec![(c.i18n.poi(c.lang, &it.d).to_owned(), txt, TEXT)];
    if !hint.is_empty() && !hidden {
        spans.push((format!("\n\n{hint}"), txt, white(0.72)));
    }
    let text = kit::para_galley(p, bw, 20.0, &spans);
    let text_h = text.size().y;
    let det_h = ph + 50.0 + text_h + 14.0 + if hidden { 46.0 } else { 0.0 } + 40.0 + pad;
    let list_h = steps.len() as f32 * rh;
    let total = if land { det_h + low + 8.0 } else { det_h + 12.0 + list_h + low + 14.0 };
    let (off, drag) = g.main.run(ui, &format!("paso {key} {}", if land { pos } else { 0 }), det, total, false, c.now_s, c.free);

    // ---- chosen step
    let q = p.with_clip_rect(det);
    let d = Rect::from_min_size(pos2(det.min.x, det.min.y - off), vec2(det.width(), det_h));
    kit::fill(&q, d, ALL, if kit::skin() { rgba(17, 21, 32, 0.72) } else { white(0.06) });
    c.round = TOP;
    let pr = Rect::from_min_size(d.min, vec2(d.width(), ph));
    c.place(&q, cur, pr, Color32::WHITE, true);
    let tag = |s: &str, x: f32, col: Color32, ink: Color32| {
        let t = T(F::V600, 12.0, 0.0);
        let r = Rect::from_min_size(pos2(x, pr.min.y + 10.0), vec2(t.width(p, s) + 16.0, 23.0));
        kit::fill(&q, r, CornerRadius::same(6), col);
        kit::txc(&q, r, s, t, ink);
        r.max.x + 6.0
    };
    let word = if miss { "" } else { tr(c.lang, "Paso ", "Step ") };
    let tx = tag(&format!("{word}{} / {}", pos + 1, steps.len()), pr.min.x + 10.0, PINK, INK);
    if !it.r.is_empty() {
        tag(c.i18n.poi(c.lang, &it.r), tx, rgba(20, 18, 30, 0.82), Color32::WHITE);
    }
    for (go, left) in [(pos.checked_sub(1), true), (Some(pos + 1).filter(|n| *n < steps.len()), false)] {
        let Some(n) = go else { continue };
        let cx = if left { pr.min.x + 26.0 } else { pr.max.x - 26.0 };
        let r = Rect::from_center_size(pos2(cx, pr.center().y), vec2(36.0, 52.0));
        let (hit, down) = tap(ui, r.expand(6.0), det, drag);
        kit::fill(&q, r, ALL, if down { Color32::WHITE } else { rgba(20, 18, 30, 0.72) });
        chevron(&q, r.center(), 9.0, if left { 2.0 } else { 0.0 }, 2.4, if down { INK } else { Color32::WHITE });
        if hit {
            g.brief_sel = Some(steps[n]);
        }
    }
    let bx = d.min.x + pad;
    let mut y = pr.max.y + 22.0;
    fit_row(&q, bx, y, &step_name(it, c.lang, c.i18n).to_uppercase(), T(F::G700, 24.0, 0.3), bw, 15.0, Color32::WHITE);
    line_pink(&q, bx, bx + bw, y + 16.0);
    y += 28.0;
    q.galley(pos2(bx, y), text, TEXT);
    y += text_h + 14.0;
    if hidden {
        let r = Rect::from_min_size(pos2(bx, y), vec2(bw, 38.0));
        if button(ui, &q, r, det, drag, tr(c.lang, "MOSTRAR LA PISTA (SPOILER)", "SHOW THE HINT (SPOILER)"), false) {
            g.shown_hints.insert(cur);
        }
        y += 46.0;
    }
    let half = ((bw - 8.0) * 0.5).floor();
    let b1 = Rect::from_min_size(pos2(bx, y), vec2(half, 40.0));
    if button(ui, &q, b1, det, drag, tr(c.lang, "VER EN EL MAPA", "SHOW ON MAP"), true) {
        actions.select_poi_step = Some(cur);
    }
    let label = if c.got(cur) { tr(c.lang, "DESMARCAR", "UNMARK") } else { tr(c.lang, "MARCAR HECHO", "MARK AS DONE") };
    if button(ui, &q, b1.translate(vec2(half + 8.0, 0.0)), det, drag, label, false) {
        actions.toggle_found_poi = Some(cur);
    }

    // ---- steps
    let (lst, ly, ldrag) = if land {
        let (o, dr) = g.side.run(ui, &format!("pasos {key}"), steps_r, list_h + low + 8.0, false, c.now_s, c.free);
        (steps_r, steps_r.min.y - o, dr)
    } else {
        (det, d.max.y + 12.0, drag)
    };
    let q = p.with_clip_rect(lst);
    for (n, &i) in steps.iter().enumerate() {
        let r = Rect::from_min_size(pos2(lst.min.x, ly + n as f32 * rh), vec2(lst.width(), rh - 1.0));
        if !r.intersects(lst) {
            continue;
        }
        let (hit, down) = tap(ui, r, lst, ldrag);
        let (sel, got) = (i == cur, c.got(i));
        if sel && !kit::skin() {
            kit::fill(&q, r, ALL, rgba(255, 79, 154, 0.16));
            kit::border(&q, r, ALL, rgba(255, 120, 190, 0.70));
        } else if sel {
            hgrad(&q, r, &[(0.0, Color32::from_rgb(250, 251, 255)), (1.0, Color32::from_rgb(228, 230, 242))]);
            q.rect_filled(Rect::from_min_size(r.min, vec2(4.0, r.height())), 0.0, PINK);
        } else if down {
            pressed(&q, r);
        }
        let m = pos2(r.min.x + 22.0, r.center().y);
        q.circle_filled(m, 12.0, if got { TEAL } else { rgba(16, 20, 31, 0.9) });
        if got {
            check(&q, m, 1.2, INK);
        } else {
            q.circle_stroke(m, 12.0, Stroke::new(1.4_f32, PINK));
            kit::txc(&q, Rect::from_center_size(m, vec2(24.0, 24.0)), &(n + 1).to_string(), T(F::G700, 14.0, 0.0), Color32::WHITE);
        }
        c.round = SMALL;
        let ir = Rect::from_min_size(pos2(r.min.x + 42.0, r.min.y + 6.0), vec2(72.0, rh - 13.0));
        c.place(&q, i, ir, if got || sel { Color32::WHITE } else { Color32::from_gray(190) }, false);
        let it = &c.pois.items[i];
        let tx = ir.max.x + 11.0;
        let w = r.max.x - 8.0 - tx;
        let dy = if it.r.is_empty() { 0.0 } else { 9.0 };
        fit_row(&q, tx, r.center().y - dy, &step_name(it, c.lang, c.i18n), T(F::V600, 14.0, 0.0), w, 11.5, if sel && kit::skin() { INK } else { TEXT });
        if !it.r.is_empty() {
            fit_row(&q, tx, r.center().y + dy, c.i18n.poi(c.lang, &it.r), T(F::V400, 12.0, 0.0), w, 10.5, if sel && kit::skin() { rgba(20, 18, 32, 0.7) } else { white(0.58) });
        }
        line_fade(&q, r.min.x, r.max.x, r.max.y);
        if hit {
            g.brief_sel = Some(i);
            if !land {
                g.main.sc.scroll_to(0.0);
            }
        }
    }
    g.main.sc.paint_scrollbar(ui, det.expand2(vec2(if land { 6.0 } else { 8.0 }, 0.0)), false);
}
