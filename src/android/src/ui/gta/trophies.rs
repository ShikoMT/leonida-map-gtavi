//! Trophies: their grid inside Progress, the page of each one and the tile of the menu.
use super::*;
use crate::trophies::{self, Tier, Trophy};

/// Six that give away nothing of the story, for the tile of the menu
const COVER: [&str; 6] = ["a-long-road", "cunning-stunts", "whip-it-good", "the-goodtime-state", "pest-control", "the-shootist"];

pub fn color(t: Tier) -> Color32 {
    match t {
        Tier::Platinum => Color32::from_rgb(142, 208, 255),
        Tier::Gold => Color32::from_rgb(245, 197, 66),
        Tier::Silver => Color32::from_rgb(208, 216, 228),
        Tier::Bronze => Color32::from_rgb(214, 142, 88),
    }
}

/// Cup `h` tall, centred on `c`.
pub fn cup(p: &Painter, c: Pos2, h: f32, col: Color32) {
    let u = h / 20.0;
    let at = |x: f32, y: f32| c + vec2(x, y) * u;
    for sx in [-1.0, 1.0] {
        let pts = vec![at(5.0 * sx, -7.5), at(8.6 * sx, -7.5), at(8.2 * sx, -3.2), at(4.4 * sx, -0.6)];
        p.add(egui::Shape::line(pts, Stroke::new(1.7 * u, col)));
    }
    let bowl = vec![at(-5.6, -9.5), at(5.6, -9.5), at(5.2, -3.6), at(3.0, 0.6), at(0.0, 2.4), at(-3.0, 0.6), at(-5.2, -3.6)];
    p.add(egui::Shape::convex_polygon(bowl, col, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(at(-1.2, 1.5), at(1.2, 6.6)), 0.0, col);
    p.rect_filled(Rect::from_min_max(at(-4.6, 6.4), at(4.6, 9.2)), 0.8 * u, col);
}

/// Picture of the trophy, or a cup when the app does not carry them.
fn picture(p: &Painter, c: &mut PageCx, t: &Trophy, r: Rect, tint: Color32, round: CornerRadius) {
    c.round = round;
    if c.photos.trophies && c.cover(p, &t.image(), r, tint) {
        return;
    }
    kit::fill(p, r, round, white(0.06));
    if !c.photos.trophies {
        cup(p, r.center(), r.height() * 0.42, color(t.tier).gamma_multiply(0.7));
    }
}

/// Picture of the Trophies tile; `foot` is the height of the band below it.
pub(super) fn tile(p: &Painter, c: &mut PageCx, r: Rect, foot: f32) {
    // The violet around each picture, so that they look like a single one
    kit::fill(p, r, ALL, Color32::from_rgb(71, 45, 84));
    let room = r.height() - foot;
    // Three rows of two when it is tall, two of three when it is wide
    let (cols, rows) = if room > r.width() * 0.9 { (2, 3) } else { (3, 2) };
    let side = ((room - 10.0) / rows as f32).min((r.width() - 10.0) / cols as f32).floor();
    let at = pos2(r.center().x - side * cols as f32 * 0.5, r.min.y + (room - side * rows as f32) * 0.5);
    for (i, t) in COVER.iter().filter_map(|id| trophies::by_id(id)).enumerate() {
        let b = Rect::from_min_size(at + vec2((i % cols) as f32, (i / cols) as f32) * side, vec2(side, side));
        picture(p, c, t, b, Color32::WHITE, CornerRadius::ZERO);
    }
    c.round = ALL;
}

fn keep(f: usize, t: &Trophy, found: &HashSet<String>) -> bool {
    match f {
        0 => true,
        1 => t.got(found),
        2 => !t.got(found),
        n => t.tier == Tier::ALL[n - 3],
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn page(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, area: Rect, low: f32, actions: &mut UiActions) {
    let lang = c.lang;
    // Beside the grid when there is room, otherwise on a page of its own
    let side = if c.tablet && area.width() >= 860.0 { (area.width() * 0.29).clamp(290.0, 400.0) } else { 0.0 };
    g.trophy_full = side == 0.0;
    if let Some(t) = g.trophy_sel.filter(|_| g.trophy_full).and_then(trophies::by_id) {
        let y0 = header(ui, p, g, area, tr(lang, "TROFEOS", "TROPHIES"), &t.tier.name(lang).to_uppercase(), area.width());
        let r = Rect::from_min_max(pos2(area.min.x, y0), pos2(area.max.x, area.max.y - low - 10.0));
        let mut reg = std::mem::take(&mut g.main);
        info(ui, p, g, c, t, r, &mut reg, actions);
        g.main = reg;
        return;
    }

    let one_line = c.landscape && !c.tablet;
    let room = if one_line { 250.0 } else { area.width() };
    let mut y = header(ui, p, g, area, tr(lang, "PROGRESO", "PROGRESS"), tr(lang, "TROFEOS", "TROPHIES"), room);
    let tabs: Vec<(String, String)> = (0..7)
        .map(|f| {
            let (got, n) = trophies::ALL.iter().filter(|t| keep(f, t, c.found)).fold((0, 0), |a, t| (a.0 + t.got(c.found) as usize, a.1 + 1));
            let name = match f {
                0 => tr(lang, "Todos", "All"),
                1 => tr(lang, "Ganados", "Earned"),
                2 => tr(lang, "Te faltan", "Still to get"),
                n => Tier::ALL[n - 3].name(lang),
            };
            (name.to_owned(), if f == 1 || f == 2 { n.to_string() } else { format!("{got}/{n}") })
        })
        .collect();
    let r = if one_line {
        Rect::from_min_max(pos2(area.min.x + room + 8.0, area.min.y + 7.0), pos2(area.max.x, area.min.y + 43.0))
    } else {
        y += 44.0;
        Rect::from_min_size(pos2(area.min.x, y - 44.0), vec2(area.width(), 38.0))
    };
    if let Some(i) = strip(ui, p, &mut g.strip, "trofeos", r, &tabs, Some(g.trophy_filter), c.now_s, c.free) {
        g.trophy_filter = i;
        g.trophy_sel = None;
    }

    // Earned first, then the ones that can be seen and the hidden ones last
    let mut items: Vec<&'static Trophy> = trophies::ALL.iter().filter(|t| keep(g.trophy_filter, t, c.found)).collect();
    items.sort_by_key(|t| if t.got(c.found) { 0 } else { 1 + t.hidden as u8 });
    let grid = Rect::from_min_max(pos2(area.min.x, y), pos2(area.max.x - if side > 0.0 { side + 18.0 } else { 0.0 }, area.max.y));
    let gap = 9.0;
    let cols = if c.tablet { columns(grid, 160.0) } else if c.landscape { 6 } else { 3 };
    let w = ((grid.width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let h = w + 23.0;
    let n_rows = items.len().div_ceil(cols);
    let tip = tr(
        lang,
        "Los que ganás en el juego llegan al sincronizar con la PC. También podés marcarlos a mano.",
        "The ones you earn in the game arrive when you sync with the PC. You can also mark them by hand.",
    );
    let tip_t = T(F::V400, 12.5, 0.0);
    let tip_g = kit::para_galley(p, grid.width(), 17.0, &[(tip.to_owned(), tip_t, white(0.6))]);
    let foot = tip_g.size().y + 16.0;
    let grid_h = n_rows as f32 * (h + gap);
    let (off, drag) = g.main.run(ui, &format!("trofeos {}", g.trophy_filter), grid, grid_h + foot + low, false, c.now_s, c.free);
    let q = p.with_clip_rect(grid);
    let sel = g.trophy_sel.and_then(trophies::by_id).or(items.first().copied()).filter(|_| side > 0.0);
    for (n, t) in items.iter().enumerate() {
        let at = pos2(grid.min.x + (n % cols) as f32 * (w + gap), (grid.min.y + (n / cols) as f32 * (h + gap) - off).round());
        let r = Rect::from_min_size(at, vec2(w, h));
        if r.max.y < grid.min.y || r.min.y > grid.max.y {
            continue;
        }
        let (hit, down) = tap(ui, r, grid, drag);
        let pic = Rect::from_min_size(at, vec2(w, w));
        let got = t.got(c.found);
        let shut = t.hidden && !got && !g.trophy_open.contains(t.id);
        if shut {
            kit::fill(&q, pic, ALL, rgba(44, 50, 72, 0.85));
            kit::txc(&q, pic, "?", T(F::G700, w * 0.42, 0.0), white(0.28));
        } else {
            picture(&q, c, t, pic, if got { Color32::WHITE } else { Color32::from_gray(112) }, ALL);
        }
        if got {
            let m = pos2(pic.max.x - 15.0, pic.min.y + 15.0);
            q.circle_filled(m, 10.0, TEAL);
            check(&q, m, 0.95, INK);
        }
        let badge = pos2(pic.min.x + 15.0, pic.max.y - 15.0);
        q.circle_filled(badge, 10.5, rgba(18, 20, 32, 0.86));
        cup(&q, badge, 12.0, color(t.tier));
        if down || sel.is_some_and(|v| v.id == t.id) {
            chosen(&q, pic);
        }
        let nt = T(F::V600, 11.0, 0.0);
        let name = if shut { tr(lang, "Trofeo oculto", "Hidden trophy") } else { t.name(lang) };
        kit::txc(&q, Rect::from_min_max(pos2(r.min.x, pic.max.y + 2.0), r.max), &nt.fit(&q, name, w), nt, white(if got { 1.0 } else { 0.72 }));
        if hit {
            g.trophy_sel = Some(t.id);
        }
    }
    if items.is_empty() {
        let none = if g.trophy_filter == 1 { tr(lang, "Todavía no ganaste ninguno", "You have not earned any yet") } else { tr(lang, "Ya los tenés todos", "You have them all") };
        kit::txc(p, grid, none, T(F::V600, 15.0, 0.0), white(0.6));
    }
    q.galley(pos2(grid.min.x, grid.min.y + grid_h + 6.0 - off), tip_g, Color32::WHITE);
    g.main.sc.paint_scrollbar(ui, grid.expand2(vec2(8.0, 0.0)), false);

    if let Some(t) = sel {
        let r = Rect::from_min_max(pos2(area.max.x - side, y), pos2(area.max.x, area.max.y - low - 12.0));
        kit::fill(p, r, ALL, rgba(17, 21, 32, 0.72));
        let mut reg = std::mem::take(&mut g.strip2);
        info(ui, p, g, c, t, r.shrink(14.0), &mut reg, actions);
        g.strip2 = reg;
    }
}

/// Everything about a trophy, with its button always in sight.
#[allow(clippy::too_many_arguments)]
fn info(ui: &mut Ui, p: &Painter, g: &mut GtaState, c: &mut PageCx, t: &'static Trophy, r: Rect, reg: &mut Region, actions: &mut UiActions) {
    let lang = c.lang;
    let got = t.got(c.found);
    let shut = t.hidden && !got && !g.trophy_open.contains(t.id);
    let bh = 46.0;
    let beside = r.width() > r.height() * 1.3;
    // Picture on the left in landscape, on top otherwise
    let pic_side = if beside { r.height().min(r.width() * 0.42) } else { r.width().min(r.height() * 0.46) }.floor();
    let pic_x = if beside { r.min.x } else { r.center().x - pic_side * 0.5 };
    let pic = Rect::from_min_size(pos2(pic_x, r.min.y), vec2(pic_side, pic_side));
    if shut {
        kit::fill(p, pic, ALL, rgba(44, 50, 72, 0.85));
        kit::txc(p, pic, "?", T(F::G700, pic_side * 0.42, 0.0), white(0.25));
    } else {
        picture(p, c, t, pic, Color32::WHITE, ALL);
    }
    let body = if beside { Rect::from_min_max(pos2(pic.max.x + 20.0, r.min.y), r.max) } else { Rect::from_min_max(pos2(r.min.x, pic.max.y + 12.0), r.max) };
    let button_r = Rect::from_min_max(pos2(body.min.x, body.max.y - bh), body.max);
    let view = Rect::from_min_max(body.min, pos2(body.max.x, button_r.min.y - 10.0));
    let name = if shut { tr(lang, "Trofeo oculto", "Hidden trophy") } else { t.name(lang) };
    let how = if shut {
        tr(lang, "Puede adelantarte algo de la historia. Tocá el botón para ver qué hay que hacer.", "It may give away part of the story. Tap the button to see what to do.")
    } else {
        t.how(lang)
    };
    let title = kit::para_galley(p, view.width(), 27.0, &[(name.to_uppercase(), T(F::G700, 25.0, 0.3), Color32::WHITE)]);
    let text = kit::para_galley(p, view.width(), 22.0, &[(how.to_owned(), T(F::V400, 15.5, 0.0), TEXT)]);
    let th = title.size().y;
    let (off, _) = reg.run(ui, &format!("trofeo {}", t.id), view, th + 46.0 + text.size().y, false, c.now_s, c.free);
    let q = p.with_clip_rect(view);
    let y = view.min.y - off;
    q.galley(pos2(view.min.x, y), title, Color32::WHITE);
    line_pink(&q, view.min.x, view.max.x, y + th + 5.0);
    let cy = y + th + 25.0;
    let small = T(F::V600, 13.5, 0.0);
    cup(&q, pos2(view.min.x + 9.0, cy), 17.0, color(t.tier));
    let mut line = t.tier.name(lang).to_owned();
    if t.g > 0 {
        line = format!("{line}  ·  {} G", t.g);
    }
    kit::txl(&q, view.min.x + 26.0, cy, &line, small, color(t.tier));
    let st = if got { tr(lang, "Ganado", "Earned") } else { tr(lang, "Sin ganar", "Not earned yet") };
    kit::txr(&q, view.max.x, cy, st, small, if got { TEAL } else { white(0.6) });
    q.galley(pos2(view.min.x, y + th + 44.0), text, TEXT);
    if shut {
        if button(ui, p, button_r, r, false, tr(lang, "MOSTRAR", "SHOW"), true) {
            g.trophy_open.insert(t.id);
        }
    } else if button(ui, p, button_r, r, false, if got { tr(lang, "DESMARCAR", "UNMARK") } else { tr(lang, "MARCAR GANADO", "MARK AS EARNED") }, !got) {
        actions.toggle_trophy = Some(t.id);
    }
}
