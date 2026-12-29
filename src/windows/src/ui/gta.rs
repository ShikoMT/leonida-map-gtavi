//! Barra de arriba con cuatro pestañas, barra izquierda por categorías y las páginas Condados,
//! Resumen y Progreso. Las usan los dos estilos: el de GTA y el clásico (`kit::classic`). Las medidas de las páginas salen de los
//! archivos de interfaz del juego (lienzo de 3840 px, acá a 1600).
mod trophies;
pub(super) use trophies::{color as tier_color, cup};

use super::card3d;
use super::kit::{self, F, Grad, T, rgba, white};
use super::{ACCENT_TEAL_TEXT, LayoutRecorder, UiActions, UiState};
use crate::chains::ChainIndex;
use crate::i18n::{I18n, Lang, tr};
use crate::menu::{FilterState, LM_GROUPS};
use crate::photos::{PhotoCache, PhotoStatus};
use crate::pois::PoiDatabase;
use crate::world_data::CountyData;
use egui::{Color32, CornerRadius, CursorIcon, Order, Painter, Rect, Sense, Stroke, Ui, pos2, vec2};
use std::collections::HashSet;
use std::sync::Arc;

pub const PINK: Color32 = Color32::from_rgb(243, 122, 184);
const INK: Color32 = Color32::from_rgb(22, 27, 38);
const TEXT: Color32 = Color32::from_rgb(236, 240, 248);
const PURPLE: Color32 = Color32::from_rgb(168, 120, 255);
const LEFT_X: f32 = 16.0;
/// Borde derecho de la lista y alto donde empieza
pub const PANEL_R: f32 = 404.0;
const LIST_Y: f32 = 134.0;
const COL_W: f32 = 58.0;
/// Centro de los íconos de la barra
pub const ICON_X: f32 = LEFT_X + 30.0;
/// Fondo de la barra y del panel en el clásico
const NIGHT: Color32 = Color32::from_rgb(13, 11, 28);
// Puntas en el clásico (en el estilo GTA todo es recto, ver `cr`)
const ALL: CornerRadius = CornerRadius::same(12);
const TOP: CornerRadius = CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 };
const LOW: CornerRadius = CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 };
const SMALL: CornerRadius = CornerRadius::same(7);

fn cr(c: CornerRadius) -> CornerRadius {
    if kit::classic() { c } else { CornerRadius::ZERO }
}

/// Fondo de una tarjeta o ficha.
fn card(gta: Color32) -> Color32 {
    if kit::classic() { rgba(40, 32, 70, 0.92) } else { gta }
}

/// Relleno de lo elegido o del botón principal; devuelve el color de su texto.
fn accent(p: &Painter, r: Rect, radius: u8) -> Color32 {
    if kit::classic() {
        kit::grad(p, r, SMALL, &[Grad::Linear(100.0, kit::PILL)]);
        Color32::WHITE
    } else {
        kit::fill(p, r, radius, PINK);
        INK
    }
}

/// Fila elegida; devuelve el color de su texto.
fn chosen_row(p: &Painter, r: Rect) -> Color32 {
    if kit::classic() {
        kit::fill(p, r, SMALL, rgba(255, 79, 154, 0.18));
        kit::border(p, r, SMALL, rgba(255, 120, 190, 0.65));
        TEXT
    } else {
        hover_white(p, r);
        kit::fill(p, Rect::from_min_size(r.min, vec2(4.0, r.height())), 0, PINK);
        INK
    }
}

/// Avance al pie de una tarjeta.
fn foot_meter(p: &Painter, r: Rect, f: f32) {
    let (dx, dy) = if kit::classic() { (12.0, 4.0) } else { (0.0, 0.0) };
    meter(p, Rect::from_min_max(pos2(r.min.x + dx, r.max.y - 4.0 - dy), pos2(r.max.x - dx, r.max.y - dy)), f);
}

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

    pub fn step(self, d: isize) -> GtaTab {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap_or(1) as isize;
        Self::ALL[(i + d).rem_euclid(4) as usize]
    }

    fn name(self, lang: Lang) -> &'static str {
        match self {
            GtaTab::Counties => tr(lang, "CONDADOS", "COUNTIES"),
            GtaTab::Map => tr(lang, "MAPA", "MAP"),
            GtaTab::Brief => tr(lang, "RESUMEN", "BRIEF"),
            GtaTab::Progress => tr(lang, "PROGRESO", "PROGRESS"),
        }
    }
}

/// Estado del estilo GTA (no se guarda, salvo `on`).
#[derive(Default)]
pub struct GtaState {
    /// Aspecto del juego; si no, el clásico
    pub on: bool,
    pub tab: GtaTab,
    /// 0 = general, 1..=10 = grupo de `LM_GROUPS`
    pub group: usize,
    pub open_sf: Option<String>,
    pub prog_group: Option<usize>,
    pub prog_stats: bool,
    pub prog_trophies: bool,
    /// 0 todos, 1 ganados, 2 faltan, 3.. por nivel
    pub trophy_filter: usize,
    pub trophy_sel: Option<&'static str>,
    /// Ocultos que ya se destaparon
    pub trophy_open: HashSet<&'static str>,
    pub prog_row: Option<usize>,
    /// La fila elegida tiene sus subgrupos cerrados
    pub prog_folded: bool,
    /// Filas con subgrupos para abrir
    foldable: Vec<bool>,
    pub prog_sel: Option<usize>,
    items: Option<(usize, Vec<usize>)>,
    county_of: Option<Vec<u8>>,
    /// Historia abierta en Resumen y el paso que se ve
    pub brief: Option<String>,
    pub brief_sel: Option<usize>,
    shown_hints: HashSet<usize>,
    pub thumbs: Option<PhotoCache>,
    /// Tipo elegido dentro de la fila (arma, vehículo o subfiltro)
    pub prog_type: Option<String>,
    /// Fila pedida por la línea de comandos (capturas de prueba)
    pub ask_row: Option<String>,
    /// Lugares que necesitan una vista del mapa
    pub views_wanted: Vec<usize>,
    /// Fotos que se repiten en muchos lugares
    generic: Option<HashSet<String>>,
    /// El teclado mueve el mapa (se tocó el mapa) y no el menú
    pub map_keys: bool,
    /// El teclado está dentro de la lista
    pub in_list: bool,
    /// Lugar de la columna elegido con el teclado
    pub slot: usize,
    /// Herramientas de la columna plegadas
    pub folded: bool,
    /// Ícono de cada grupo y la parte de la imagen que ocupa
    pub group_icons: Vec<(egui::TextureHandle, Rect)>,
}

impl GtaState {
    pub fn page_open(&self) -> bool {
        self.tab != GtaTab::Map
    }

    pub fn go(&mut self, tab: GtaTab) {
        if self.tab == GtaTab::Brief && tab == GtaTab::Brief {
            self.brief = None;
        }
        self.tab = tab;
        self.prog_group = None;
        self.prog_stats = false;
        self.prog_trophies = false;
        self.prog_sel = None;
    }

    /// Escape: primero sale de la subpágina, después vuelve al mapa.
    pub fn back(&mut self) {
        if self.tab == GtaTab::Progress && (self.prog_group.is_some() || self.prog_stats || self.prog_trophies) {
            self.go(GtaTab::Progress);
        } else if self.tab == GtaTab::Brief && self.brief.is_some() {
            self.brief = None;
        } else {
            self.go(GtaTab::Map);
        }
    }
}

fn hand(ui: &mut Ui, r: Rect) -> egui::Response {
    let mut resp = ui.allocate_rect(r, Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    super::nav::hit(ui, &mut resp);
    resp
}

/// Degradado horizontal para líneas finas: una textura de 1 px de alto se pierde al dibujarla.
fn hgrad(p: &Painter, r: Rect, stops: &[(f32, Color32)]) {
    let ppp = p.ctx().pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let (y0, y1) = (snap(r.min.y), snap(r.min.y) + (r.height() * ppp).round().max(1.0) / ppp);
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

/// Separador claro que se desvanece a la derecha (`DIVIDER_LIGHT_GRADIENT_FADE_RIGHT`).
fn line_fade(p: &Painter, x0: f32, x1: f32, y: f32) {
    let r = Rect::from_min_max(pos2(x0, y), pos2(x1, y + 1.0));
    let c = rgba(226, 232, 244, 0.20);
    hgrad(p, r, &[(0.0, c), (0.54, c), (1.0, Color32::TRANSPARENT)]);
}

/// Línea rosa que se desvanece a la derecha (`DIVIDER_THEME_GRADIENT`).
fn line_pink(p: &Painter, x0: f32, x1: f32, y: f32) {
    let r = Rect::from_min_max(pos2(x0, y), pos2(x1, y + 2.0));
    hgrad(p, r, &[(0.0, PINK), (0.4, PINK), (1.0, Color32::TRANSPARENT)]);
}

fn hover_white(p: &Painter, r: Rect) {
    kit::grad(p, r, 0, &[Grad::Linear(90.0, &[(0.0, (250, 251, 255, 0.97)), (1.0, (232, 236, 246, 0.86))])]);
}

fn diamond(p: &Painter, c: egui::Pos2, r: f32, col: Color32) {
    let pts = vec![c + vec2(0.0, -r), c + vec2(r, 0.0), c + vec2(0.0, r), c + vec2(-r, 0.0)];
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

fn check(p: &Painter, c: egui::Pos2, k: f32, col: Color32) {
    let pts = vec![c + vec2(-3.6, 0.2) * k, c + vec2(-1.1, 2.8) * k, c + vec2(3.7, -2.7) * k];
    p.add(egui::Shape::line(pts, Stroke::new(1.8 * k, col)));
}

fn meter(p: &Painter, r: Rect, f: f32) {
    kit::fill(p, r, 1, white(0.16));
    if f > 0.0 {
        let w = (r.width() * f.clamp(0.0, 1.0)).max(2.0);
        kit::fill(p, Rect::from_min_size(r.min, vec2(w, r.height())), 1, PINK);
    }
}

fn num(n: usize) -> String {
    if n < 1000 { n.to_string() } else { format!("{}.{:03}", n / 1000, n % 1000) }
}

fn thumb(p: &Painter, s: &UiState, key: &str, r: Rect, tint: Color32) {
    if let (Some(t), Some(&uv)) = (&s.thumb_atlas, s.thumb_uvs.get(key)) {
        p.image(t.id(), r, uv, tint);
    }
}

fn trackable(pois: &PoiDatabase, cat: &str) -> bool {
    pois.cat_index.get(cat).is_some_and(|&c| pois.categories[c].trackable)
}

/// (encontrados, total) de un grupo, solo lo que se puede marcar.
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

fn frac(a: usize, b: usize) -> f32 {
    if b == 0 { 0.0 } else { a as f32 / b as f32 }
}

// ---------------------------------------------------------------- barra de arriba

/// Franja de arriba: sobre el mapa, el mismo color del panel de la izquierda; en las páginas,
/// un velo oscuro que deja pasar el degradé rosa y cambia de tono con él.
const BAND_MAP: Color32 = Color32::from_rgb(32, 35, 49);
const BAND_PAGE: [(f32, Color32); 3] =
    [(0.0, Color32::from_rgb(46, 35, 56)), (0.5, Color32::from_rgb(55, 38, 62)), (1.0, Color32::from_rgb(63, 41, 66))];

/// Fondo de la franja (se pinta en la capa que arrastra la ventana).
pub fn band_bg(p: &Painter, w: f32, page: bool) {
    if kit::classic() {
        kit::fill(p, Rect::from_min_size(pos2(0.0, 0.0), vec2(w, 58.0)), 0, NIGHT);
        kit::fill(p, Rect::from_min_size(pos2(0.0, 57.0), vec2(w, 1.0)), 0, white(0.09));
        return;
    }
    let t = p.ctx().animate_bool_with_time(egui::Id::new("gta_band"), page, 0.18);
    let stops = BAND_PAGE.map(|(x, c)| (x, BAND_MAP.lerp_to_gamma(c, t)));
    hgrad(p, Rect::from_min_size(pos2(0.0, 0.0), vec2(w, 58.0)), &stops);
}

/// Tecla blanca con letra negra, como las del juego.
fn keycap(p: &Painter, r: Rect, s: &str, hov: bool) {
    kit::fill(p, r.expand(1.5), 5, rgba(10, 10, 16, 0.85));
    kit::fill(p, r, 4, if hov { Color32::WHITE } else { Color32::from_gray(238) });
    kit::txc(p, r, s, T(F::ArialB, r.height() * 0.68, 0.0), Color32::from_gray(12));
}

/// Mouse blanco con el botón que hay que tocar en rosa.
fn mouse_icon(p: &Painter, c: egui::Pos2, h: f32, right: bool) {
    let r = Rect::from_center_size(c, vec2((h * 0.72).round(), h));
    let round = r.width() * 0.5;
    let dark = Color32::from_rgb(16, 14, 24);
    p.rect_filled(r.expand(1.5), round + 1.5, dark);
    p.rect_filled(r, round, Color32::from_gray(238));
    let cut = r.min.y + h * 0.42;
    let mut b = Rect::from_min_max(r.min, pos2(c.x, cut));
    let mut corner = egui::CornerRadius { nw: round as u8, ..Default::default() };
    if right {
        b = b.translate(vec2(b.width(), 0.0));
        corner = egui::CornerRadius { ne: round as u8, ..Default::default() };
    }
    p.rect_filled(b, corner, Color32::from_rgb(236, 72, 153));
    p.line_segment([pos2(c.x, r.min.y), pos2(c.x, cut)], Stroke::new(1.2_f32, dark));
    p.line_segment([pos2(r.min.x, cut), pos2(r.max.x, cut)], Stroke::new(1.2_f32, dark));
}

#[allow(clippy::too_many_arguments)]
pub fn band(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    // Lo que ocupa el buscador, a la izquierda de los botones de la ventana
    search_w: f32,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let w = ctx.screen_rect().width();
    let (hh, mm) = ui_state.live_clock.unwrap_or_else(super::top_bar::local_hm);
    let time = format!("{hh:02}:{mm:02}");
    let cy = 29.0;

    let clock = Rect::from_min_size(pos2(18.0, 13.0), vec2(96.0, 32.0));
    recorder.record("#gta-clock", clock);
    egui::Area::new(egui::Id::new("gta_clock")).fixed_pos(clock.min).order(Order::Foreground).show(ctx, |ui| {
        let resp = hand(ui, clock);
        let p = ui.painter().clone();
        let col = if resp.hovered() { Color32::WHITE } else { TEXT };
        let r = kit::txl(&p, 24.0, cy, &time, T(F::V300, 21.0, 0.2), col);
        let forced = match ui_state.tod_mode {
            super::TodMode::Auto => None,
            super::TodMode::Day => Some("sun"),
            super::TodMode::Night => Some("ic_moon"),
        };
        if let Some(ic) = forced {
            kit::svg(&p, ic, Rect::from_center_size(pos2(r.max.x + 14.0, cy), vec2(14.0, 14.0)), PINK);
        }
        if resp.clicked() {
            actions.cycle_tod_mode = true;
        }
        resp.on_hover_text(i18n.ui(lang, "clock_tip"));
    });

    let (size, gap) = if w <= 1250.0 { (18.0, 22.0) } else if w <= 1500.0 { (21.0, 32.0) } else { (23.0, 42.0) };
    let t = T(F::G700, size, 0.3);
    let measure = ctx.layer_painter(egui::LayerId::background());
    let widths: Vec<f32> = GtaTab::ALL.iter().map(|g| t.width(&measure, g.name(lang)).round()).collect();
    let key_w = 22.0;
    let total = widths.iter().sum::<f32>() + gap * 5.0 + key_w * 2.0;
    let limit = w - 156.0 - search_w - 14.0 - total;
    let x0 = ((w - total) * 0.5).min(limit).max(120.0).round();
    let nav = Rect::from_min_size(pos2(x0, 8.0), vec2(total, 44.0));
    recorder.record("#gta-tabs", nav);
    egui::Area::new(egui::Id::new("gta_tabs")).fixed_pos(nav.min).order(Order::Foreground).show(ctx, |ui| {
        let p = ui.painter().clone();
        for (x, s, d) in [(x0, "Q", -1), (nav.max.x - key_w, "E", 1)] {
            let r = Rect::from_center_size(pos2(x + key_w * 0.5, cy), vec2(key_w, key_w));
            let resp = hand(ui, r.expand(4.0));
            keycap(&p, r, s, resp.hovered());
            if resp.clicked() {
                let to = ui_state.gta.tab.step(d);
                ui_state.gta.go(to);
            }
        }
        let mut x = x0 + key_w + gap;
        for (g, tw) in GtaTab::ALL.into_iter().zip(widths) {
            let hit = Rect::from_min_max(pos2(x - gap * 0.45, 8.0), pos2(x + tw + gap * 0.45, 52.0));
            let resp = hand(ui, hit);
            let on = ui_state.gta.tab == g;
            let classic = kit::classic();
            let col = if on && !classic { PINK } else if on || resp.hovered() { Color32::WHITE } else { rgba(236, 234, 242, if classic { 0.68 } else { 0.88 }) };
            let r = Rect::from_min_max(pos2(x, 8.0), pos2(x + tw, 50.0));
            kit::txc(&p, r, g.name(lang), t, col);
            if on {
                let u = Rect::from_min_max(pos2(x - 8.0, 46.0), pos2(x + tw + 8.0, 47.5));
                let no = Color32::TRANSPARENT;
                if classic {
                    let u = Rect::from_min_max(pos2(x - 4.0, 45.0), pos2(x + tw + 4.0, 47.5));
                    kit::grad(&p, u, 1, &[Grad::Linear(90.0, kit::PILL)]);
                } else {
                hgrad(&p, u, &[(0.0, no), (0.4, PINK), (0.6, PINK), (1.0, no)]);
                }
            }
            if resp.clicked() {
                ui_state.gta.go(g);
            }
            x += tw + gap;
        }
    });
}

// ---------------------------------------------------------------- barra izquierda

/// Rectángulo que ocupa la barra (para que los pines de abajo no se vean encima).
pub fn side_rect(screen: Rect, open: bool) -> Rect {
    if open {
        Rect::from_min_max(pos2(0.0, 58.0), pos2(PANEL_R, screen.max.y))
    } else {
        Rect::from_min_size(pos2(LEFT_X, 72.0), vec2(COL_W, (screen.height() - 140.0).max(300.0)))
    }
}

struct Tool {
    id: &'static str,
    icon: &'static str,
    tip: &'static str,
    on: bool,
}

/// Dónde dibujar una imagen para que lo que se ve de ella (`ink`, en fracciones) quede centrado
/// en `c` y con el mismo peso que los demás íconos.
fn even(ink: Rect, c: egui::Pos2, size: f32) -> Rect {
    let (w, h) = (ink.width().max(0.05), ink.height().max(0.05));
    let k = (size / w.max(h)).min(size * 0.88 / (w * h).sqrt());
    Rect::from_min_size(c - ink.center().to_vec2() * k, vec2(k, k))
}

/// Flechita: `a` = 0 mira a la derecha, 1 hacia abajo, -1 hacia arriba.
fn chevron(p: &Painter, c: egui::Pos2, r: f32, a: f32, w: f32, col: Color32) {
    let (s, k) = (a * std::f32::consts::FRAC_PI_2).sin_cos();
    let at = |x: f32, y: f32| c + vec2(x * k - y * s, x * s + y * k) * r;
    p.add(egui::Shape::line(vec![at(-0.45, -0.95), at(0.5, 0.0), at(-0.45, 0.95)], Stroke::new(w, col)));
}

fn hover_soft(p: &Painter, r: Rect) {
    if kit::classic() {
        return kit::fill(p, r, SMALL, white(0.08));
    }
    hgrad(p, r, &[(0.0, white(0.20)), (0.6, white(0.13)), (1.0, white(0.03))]);
}

/// Título que separa las filas dentro de un grupo.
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

#[allow(clippy::too_many_arguments)]
pub fn side_bar(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    hide_found: bool,
    visible_pois: u32,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let open = ui_state.show_categories;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let ot = ease(ctx.animate_value_with_time(egui::Id::new("gta_open_t"), open as u8 as f32, 0.24));
    let ut = ease(ctx.animate_value_with_time(egui::Id::new("gta_tools_t"), !ui_state.gta.folded as u8 as f32, 0.24));
    let area = side_rect(screen, open);
    recorder.record("#gta-side", area);

    // Columna: general, diez grupos, la flecha y siete herramientas
    let tools_n = 7.0;
    let top = 78.0 + (LIST_Y - 78.0) * ot;
    let slots = 12.0 + tools_n * ut;
    let bottom = screen.max.y - 70.0;
    let pitch = ((bottom - top) / slots).clamp(18.0, 48.0);
    let col = Rect::from_min_max(pos2(LEFT_X, top - 6.0), pos2(LEFT_X + COL_W, top + pitch * slots + 6.0));

    egui::Area::new(egui::Id::new("gta_side")).fixed_pos(area.min).order(Order::Middle).constrain(false).show(ctx, |ui| {
        ui.allocate_rect(if open { area } else { col }, Sense::click_and_drag());
        let p = ui.painter().clone();
        let dark = |a: f32| rgba(32, 32, 44, a);

        // Teclado: arriba y abajo recorren la columna, derecha abre la lista y entra
        if ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|q| (if open { area } else { col }).contains(q))) {
            ui_state.gta.map_keys = false;
        }
        ui_state.gta.in_list &= open && !ui_state.gta.map_keys;
        if !super::nav::using_keys() {
            ui_state.gta.slot = ui_state.gta.group;
        }
        let mut tap = false;
        if !ui_state.gta.map_keys && !ui_state.gta.in_list {
            use super::nav::Key;
            let last = if ui_state.gta.folded { 11 } else { 11 + tools_n as usize };
            let g = &mut ui_state.gta;
            let key = super::nav::take();
            match key {
                Some(Key::Up) => g.slot = g.slot.saturating_sub(1),
                Some(Key::Down) => g.slot = (g.slot + 1).min(last),
                Some(Key::Left) => ui_state.show_categories = false,
                Some(Key::Right | Key::Ok) if g.slot <= 10 => {
                    ui_state.show_categories = true;
                    g.in_list = true;
                }
                Some(Key::Right | Key::Ok) => tap = true,
                None => {}
            }
            if key.is_some() {
                if ui_state.gta.slot <= 10 {
                    ui_state.gta.group = ui_state.gta.slot;
                }
                ctx.request_repaint();
            }
        }
        let by_key = (super::nav::using_keys() && !ui_state.gta.map_keys && !ui_state.gta.in_list).then_some(ui_state.gta.slot);
        if kit::classic() {
            if ot < 1.0 {
                kit::fill(&p, col, ALL, rgba(13, 11, 28, 0.93 * (1.0 - ot)));
                kit::border(&p, col, ALL, white(0.12 * (1.0 - ot)));
            }
            if ot > 0.0 {
                let r = Rect::from_min_max(pos2(-4.0, 58.0), pos2(PANEL_R, screen.max.y)).translate(vec2(-60.0 * (1.0 - ot), 0.0));
                kit::fill(&p, r, 0, rgba(13, 11, 28, 0.96 * ot));
                kit::fill(&p, Rect::from_min_max(r.min, pos2(LEFT_X + COL_W + 3.0, r.max.y)), 0, rgba(0, 0, 0, 0.22 * ot));
                kit::fill(&p, Rect::from_min_max(pos2(r.max.x - 1.0, r.min.y), r.max), 0, white(0.12 * ot));
            }
        } else {
        if ot < 1.0 {
            kit::fill(&p, col, 0, dark(0.93 * (1.0 - ot)));
        }
        if ot > 0.0 {
            let r = Rect::from_min_max(pos2(0.0, 58.0), pos2(PANEL_R + 130.0, screen.max.y));
            let r = r.translate(vec2(-60.0 * (1.0 - ot), 0.0));
            hgrad(&p, r, &[(0.0, dark(0.98 * ot)), (0.45, dark(0.95 * ot)), (0.70, dark(0.82 * ot)), (0.88, dark(0.34 * ot)), (1.0, dark(0.0))]);
        }
        }

        let icon_r = |i: usize| Rect::from_min_size(pos2(LEFT_X + 8.0, top + i as f32 * pitch + 1.0), vec2(COL_W - 14.0, pitch - 3.0));
        let side = (pitch - 3.0).min(COL_W - 14.0);
        let glyph = (pitch * 0.56).clamp(11.0, 25.0);
        let mut slot = |ui: &mut Ui, i: usize, sel: bool, on: bool, tip: &str, a: f32| -> (egui::Response, egui::Pos2, Color32) {
            let r = icon_r(i);
            recorder.record(&format!(".gta-ico[{i}]"), r);
            let mut resp = hand(ui, r);
            if by_key == Some(i) {
                super::nav::force(&mut resp, tap);
            }
            let hov = resp.hovered() && (by_key.is_none() || by_key == Some(i));
            let b = Rect::from_center_size(r.center(), vec2(side, side));
            if sel && kit::classic() {
                accent(&p, b, 0);
            } else if sel {
                let g = [(0.0, (252, 252, 255, 1.0)), (0.52, (248, 248, 252, 1.0)), (1.0, (74, 76, 92, 1.0))];
                kit::grad(&p, b, 0, &[Grad::Linear(112.0, &g)]);
                p.rect_stroke(b, 0.0, Stroke::new(1.4_f32, Color32::WHITE), egui::StrokeKind::Inside);
            } else if hov {
                kit::fill(&p, b, cr(SMALL), white(0.16 * a));
            }
            if on {
                let c = if i == 1 { Color32::from_rgb(255, 118, 168) } else { Color32::from_rgb(198, 156, 246) };
                let bar = Rect::from_min_max(pos2(LEFT_X + 1.0, b.min.y), pos2(LEFT_X + 5.0, b.max.y));
                kit::fill(&p, bar, 0, c.gamma_multiply(a));
            }
            if hov {
                kit::bubble(ui.ctx(), LEFT_X + COL_W + 8.0, r.center().y, tip);
            }
            let ink = if sel && !kit::classic() { Color32::from_rgb(18, 18, 24) } else { white(if hov { a } else { 0.94 * a }) };
            (resp, b.center(), ink)
        };

        let cur = ui_state.gta.group;
        let pick = |s: &mut UiState, i: usize| {
            s.show_categories = !(open && cur == i);
            s.gta.group = i;
        };
        let (resp, c, ink) = slot(ui, 0, cur == 0, false, i18n.ui(lang, "tip_filters"), 1.0);
        kit::svg(&p, "filters", even(kit::svg_ink("filters"), c, glyph), ink);
        if resp.clicked() {
            pick(ui_state, 0);
        }
        for (n, grp) in LM_GROUPS.iter().enumerate() {
            let i = n + 1;
            let rows: Vec<usize> =
                filters.rows.iter().enumerate().filter(|(_, r)| r.group == grp.id && r.count > 0).map(|(k, _)| k).collect();
            let any = rows.iter().any(|&k| filters.is_row_on(k));
            let name = if lang.is_en() { grp.name_en } else { grp.name_es };
            let (resp, c, ink) = slot(ui, i, cur == i, any, name, 1.0);
            if let Some((tex, ink_r)) = ui_state.gta.group_icons.get(n) {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                p.image(tex.id(), even(*ink_r, c, glyph), uv, ink);
            }
            if resp.clicked() {
                pick(ui_state, i);
            }
            if resp.secondary_clicked() {
                for k in rows {
                    filters.set_row(k, !any);
                }
                actions.pois_changed = true;
            }
        }
        if ot < 1.0 {
            // Tecla que abre la lista, al lado del ícono elegido
            let c = icon_r(cur).center();
            let q = p.clone();
            let mut q2 = q.clone();
            q2.multiply_opacity(1.0 - ot);
            let kr = Rect::from_center_size(pos2(LEFT_X + COL_W + 24.0, c.y), vec2(22.0, 22.0));
            if ui_state.gta.map_keys {
                keycap(&q2, kr, "L", false);
            } else {
                keycap(&q2, kr, "", false);
                let (ink, k) = (Stroke::new(2.2_f32, Color32::from_gray(12)), kr.center());
                q2.line_segment([k - vec2(5.5, 0.0), k + vec2(5.0, 0.0)], ink);
                q2.add(egui::Shape::line(vec![k + vec2(0.8, -4.6), k + vec2(5.4, 0.0), k + vec2(0.8, 4.6)], ink));
            }
        }

        // Flecha que pliega las herramientas
        let y = icon_r(11).min.y - 2.0;
        kit::fill(&p, Rect::from_min_size(pos2(LEFT_X + 12.0, y), vec2(COL_W - 22.0, 1.0)), 0, white(0.22));
        let folded = ui_state.gta.folded;
        let tip = if folded { tr(lang, "Mostrar herramientas", "Show tools") } else { tr(lang, "Ocultar herramientas", "Hide tools") };
        let busy = folded && (ui_state.follow_player || ui_state.is_floating);
        let (resp, c, ink) = slot(ui, 11, false, busy, tip, 1.0);
        chevron(&p, c, glyph * 0.42, 1.0 - 2.0 * ut, 2.2, ink);
        // Con las herramientas plegadas el engranaje no se ve: el puntito va en la flecha
        if ut < 0.4 && ui_state.has_update() {
            super::win::upd_dot(&p, c + vec2(glyph * 0.5, -glyph * 0.42));
        }
        if resp.clicked() {
            ui_state.gta.folded = !folded;
            actions.settings_changed = true;
        }

        let tools = [
            Tool { id: "float", icon: "float", tip: "tip_float", on: ui_state.is_floating },
            Tool { id: "markers", icon: "pin", tip: "tip_markers", on: ui_state.show_markers },
            Tool { id: "follow", icon: "follow", tip: "tip_follow", on: ui_state.follow_player },
            Tool { id: "trail", icon: "trail", tip: "tip_trail", on: ui_state.show_trail },
            Tool { id: "radar", icon: "radar", tip: "tip_radar", on: ui_state.radar_enabled },
            Tool { id: "north", icon: "north", tip: "tip_north", on: false },
            Tool { id: "settings", icon: "gear", tip: "tip_settings", on: ui_state.show_settings_modal },
        ];
        for (n, tool) in tools.iter().enumerate() {
            // Al plegarse desaparecen de abajo hacia arriba
            let a = (ut * 1.6 - n as f32 * 0.6 / tools_n).clamp(0.0, 1.0);
            if a < 0.02 {
                continue;
            }
            let (resp, c, ink) = slot(ui, 12 + n, false, tool.on, i18n.ui(lang, tool.tip), a);
            kit::svg(&p, tool.icon, even(kit::svg_ink(tool.icon), c, glyph), ink);
            if tool.id == "settings" && ui_state.has_update() && a > 0.6 {
                super::win::upd_dot(&p, c + vec2(glyph * 0.5, -glyph * 0.42));
            }
            if !resp.clicked() || folded {
                continue;
            }
            match tool.id {
                "markers" => {
                    ui_state.show_markers = !ui_state.show_markers;
                    actions.pois_changed = true;
                }
                "follow" => ui_state.follow_player = !ui_state.follow_player,
                "trail" if ui.input(|i| i.modifiers.shift) => actions.clear_trail = true,
                "trail" => ui_state.show_trail = !ui_state.show_trail,
                "radar" => ui_state.radar_enabled = !ui_state.radar_enabled,
                "north" => actions.align_north = true,
                "float" => actions.toggle_floating = true,
                _ => {
                    ui_state.show_settings_modal = !ui_state.show_settings_modal;
                    ui_state.show_help_modal = false;
                }
            }
        }
        if ot < 0.02 {
            return;
        }

        // ---- título y lista
        let dx = -36.0 * (1.0 - ot);
        let mut u = ui.new_child(egui::UiBuilder::new().max_rect(area));
        u.multiply_opacity(ot);
        if !open {
            u.disable();
        }
        let ui = &mut u;
        let p = ui.painter().clone();
        let title = if cur == 0 {
            "LEONIDA".to_owned()
        } else {
            let g = &LM_GROUPS[cur - 1];
            (if lang.is_en() { g.name_en } else { g.name_es }).to_uppercase()
        };
        let mut tt = T(F::G700, 42.0, 0.3);
        while tt.width(&p, &title) > PANEL_R - 84.0 && tt.1 > 26.0 {
            tt.1 -= 2.0;
        }
        kit::txl(&p, LEFT_X + 9.0 + dx, 98.0, &title, tt, Color32::WHITE);
        let xr = Rect::from_center_size(pos2(PANEL_R - 18.0 + dx, 98.0), vec2(28.0, 28.0));
        let x = hand(ui, xr);
        chevron(&p, xr.center(), 7.0, 2.0, 2.0, white(if x.hovered() { 1.0 } else { 0.5 }));
        if x.clicked() {
            ui_state.show_categories = false;
        }
        if cur == 0 {
            // Cambio de estilo, con los colores del que se va a poner
            let r = Rect::from_min_size(pos2(xr.min.x - 86.0, 85.0), vec2(80.0, 26.0));
            let (label, stops): (_, &[(f32, kit::C4)]) = if kit::classic() {
                ("GTA", &[(0.0, (103, 63, 109, 1.0)), (0.5, (158, 82, 140, 1.0)), (1.0, (228, 108, 166, 1.0))])
            } else {
                (tr(lang, "Clásico", "Classic"), kit::PILL)
            };
            let b = hand(ui, r);
            kit::grad(&p, r, 8, &[Grad::Linear(100.0, stops)]);
            kit::border(&p, r, 8, white(if b.hovered() { 0.75 } else { 0.30 }));
            kit::txc(&p, r, label, T(F::M800, 11.5, 0.0), Color32::WHITE);
            if b.on_hover_text(tr(lang, "Cambiar el estilo", "Change the style")).clicked() {
                ui_state.switch_style(!ui_state.gta.on);
                actions.settings_changed = true;
            }
        }
        let list = Rect::from_min_max(pos2(LEFT_X + COL_W + 10.0 + dx, LIST_Y - 2.0), pos2(PANEL_R + dx, screen.max.y - 48.0));
        let over = ui.input(|i| i.pointer.secondary_clicked() && i.pointer.interact_pos().is_some_and(|q| list.contains(q)));
        if over && open {
            ui_state.show_categories = false;
        }
        let keyed = ui_state.gta.in_list;
        if keyed {
            super::nav::begin(format!("lista {cur}"));
        }
        if cur == 0 {
            general_list(ui, ui_state, lang, i18n, pois, filters, hide_found, visible_pois, list, actions);
        } else {
            group_list(ui, ui_state, lang, i18n, pois, filters, cur - 1, list, actions);
        }
        if keyed && super::nav::end(ctx) == Some(super::nav::Key::Left) {
            ui_state.gta.in_list = false;
            ctx.request_repaint();
        }
    });
}

/// Contador "1 / 11" del pie de la lista.
fn counter(p: &Painter, list: Rect, at: usize, of: usize) {
    let t = T(F::V400, 15.0, 0.0);
    let y = list.max.y + 24.0;
    let r = kit::txr(p, list.max.x - 10.0, y, &format!("/ {of}"), t, white(0.5));
    kit::txr(p, r.min.x - 5.0, y, &at.to_string(), t, Color32::WHITE);
}

#[allow(clippy::too_many_arguments)]
fn general_list(
    ui: &mut Ui,
    s: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    hide_found: bool,
    visible: u32,
    list: Rect,
    actions: &mut UiActions,
) {
    let (f, t) = total_progress(pois, filters);
    let any = filters.any_on();
    // (texto, valor, interruptor, acción)
    let mut rows: Vec<(&str, String, Option<bool>, u8)> = vec![
        (tr(lang, "Más cercano sin encontrar", "Nearest not found"), "→".into(), None, 0),
        (i18n.ui(lang, "fd_hide_found"), String::new(), Some(hide_found), 1),
        (if any { tr(lang, "Ocultar todo", "Hide all") } else { tr(lang, "Mostrar todo", "Show all") }, num(visible as usize), None, 2),
        (tr(lang, "Coleccionables", "Collectibles"), String::new(), Some(filters.collectibles_on()), 3),
    ];
    rows.extend([
        (tr(lang, "Importar progreso", "Import progress"), String::new(), None, 5),
        (tr(lang, "Exportar progreso", "Export progress"), String::new(), None, 6),
        (tr(lang, "Reiniciar progreso", "Reset progress"), String::new(), None, 7),
    ]);
    let (head, rh) = (72.0, 46.0);
    let off = super::win::scroll(ui, "gta_general", list, head + rows.len() as f32 * rh);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(list));
    u.set_clip_rect(list);
    let p = u.painter().clone();
    let y0 = list.min.y - off;
    kit::txl(&p, list.min.x + 4.0, y0 + 20.0, tr(lang, "Progreso total", "Total progress"), T(F::V400, 16.0, 0.0), TEXT);
    let pct = format!("{} / {}  {:.1} %", num(f), num(t), frac(f, t) * 100.0);
    kit::txr(&p, list.max.x - 10.0, y0 + 20.0, &pct, T(F::Semi, 13.0, 0.0), PINK);
    meter(&p, Rect::from_min_size(pos2(list.min.x + 4.0, y0 + 40.0), vec2(list.width() - 14.0, 5.0)), frac(f, t));
    line_fade(&p, list.min.x, list.max.x, y0 + head - 1.0);
    let of = rows.len();
    let mut at = 1;
    for (n, (label, val, sw, act)) in rows.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(list.min.x, y0 + head + n as f32 * rh), vec2(list.width() - 1.0, rh - 1.0));
        let resp = hand(&mut u, r);
        if resp.hovered() {
            hover_soft(&p, r);
            at = n + 1;
        }
        let ink = if resp.hovered() { Color32::WHITE } else { TEXT };
        let icon = match act {
            0 => "g_near",
            1 => "g_found",
            3 => "g_collect",
            2 if any => "g_eye_off",
            2 => "g_eye",
            5 => "g_import",
            6 => "g_export",
            _ => "g_reset",
        };
        kit::svg(&p, icon, even(kit::svg_ink(icon), pos2(r.min.x + 16.0, r.center().y), 18.0), ink);
        kit::txl(&p, r.min.x + 38.0, r.center().y, label, T(F::V400, 16.5, 0.0), ink);
        if let Some(on) = sw {
            let b = Rect::from_center_size(pos2(r.max.x - 18.0, r.center().y), vec2(18.0, 18.0));
            p.rect_stroke(b, 2.0, Stroke::new(1.6_f32, TEXT), egui::StrokeKind::Inside);
            if on {
                check(&p, b.center(), 1.1, PINK);
            }
        } else if val == "→" {
            chevron(&p, pos2(r.max.x - 18.0, r.center().y), 7.0, 0.0, 2.0, TEXT);
        } else {
            kit::txr(&p, r.max.x - 10.0, r.center().y, &val, T(F::V400, 14.5, 0.0), white(0.65));
        }
        line_fade(&p, r.min.x, r.max.x, r.max.y);
        if resp.clicked() {
            match act {
                0 => actions.find_nearest_unfound = true,
                1 => actions.toggle_hide_found = true,
                2 => {
                    filters.toggle_hide_all(pois);
                    actions.pois_changed = true;
                }
                3 => {
                    filters.toggle_collectibles();
                    actions.pois_changed = true;
                }
                5 => actions.import_progress = true,
                6 => actions.export_progress = true,
                _ => s.confirm_reset_progress = true,
            }
        }
    }
    counter(ui.painter(), list, at, of);
}

#[allow(clippy::too_many_arguments)]
fn group_list(
    ui: &mut Ui,
    s: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    pois: &PoiDatabase,
    filters: &mut FilterState,
    group: usize,
    list: Rect,
    actions: &mut UiActions,
) {
    let gid = LM_GROUPS[group].id;
    let rows: Vec<usize> =
        filters.rows.iter().enumerate().filter(|(_, r)| r.group == gid && r.count > 0).map(|(k, _)| k).collect();
    let (rh, chip_h, sec_h) = (46.0, 26.0, 54.0);
    let p0 = ui.painter().clone();
    let chip_t = T(F::V600, 12.0, 0.0);

    // Bandeja de subfiltros abierta: se acomoda antes para saber cuánto mide
    let mut chips: Vec<(Option<String>, String, Rect)> = Vec::new();
    let mut tray_h = 0.0;
    let open_cat = s.gta.open_sf.clone();
    let open_row = rows.iter().copied().find(|&k| filters.rows[k].sf.is_none() && Some(&filters.rows[k].cat) == open_cat.as_ref());
    if let Some(k) = open_row {
        let cat = &pois.categories[pois.cat_index[&filters.rows[k].cat]];
        let all = [(None, i18n.ui(lang, "fd_all").to_owned(), cat.count)];
        let subs = cat.subfilters.iter().map(|f| (Some(f.id.clone()), i18n.sf_label(lang, &f.id, &f.label).to_owned(), f.count));
        let (mut x, mut y) = (0.0_f32, 6.0_f32);
        let max = list.width() - 18.0;
        for (id, l, n) in all.into_iter().chain(subs) {
            let text = chip_t.fit(&p0, &format!("{l}  {n}"), max - 16.0);
            let w = chip_t.width(&p0, &text).round() + 16.0;
            if x > 0.0 && x + w > max {
                x = 0.0;
                y += chip_h + 4.0;
            }
            chips.push((id, text, Rect::from_min_size(pos2(x, y), vec2(w, chip_h))));
            x += w + 4.0;
        }
        tray_h = y + chip_h + 8.0;
    }
    // Títulos de sección: solo si el grupo tiene más de una
    let sec: Vec<&str> = rows.iter().map(|&k| section(&filters.rows[k].key, lang)).collect();
    let many = sec.windows(2).any(|w| w[0] != w[1]);
    let starts = |n: usize| many && !sec[n].is_empty() && (n == 0 || sec[n] != sec[n - 1]);
    let secs = (0..rows.len()).filter(|&n| starts(n)).count() as f32;

    let head = 38.0;
    let off = super::win::scroll(ui, &format!("gta_group_{gid}"), list, head + rows.len() as f32 * rh + secs * sec_h + tray_h);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(list));
    u.set_clip_rect(list);
    let p = u.painter().clone();
    let mut y = list.min.y - off;

    // Encabezado: progreso del grupo, Todos y Ninguno
    let (f, t) = group_progress(pois, filters, gid);
    let shown = if t > 0 { format!("{} / {}", num(f), num(t)) } else { num(rows.iter().map(|&k| filters.rows[k].count).sum()) };
    kit::txl(&p, list.min.x + 4.0, y + head * 0.5 - 2.0, &shown, T(F::V600, 14.0, 0.0), PINK);
    let mut right = list.max.x - 8.0;
    for (label, on) in [(i18n.ui(lang, "fd_none"), false), (i18n.ui(lang, "fd_all"), true)] {
        let bt = T(F::V600, 12.5, 0.0);
        let w = bt.width(&p, label).round() + 18.0;
        let r = Rect::from_min_size(pos2(right - w, y + 5.0), vec2(w, 24.0));
        right -= w + 4.0;
        let resp = hand(&mut u, r);
        kit::fill(&p, r, cr(SMALL), white(if resp.hovered() { 0.26 } else { 0.10 }));
        kit::txc(&p, r, label, bt, TEXT);
        if resp.clicked() {
            for &k in &rows {
                filters.set_row(k, on);
            }
            actions.pois_changed = true;
        }
    }
    line_fade(&p, list.min.x, list.max.x, y + head - 1.0);
    y += head;

    let of = rows.len();
    let mut at = 1;
    for (n, k) in rows.into_iter().enumerate() {
        if starts(n) {
            kit::txl(&p, list.min.x + 1.0, y + sec_h * 0.56, sec[n], T(F::G700, 25.0, 0.3), Color32::WHITE);
            y += sec_h;
        }
        let on = filters.is_row_on(k);
        let row = &filters.rows[k];
        let (key, cat) = (row.key.clone(), row.cat.clone());
        let r = Rect::from_min_size(pos2(list.min.x, y), vec2(list.width() - 1.0, rh - 1.0));
        y += rh;
        if r.max.y > list.min.y - 2.0 && r.min.y < list.max.y {
            let subs = if row.sf.is_none() { pois.categories[pois.cat_index[&cat]].subfilters.len() } else { 0 };
            let tour = cat == "misterios" || cat == "portal";
            let resp = hand(&mut u, r);
            // La flecha es un botón aparte: abre los subfiltros o el recorrido
            let extra = (tour || subs > 1).then(|| Rect::from_min_size(pos2(r.max.x - 36.0, r.min.y), vec2(36.0, r.height())));
            let extra_resp = extra.map(|e| hand(&mut u, e));
            let extra_hov = extra_resp.as_ref().is_some_and(|e| e.hovered());
            let hov = resp.hovered() || extra_hov;
            if hov {
                hover_soft(&p, r);
                at = n + 1;
            }
            let ink = if hov || on { Color32::WHITE } else { rgba(226, 226, 236, 0.60) };
            let tint = if on || hov { Color32::WHITE } else { white(0.45) };
            if on {
                kit::fill(&p, Rect::from_min_size(r.min + vec2(0.0, 6.0), vec2(3.0, r.height() - 12.0)), 0, Color32::from_rgb(198, 156, 246));
            }
            thumb(&p, s, &key, Rect::from_center_size(pos2(r.min.x + 27.0, r.center().y), vec2(32.0, 32.0)), tint);
            let cy = r.center().y;
            let tr_ok = trackable(pois, &cat);
            let count = if tr_ok { format!("{}/{}", row.found, row.count) } else { num(row.count) };
            let right = extra.map_or(r.max.x - 10.0, |e| e.min.x - 2.0);
            let right = kit::txr(&p, right, cy, &count, T(F::V400, 13.5, 0.0), white(if on || hov { 0.75 } else { 0.45 })).min.x;
            let lx = r.min.x + 52.0;
            let label = if lang.is_en() { &row.label_en } else { &row.label };
            let room = right - 8.0 - lx;
            let mut lt = T(F::V400, 17.0, 0.0);
            while lt.width(&p, label) > room && lt.1 > 13.5 {
                lt.1 -= 0.5;
            }
            kit::txl(&p, lx, cy, &lt.fit(&p, label, room), lt, ink);
            if let Some(e) = extra {
                let a = if open_row == Some(k) { 1.0 } else { 0.0 };
                chevron(&p, e.center(), 7.0, a, 2.0, if extra_hov { PINK } else { ink });
            }
            line_fade(&p, r.min.x, r.max.x, r.max.y);
            if extra_resp.is_some_and(|e| e.clicked()) {
                if cat == "portal" {
                    filters.enabled_cats.insert(cat.clone());
                    actions.pois_changed = true;
                    actions.start_portal_tour = true;
                } else if tour {
                    actions.open_mystery_chain = Some(key.clone());
                } else {
                    s.gta.open_sf = if open_row == Some(k) { None } else { Some(cat.clone()) };
                }
            } else if resp.clicked() {
                filters.set_row(k, !on);
                actions.pois_changed = true;
            }
        }
        if open_row == Some(k) {
            for (id, text, chip) in &chips {
                let c = chip.translate(vec2(list.min.x + 4.0, y));
                let resp = hand(&mut u, c);
                let sel = filters.is_row_on(k)
                    && match id {
                        Some(v) => filters.sub_on(&cat, v),
                        None => !filters.active_subfilter.contains_key(&cat),
                    };
                let ink = if sel {
                    accent(&p, c, 0)
                } else {
                    kit::fill(&p, c, cr(SMALL), white(if resp.hovered() { 0.26 } else { 0.10 }));
                    TEXT
                };
                kit::txc(&p, c, text, chip_t, ink);
                if resp.clicked() {
                    filters.toggle_sub(&pois.categories[pois.cat_index[&cat]], id.as_deref());
                    actions.pois_changed = true;
                }
            }
            y += tray_h;
        }
    }
    counter(ui.painter(), list, at, of);
}

// ---------------------------------------------------------------- páginas

pub struct PageData<'a> {
    pub pois: &'a PoiDatabase,
    pub chains: &'a ChainIndex,
    pub found: &'a HashSet<String>,
    pub counties: &'a CountyData,
    pub on_ready: &'a Arc<dyn Fn() + Send + Sync>,
    pub markers: usize,
}

/// Foto recortada para llenar la caja (`Stretch=FILL`). Devuelve si se dibujó.
fn cover(p: &Painter, s: &mut UiState, d: &PageData, img: &str, r: Rect, tint: Color32, round: CornerRadius) -> bool {
    let Some(cache) = s.gta.thumbs.as_mut() else { return false };
    let cb = d.on_ready.clone();
    let PhotoStatus::Ready(tex, sz) = cache.get_or_request(img, move || cb()) else { return false };
    let (iw, ih) = (sz[0].max(1) as f32, sz[1].max(1) as f32);
    let k = (r.width() / iw).max(r.height() / ih);
    let (u, v) = (r.width() / (iw * k), r.height() / (ih * k));
    let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(u, v));
    kit::image_rect(p, r, cr(round), tex.id(), uv, tint);
    true
}

/// Banda oscura del pie de las tarjetas (`TILE_BANNER_GRADIENT`).
fn banner(p: &Painter, r: Rect, round: CornerRadius) {
    let c = |a| if kit::classic() { (16, 12, 34, a) } else { (22, 27, 40, a) };
    kit::grad(p, r, cr(round), &[Grad::Linear(90.0, &[(0.0, c(0.96)), (0.34, c(0.96)), (1.0, c(0.62))])]);
}

pub fn view_key(idx: usize) -> String {
    format!("vista:{idx}")
}

/// Foto de un lugar: la suya, o una vista del mapa en ese punto si no tiene o si la que tiene
/// es la misma para toda la categoría. Devuelve (se dibujó, es una vista).
fn place_photo(p: &Painter, s: &mut UiState, d: &PageData, key: &str, idx: usize, r: Rect, tint: Color32, round: CornerRadius) -> (bool, bool) {
    if s.gta.generic.is_none() {
        let mut n: std::collections::HashMap<&str, usize> = Default::default();
        for it in d.pois.items.iter().filter(|i| i.c != "cartas") {
            *n.entry(it.img.as_deref().unwrap_or("")).or_default() += 1;
        }
        s.gta.generic = Some(n.into_iter().filter(|(k, v)| !k.is_empty() && !k.starts_with("mod_veh_") && *v >= 5).map(|(k, _)| k.to_owned()).collect());
    }
    // Primero la foto que puso el usuario en ese lugar
    let id = &d.pois.items[idx].id;
    let mine = s.gta.thumbs.as_ref().is_some_and(|c| c.has_user_photo(id)).then(|| crate::photos::user_photo_key(id));
    let own = mine.or_else(|| d.pois.items[idx].img.clone().filter(|i| d.pois.items[idx].c != "atms" && !s.gta.generic.as_ref().is_some_and(|g| g.contains(i))));
    if let Some(img) = own {
        // En grande se pide la foto entera; mientras carga queda la chica
        let small = cover(p, s, d, &img, r, tint, round);
        return ((r.width() > 480.0 && cover(p, s, d, &format!("grande:{img}"), r, tint, round)) || small, false);
    }
    let Some((tex, sz)) = s.gta.thumbs.as_mut().and_then(|c| c.peek(&view_key(idx))) else {
        if !s.gta.views_wanted.contains(&idx) {
            s.gta.views_wanted.push(idx);
            p.ctx().request_repaint();
        }
        return (false, true);
    };
    let k = (r.width() / sz[0] as f32).max(r.height() / sz[1] as f32);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(r.width() / (sz[0] as f32 * k), r.height() / (sz[1] as f32 * k)));
    kit::image_rect(p, r, cr(round), tex.id(), uv, tint);
    let m = (r.width() * 0.13).clamp(26.0, 44.0);
    p.circle_filled(r.center(), m * 0.72, rgba(20, 18, 30, 0.62));
    p.circle_stroke(r.center(), m * 0.72, Stroke::new(1.5_f32, white(0.75)));
    thumb(p, s, key, Rect::from_center_size(r.center(), vec2(m, m)), tint);
    (true, true)
}

/// Tipos de armas y vehículos, en el orden en que se muestran.
const TYPES: [(&str, &str, &str); 24] = [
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
    ("", "", ""),
];

fn frame(p: &Painter, r: Rect, hov: bool, sel: bool) {
    let c = cr(ALL);
    if sel {
        p.rect_stroke(r, c, Stroke::new(3.0_f32, Color32::WHITE), egui::StrokeKind::Outside);
    } else if hov {
        p.rect_stroke(r, c, Stroke::new(2.0_f32, white(0.55)), egui::StrokeKind::Outside);
    } else {
        kit::border(p, r, c, white(0.14));
    }
}

fn button(ui: &mut Ui, p: &Painter, r: Rect, label: &str, main: bool) -> bool {
    let resp = hand(ui, r);
    let hov = resp.hovered();
    let ink = if main && !hov {
        accent(p, r, 2)
    } else {
        kit::fill(p, r, if kit::classic() { SMALL } else { CornerRadius::same(2) }, if hov { Color32::WHITE } else { white(0.13) });
        if hov { INK } else { Color32::WHITE }
    };
    kit::txc(p, r, label, T(F::G700, 17.0, 0.3), ink);
    resp.clicked()
}

fn show_on_map(s: &mut UiState, filters: &mut FilterState, pois: &PoiDatabase, idx: usize, actions: &mut UiActions) {
    filters.show_poi(&pois.items[idx]);
    actions.pois_changed = true;
    actions.select_poi = Some(idx);
    actions.fly_to_poi = Some(idx);
    s.gta.tab = GtaTab::Map;
}

/// Fondo violeta de las páginas, con los colores medidos en las esquinas del menú del juego.
fn page_bg(p: &Painter, r: Rect) {
    if kit::classic() {
        kit::grad(p, r, 0, &[Grad::Linear(165.0, &[(0.0, (24, 17, 48, 1.0)), (0.5, (15, 12, 32, 1.0)), (1.0, (12, 10, 26, 1.0))])]);
        return;
    }
    const C: [[(u8, u8, u8); 3]; 2] = [[(91, 59, 100), (125, 71, 122), (143, 79, 133)], [(66, 42, 78), (79, 49, 90), (103, 63, 109)]];
    let mix = |a: (u8, u8, u8), b: (u8, u8, u8), t: f32| {
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
    };
    let mut m = egui::Mesh::default();
    const N: u32 = 12;
    for y in 0..=N {
        for x in 0..=N {
            let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
            let row = |k: usize| if u < 0.5 { mix(C[k][0], C[k][1], u * 2.0) } else { mix(C[k][1], C[k][2], u * 2.0 - 1.0) };
            let c = mix(row(0), row(1), v);
            m.colored_vertex(r.min + r.size() * vec2(u, v), Color32::from_rgb(c.0, c.1, c.2));
            if x > 0 && y > 0 {
                let i = y * (N + 1) + x;
                m.add_triangle(i - N - 2, i - N - 1, i);
                m.add_triangle(i - N - 2, i, i - 1);
            }
        }
    }
    p.add(m);
}

/// Condados, Informe y Progreso: tapan el mapa debajo de la barra de arriba.
pub fn page(
    ctx: &egui::Context,
    s: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    filters: &mut FilterState,
    d: &PageData,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    let screen = ctx.screen_rect();
    let area = Rect::from_min_max(pos2(0.0, 58.0), screen.max);
    recorder.record("#gta-page", area);
    egui::Area::new(egui::Id::new("gta_page")).fixed_pos(area.min).order(Order::Middle).constrain(false).show(ctx, |ui| {
        ui.allocate_rect(area, Sense::click_and_drag());
        let p = ui.painter().clone();
        page_bg(&p, area);
        let k = (area.width() / 1600.0).min(area.height() / 842.0).clamp(0.6, 1.5);
        super::nav::begin(format!("{:?} {:?} {} {} {:?}", s.gta.tab, s.gta.prog_group, s.gta.prog_stats, s.gta.prog_trophies, s.gta.brief));
        match s.gta.tab {
            GtaTab::Counties => counties_page(ui, &p, s, lang, i18n, d, area, k, actions),
            GtaTab::Brief => brief_page(ui, &p, s, lang, i18n, filters, d, area, k, actions),
            _ if s.gta.prog_trophies => trophies::page(ui, &p, s, lang, d, area, k, actions),
            _ if s.gta.prog_stats => stats_page(ui, &p, s, lang, filters, d, area, k),
            _ => match s.gta.prog_group {
                Some(g) => grid_page(ui, &p, s, lang, i18n, filters, d, g, area, k, actions),
                None => tiles_page(ui, &p, s, lang, filters, d, area, k),
            },
        }
        super::nav::end(ctx);
        // Ayudas de abajo a la derecha
        let t = T(F::V400, (15.0 * k).max(12.0), 0.0);
        let cy = area.max.y - 26.0 * k;
        let mut x = area.max.x - 40.0 * k;
        let keys = super::nav::using_keys();
        for (key, label, back) in [("Esc", tr(lang, "Volver", "Back"), true), ("Enter", tr(lang, "Seleccionar", "Select"), false)] {
            let kw = if keys { T(F::ArialB, 12.0, 0.0).width(&p, key) + 12.0 } else { 16.0 };
            let w = kw + 8.0 + t.width(&p, label);
            let r = Rect::from_min_max(pos2(x - w, cy - 10.0), pos2(x, cy + 10.0));
            let hov = back && {
                let resp = ui.allocate_rect(r.expand(4.0), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                if resp.clicked() {
                    s.gta.back();
                }
                resp.hovered()
            };
            if keys {
                keycap(&p, Rect::from_min_size(pos2(r.min.x, cy - 9.0), vec2(kw, 18.0)), key, hov);
            } else {
                mouse_icon(&p, pos2(r.min.x + kw * 0.5, cy), 21.0, back);
            }
            kit::txl(&p, r.min.x + kw + 8.0, cy, label, t, if hov { Color32::WHITE } else { TEXT });
            x = r.min.x - 22.0 * k;
        }
    });
}

/// Foto de un lugar de cada condado (todas ya vienen con la app).
const COUNTY_IMG: [(&str, &str); 5] = [
    ("vicedale", "c194f51b16c0b6e2.jpg"),
    ("kelly", "860a0c404d91801d.jpg"),
    ("lummox", "7ef80f4e1f124566.jpg"),
    ("leonard", "8e254aaaa49767d5.jpg"),
    ("mariana", "5f74e238517d0540.jpg"),
];

#[allow(clippy::too_many_arguments)]
fn counties_page(ui: &mut Ui, p: &Painter, s: &mut UiState, lang: Lang, i18n: &I18n, d: &PageData, area: Rect, k: f32, actions: &mut UiActions) {
    if s.gta.county_of.is_none() {
        let v = d.pois.items.iter().map(|i| d.counties.index_at(i.x, i.y).map_or(255, |c| c as u8)).collect();
        s.gta.county_of = Some(v);
    }
    let n = d.counties.counties.len().max(1);
    let gap = 8.0;
    let margin = 40.0 * k;
    let w = ((area.width() - margin * 2.0 - gap * (n as f32 - 1.0)) / n as f32).floor();
    let h = (690.0 * k).min(area.height() - 48.0).round();
    let y = (area.center().y - h * 0.5).round();
    let of = s.gta.county_of.take().unwrap_or_default();
    for (ci, co) in d.counties.counties.iter().enumerate() {
        let r = Rect::from_min_size(pos2((area.min.x + margin + ci as f32 * (w + gap)).round(), y), vec2(w, h));
        let (mut f, mut t) = (0, 0);
        for (it, &c) in d.pois.items.iter().zip(&of) {
            if c as usize == ci && trackable(d.pois, &it.c) {
                t += 1;
                f += d.found.contains(&it.id) as usize;
            }
        }
        let photo = Rect::from_min_size(r.min, vec2(w, (h * 0.40).round()));
        kit::fill(p, r, cr(ALL), card(rgba(20, 25, 38, 0.80)));
        let resp = hand(ui, photo);
        let img = COUNTY_IMG.iter().find(|c| c.0 == co.id).map(|c| c.1);
        if let Some(m) = img {
            cover(p, s, d, m, photo, Color32::WHITE, TOP);
        }
        let bh = (78.0 * k).round();
        let b = Rect::from_min_max(pos2(r.min.x, photo.max.y - bh), photo.max);
        banner(p, b, CornerRadius::ZERO);
        let x = r.min.x + 16.0 * k;
        let tt = T(F::G700, 29.0 * k, 0.3);
        let name = i18n.poi(lang, &co.short).to_uppercase();
        kit::txl(p, x, b.min.y + bh * 0.36, &tt.fit(p, &name, w - 32.0 * k), tt, Color32::WHITE);
        let small = T(F::Semi, (13.0 * k).max(11.0), 0.0);
        kit::txl(p, x, b.min.y + bh * 0.72, &format!("{} / {}", num(f), num(t)), small, PINK);
        meter(p, Rect::from_min_max(pos2(r.min.x, photo.max.y - 4.0), photo.max), frac(f, t));
        if resp.clicked() {
            actions.jump_county = Some(co.id.clone());
        }
        // Lugares del condado
        let list = Rect::from_min_max(pos2(r.min.x, photo.max.y + 2.0), r.max);
        let rh = (30.0 * k).max(25.0).round();
        let off = super::win::scroll(ui, &format!("gta_county_{ci}"), list, co.places.len() as f32 * rh);
        let mut u = ui.new_child(egui::UiBuilder::new().max_rect(list));
        u.set_clip_rect(list);
        let q = u.painter().clone();
        for (i, pl) in co.places.iter().enumerate() {
            let row = Rect::from_min_size(pos2(list.min.x, list.min.y - off + i as f32 * rh), vec2(w - 7.0, rh - 1.0));
            if row.max.y < list.min.y || row.min.y > list.max.y {
                continue;
            }
            let resp = hand(&mut u, row);
            if resp.hovered() {
                hover_soft(&q, row);
            }
            let ink = if resp.hovered() { Color32::WHITE } else { TEXT };
            let nt = T(F::Semi, (13.5 * k).max(12.0), 0.0);
            kit::txl(&q, x, row.center().y, &nt.fit(&q, &pl.name, w - 32.0 * k), nt, ink);
            line_fade(&q, row.min.x, row.max.x, row.max.y);
            if resp.clicked() {
                actions.fly_to_world = Some((glam::Vec3::new(pl.x, 0.0, -pl.y), pl.d.min(1800.0)));
            }
        }
        frame(p, r, resp.hovered(), false);
    }
    s.gta.county_of = Some(of);
}

/// Foto de cada tarjeta grande: las del menú de Progreso del juego (vienen achatadas a lo ancho)
/// y, para Misterios, un cartel de noche con el lado que se muestra.
fn tile_image(p: &Painter, s: &mut UiState, d: &PageData, gid: &str, r: Rect) -> bool {
    let (img, crop) = match gid {
        "story" => ("a03ed4cc18740231.jpg", None),
        "activities" => ("d849462bf54211db.jpg", None),
        "mysteries" => ("grande:7ef80f4e1f124566.jpg", Some(0.66)),
        "exploration" => ("18c0f60e28e0cfee.jpg", None),
        "opportunities" => ("ee500b63568f2389.jpg", None),
        "vehicles" => ("e6d0bb82025f66e8.jpg", None),
        "weapons" => ("9c9437c0b7fc643a.jpg", None),
        "customization" => ("c61d96a4f463c5ce.jpg", None),
        _ => ("62c08037bc75cc6c.jpg", None),
    };
    let Some(cache) = s.gta.thumbs.as_mut() else { return false };
    let cb = d.on_ready.clone();
    let PhotoStatus::Ready(tex, sz) = cache.get_or_request(img, move || cb()) else { return false };
    let mut uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if let Some(cx) = crop {
        let w = r.aspect_ratio() * sz[1] as f32 / sz[0].max(1) as f32;
        uv = Rect::from_center_size(pos2(cx, 0.5), vec2(w, 1.0));
    }
    kit::image_rect(p, r, cr(ALL), tex.id(), uv, Color32::WHITE);
    true
}

#[allow(clippy::too_many_arguments)]
fn tiles_page(ui: &mut Ui, p: &Painter, s: &mut UiState, lang: Lang, filters: &FilterState, d: &PageData, area: Rect, k: f32) {
    let groups: Vec<(usize, usize, usize)> = LM_GROUPS
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let (f, t) = group_progress(d.pois, filters, g.id);
            (i, f, t)
        })
        .filter(|g| g.2 > 0)
        .collect();
    // 960 × 1442 y 16 de separación sobre un lienzo de 3840
    let (tw, th, gap) = ((400.0 * k).round(), (601.0 * k).round(), 8.0);
    let x0 = area.min.x + 27.0 * k;
    let y = (area.min.y + (area.height() - th - 46.0 * k) * 0.5).round();
    let total = (groups.len() + 2) as f32 * (tw + gap) - gap + 54.0 * k;
    let max = (total - area.width()).max(0.0);
    let id = egui::Id::new("gta_tiles_off");
    let mut off: f32 = ui.data(|m| m.get_temp(id)).unwrap_or(0.0);
    off -= ui.input(|i| i.smooth_scroll_delta.y + i.smooth_scroll_delta.x) + super::win::drag_scroll(ui, id, area).x;
    off = off.clamp(0.0, max);
    ui.data_mut(|m| m.insert_temp(id, off));

    let mut hovered = None;
    let (f_all, t_all) = total_progress(d.pois, filters);
    for n in 0..groups.len() + 2 {
        let r = Rect::from_min_size(pos2((x0 + n as f32 * (tw + gap) - off).round(), y), vec2(tw, th));
        if r.max.x < area.min.x || r.min.x > area.max.x {
            continue;
        }
        let resp = hand(ui, r);
        let (title, f, t, g) = if n == 0 {
            (tr(lang, "Estadísticas", "Stats"), f_all, t_all, None)
        } else if n == 1 {
            (tr(lang, "Trofeos", "Trophies"), crate::trophies::earned(d.found), crate::trophies::ALL.len(), None)
        } else {
            let (i, f, t) = groups[n - 2];
            (if lang.is_en() { LM_GROUPS[i].name_en } else { LM_GROUPS[i].name_es }, f, t, Some(i))
        };
        kit::grad(p, r, cr(ALL), &[Grad::Linear(155.0, &[(0.0, (72, 48, 88, 1.0)), (1.0, (38, 33, 54, 1.0))])]);
        let drawn = g.is_some_and(|i| tile_image(p, s, d, LM_GROUPS[i].id, r));
        if let Some(i) = g {
            if !drawn {
                thumb(p, s, &format!("group:{}", LM_GROUPS[i].id), Rect::from_center_size(r.center(), vec2(64.0, 64.0) * k), white(0.8));
            }
        } else if n == 1 {
            trophies::tile(p, s, d, r, (58.0 * k).round());
        } else {
            // Estadísticas: el porcentaje total, en grande
            let c = pos2(r.center().x, r.min.y + th * 0.40);
            let rad = 104.0 * k;
            ring(p, c, rad, 9.0 * k, frac(f, t));
            let big = format!("{:.1}%", frac(f, t) * 100.0);
            kit::txc(p, Rect::from_center_size(c, vec2(rad * 2.0, 40.0)), &big, T(F::G700, 56.0 * k, 0.0), Color32::WHITE);
            let sub = tr(lang, "Progreso total", "Total progress");
            kit::txc(p, Rect::from_center_size(pos2(c.x, c.y + rad + 34.0 * k), vec2(tw, 20.0)), sub, T(F::Semi, 16.0 * k, 0.0), TEXT);
        }
        if !resp.hovered() {
            kit::fill(p, r, cr(ALL), rgba(20, 18, 30, 0.14));
        }
        let bh = (58.0 * k).round();
        let b = Rect::from_min_max(pos2(r.min.x, r.max.y - bh), r.max);
        kit::fill(p, b, cr(LOW), rgba(24, 23, 38, 0.86));
        let cy = b.center().y - 2.0;
        let nt = T(F::V400, (16.0 * k).max(11.0), 0.0);
        let left = kit::txr(p, r.max.x - 16.0 * k, cy, &format!("{} / {}", num(f), num(t)), nt, white(0.8)).min.x;
        let x = r.min.x + 16.0 * k;
        let tt = T(F::G700, 27.0 * k, 0.3);
        kit::txl(p, x, cy, &tt.fit(p, &title.to_uppercase(), left - 10.0 - x), tt, Color32::WHITE);
        foot_meter(p, r, frac(f, t));
        frame(p, r, false, resp.hovered());
        if resp.hovered() {
            hovered = Some(n);
        }
        if resp.clicked() {
            match g {
                Some(i) => {
                    s.gta.prog_group = Some(i);
                    s.gta.prog_row = None;
                    s.gta.prog_folded = false;
                    s.gta.prog_type = None;
                    s.gta.prog_sel = None;
                }
                None if n == 1 => s.gta.prog_trophies = true,
                None => s.gta.prog_stats = true,
            }
        }
    }
    let first = ((off / (tw + gap)).round() as usize).min(groups.len() + 1);
    let nt = T(F::Semi, (17.0 * k).max(12.0), 0.0);
    let cy = y + th + 25.0 * k;
    let a = kit::txl(p, x0, cy, &(hovered.unwrap_or(first) + 1).to_string(), nt, Color32::WHITE);
    kit::txl(p, a.max.x + 6.0, cy, &format!("/ {}", groups.len() + 2), nt, white(0.5));
}

fn ring(p: &Painter, c: egui::Pos2, r: f32, w: f32, f: f32) {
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

/// Migas y título grande, como `GRD_MenuHeader`. Devuelve la `y` donde sigue el contenido.
fn header(ui: &mut Ui, p: &Painter, s: &mut UiState, area: Rect, k: f32, crumb: Option<&str>, title: &str) -> f32 {
    let x = area.min.x + 40.0 * k;
    let mut y = area.min.y + 26.0 * k;
    if let Some(c) = crumb {
        let t = T(F::G600, 19.0 * k, 0.3);
        let w = t.width(p, c) + 24.0;
        let r = Rect::from_min_size(pos2(x, y - 2.0), vec2(w, 24.0 * k));
        let resp = hand(ui, r);
        let col = if resp.hovered() { PINK } else { white(0.6) };
        kit::txl(p, x, r.center().y, &format!("‹ {c}"), t, col);
        if resp.clicked() {
            s.gta.back();
        }
        y += 24.0 * k;
    }
    kit::txl(p, x, y + 22.0 * k, title, T(F::G700, 46.0 * k, 0.4), Color32::WHITE);
    y + 56.0 * k
}

#[allow(clippy::too_many_arguments)]
fn stats_page(ui: &mut Ui, p: &Painter, s: &mut UiState, lang: Lang, filters: &FilterState, d: &PageData, area: Rect, k: f32) {
    let y0 = header(ui, p, s, area, k, Some(tr(lang, "PROGRESO", "PROGRESS")), tr(lang, "ESTADÍSTICAS", "STATS"));
    let x = area.min.x + 40.0 * k;
    let (f, t) = total_progress(d.pois, filters);
    let left_w = 400.0 * k;
    let facts = [
        (tr(lang, "Encontrados", "Found"), num(f)),
        (tr(lang, "Te faltan", "Still to find"), num(t - f)),
        (tr(lang, "Marcadores propios", "Your own markers"), num(d.markers)),
        (tr(lang, "Notas", "Notes"), num(s.poi_notes_draft.values().filter(|n| !n.trim().is_empty()).count())),
        (tr(lang, "Lugares en el mapa", "Places on the map"), num(d.pois.items.len())),
    ];
    let c = pos2(x + left_w * 0.5, y0 + 150.0 * k);
    ring(p, c, 116.0 * k, 10.0 * k, frac(f, t));
    let big = format!("{:.1}%", frac(f, t) * 100.0);
    kit::txc(p, Rect::from_center_size(c, vec2(220.0 * k, 50.0)), &big, T(F::G700, 60.0 * k, 0.0), Color32::WHITE);
    let rh = (44.0 * k).round();
    let nt = T(F::Semi, (15.0 * k).max(11.5), 0.0);
    for (i, (l, v)) in facts.iter().enumerate() {
        let cy = y0 + 312.0 * k + (i as f32 + 0.5) * rh;
        kit::txl(p, x, cy, l, nt, TEXT);
        kit::txr(p, x + left_w, cy, v, T(F::Bold, nt.1, 0.0), PINK);
        line_fade(p, x, x + left_w, (cy + rh * 0.5).round());
    }
    // Una barra por cada cosa que se puede completar
    let rows: Vec<usize> = LM_GROUPS
        .iter()
        .flat_map(|g| filters.rows.iter().enumerate().filter(move |(_, r)| r.group == g.id))
        .filter(|(_, r)| r.count > 0 && trackable(d.pois, &r.cat))
        .map(|(i, _)| i)
        .collect();
    let body = Rect::from_min_max(pos2(x + left_w + 60.0 * k, y0), pos2(area.max.x - 40.0 * k, area.max.y - 24.0 * k));
    let off = super::win::scroll(ui, "gta_stats", body, rows.len().div_ceil(2) as f32 * rh);
    let q = p.with_clip_rect(body);
    let cw = (body.width() - 40.0 * k) * 0.5;
    for (n, i) in rows.into_iter().enumerate() {
        let row = &filters.rows[i];
        let at = pos2(body.min.x + (n % 2) as f32 * (cw + 26.0 * k), body.min.y - off + (n / 2) as f32 * rh);
        if at.y > body.max.y || at.y + rh < body.min.y {
            continue;
        }
        let cy = at.y + rh * 0.42;
        thumb(&q, s, &row.key, Rect::from_center_size(pos2(at.x + 14.0 * k, cy + 3.0), vec2(27.0, 27.0) * k), Color32::WHITE);
        let vx = kit::txr(&q, at.x + cw, cy, &format!("{} / {}", num(row.found), num(row.count)), nt, if row.found == row.count { ACCENT_TEAL_TEXT } else { white(0.75) }).min.x;
        let label = if lang.is_en() { &row.label_en } else { &row.label };
        kit::txl(&q, at.x + 38.0 * k, cy, &nt.fit(&q, label, vx - at.x - 48.0 * k), nt, TEXT);
        meter(&q, Rect::from_min_max(pos2(at.x + 38.0 * k, at.y + rh - 9.0), pos2(at.x + cw, at.y + rh - 6.0)), frac(row.found, row.count));
    }
}

#[allow(clippy::too_many_arguments)]
fn grid_page(
    ui: &mut Ui,
    p: &Painter,
    s: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    filters: &mut FilterState,
    d: &PageData,
    group: usize,
    area: Rect,
    k: f32,
    actions: &mut UiActions,
) {
    let grp = &LM_GROUPS[group];
    let title = (if lang.is_en() { grp.name_en } else { grp.name_es }).to_uppercase();
    let y0 = header(ui, p, s, area, k, Some(tr(lang, "PROGRESO", "PROGRESS")), &title);
    let rows: Vec<usize> = filters
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.group == grp.id && r.count > 0 && trackable(d.pois, &r.cat))
        .map(|(i, _)| i)
        .collect();
    let Some(&first) = rows.first() else { return };
    let cur = s.gta.prog_row.filter(|r| rows.contains(r)).unwrap_or(first);
    let bottom = area.max.y - 52.0 * k;
    let x = area.min.x + 40.0 * k;

    // Índice de la izquierda
    let index = Rect::from_min_max(pos2(x, y0), pos2(x + 300.0 * k, bottom));
    let rh = (44.0 * k).round();
    if let Some(i) = s.gta.ask_row.take().and_then(|a| rows.iter().copied().find(|&i| filters.rows[i].key == a)) {
        s.gta.prog_row = Some(i);
        s.gta.prog_sel = None;
        ui.ctx().request_repaint();
    }
    if s.gta.items.as_ref().map(|v| v.0) != Some(cur) {
        let v = (0..d.pois.items.len()).filter(|&i| filters.row_index_of(&d.pois.items[i]) == Some(cur)).collect();
        s.gta.items = Some((cur, v));
    }
    let all = s.gta.items.take().map(|v| v.1).unwrap_or_default();
    // Dentro de la fila elegida: tipos de arma o vehículo, o los subfiltros de la categoría
    let kind = |i: usize| {
        let it = &d.pois.items[i];
        it.ty.as_deref().or(if filters.rows[cur].sf.is_none() { it.sf.as_deref() } else { None })
    };
    let count = |t: &str| {
        all.iter().filter(|&&i| kind(i) == Some(t)).fold((0, 0), |a, &i| (a.0 + d.found.contains(&d.pois.items[i].id) as usize, a.1 + 1))
    };
    let cat = &d.pois.categories[d.pois.cat_index[&filters.rows[cur].cat]];
    let mut kinds: Vec<(String, String, (usize, usize))> = if all.iter().any(|&i| d.pois.items[i].ty.is_some()) {
        TYPES.iter().map(|t| (t.0.to_owned(), if lang.is_en() { t.2 } else { t.1 }.to_owned(), count(t.0))).collect()
    } else {
        cat.subfilters.iter().map(|f| (f.id.clone(), i18n.sf_label(lang, &f.id, &f.label).to_owned(), count(&f.id))).collect()
    };
    kinds.retain(|v| v.2.1 > 0);
    if kinds.len() < 2 {
        kinds.clear();
    }
    if s.gta.foldable.len() != filters.rows.len() {
        let mut subs: Vec<HashSet<&str>> = vec![HashSet::new(); filters.rows.len()];
        for it in &d.pois.items {
            let Some(r) = filters.row_index_of(it) else { continue };
            if let Some(t) = it.ty.as_deref().or(if filters.rows[r].sf.is_none() { it.sf.as_deref() } else { None }) {
                subs[r].insert(t);
            }
        }
        s.gta.foldable = subs.iter().map(|v| v.len() > 1).collect();
    }
    if s.gta.prog_folded {
        kinds.clear();
    }
    let ty = s.gta.prog_type.clone().filter(|t| kinds.iter().any(|v| v.0 == *t));
    let mut pick: Option<(usize, Option<String>)> = None;
    let off = super::win::scroll(ui, &format!("gta_index_{group}"), index, (rows.len() + kinds.len()) as f32 * rh);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(index));
    u.set_clip_rect(index);
    let q = u.painter().clone();
    let mut slot = Rect::from_min_size(pos2(index.min.x, index.min.y - off), vec2(index.width() - 7.0, rh - 1.0));
    for &i in &rows {
        let row = &filters.rows[i];
        let val = format!("{}/{}", row.found, row.count);
        if index_row(&mut u, &q, slot, k, i == cur && ty.is_none(), (if lang.is_en() { &row.label_en } else { &row.label }, &val), s.gta.foldable[i].then_some(i == cur && !s.gta.prog_folded)) {
            pick = Some((i, None));
        }
        slot = slot.translate(vec2(0.0, rh));
        for (id, label, (f, t)) in kinds.iter().filter(|_| i == cur) {
            let r = Rect::from_min_max(slot.min + vec2(16.0 * k, 0.0), slot.max);
            if index_row(&mut u, &q, r, k, ty.as_ref() == Some(id), (label, &format!("{f}/{t}")), None) {
                pick = Some((i, Some(id.clone())));
            }
            slot = slot.translate(vec2(0.0, rh));
        }
    }
    let items: Vec<usize> = match &ty {
        Some(t) => all.iter().copied().filter(|&i| kind(i) == Some(t.as_str())).collect(),
        None => all.clone(),
    };
    let pick_done = pick.is_some();
    if let Some((row, t)) = pick {
        // Tocar la que ya está elegida la cierra o la vuelve a abrir
        s.gta.prog_folded = row == cur && t.is_none() && !s.gta.prog_folded;
        s.gta.prog_row = Some(row);
        s.gta.prog_type = t;
        s.gta.prog_sel = None;
    }
    // Los nombres repetidos llevan también la zona
    let mut seen: std::collections::HashMap<&str, usize> = Default::default();
    for &i in &all {
        *seen.entry(d.pois.items[i].n.as_str()).or_default() += 1;
    }

    // Cuadrícula de 600 × 336 (sobre 3840)
    let info_w = 400.0 * k;
    let grid = Rect::from_min_max(pos2(index.max.x + 24.0 * k, y0), pos2(area.max.x - 40.0 * k - info_w - 28.0 * k, bottom));
    let cards = items.first().is_some_and(|&i| card3d::is_card(&d.pois.items[i]));
    let gap = if cards { (14.0 * k).round() } else { 7.0 };
    let cols = (((grid.width() - 8.0) / (if cards { 140.0 } else { 240.0 } * k)).floor() as usize).max(1);
    let cw = ((grid.width() - 10.0 - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let name_h = (24.0 * k).max(18.0).round();
    let ch = if cards { (cw / card3d::ASPECT).round() + name_h } else { (cw * 336.0 / 600.0).round() };
    let n_rows = items.len().div_ceil(cols);
    let off = super::win::scroll(ui, &format!("gta_grid_{cur}_{}", ty.as_deref().unwrap_or("")), grid.expand2(vec2(0.0, 4.0)), n_rows as f32 * (ch + gap) + 4.0);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(grid));
    u.set_clip_rect(grid.expand(4.0));
    let q = u.painter().clone();
    let key = filters.rows[cur].key.clone();
    let sel = s.gta.prog_sel.or_else(|| items.first().copied());
    let from = (off / (ch + gap)).floor() as usize;
    let to = ((off + grid.height()) / (ch + gap)).ceil() as usize;
    for n in from * cols..(to * cols).min(items.len()) {
        let idx = items[n];
        let it = &d.pois.items[idx];
        let got = d.found.contains(&it.id);
        let at = pos2(grid.min.x + (n % cols) as f32 * (cw + gap), (grid.min.y + (n / cols) as f32 * (ch + gap) - off).round());
        let r = Rect::from_min_size(at, vec2(cw, ch));
        let resp = hand(&mut u, r);
        if cards {
            // Solo el frente, parada y entera; el nombre va abajo
            let cr = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - name_h));
            let on = sel == Some(idx);
            if on {
                let glow = cr.expand(4.0);
                q.rect_stroke(glow, 7.0, Stroke::new(2.0_f32, Color32::WHITE), egui::StrokeKind::Inside);
            }
            let hover = resp.hovered().then(|| u.input(|i| i.pointer.hover_pos())).flatten();
            if !card3d::small(&q, s, d.on_ready, it, got, cr, hover) {
                kit::fill(&q, cr, 4, white(0.06));
            }
            let nt = T(F::Semi, (12.0 * k).max(10.0), 0.0);
            let full = i18n.poi(lang, &it.n);
            let name = full.split_once(": ").map_or(full, |v| v.1);
            let label = nt.fit(&q, name, cw);
            let nr = Rect::from_min_max(pos2(r.min.x, cr.max.y + 4.0), r.max);
            kit::txc(&q, nr, &label, nt, if got || on { Color32::WHITE } else { white(0.62) });
            if on && resp.clicked() && super::nav::on(&resp) || resp.double_clicked() {
                s.card_big = Some(idx);
            }
            if resp.clicked() || super::nav::on(&resp) {
                s.gta.prog_sel = Some(idx);
            }
            continue;
        }
        kit::fill(&q, r, cr(ALL), card(rgba(44, 50, 72, 0.85)));
        let tint = if got { Color32::WHITE } else { Color32::from_gray(168) };
        let (drawn, _) = place_photo(&q, s, d, &key, idx, r, tint, ALL);
        if !drawn {
            thumb(&q, s, &key, Rect::from_center_size(r.center() - vec2(0.0, 8.0), vec2(44.0, 44.0) * k), if got { Color32::WHITE } else { white(0.4) });
        }
        let bh = (28.0 * k).max(21.0).round();
        let b = Rect::from_min_max(pos2(r.min.x, r.max.y - bh), r.max);
        banner(&q, b, LOW);
        let nt = T(F::Semi, (12.5 * k).max(10.5), 0.0);
        let mut name = place_name(it, lang, i18n, seen[it.n.as_str()] > 1);
        // Si no entra, se acorta el nombre y no la zona, que es lo que lo distingue
        if let Some((n, z)) = name.rsplit_once(" · ").filter(|_| nt.width(&q, &name) > cw - 18.0) {
            let tail = format!(" · {z}");
            name = format!("{}{tail}", nt.fit(&q, n, (cw - 18.0 - nt.width(&q, &tail)).max(40.0)));
        }
        kit::txl(&q, b.min.x + 9.0, b.center().y, &nt.fit(&q, &name, cw - 18.0), nt, if got { Color32::WHITE } else { white(0.72) });
        let mark = pos2(r.max.x - 16.0 * k, r.min.y + 16.0 * k);
        if got {
            diamond(&q, mark, 12.0 * k, ACCENT_TEAL_TEXT);
            check(&q, mark, 1.05 * k, INK);
        } else {
            let m = 10.0 * k;
            let pts = vec![mark + vec2(0.0, -m), mark + vec2(m, 0.0), mark + vec2(0.0, m), mark + vec2(-m, 0.0)];
            q.add(egui::Shape::closed_line(pts, Stroke::new(1.4_f32, white(0.55))));
        }
        frame(&q, r.shrink(1.0), resp.hovered(), sel == Some(idx));
        if resp.clicked() || super::nav::on(&resp) {
            s.gta.prog_sel = Some(idx);
        }
        if resp.double_clicked() {
            show_on_map(s, filters, d.pois, idx, actions);
        }
    }
    let got = items.iter().filter(|&&i| d.found.contains(&d.pois.items[i].id)).count();
    let nt = T(F::Semi, (17.0 * k).max(12.0), 0.0);
    let cy = bottom + 24.0 * k;
    let a = kit::txl(p, grid.min.x, cy, &num(got), nt, Color32::WHITE);
    kit::txl(p, a.max.x + 6.0, cy, &format!("/ {}", num(items.len())), nt, white(0.5));

    // Ficha de la derecha
    if let Some(idx) = sel {
        let r = Rect::from_min_max(pos2(area.max.x - 40.0 * k - info_w, y0), pos2(area.max.x - 40.0 * k, bottom));
        info_panel(ui, p, s, lang, i18n, filters, d, idx, r, k, actions);
    }
    if pick_done {
        s.gta.items = None;
    } else {
        s.gta.items = Some((cur, all));
    }
}

fn place_name(it: &crate::pois::PoiItem, lang: Lang, i18n: &I18n, zone: bool) -> String {
    let n = i18n.poi(lang, &it.n);
    if zone && !it.r.is_empty() { format!("{n} · {}", i18n.poi(lang, &it.r)) } else { n.to_owned() }
}

/// `open`: si la fila tiene subgrupos, y si se ven.
fn index_row(ui: &mut Ui, p: &Painter, r: Rect, k: f32, sel: bool, (label, val): (&str, &str), open: Option<bool>) -> bool {
    let resp = hand(ui, r);
    let hov = resp.hovered();
    let on = sel.then(|| chosen_row(p, r));
    if hov && !sel {
        hover_soft(p, r);
    }
    let ink = on.unwrap_or(if hov { Color32::WHITE } else { TEXT });
    let t = T(F::Semi, (14.5 * k).max(11.5), 0.0);
    let vx = kit::txr(p, r.max.x - 12.0, r.center().y, val, T(F::Semi, (13.0 * k).max(11.0), 0.0), on.unwrap_or(white(if hov { 0.9 } else { 0.6 }))).min.x;
    let x = r.min.x + 14.0;
    let arrow = if open.is_some() { 22.0 * k } else { 0.0 };
    let end = kit::txl(p, x, r.center().y, &t.fit(p, label, vx - 10.0 - arrow - x), t, ink).max.x;
    if let Some(open) = open {
        let a = ui.ctx().animate_bool_with_time(resp.id.with("open"), open, 0.15);
        chevron(p, pos2(end + 14.0 * k, r.center().y + 1.0), 5.0 * k, a, 1.8, ink);
    }
    line_fade(p, r.min.x, r.max.x, r.max.y);
    resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn info_panel(
    ui: &mut Ui,
    p: &Painter,
    s: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    filters: &mut FilterState,
    d: &PageData,
    idx: usize,
    r: Rect,
    k: f32,
    actions: &mut UiActions,
) {
    let it = &d.pois.items[idx];
    let got = d.found.contains(&it.id);
    kit::fill(p, r, cr(ALL), card(rgba(17, 21, 32, 0.72)));
    let pad = 18.0 * k;
    let (x, w) = (r.min.x + pad, r.width() - pad * 2.0);
    let title = kit::para_galley(p, w, 29.0 * k, &[(i18n.poi(lang, &it.n).to_uppercase(), T(F::G700, 27.0 * k, 0.3), Color32::WHITE)]);
    let mut y = r.min.y + pad;
    let th = title.size().y;
    p.galley(pos2(x, y), title, Color32::WHITE);
    y += th + 8.0;
    line_pink(p, x, x + w, y);
    y += 12.0;
    if card3d::is_card(it) {
        let h = (w * 1.08).min(r.height() * 0.45).round();
        let zone = Rect::from_min_size(pos2(x, y), vec2(w, h + 32.0));
        if card3d::show(ui, p, s, d.on_ready, idx, it, got, zone, h, card3d::Slot::Panel) {
            s.card_big = Some(idx);
        }
        y = zone.max.y + 14.0;
    } else {
        let pr = Rect::from_min_size(pos2(x, y), vec2(w, (w * 0.56).round()));
        kit::fill(p, pr, cr(SMALL), white(0.06));
        let key = filters.row_of(it).map_or(it.c.clone(), |r| r.key.clone());
        let (_, view) = place_photo(p, s, d, &key, idx, pr, Color32::WHITE, SMALL);
        // Con la vista del mapa, la foto del objeto va chica en la esquina
        if let Some(m) = it.img.clone().filter(|_| view) {
            let size = vec2(w * 0.36, w * 0.36 * 0.56).round();
            let r = Rect::from_min_size(pr.max - size - vec2(6.0, 6.0), size);
            kit::fill(p, r.expand(2.0), cr(SMALL), Color32::WHITE);
            cover(p, s, d, &m, r, Color32::WHITE, SMALL);
        }
        y = pr.max.y + 14.0;
    }
    let bh = (38.0 * k).round();
    let by = r.max.y - pad - bh * 2.0 - 8.0;
    let small = T(F::Bold, (13.0 * k).max(11.0), 0.0);
    kit::txl(p, x, y + 8.0, &small.fit(p, i18n.poi(lang, &it.r), w * 0.6), small, PINK);
    let st = if got { tr(lang, "Encontrado", "Found") } else { tr(lang, "Sin encontrar", "Not found yet") };
    kit::txr(p, x + w, y + 8.0, st, small, if got { ACCENT_TEAL_TEXT } else { white(0.6) });
    y += 26.0;
    let body = Rect::from_min_max(pos2(x, y), pos2(x + w, by - 12.0));
    let bt = T(F::Sans, (14.0 * k).max(12.0), 0.0);
    let desc = i18n.poi(lang, &it.d);
    let hint = i18n.poi(lang, &it.h);
    let mut spans = vec![(desc.to_owned(), bt, TEXT)];
    if !hint.is_empty() && it.spo == 0 {
        spans.push((format!("\n\n{hint}"), bt, white(0.7)));
    }
    let g = kit::para_galley(p, w - 10.0, (20.0 * k).max(17.0), &spans);
    if body.height() > 20.0 {
        let off = super::win::scroll(ui, &format!("gta_info_{idx}"), body, g.size().y);
        p.with_clip_rect(body).galley(pos2(x, y - off), g, TEXT);
    }
    let b1 = Rect::from_min_size(pos2(x, by), vec2(w, bh));
    if button(ui, p, b1, tr(lang, "VER EN EL MAPA", "SHOW ON MAP"), true) {
        show_on_map(s, filters, d.pois, idx, actions);
    }
    let label = if got { tr(lang, "DESMARCAR", "UNMARK") } else { tr(lang, "MARCAR ENCONTRADO", "MARK AS FOUND") };
    if button(ui, p, b1.translate(vec2(0.0, bh + 8.0)), label, false) {
        actions.toggle_found_poi = Some(idx);
    }
}

/// Nombre de un paso sin el del misterio adelante o atrás, que ya está en el título.
fn step_name(it: &crate::pois::PoiItem, lang: Lang, i18n: &I18n) -> String {
    let n = i18n.poi(lang, &it.n).trim_start_matches(['⚠', '\u{fe0f}', ' ']);
    let n = match it.c.as_str() {
        "misterios" => n.split_once(": ").map_or(n, |v| v.1),
        "portal" => n.split_once(" — ").map_or(n, |v| v.0),
        _ => n,
    };
    let mut c = n.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// Resumen: una tarjeta por historia y, adentro, sus pasos de a uno con la foto grande.
#[allow(clippy::too_many_arguments)]
fn brief_page(
    ui: &mut Ui,
    p: &Painter,
    s: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    filters: &mut FilterState,
    d: &PageData,
    area: Rect,
    k: f32,
    actions: &mut UiActions,
) {
    // (clave, nombre, pasos)
    let mut list: Vec<(String, String, Vec<usize>)> = Vec::new();
    for r in &filters.rows {
        let steps = if r.cat == "misterios" || r.cat == "portal" {
            d.chains.chains.get(&r.key).cloned().unwrap_or_default()
        } else if r.cat == "perdibles" {
            // Una historia por capítulo, en el orden de los datos
            for (i, it) in d.pois.items.iter().enumerate().filter(|(_, it)| it.c == "perdibles") {
                let ch = it.sf.as_deref().unwrap_or("");
                let key = format!("perdibles::{ch}");
                match list.iter_mut().find(|l| l.0 == key) {
                    Some(l) => l.2.push(i),
                    None => list.push((key, i18n.poi(lang, ch).replace("Cap. ", tr(lang, "Capítulo ", "Chapter ")), vec![i])),
                }
            }
            continue;
        } else {
            Vec::new()
        };
        if !steps.is_empty() {
            list.push((r.key.clone(), if lang.is_en() { r.label_en.clone() } else { r.label.clone() }, steps));
        }
    }
    if let Some(a) = s.gta.ask_row.take() {
        s.gta.brief = Some(a);
    }
    match s.gta.brief.clone().and_then(|b| list.iter().find(|l| l.0 == b)) {
        Some(story) => story_page(ui, p, s, lang, i18n, filters, d, story, area, k, actions),
        None => stories_page(ui, p, s, lang, i18n, d, &list, area, k),
    }
}

#[allow(clippy::too_many_arguments)]
fn stories_page(ui: &mut Ui, p: &Painter, s: &mut UiState, lang: Lang, i18n: &I18n, d: &PageData, list: &[(String, String, Vec<usize>)], area: Rect, k: f32) {
    let y0 = header(ui, p, s, area, k, None, tr(lang, "RESUMEN", "BRIEF"));
    let x = area.min.x + 40.0 * k;
    let grid = Rect::from_min_max(pos2(x, y0 + 6.0 * k), pos2(area.max.x - 40.0 * k, area.max.y - 56.0 * k));
    let gap = (12.0 * k).round();
    let cols = ((grid.width() / (290.0 * k)).floor() as usize).max(1);
    let size = |cols: usize| {
        let cw = ((grid.width() - 10.0 - gap * (cols as f32 - 1.0)) / cols as f32).floor();
        (cols, cw, (cw * 0.7).round())
    };
    // Dos bloques con su título: los perdibles por capítulo y las misiones secretas
    let missable = |key: &str| key.starts_with("perdibles::");
    let split = list.iter().take_while(|l| missable(&l.0)).count();
    let hh = (46.0 * k).round();
    // Si a los capítulos les falta un lugar para entrar en una fila, se angostan
    let (small, big) = (size(if split == cols + 1 { split } else { cols }), size(cols));
    let block = |n: usize, (cols, _, ch): (usize, f32, f32)| if n == 0 { 0.0 } else { hh + n.div_ceil(cols) as f32 * (ch + gap) };
    let first = block(split, small);
    let off = super::win::scroll(ui, "gta_stories", grid.expand2(vec2(0.0, 4.0)), first + block(list.len() - split, big) - gap + 8.0);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(grid));
    u.set_clip_rect(grid.expand(4.0));
    let q = u.painter().clone();
    for (y, n, title) in [
        (0.0, split, tr(lang, "PERDIBLES POR CAPÍTULO", "MISSABLES BY CHAPTER")),
        (first, list.len() - split, tr(lang, "MISTERIOS Y MISIONES SECRETAS", "MYSTERIES AND SECRET MISSIONS")),
    ] {
        if n > 0 {
            let cy = grid.min.y + y - off + hh * 0.42;
            let t = T(F::G700, 25.0 * k, 0.4);
            kit::txl(&q, grid.min.x, cy, title, t, Color32::WHITE);
            line_pink(&q, grid.min.x + t.width(&q, title) + 14.0 * k, grid.max.x - 10.0, cy);
        }
    }
    for (n, (key, name, steps)) in list.iter().enumerate() {
        let (n, top, (cols, cw, ch)) = if n < split { (n, hh, small) } else { (n - split, first + hh, big) };
        let icon = if missable(key) { "perdibles" } else { key.as_str() };
        let at = pos2(grid.min.x + (n % cols) as f32 * (cw + gap), (grid.min.y + top + (n / cols) as f32 * (ch + gap) - off).round());
        let r = Rect::from_min_size(at, vec2(cw, ch));
        if !r.intersects(grid) {
            // El teclado necesita saber que está, aunque no se vea
            hand(&mut u, r);
            continue;
        }
        let resp = hand(&mut u, r);
        let is_done = |i: &usize| d.found.contains(&d.pois.items[*i].id);
        let done = steps.iter().filter(|i| is_done(i)).count();
        let next = steps.iter().copied().find(|i| !is_done(i));
        // La tapa es la del paso que sigue; si no tiene foto propia, la primera que haya
        let own = |i: &usize| {
            let it = &d.pois.items[*i];
            it.img.is_some() || s.gta.thumbs.as_ref().is_some_and(|c| c.has_user_photo(&it.id))
        };
        let face = next.filter(own).or_else(|| steps.iter().copied().find(|i| own(i))).unwrap_or(next.unwrap_or(steps[0]));
        kit::fill(&q, r, cr(ALL), card(rgba(44, 50, 72, 0.85)));
        let bh = (58.0 * k).max(44.0).round();
        let pr = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - bh));
        // Primero la portada de la historia
        let art = crate::photos::cover_key(key);
        let drawn = if s.gta.thumbs.as_ref().is_some_and(|c| c.has_cover(&art)) {
            cover(&q, s, d, &art, pr, Color32::WHITE, TOP)
        } else {
            place_photo(&q, s, d, icon, face, pr, Color32::WHITE, TOP).0
        };
        if !drawn {
            thumb(&q, s, icon, Rect::from_center_size(pr.center(), vec2(48.0, 48.0) * k), white(0.6));
        }
        if !resp.hovered() {
            kit::fill(&q, pr, cr(TOP), rgba(20, 18, 30, if missable(key) { 0.0 } else { 0.10 }));
        }
        let b = Rect::from_min_max(pos2(r.min.x, pr.max.y), r.max);
        kit::fill(&q, b, cr(LOW), if resp.hovered() { rgba(44, 38, 62, 0.98) } else { rgba(24, 23, 38, 0.94) });
        let pad = 13.0 * k;
        let (y1, y2) = (b.min.y + bh * 0.33, b.min.y + bh * 0.70);
        let nt = T(F::Semi, (14.0 * k).max(11.0), 0.0);
        let left = kit::txr(&q, r.max.x - pad, y1, &format!("{done} / {}", steps.len()), nt, white(0.8)).min.x;
        // Los nombres largos se achican un poco antes de cortarse
        let (title, room) = (name.to_uppercase(), left - 10.0 - r.min.x - pad);
        let full = T(F::G700, 23.0 * k, 0.3);
        let tt = T(F::G700, 23.0 * k * (room / full.width(&q, &title) * 0.97).clamp(0.6, 1.0), 0.3);
        kit::txl(&q, r.min.x + pad, y1, &tt.fit(&q, &title, room + 1.0), tt, Color32::WHITE);
        let st = T(F::Sans, (13.0 * k).max(11.0), 0.0);
        let (sub, col) = match next {
            None => (tr(lang, "Completo", "Complete").to_owned(), ACCENT_TEAL_TEXT),
            Some(i) => {
                let w = if missable(key) { tr(lang, "Falta", "Missing") } else if done == 0 { tr(lang, "Empieza", "Starts") } else { tr(lang, "Sigue", "Next") };
                (format!("{w}: {}", step_name(&d.pois.items[i], lang, i18n)), white(0.68))
            }
        };
        kit::txl(&q, r.min.x + pad, y2, &st.fit(&q, &sub, cw - pad * 2.0), st, col);
        foot_meter(&q, r, frac(done, steps.len()));
        if next.is_none() {
            let m = pos2(r.max.x - 18.0 * k, r.min.y + 18.0 * k);
            diamond(&q, m, 13.0 * k, ACCENT_TEAL_TEXT);
            check(&q, m, 1.15 * k, INK);
        }
        frame(&q, r.shrink(1.0), false, resp.hovered());
        if resp.clicked() {
            s.gta.brief = Some(key.clone());
            s.gta.brief_sel = None;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn story_page(
    ui: &mut Ui,
    p: &Painter,
    s: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    filters: &mut FilterState,
    d: &PageData,
    (key, name, steps): &(String, String, Vec<usize>),
    area: Rect,
    k: f32,
    actions: &mut UiActions,
) {
    // Los perdibles de un capítulo dicen de qué son
    let missable = key.starts_with("perdibles::");
    let title = if missable { format!("{} · {name}", tr(lang, "Perdibles", "Missables")) } else { name.clone() };
    let key = if missable { "perdibles" } else { key.as_str() };
    let y0 = header(ui, p, s, area, k, Some(tr(lang, "RESUMEN", "BRIEF")), &title.to_uppercase());
    let got = |i: usize| d.found.contains(&d.pois.items[i].id);
    let x = area.min.x + 40.0 * k;
    let bottom = area.max.y - 56.0 * k;
    // Al entrar se muestra el primero sin hacer
    let cur = s.gta.brief_sel.filter(|i| steps.contains(i)).unwrap_or_else(|| steps.iter().copied().find(|&i| !got(i)).unwrap_or(steps[0]));
    s.gta.brief_sel = Some(cur);
    let pos = steps.iter().position(|&i| i == cur).unwrap_or(0);

    // Pasos, con miniatura
    let index = Rect::from_min_max(pos2(x, y0 + 6.0 * k), pos2(x + 430.0 * k, bottom));
    let rh = (68.0 * k).max(48.0).round();
    let off = super::win::scroll(ui, &format!("gta_steps_{key}"), index, steps.len() as f32 * rh);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(index));
    u.set_clip_rect(index);
    let q = u.painter().clone();
    for (n, &i) in steps.iter().enumerate() {
        let r = Rect::from_min_size(pos2(index.min.x, index.min.y - off + n as f32 * rh), vec2(index.width() - 9.0, rh - 1.0));
        let resp = hand(&mut u, r);
        if resp.clicked() || super::nav::on(&resp) {
            s.gta.brief_sel = Some(i);
        }
        if !r.intersects(index) {
            continue;
        }
        let it = &d.pois.items[i];
        let sel = i == cur;
        let on = sel.then(|| chosen_row(&q, r));
        if resp.hovered() && !sel {
            hover_soft(&q, r);
        }
        let dark = sel && !kit::classic();
        let c = pos2(r.min.x + 28.0 * k, r.center().y);
        let rad = 14.0 * k;
        q.circle_filled(c, rad, if got(i) { ACCENT_TEAL_TEXT } else { rgba(16, 20, 31, 0.85) });
        if got(i) {
            check(&q, c, 1.4 * k, INK);
        } else {
            q.circle_stroke(c, rad, Stroke::new(1.4_f32, PINK));
            kit::txc(&q, Rect::from_center_size(c, vec2(rad, rad) * 2.0), &(n + 1).to_string(), T(F::G700, 16.0 * k, 0.0), Color32::WHITE);
        }
        let ih = rh - 14.0 * k;
        let ir = Rect::from_min_size(pos2(r.min.x + 54.0 * k, r.min.y + 7.0 * k), vec2((ih * 1.6).round(), ih - 1.0));
        kit::fill(&q, ir, cr(SMALL), card(rgba(44, 50, 72, 0.85)));
        let tint = if got(i) || sel { Color32::WHITE } else { Color32::from_gray(190) };
        if !place_photo(&q, s, d, key, i, ir, tint, SMALL).0 {
            thumb(&q, s, key, Rect::from_center_size(ir.center(), vec2(26.0, 26.0) * k), white(0.6));
        }
        let tx = ir.max.x + 13.0 * k;
        let w = r.max.x - 10.0 - tx;
        let t = T(F::Semi, (14.5 * k).max(11.5), 0.0);
        let st = T(F::Sans, (12.5 * k).max(10.5), 0.0);
        let sub = i18n.poi(lang, &it.r);
        let dy = if sub.is_empty() { 0.0 } else { 10.0 * k };
        kit::txl(&q, tx, r.center().y - dy, &t.fit(&q, &step_name(it, lang, i18n), w), t, on.unwrap_or(TEXT));
        if !sub.is_empty() {
            kit::txl(&q, tx, r.center().y + dy, &st.fit(&q, i18n.poi(lang, sub), w), st, if dark { rgba(20, 18, 32, 0.7) } else { white(0.55) });
        }
        line_fade(&q, r.min.x, r.max.x, r.max.y);
    }

    // El paso elegido
    let it = &d.pois.items[cur];
    let body = Rect::from_min_max(pos2(index.max.x + 30.0 * k, y0 - 30.0 * k), pos2(area.max.x - 40.0 * k, bottom));
    kit::fill(p, body, cr(ALL), card(rgba(17, 21, 32, 0.72)));
    let ph = (body.width() * 0.5).min(body.height() * 0.56).round();
    let pr = Rect::from_min_size(body.min, vec2(body.width(), ph));
    kit::fill(p, pr, cr(TOP), white(0.06));
    let (drawn, view) = place_photo(p, s, d, key, cur, pr, Color32::WHITE, TOP);
    if !drawn {
        thumb(p, s, key, Rect::from_center_size(pr.center(), vec2(60.0, 60.0) * k), white(0.6));
    }
    let tag = |s: &str, x: f32, col: Color32, ink: Color32| {
        let t = T(F::Bold, (12.5 * k).max(11.0), 0.0);
        let r = Rect::from_min_size(pos2(x, pr.min.y + 14.0 * k), vec2(t.width(p, s) + 18.0, (26.0 * k).max(21.0)));
        kit::fill(p, r, if kit::classic() { SMALL } else { CornerRadius::same(2) }, col);
        kit::txc(p, r, s, t, ink);
        r.max.x + 6.0
    };
    // Los perdibles no van en orden
    let word = if it.c == "perdibles" { "" } else { tr(lang, "Paso ", "Step ") };
    let mut tx = tag(&format!("{word}{} / {}", pos + 1, steps.len()), pr.min.x + 14.0 * k, PINK, INK);
    if !it.r.is_empty() {
        tx = tag(i18n.poi(lang, &it.r), tx, rgba(20, 18, 30, 0.82), Color32::WHITE);
    }
    if view {
        tag(tr(lang, "Vista del mapa", "Map view"), tx, rgba(20, 18, 30, 0.82), white(0.8));
    }
    // Anterior y siguiente, sobre los costados de la foto
    for (go, left) in [(pos.checked_sub(1), true), (Some(pos + 1).filter(|n| *n < steps.len()), false)] {
        let Some(n) = go else { continue };
        let w = 44.0 * k;
        let cx = if left { pr.min.x + 10.0 + w * 0.5 } else { pr.max.x - 10.0 - w * 0.5 };
        let r = Rect::from_center_size(pos2(cx, pr.center().y), vec2(w, w * 1.4));
        let resp = hand(ui, r);
        kit::fill(p, r, if kit::classic() { SMALL } else { CornerRadius::same(2) }, if resp.hovered() { Color32::WHITE } else { rgba(20, 18, 30, 0.72) });
        kit::symbol(p, r.center(), if left { "‹" } else { "›" }, T(F::Arial, 34.0 * k, 0.0), if resp.hovered() { INK } else { Color32::WHITE });
        if resp.clicked() {
            s.gta.brief_sel = Some(steps[n]);
        }
    }

    let pad = 22.0 * k;
    let (bx, bw) = (body.min.x + pad, body.width() - pad * 2.0);
    let mut y = pr.max.y + 28.0 * k;
    let tt = T(F::G700, 30.0 * k, 0.3);
    kit::txl(p, bx, y, &tt.fit(p, &step_name(it, lang, i18n).to_uppercase(), bw), tt, Color32::WHITE);
    y += 20.0 * k;
    line_pink(p, bx, bx + bw, y);
    y += 12.0 * k;
    let bh = (40.0 * k).round();
    let by = body.max.y - pad - bh;
    let hint = i18n.poi(lang, &it.h);
    let hidden = it.spo != 0 && !got(cur) && !s.gta.shown_hints.contains(&cur) && !hint.is_empty();
    let txt = T(F::Sans, (15.5 * k).max(12.5), 0.0);
    let mut spans = vec![(i18n.poi(lang, &it.d).to_owned(), txt, TEXT)];
    if !hint.is_empty() && !hidden {
        spans.push((format!("\n\n{hint}"), txt, white(0.72)));
    }
    let g = kit::para_galley(p, bw - 12.0, (22.5 * k).max(18.0), &spans);
    let tr_ = Rect::from_min_max(pos2(bx, y), pos2(bx + bw, by - 12.0 * k));
    if tr_.height() > 16.0 {
        let gh = g.size().y;
        let off = super::win::scroll(ui, &format!("gta_step_{cur}"), tr_, gh);
        p.with_clip_rect(tr_).galley(pos2(bx, y - off), g, TEXT);
    }
    let mut r = Rect::from_min_size(pos2(bx, by), vec2(200.0 * k, bh));
    if button(ui, p, r, tr(lang, "VER EN EL MAPA", "SHOW ON MAP"), true) {
        show_on_map(s, filters, d.pois, cur, actions);
    }
    r = r.translate(vec2(208.0 * k, 0.0));
    let label = if got(cur) { tr(lang, "DESMARCAR", "UNMARK") } else { tr(lang, "MARCAR COMO HECHO", "MARK AS DONE") };
    if button(ui, p, r, label, false) {
        actions.toggle_found_poi = Some(cur);
    }
    if hidden {
        r = Rect::from_min_size(pos2(r.max.x + 8.0 * k, by), vec2(300.0 * k, bh));
        if button(ui, p, r, tr(lang, "MOSTRAR LA PISTA (SPOILER)", "SHOW THE HINT (SPOILER)"), false) {
            s.gta.shown_hints.insert(cur);
        }
    }
}
