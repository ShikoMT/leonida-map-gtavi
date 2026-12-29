//! Trofeos: la cuadrícula dentro de Progreso, su ficha y la tarjeta del menú.
use super::*;
use crate::trophies::{self, Tier, Trophy};

/// Seis que no adelantan nada de la historia, para la tarjeta del menú
const COVER: [&str; 6] = ["a-long-road", "cunning-stunts", "whip-it-good", "the-goodtime-state", "pest-control", "the-shootist"];

pub fn color(t: Tier) -> Color32 {
    match t {
        Tier::Platinum => Color32::from_rgb(142, 208, 255),
        Tier::Gold => Color32::from_rgb(245, 197, 66),
        Tier::Silver => Color32::from_rgb(208, 216, 228),
        Tier::Bronze => Color32::from_rgb(214, 142, 88),
    }
}

/// Copa de `h` de alto centrada en `c`.
pub fn cup(p: &Painter, c: egui::Pos2, h: f32, col: Color32) {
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

/// Imagen del trofeo, o una copa si no está.
fn picture(p: &Painter, s: &mut UiState, d: &PageData, t: &Trophy, r: Rect, tint: Color32, round: CornerRadius) {
    let img = t.image();
    let has = s.gta.thumbs.as_ref().is_some_and(|c| c.has_cover(&img));
    if !has || !cover(p, s, d, &img, r, tint, round) {
        kit::fill(p, r, cr(round), white(0.06));
        if !has {
            cup(p, r.center(), r.height() * 0.42, color(t.tier).gamma_multiply(0.7));
        }
    }
}

/// Fondo de la tarjeta de Trofeos en el menú de Progreso. `foot`: alto de la banda del pie.
pub(super) fn tile(p: &Painter, s: &mut UiState, d: &PageData, r: Rect, foot: f32) {
    // El violeta de alrededor de cada imagen, para que se vean como una sola
    kit::fill(p, r, cr(ALL), Color32::from_rgb(71, 45, 84));
    let side = ((r.height() - foot - 12.0) / 3.0).min(r.width() * 0.5).floor();
    let at = pos2(r.center().x - side, r.min.y + (r.height() - foot - side * 3.0) * 0.5);
    for (i, id) in COVER.iter().enumerate() {
        let Some(t) = trophies::ALL.iter().find(|t| t.id == *id) else { continue };
        let c = Rect::from_min_size(at + vec2((i % 2) as f32, (i / 2) as f32) * side, vec2(side, side));
        picture(p, s, d, t, c, Color32::WHITE, CornerRadius::ZERO);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn page(ui: &mut Ui, p: &Painter, s: &mut UiState, lang: Lang, d: &PageData, area: Rect, k: f32, actions: &mut UiActions) {
    let y0 = header(ui, p, s, area, k, Some(tr(lang, "PROGRESO", "PROGRESS")), tr(lang, "TROFEOS", "TROPHIES"));
    let bottom = area.max.y - 52.0 * k;
    let x = area.min.x + 40.0 * k;

    // Izquierda: el total y los filtros
    let index = Rect::from_min_max(pos2(x, y0), pos2(x + 300.0 * k, bottom));
    let got_all = trophies::earned(d.found);
    let c = pos2(index.center().x - 3.0, y0 + 84.0 * k);
    ring(p, c, 70.0 * k, 8.0 * k, frac(got_all, trophies::ALL.len()));
    kit::txc(p, Rect::from_center_size(c - vec2(0.0, 6.0 * k), vec2(130.0 * k, 40.0)), &got_all.to_string(), T(F::G700, 44.0 * k, 0.0), Color32::WHITE);
    let small = T(F::Semi, (13.0 * k).max(11.0), 0.0);
    let of = format!("{} {}", tr(lang, "de", "of"), trophies::ALL.len());
    kit::txc(p, Rect::from_center_size(c + vec2(0.0, 24.0 * k), vec2(130.0 * k, 20.0)), &of, small, white(0.65));

    let keep = |f: usize, t: &Trophy| match f {
        0 => true,
        1 => t.got(d.found),
        2 => !t.got(d.found),
        n => t.tier == Tier::ALL[n - 3],
    };
    let rh = (44.0 * k).round();
    let list = Rect::from_min_max(pos2(index.min.x, y0 + 176.0 * k), index.max);
    let off = super::super::win::scroll(ui, "gta_trophy_index", list, 7.0 * rh);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(list));
    u.set_clip_rect(list);
    let q = u.painter().clone();
    for f in 0..7 {
        let (g, n) = trophies::ALL.iter().filter(|t| keep(f, t)).fold((0, 0), |a, t| (a.0 + t.got(d.found) as usize, a.1 + 1));
        let label = match f {
            0 => tr(lang, "Todos", "All"),
            1 => tr(lang, "Ganados", "Earned"),
            2 => tr(lang, "Te faltan", "Still to get"),
            n => Tier::ALL[n - 3].name(lang),
        };
        let val = if f == 1 || f == 2 { n.to_string() } else { format!("{g}/{n}") };
        let r = Rect::from_min_size(pos2(list.min.x, list.min.y - off + f as f32 * rh), vec2(list.width() - 7.0, rh - 1.0));
        if index_row(&mut u, &q, r, k, s.gta.trophy_filter == f, (label, &val), None) {
            s.gta.trophy_filter = f;
            s.gta.trophy_sel = None;
        }
    }

    // Cuadrícula: las imágenes son cuadradas y el nombre va abajo
    let info_w = 400.0 * k;
    let grid = Rect::from_min_max(pos2(index.max.x + 24.0 * k, y0), pos2(area.max.x - 40.0 * k - info_w - 28.0 * k, bottom));
    let mut items: Vec<&'static Trophy> = trophies::ALL.iter().filter(|t| keep(s.gta.trophy_filter, t)).collect();
    // Primero los ganados, después los que se pueden ver y al final los ocultos
    items.sort_by_key(|t| if t.got(d.found) { 0 } else { 1 + t.hidden as u8 });
    let gap = (12.0 * k).round();
    let cols = (((grid.width() - 8.0) / (150.0 * k)).floor() as usize).max(1);
    let cw = ((grid.width() - 10.0 - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let name_h = (26.0 * k).max(19.0).round();
    let ch = cw + name_h;
    let off = super::super::win::scroll(ui, &format!("gta_trophies_{}", s.gta.trophy_filter), grid.expand2(vec2(0.0, 4.0)), items.len().div_ceil(cols) as f32 * (ch + gap) + 4.0);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(grid));
    u.set_clip_rect(grid.expand(4.0));
    let q = u.painter().clone();
    let sel = s.gta.trophy_sel.and_then(|id| items.iter().copied().find(|t| t.id == id)).or(items.first().copied());
    let covered = |s: &UiState, t: &Trophy| t.hidden && !t.got(d.found) && !s.gta.trophy_open.contains(t.id);
    for (n, t) in items.iter().enumerate() {
        let at = pos2(grid.min.x + 4.0 + (n % cols) as f32 * (cw + gap), (grid.min.y + 4.0 + (n / cols) as f32 * (ch + gap) - off).round());
        let r = Rect::from_min_size(at, vec2(cw, ch));
        if r.max.y < grid.min.y - ch || r.min.y > grid.max.y + ch {
            continue;
        }
        let resp = hand(&mut u, r);
        let pic = Rect::from_min_size(at, vec2(cw, cw));
        let got = t.got(d.found);
        let shut = covered(s, t);
        if shut {
            kit::fill(&q, pic, cr(ALL), card(rgba(44, 50, 72, 0.85)));
            kit::txc(&q, pic, "?", T(F::G700, 58.0 * k, 0.0), white(0.28));
        } else {
            picture(&q, s, d, t, pic, if got { Color32::WHITE } else { Color32::from_gray(112) }, ALL);
        }
        let on = sel.is_some_and(|v| v.id == t.id);
        let m = 13.0 * k;
        let mark = pos2(pic.max.x - m - 6.0 * k, pic.min.y + m + 6.0 * k);
        if got {
            q.circle_filled(mark, m, ACCENT_TEAL_TEXT);
            check(&q, mark, 1.2 * k, INK);
        }
        let badge = pos2(pic.min.x + m + 6.0 * k, pic.max.y - m - 6.0 * k);
        q.circle_filled(badge, m, rgba(18, 20, 32, 0.86));
        cup(&q, badge, m * 1.15, color(t.tier));
        frame(&q, pic.shrink(1.0), resp.hovered(), on);
        let nt = T(F::Semi, (12.5 * k).max(10.5), 0.0);
        let name = if shut { tr(lang, "Trofeo oculto", "Hidden trophy") } else { t.name(lang) };
        let nr = Rect::from_min_max(pos2(r.min.x, pic.max.y + 4.0), r.max);
        kit::txc(&q, nr, &nt.fit(&q, name, cw), nt, if got || on { Color32::WHITE } else { white(0.66) });
        if resp.clicked() || super::super::nav::on(&resp) {
            s.gta.trophy_sel = Some(t.id);
        }
        // Tocarlo lo destapa; con el teclado hace falta Enter, que también cuenta como clic
        if resp.clicked() && t.hidden {
            s.gta.trophy_open.insert(t.id);
        }
    }
    if items.is_empty() {
        let none = if s.gta.trophy_filter == 1 { tr(lang, "Todavía no ganaste ninguno", "You have not earned any yet") } else { tr(lang, "Ya los tenés todos", "You have them all") };
        kit::txc(p, grid, none, T(F::Semi, 17.0 * k, 0.0), white(0.6));
    }
    let nt = T(F::Semi, (13.5 * k).max(11.0), 0.0);
    let tip = tr(
        lang,
        "Con el mod de trofeos en el juego se marcan solos. También podés marcarlos a mano.",
        "With the trophies mod in the game they get marked on their own. You can also mark them by hand.",
    );
    kit::txl(p, grid.min.x + 4.0, bottom + 24.0 * k, &nt.fit(p, tip, grid.width()), nt, white(0.6));

    if let Some(t) = sel {
        let r = Rect::from_min_max(pos2(area.max.x - 40.0 * k - info_w, y0), pos2(area.max.x - 40.0 * k, bottom));
        let shut = covered(s, t);
        info(ui, p, s, lang, d, t, shut, r, k, actions);
    }
}

#[allow(clippy::too_many_arguments)]
fn info(ui: &mut Ui, p: &Painter, s: &mut UiState, lang: Lang, d: &PageData, t: &'static Trophy, shut: bool, r: Rect, k: f32, actions: &mut UiActions) {
    let got = t.got(d.found);
    kit::fill(p, r, cr(ALL), card(rgba(17, 21, 32, 0.72)));
    let pad = 18.0 * k;
    let (x, w) = (r.min.x + pad, r.width() - pad * 2.0);
    let name = if shut { tr(lang, "Trofeo oculto", "Hidden trophy") } else { t.name(lang) };
    let title = kit::para_galley(p, w, 29.0 * k, &[(name.to_uppercase(), T(F::G700, 27.0 * k, 0.3), Color32::WHITE)]);
    let mut y = r.min.y + pad;
    let th = title.size().y;
    p.galley(pos2(x, y), title, Color32::WHITE);
    y += th + 8.0;
    line_pink(p, x, x + w, y);
    y += 12.0;
    let bh = (38.0 * k).round();
    let by = r.max.y - pad - bh;
    let side = w.min((by - y - 130.0 * k).max(90.0)).round();
    let pic = Rect::from_min_size(pos2(x + (w - side) * 0.5, y), vec2(side, side));
    if shut {
        kit::fill(p, pic, cr(SMALL), white(0.06));
        kit::txc(p, pic, "?", T(F::G700, 120.0 * k, 0.0), white(0.25));
    } else {
        picture(p, s, d, t, pic, Color32::WHITE, SMALL);
    }
    y = pic.max.y + 22.0 * k;
    let small = T(F::Bold, (14.0 * k).max(11.5), 0.0);
    cup(p, pos2(x + 9.0 * k, y), 18.0 * k, color(t.tier));
    let mut line = t.tier.name(lang).to_owned();
    if t.g > 0 {
        line = format!("{line}  ·  {} G", t.g);
    }
    kit::txl(p, x + 26.0 * k, y, &line, small, color(t.tier));
    let st = if got { tr(lang, "Ganado", "Earned") } else { tr(lang, "Sin ganar", "Not earned yet") };
    kit::txr(p, x + w, y, st, small, if got { ACCENT_TEAL_TEXT } else { white(0.6) });
    y += 20.0 * k;
    let how = if shut {
        tr(lang, "Puede adelantarte algo de la historia. Tocalo para ver qué hay que hacer.", "It may give away part of the story. Click it to see what to do.")
    } else {
        t.how(lang)
    };
    let body = Rect::from_min_max(pos2(x, y), pos2(x + w, by - 10.0));
    let g = kit::para_galley(p, w - 10.0, (21.0 * k).max(17.0), &[(how.to_owned(), T(F::Sans, (15.0 * k).max(12.0), 0.0), TEXT)]);
    let off = super::super::win::scroll(ui, &format!("gta_trophy_{}", t.id), body, g.size().y);
    p.with_clip_rect(body).galley(pos2(x, y - off), g, TEXT);
    let b = Rect::from_min_size(pos2(x, by), vec2(w, bh));
    if shut {
        if button(ui, p, b, tr(lang, "MOSTRAR", "SHOW"), true) {
            s.gta.trophy_open.insert(t.id);
        }
    } else if button(ui, p, b, if got { tr(lang, "DESMARCAR", "UNMARK") } else { tr(lang, "MARCAR GANADO", "MARK AS EARNED") }, !got) {
        actions.toggle_trophy = Some(t.id);
    }
}
