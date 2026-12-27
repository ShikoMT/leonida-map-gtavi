use egui::{Color32, Painter, Pos2, Rect, Stroke, pos2, vec2};

/// Crisp vector icons drawn directly with egui::Painter (zero emojis, zero ASCII placeholders).
pub fn draw_moon(p: &Painter, c: Pos2, r: f32, col: Color32) {
    // Crescent moon arc approximated with polyline
    let mut pts = Vec::with_capacity(20);
    for i in 0..=14 {
        let a = -0.35 + (i as f32 / 14.0) * (std::f32::consts::PI * 1.38);
        pts.push(pos2(c.x + a.cos() * r, c.y + a.sin() * r));
    }
    p.add(egui::Shape::line(pts, Stroke::new(1.7_f32, col)));
    // Inner crescent curve
    let mut inner = Vec::with_capacity(14);
    let ic = pos2(c.x + r * 0.42, c.y - r * 0.32);
    let ir = r * 0.78;
    for i in 0..=10 {
        let a = 1.05 + (i as f32 / 10.0) * 2.15;
        inner.push(pos2(ic.x + a.cos() * ir, ic.y + a.sin() * ir));
    }
    p.add(egui::Shape::line(inner, Stroke::new(1.5_f32, col)));
}

pub fn draw_sun(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.circle_stroke(c, r * 0.48, Stroke::new(1.7_f32, col));
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let a0 = pos2(c.x + a.cos() * r * 0.72, c.y + a.sin() * r * 0.72);
        let a1 = pos2(c.x + a.cos() * r * 1.05, c.y + a.sin() * r * 1.05);
        p.line_segment([a0, a1], Stroke::new(1.6_f32, col));
    }
}

pub fn draw_search(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let lc = pos2(c.x - r * 0.16, c.y - r * 0.16);
    let lr = r * 0.56;
    p.circle_stroke(lc, lr, Stroke::new(1.8_f32, col));
    p.line_segment(
        [
            pos2(lc.x + lr * 0.72, lc.y + lr * 0.72),
            pos2(c.x + r * 0.82, c.y + r * 0.82),
        ],
        Stroke::new(2.0_f32, col),
    );
}

pub fn draw_win_min(p: &Painter, c: Pos2, col: Color32) {
    p.line_segment(
        [pos2(c.x - 5.0, c.y + 0.5), pos2(c.x + 5.0, c.y + 0.5)],
        Stroke::new(1.2_f32, col),
    );
}

pub fn draw_win_max(p: &Painter, c: Pos2, maximized: bool, col: Color32) {
    if maximized {
        let r1 = Rect::from_min_size(pos2(c.x - 4.5, c.y - 2.5), vec2(7.0, 7.0));
        p.rect_stroke(r1, 0.0, Stroke::new(1.1_f32, col), egui::StrokeKind::Inside);
        p.line_segment(
            [pos2(c.x - 2.5, c.y - 2.5), pos2(c.x - 2.5, c.y - 4.5)],
            Stroke::new(1.1_f32, col),
        );
        p.line_segment(
            [pos2(c.x - 2.5, c.y - 4.5), pos2(c.x + 4.5, c.y - 4.5)],
            Stroke::new(1.1_f32, col),
        );
        p.line_segment(
            [pos2(c.x + 4.5, c.y - 4.5), pos2(c.x + 4.5, c.y + 2.5)],
            Stroke::new(1.1_f32, col),
        );
        p.line_segment(
            [pos2(c.x + 2.5, c.y + 2.5), pos2(c.x + 4.5, c.y + 2.5)],
            Stroke::new(1.1_f32, col),
        );
    } else {
        let r = Rect::from_center_size(c, vec2(9.0, 9.0));
        p.rect_stroke(r, 0.0, Stroke::new(1.1_f32, col), egui::StrokeKind::Inside);
    }
}

pub fn draw_win_close(p: &Painter, c: Pos2, col: Color32) {
    p.line_segment(
        [pos2(c.x - 4.5, c.y - 4.5), pos2(c.x + 4.5, c.y + 4.5)],
        Stroke::new(1.25_f32, col),
    );
    p.line_segment(
        [pos2(c.x + 4.5, c.y - 4.5), pos2(c.x - 4.5, c.y + 4.5)],
        Stroke::new(1.25_f32, col),
    );
}

pub fn draw_filters(p: &Painter, c: Pos2, col: Color32) {
    // 3 centered horizontal bars (funnel/filter icon)
    let st = Stroke::new(2.0_f32, col);
    p.line_segment([pos2(c.x - 7.5, c.y - 4.5), pos2(c.x + 7.5, c.y - 4.5)], st);
    p.line_segment([pos2(c.x - 5.0, c.y), pos2(c.x + 5.0, c.y)], st);
    p.line_segment([pos2(c.x - 2.2, c.y + 4.5), pos2(c.x + 2.2, c.y + 4.5)], st);
}

pub fn draw_layers(p: &Painter, c: Pos2, col: Color32) {
    let top = vec![
        pos2(c.x, c.y - 7.5),
        pos2(c.x + 8.0, c.y - 3.0),
        pos2(c.x, c.y + 1.5),
        pos2(c.x - 8.0, c.y - 3.0),
    ];
    p.add(egui::Shape::convex_polygon(top, col, Stroke::NONE));
    let st = Stroke::new(1.7_f32, col);
    p.add(egui::Shape::line(
        vec![
            pos2(c.x - 7.5, c.y + 1.5),
            pos2(c.x, c.y + 5.5),
            pos2(c.x + 7.5, c.y + 1.5),
        ],
        st,
    ));
    p.add(egui::Shape::line(
        vec![
            pos2(c.x - 7.5, c.y + 5.0),
            pos2(c.x, c.y + 9.0),
            pos2(c.x + 7.5, c.y + 5.0),
        ],
        st,
    ));
}

pub fn draw_pin_marker(p: &Painter, c: Pos2, col: Color32) {
    p.circle_filled(pos2(c.x, c.y - 2.5), 5.5, col);
    let tip = vec![
        pos2(c.x - 4.7, c.y),
        pos2(c.x + 4.7, c.y),
        pos2(c.x, c.y + 8.0),
    ];
    p.add(egui::Shape::convex_polygon(tip, col, Stroke::NONE));
    p.circle_filled(pos2(c.x, c.y - 2.5), 2.1, Color32::from_rgb(20, 18, 38));
}

pub fn draw_follow_crosshair(p: &Painter, c: Pos2, col: Color32) {
    p.circle_stroke(c, 5.5, Stroke::new(1.6_f32, col));
    p.circle_filled(c, 2.2, col);
    let st = Stroke::new(1.6_f32, col);
    p.line_segment([pos2(c.x, c.y - 8.5), pos2(c.x, c.y - 5.5)], st);
    p.line_segment([pos2(c.x, c.y + 5.5), pos2(c.x, c.y + 8.5)], st);
    p.line_segment([pos2(c.x - 8.5, c.y), pos2(c.x - 5.5, c.y)], st);
    p.line_segment([pos2(c.x + 5.5, c.y), pos2(c.x + 8.5, c.y)], st);
}

pub fn draw_trail(p: &Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.9_f32, col);
    let pts = vec![
        pos2(c.x - 6.0, c.y + 7.0),
        pos2(c.x - 6.0, c.y + 3.0),
        pos2(c.x - 4.0, c.y + 1.0),
        pos2(c.x + 4.0, c.y + 1.0),
        pos2(c.x + 6.0, c.y - 1.5),
        pos2(c.x + 4.0, c.y - 4.0),
        pos2(c.x - 3.5, c.y - 4.0),
    ];
    p.add(egui::Shape::line(pts, st));
}

pub fn draw_radar(p: &Painter, c: Pos2, col: Color32) {
    p.circle_stroke(c, 7.5, Stroke::new(1.4_f32, col));
    p.circle_stroke(c, 4.3, Stroke::new(1.3_f32, col));
    p.circle_filled(c, 1.8, col);
    p.line_segment([c, pos2(c.x + 5.5, c.y - 5.5)], Stroke::new(1.7_f32, col));
}

pub fn draw_north_arrow(p: &Painter, c: Pos2, col: Color32) {
    let tri_l = vec![
        pos2(c.x, c.y - 8.0),
        pos2(c.x - 5.8, c.y + 7.2),
        pos2(c.x, c.y + 3.8),
    ];
    let tri_r = vec![
        pos2(c.x, c.y - 8.0),
        pos2(c.x, c.y + 3.8),
        pos2(c.x + 5.8, c.y + 7.2),
    ];
    p.add(egui::Shape::convex_polygon(tri_l, col, Stroke::NONE));
    p.add(egui::Shape::convex_polygon(tri_r, col, Stroke::NONE));
}

pub fn draw_float_pip(p: &Painter, c: Pos2, col: Color32) {
    let outer = Rect::from_center_size(c, vec2(15.5, 12.0));
    p.rect_stroke(outer, 2.0, Stroke::new(1.6_f32, col), egui::StrokeKind::Inside);
    let inner = Rect::from_min_size(pos2(c.x + 0.5, c.y - 3.0), vec2(5.5, 4.5));
    p.rect_filled(inner, 1.0, col);
}

pub fn draw_gear(p: &Painter, c: Pos2, col: Color32) {
    p.circle_stroke(c, 5.0, Stroke::new(2.2_f32, col));
    p.circle_stroke(c, 2.1, Stroke::new(1.2_f32, col));
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let a0 = pos2(c.x + a.cos() * 5.6, c.y + a.sin() * 5.6);
        let a1 = pos2(c.x + a.cos() * 7.8, c.y + a.sin() * 7.8);
        p.line_segment([a0, a1], Stroke::new(2.2_f32, col));
    }
}

pub fn draw_help(p: &Painter, c: Pos2, col: Color32) {
    p.circle_filled(c, 8.0, col);
    p.text(
        pos2(c.x, c.y + 0.3),
        egui::Align2::CENTER_CENTER,
        "?",
        egui::FontId::new(12.0, egui::FontFamily::Name("bold".into())),
        Color32::from_rgb(16, 14, 32),
    );
}

pub fn draw_play_triangle(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let pts = vec![
        pos2(c.x - r * 0.48, c.y - r * 0.72),
        pos2(c.x + r * 0.76, c.y),
        pos2(c.x - r * 0.48, c.y + r * 0.72),
    ];
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

pub fn draw_layer_buildings(p: &Painter, c: Pos2, col: Color32) {
    p.rect_filled(Rect::from_min_size(pos2(c.x - 6.5, c.y - 1.5), vec2(3.5, 7.5)), 0.5, col);
    p.rect_filled(Rect::from_min_size(pos2(c.x - 1.8, c.y - 6.0), vec2(3.6, 12.0)), 0.5, col);
    p.rect_filled(Rect::from_min_size(pos2(c.x + 3.0, c.y - 3.5), vec2(3.5, 9.5)), 0.5, col);
}

pub fn draw_layer_roads(p: &Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(1.8_f32, col);
    p.line_segment([pos2(c.x - 3.0, c.y - 6.0), pos2(c.x - 6.0, c.y + 6.0)], st);
    p.line_segment([pos2(c.x + 3.0, c.y - 6.0), pos2(c.x + 6.0, c.y + 6.0)], st);
    p.line_segment([pos2(c.x, c.y - 4.5), pos2(c.x, c.y - 1.5)], Stroke::new(1.5_f32, col));
    p.line_segment([pos2(c.x, c.y + 1.5), pos2(c.x, c.y + 4.5)], Stroke::new(1.5_f32, col));
}

pub fn draw_layer_labels(p: &Painter, c: Pos2, col: Color32) {
    let st = Stroke::new(2.0_f32, col);
    p.line_segment([pos2(c.x - 5.5, c.y - 5.0), pos2(c.x + 5.5, c.y - 5.0)], st);
    p.line_segment([pos2(c.x, c.y - 5.0), pos2(c.x, c.y + 6.0)], st);
}

pub fn draw_layer_borders(p: &Painter, c: Pos2, col: Color32) {
    let r = Rect::from_center_size(c, vec2(12.0, 10.0));
    let st = Stroke::new(1.5_f32, col);
    // Dashed rectangle corners
    p.line_segment([r.left_top(), pos2(r.min.x + 3.5, r.min.y)], st);
    p.line_segment([r.left_top(), pos2(r.min.x, r.min.y + 3.5)], st);
    p.line_segment([r.right_top(), pos2(r.max.x - 3.5, r.min.y)], st);
    p.line_segment([r.right_top(), pos2(r.max.x, r.min.y + 3.5)], st);
    p.line_segment([r.left_bottom(), pos2(r.min.x + 3.5, r.max.y)], st);
    p.line_segment([r.left_bottom(), pos2(r.min.x, r.max.y - 3.5)], st);
    p.line_segment([r.right_bottom(), pos2(r.max.x - 3.5, r.max.y)], st);
    p.line_segment([r.right_bottom(), pos2(r.max.x, r.max.y - 3.5)], st);
}

pub fn draw_caret_down(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let pts = vec![
        pos2(c.x - sz, c.y - sz * 0.45),
        pos2(c.x + sz, c.y - sz * 0.45),
        pos2(c.x, c.y + sz * 0.65),
    ];
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

pub fn draw_caret_up(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let pts = vec![
        pos2(c.x - sz, c.y + sz * 0.55),
        pos2(c.x + sz, c.y + sz * 0.55),
        pos2(c.x, c.y - sz * 0.55),
    ];
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

pub fn draw_caret_right(p: &Painter, c: Pos2, sz: f32, col: Color32) {
    let pts = vec![
        pos2(c.x - sz * 0.45, c.y - sz),
        pos2(c.x + sz * 0.65, c.y),
        pos2(c.x - sz * 0.45, c.y + sz),
    ];
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
}

pub fn draw_checkmark(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.8_f32, col);
    p.line_segment(
        [pos2(c.x - r * 0.78, c.y + r * 0.05), pos2(c.x - r * 0.15, c.y + r * 0.65)],
        st,
    );
    p.line_segment(
        [pos2(c.x - r * 0.15, c.y + r * 0.65), pos2(c.x + r * 0.85, c.y - r * 0.58)],
        st,
    );
}

pub fn draw_target_crosshair(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.35_f32, col);
    p.circle_stroke(c, r * 0.56, st);
    p.circle_filled(c, r * 0.18, col);
    p.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y - r * 0.5)], st);
    p.line_segment([pos2(c.x, c.y + r * 0.5), pos2(c.x, c.y + r)], st);
    p.line_segment([pos2(c.x - r, c.y), pos2(c.x - r * 0.5, c.y)], st);
    p.line_segment([pos2(c.x + r * 0.5, c.y), pos2(c.x + r, c.y)], st);
}

pub fn draw_globe(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.35_f32, col);
    p.circle_stroke(c, r, st);
    p.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], st);
    // Meridian arcs
    let mut left_arc = Vec::with_capacity(9);
    let mut right_arc = Vec::with_capacity(9);
    for i in 0..=8 {
        let t = -std::f32::consts::FRAC_PI_2 + (i as f32 / 8.0) * std::f32::consts::PI;
        let y = c.y + t.sin() * r;
        let dx = t.cos() * r * 0.48;
        left_arc.push(pos2(c.x - dx, y));
        right_arc.push(pos2(c.x + dx, y));
    }
    p.add(egui::Shape::line(left_arc, st));
    p.add(egui::Shape::line(right_arc, st));
}

pub fn draw_refresh_arrows(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.4_f32, col);
    let mut top_arc = Vec::with_capacity(10);
    let mut bot_arc = Vec::with_capacity(10);
    for i in 0..=8 {
        let a1 = std::f32::consts::PI * (1.05 + (i as f32 / 8.0) * 0.72);
        top_arc.push(pos2(c.x + a1.cos() * r, c.y + a1.sin() * r));
        let a2 = std::f32::consts::PI * (0.05 + (i as f32 / 8.0) * 0.72);
        bot_arc.push(pos2(c.x + a2.cos() * r, c.y + a2.sin() * r));
    }
    p.add(egui::Shape::line(top_arc, st));
    p.add(egui::Shape::line(bot_arc, st));
    // Small arrowheads
    p.line_segment([pos2(c.x + r * 0.72, c.y - r * 0.55), pos2(c.x + r * 0.72, c.y - r * 0.12)], st);
    p.line_segment([pos2(c.x + r * 0.72, c.y - r * 0.12), pos2(c.x + r * 0.28, c.y - r * 0.12)], st);
    p.line_segment([pos2(c.x - r * 0.72, c.y + r * 0.55), pos2(c.x - r * 0.72, c.y + r * 0.12)], st);
    p.line_segment([pos2(c.x - r * 0.72, c.y + r * 0.12), pos2(c.x - r * 0.28, c.y + r * 0.12)], st);
}

pub fn draw_phone(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.4_f32, col);
    let rect = Rect::from_center_size(c, vec2(r * 1.15, r * 1.9));
    p.rect_stroke(rect, 2.0, st, egui::StrokeKind::Inside);
    p.line_segment(
        [pos2(c.x - r * 0.18, rect.max.y - 2.4), pos2(c.x + r * 0.18, rect.max.y - 2.4)],
        st,
    );
}

pub fn draw_gamepad(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.35_f32, col);
    let body = Rect::from_center_size(c, vec2(r * 2.0, r * 1.25));
    p.rect_stroke(body, 4.0, st, egui::StrokeKind::Inside);
    // D-pad left
    p.line_segment([pos2(c.x - r * 0.62, c.y), pos2(c.x - r * 0.22, c.y)], st);
    p.line_segment([pos2(c.x - r * 0.42, c.y - r * 0.2), pos2(c.x - r * 0.42, c.y + r * 0.2)], st);
    // Buttons right
    p.circle_filled(pos2(c.x + r * 0.35, c.y + r * 0.12), 1.0, col);
    p.circle_filled(pos2(c.x + r * 0.62, c.y - r * 0.12), 1.0, col);
}

pub fn draw_star(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let mut pts = Vec::with_capacity(11);
    for i in 0..=10 {
        let a = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
        let rad = if i % 2 == 0 { r } else { r * 0.44 };
        pts.push(pos2(c.x + a.cos() * rad, c.y + a.sin() * rad));
    }
    p.add(egui::Shape::line(pts, Stroke::new(1.35_f32, col)));
}

pub fn draw_keyboard(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.35_f32, col);
    let rect = Rect::from_center_size(c, vec2(r * 2.0, r * 1.3));
    p.rect_stroke(rect, 2.0, st, egui::StrokeKind::Inside);
    for dx in [-0.55, -0.18, 0.18, 0.55] {
        p.circle_filled(pos2(c.x + dx * r, c.y - r * 0.18), 0.9, col);
    }
    p.line_segment(
        [pos2(c.x - r * 0.45, c.y + r * 0.25), pos2(c.x + r * 0.45, c.y + r * 0.25)],
        st,
    );
}

pub fn draw_folder(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.4_f32, col);
    let pts = vec![
        pos2(c.x - r, c.y - r * 0.65),
        pos2(c.x - r * 0.2, c.y - r * 0.65),
        pos2(c.x, c.y - r * 0.4),
        pos2(c.x + r, c.y - r * 0.4),
        pos2(c.x + r, c.y + r * 0.72),
        pos2(c.x - r, c.y + r * 0.72),
        pos2(c.x - r, c.y - r * 0.65),
    ];
    p.add(egui::Shape::line(pts, st));
}

pub fn draw_app_window(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.4_f32, col);
    let rect = Rect::from_center_size(c, vec2(r * 1.95, r * 1.55));
    p.rect_stroke(rect, 2.0, st, egui::StrokeKind::Inside);
    p.line_segment(
        [pos2(rect.min.x, rect.min.y + r * 0.48), pos2(rect.max.x, rect.min.y + r * 0.48)],
        st,
    );
    p.circle_filled(pos2(rect.min.x + 3.2, rect.min.y + r * 0.24), 0.9, col);
    p.circle_filled(pos2(rect.min.x + 6.0, rect.min.y + r * 0.24), 0.9, col);
}

pub fn draw_kofi_cup(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let cup = Rect::from_min_size(pos2(c.x - r * 0.75, c.y - r * 0.5), vec2(r * 1.2, r * 1.05));
    p.rect_filled(cup, egui::CornerRadius { nw: 1, ne: 1, sw: 4, se: 4 }, col);
    p.circle_stroke(
        pos2(cup.max.x + 1.0, cup.center().y - 0.5),
        r * 0.34,
        Stroke::new(1.5_f32, col),
    );
    // Small red heart inside cup
    p.circle_filled(cup.center(), r * 0.26, Color32::from_rgb(255, 94, 91));
}

pub fn draw_info_circle(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.4_f32, col);
    p.circle_stroke(c, r, st);
    p.circle_filled(pos2(c.x, c.y - r * 0.38), 1.0, col);
    p.line_segment([pos2(c.x, c.y - r * 0.05), pos2(c.x, c.y + r * 0.48)], st);
}

pub fn draw_lightbulb(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let st = Stroke::new(1.4_f32, col);
    p.circle_stroke(pos2(c.x, c.y - r * 0.12), r * 0.52, st);
    p.line_segment([pos2(c.x - r * 0.26, c.y + r * 0.52), pos2(c.x + r * 0.26, c.y + r * 0.52)], st);
    p.line_segment([pos2(c.x - r * 0.2, c.y + r * 0.78), pos2(c.x + r * 0.2, c.y + r * 0.78)], st);
}
