//! Custom Android-style inertial scroll engine (`FlingScroll`) for all lists and horizontal bars.
//!
//! - Release velocity computed from finger samples in the last 80-100 ms.
//! - Smooth exponential deceleration (`exp(-k * dt)`), framerate-independent.
//! - Consecutive flings in the same direction accumulate velocity.
//! - Touching while gliding stops immediately without overshoot; boundaries stop cleanly with no bounce.
//! - Virtualization helper `visible_item_range` ensures only visible rows are laid out and painted.

use egui::{Pos2, Rect, Sense, Ui, Vec2};
use std::collections::VecDeque;

/// Time window (seconds) used to estimate finger release velocity (80-100 ms).
pub const SAMPLE_WINDOW_S: f64 = 0.095;
/// If finger stayed still for longer than this before lift, release velocity is 0.
const STALE_LIFT_S: f64 = 0.085;
/// Exponential deceleration rate (1/s). At 2.25/s, a 3000 dp/s fling travels ~1333 dp (>= 1000 dp).
pub const FLING_DECEL_RATE: f32 = 2.25;
/// Speed threshold below which scrolling settles completely (dp/s).
pub const FLING_STOP_SPEED: f32 = 10.0;
/// Maximum velocity cap (dp/s) to keep multi-fling stacking controllable.
pub const FLING_MAX_SPEED: f32 = 12_000.0;
/// Maximum duration between touch-down and release for consecutive flings to stack.
const CHAIN_MAX_HOLD_S: f64 = 0.30;
/// Fraction of previous fling velocity carried into a chained same-direction fling.
const CHAIN_RETAIN: f32 = 0.65;

#[derive(Debug, Clone)]
pub struct FlingScroll {
    /// Current scroll offset in logical dp (`0.0 ..= max_offset`).
    pub offset: f32,
    /// Maximum scrollable offset (`(content_size - viewport_size).max(0.0)`).
    pub max_offset: f32,
    /// Current inertial velocity in dp/s (positive = scrolling down/right, increasing `offset`).
    pub velocity: f32,
    /// Whether a finger/pointer is currently dragging this scroll container.
    pub dragging: bool,
    /// Velocity that was active right before the latest touch-down (for consecutive fling stacking).
    pre_touch_vel: f32,
    touch_down_time: f64,
    last_pos_dp: f32,
    drag_accum_dp: f32,
    /// Ring buffer of `(time_s, pointer_axis_pos_dp)` over the last ~100 ms.
    samples: VecDeque<(f64, f32)>,
}

impl Default for FlingScroll {
    fn default() -> Self {
        Self::new()
    }
}

impl FlingScroll {
    pub fn new() -> Self {
        Self {
            offset: 0.0,
            max_offset: 0.0,
            velocity: 0.0,
            dragging: false,
            pre_touch_vel: 0.0,
            touch_down_time: 0.0,
            last_pos_dp: 0.0,
            drag_accum_dp: 0.0,
            samples: VecDeque::with_capacity(32),
        }
    }

    pub fn is_gliding(&self) -> bool {
        !self.dragging && self.velocity.abs() >= FLING_STOP_SPEED
    }

    pub fn is_at_top(&self) -> bool {
        self.offset <= 1.0
    }

    pub fn set_bounds(&mut self, content_size: f32, viewport_size: f32) {
        self.max_offset = (content_size - viewport_size).max(0.0);
        if self.offset > self.max_offset {
            self.offset = self.max_offset;
            if self.velocity > 0.0 {
                self.velocity = 0.0;
            }
        }
        if self.offset < 0.0 {
            self.offset = 0.0;
            if self.velocity < 0.0 {
                self.velocity = 0.0;
            }
        }
    }

    pub fn scroll_to(&mut self, target_offset: f32) {
        self.offset = target_offset.clamp(0.0, self.max_offset);
        self.velocity = 0.0;
    }

    pub fn stop(&mut self) {
        self.velocity = 0.0;
        self.pre_touch_vel = 0.0;
    }

    /// Touch/pointer pressed down inside the scroll viewport.
    /// Immediately brakes any active fling; remembers prior velocity in case the user chains a fling.
    pub fn on_pointer_down(&mut self, axis_pos_dp: f32, now_s: f64) {
        self.pre_touch_vel = self.velocity;
        self.velocity = 0.0;
        self.dragging = true;
        self.touch_down_time = now_s;
        self.last_pos_dp = axis_pos_dp;
        self.drag_accum_dp = 0.0;
        self.samples.clear();
        self.samples.push_back((now_s, axis_pos_dp));
    }

    /// Touch/pointer moved along the scroll axis.
    pub fn on_pointer_move(&mut self, axis_pos_dp: f32, now_s: f64) {
        if !self.dragging {
            self.on_pointer_down(axis_pos_dp, now_s);
            return;
        }
        let delta = axis_pos_dp - self.last_pos_dp;
        self.last_pos_dp = axis_pos_dp;
        self.drag_accum_dp += delta.abs();

        // Dragging finger upward/leftward (negative delta) increases scroll offset
        self.offset = (self.offset - delta).clamp(0.0, self.max_offset);

        // Keep samples within slightly more than SAMPLE_WINDOW_S
        self.samples.push_back((now_s, axis_pos_dp));
        while let Some(&(t, _)) = self.samples.front() {
            if now_s - t > SAMPLE_WINDOW_S + 0.025 && self.samples.len() > 2 {
                self.samples.pop_front();
            } else {
                break;
            }
        }
    }

    /// Touch/pointer lifted: calculates release velocity over the last 80-100 ms and starts inertia.
    pub fn on_pointer_up(&mut self, now_s: f64) {
        if !self.dragging {
            return;
        }
        self.dragging = false;

        let raw_vel = self.compute_release_velocity(now_s);
        let hold_s = now_s - self.touch_down_time;

        if raw_vel.abs() >= 60.0 {
            let chained = if hold_s <= CHAIN_MAX_HOLD_S
                && self.pre_touch_vel.abs() >= 100.0
                && self.pre_touch_vel.signum() == raw_vel.signum()
            {
                raw_vel + self.pre_touch_vel * CHAIN_RETAIN
            } else {
                raw_vel
            };
            self.velocity = chained.clamp(-FLING_MAX_SPEED, FLING_MAX_SPEED);
        } else {
            self.velocity = 0.0;
        }

        // Stop immediately if already pressed against the boundary in that direction
        if (self.offset <= 0.0 && self.velocity < 0.0)
            || (self.offset >= self.max_offset && self.velocity > 0.0)
        {
            self.velocity = 0.0;
        }

        self.pre_touch_vel = 0.0;
        self.samples.clear();
    }

    /// Directly injects a fling impulse (dp/s). Consecutive impulses in the same direction add up.
    /// Positive velocity scrolls down/right (increases `offset`); negative scrolls up/left.
    pub fn apply_impulse(&mut self, vel_dp_per_s: f32) {
        self.dragging = false;
        let combined = if self.velocity.abs() >= FLING_STOP_SPEED
            && self.velocity.signum() == vel_dp_per_s.signum()
        {
            self.velocity * CHAIN_RETAIN + vel_dp_per_s
        } else {
            vel_dp_per_s
        };
        self.velocity = combined.clamp(-FLING_MAX_SPEED, FLING_MAX_SPEED);
        if (self.offset <= 0.0 && self.velocity < 0.0)
            || (self.offset >= self.max_offset && self.velocity > 0.0)
        {
            self.velocity = 0.0;
        }
    }

    /// Mouse wheel / trackpad scroll delta (positive = scroll down).
    pub fn apply_wheel_delta(&mut self, delta_dp: f32) {
        self.offset = (self.offset - delta_dp).clamp(0.0, self.max_offset);
        self.velocity = 0.0;
    }

    fn compute_release_velocity(&self, now_s: f64) -> f32 {
        let Some(&(last_t, last_pos)) = self.samples.back() else {
            return 0.0;
        };
        // If finger paused at the end before releasing, do not fling
        if now_s - last_t > STALE_LIFT_S {
            return 0.0;
        }
        let cutoff = last_t - SAMPLE_WINDOW_S;
        // Find oldest sample inside [last_t - SAMPLE_WINDOW_S, last_t]
        let mut first = (last_t, last_pos);
        for &(t, pos) in self.samples.iter().rev() {
            first = (t, pos);
            if t <= cutoff {
                break;
            }
        }
        let dt = (last_t - first.0) as f32;
        if dt < 0.004 {
            return 0.0;
        }
        // Negative pointer displacement = positive scroll offset velocity
        -(last_pos - first.1) / dt
    }

    /// Advances inertial glide by `dt` seconds (framerate-independent analytical exponential decay).
    /// Returns `true` if still animating and another frame is needed.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.dragging {
            return true;
        }
        if self.velocity.abs() < FLING_STOP_SPEED {
            self.velocity = 0.0;
            return false;
        }
        let dt = dt.clamp(0.0, 0.05);
        let decay = (-FLING_DECEL_RATE * dt).exp();
        // Exact integral of v0 * exp(-k * t) over [0, dt]
        let disp = self.velocity * (1.0 - decay) / FLING_DECEL_RATE;
        let next = self.offset + disp;

        if next <= 0.0 {
            self.offset = 0.0;
            self.velocity = 0.0;
            return false;
        }
        if next >= self.max_offset {
            self.offset = self.max_offset;
            self.velocity = 0.0;
            return false;
        }

        self.offset = next;
        self.velocity *= decay;
        if self.velocity.abs() < FLING_STOP_SPEED {
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }

    /// Integrates pointer press/drag/release and mouse wheel directly inside `viewport_rect`
    /// using egui's pointer state and monotonic `now_s`.
    /// Returns `true` if the user actively dragged enough to suppress a tap click on child rows.
    pub fn handle_egui_input(
        &mut self,
        ctx: &egui::Context,
        viewport_rect: Rect,
        horizontal: bool,
        now_s: f64,
        allow_drag: bool,
    ) -> bool {
        let mut dragged_past_slop = false;
        let (pressed, released, pos, wheel) = ctx.input(|i| {
            let p = i.pointer.interact_pos();
            let wheel = if horizontal {
                i.smooth_scroll_delta.x + i.smooth_scroll_delta.y
            } else {
                i.smooth_scroll_delta.y
            };
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                p,
                wheel,
            )
        });

        if let Some(p) = pos {
            let axis = if horizontal { p.x } else { p.y };
            if allow_drag && pressed && viewport_rect.contains(p) {
                self.on_pointer_down(axis, now_s);
            } else if self.dragging && allow_drag {
                if released {
                    dragged_past_slop = self.drag_accum_dp > 8.0;
                    self.on_pointer_up(now_s);
                } else {
                    self.on_pointer_move(axis, now_s);
                    dragged_past_slop = self.drag_accum_dp > 8.0;
                }
            }
            if wheel.abs() > 0.1 && viewport_rect.contains(p) {
                self.apply_wheel_delta(wheel);
            }
        } else if self.dragging && released {
            dragged_past_slop = self.drag_accum_dp > 8.0;
            self.on_pointer_up(now_s);
        }

        dragged_past_slop
    }

    /// Draws a subtle thin scrollbar indicator on the right (vertical) or bottom (horizontal) edge
    /// when `max_offset > 1.0`.
    pub fn paint_scrollbar(&self, ui: &Ui, viewport_rect: Rect, horizontal: bool) {
        if self.max_offset <= 1.0 {
            return;
        }
        let painter = ui.painter();
        let alpha = if self.dragging || self.is_gliding() { 115 } else { 42 };
        let col = egui::Color32::from_rgba_unmultiplied(230, 234, 255, alpha);
        if horizontal {
            let total = viewport_rect.width() + self.max_offset;
            let thumb_w = ((viewport_rect.width() / total) * viewport_rect.width()).clamp(24.0, viewport_rect.width());
            let frac = (self.offset / self.max_offset).clamp(0.0, 1.0);
            let x = viewport_rect.min.x + frac * (viewport_rect.width() - thumb_w);
            let r = Rect::from_min_size(Pos2::new(x, viewport_rect.max.y - 3.0), Vec2::new(thumb_w, 2.5));
            painter.rect_filled(r, 1.5, col);
        } else {
            let total = viewport_rect.height() + self.max_offset;
            let thumb_h = ((viewport_rect.height() / total) * viewport_rect.height()).clamp(28.0, viewport_rect.height());
            let frac = (self.offset / self.max_offset).clamp(0.0, 1.0);
            let y = viewport_rect.min.y + frac * (viewport_rect.height() - thumb_h);
            let r = Rect::from_min_size(Pos2::new(viewport_rect.max.x - 4.0, y), Vec2::new(2.5, thumb_h));
            painter.rect_filled(r, 1.5, col);
        }
    }
}

/// Computes the inclusive-exclusive index range `[start..end)` of items whose vertical spans
/// `(item_tops[i], item_tops[i] + item_heights[i])` intersect `[scroll_y - overscan, scroll_y + viewport_h + overscan]`.
pub fn visible_item_range(
    item_tops: &[f32],
    item_heights: &[f32],
    scroll_y: f32,
    viewport_h: f32,
    overscan: f32,
) -> std::ops::Range<usize> {
    let n = item_tops.len().min(item_heights.len());
    if n == 0 {
        return 0..0;
    }
    let vis_top = (scroll_y - overscan).max(0.0);
    let vis_bot = scroll_y + viewport_h + overscan;

    // Binary search first item whose bottom > vis_top
    let start = item_tops.partition_point(|&top| {
        let idx = 0;
        let _ = idx;
        top < vis_top
    });
    // Back up while previous item's bottom still reaches into vis_top
    let mut s = start;
    while s > 0 && item_tops[s - 1] + item_heights[s - 1] > vis_top {
        s -= 1;
    }
    let mut e = s;
    while e < n && item_tops[e] <= vis_bot {
        e += 1;
    }
    s..e
}

/// Helper to create a clipped child `egui::Ui` translated by `-scroll.offset` for variable-height
/// content when total height is measured dynamically.
pub fn show_vertical_clipped<R>(
    ui: &mut Ui,
    id_salt: &str,
    viewport_rect: Rect,
    scroll: &mut FlingScroll,
    now_s: f64,
    allow_drag: bool,
    add_contents: impl FnOnce(&mut Ui, bool) -> R,
) -> R {
    let dragged = scroll.handle_egui_input(ui.ctx(), viewport_rect, false, now_s, allow_drag);
    // Reserve background interaction so drags on empty space inside the scroll area also work
    let _bg_resp = ui.interact(viewport_rect, ui.id().with(id_salt), Sense::hover());

    let content_top = viewport_rect.min.y - scroll.offset;
    let max_rect = Rect::from_min_max(
        Pos2::new(viewport_rect.min.x, content_top),
        Pos2::new(viewport_rect.max.x, content_top + 100_000.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id_salt)
            .max_rect(max_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(viewport_rect);

    let out = add_contents(&mut child, dragged);

    let used_h = (child.min_rect().max.y - content_top).max(0.0);
    scroll.set_bounds(used_h, viewport_rect.height());
    scroll.paint_scrollbar(ui, viewport_rect, false);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simulate_until_stop(s: &mut FlingScroll, dt: f32) -> (f32, usize) {
        let start = s.offset;
        let mut steps = 0;
        while s.step(dt) && steps < 5000 {
            steps += 1;
        }
        (s.offset - start, steps)
    }

    #[test]
    fn fling_3000_dp_per_sec_travels_at_least_1000_dp() {
        let mut s = FlingScroll::new();
        s.set_bounds(5000.0, 600.0);
        s.apply_impulse(3000.0);
        let (traveled, steps) = simulate_until_stop(&mut s, 1.0 / 60.0);
        assert!(
            traveled >= 1000.0,
            "3000 dp/s fling only traveled {traveled:.1} dp (expected >= 1000 dp)"
        );
        assert!(steps > 20, "Fling stopped too abruptly in {steps} frames");
    }

    #[test]
    fn two_consecutive_flings_travel_more_than_one() {
        // Single fling
        let mut single = FlingScroll::new();
        single.set_bounds(8000.0, 600.0);
        single.apply_impulse(3000.0);
        let (dist_one, _) = simulate_until_stop(&mut single, 1.0 / 60.0);

        // Two consecutive flings via touch gestures (2nd gesture after 0.15s while gliding)
        let mut chained = FlingScroll::new();
        chained.set_bounds(8000.0, 600.0);
        // First gesture: 3000 dp/s over 80 ms (finger moves up 240 dp)
        chained.on_pointer_down(600.0, 0.00);
        chained.on_pointer_move(480.0, 0.04);
        chained.on_pointer_move(360.0, 0.08);
        chained.on_pointer_up(0.08);
        let v1 = chained.velocity;
        assert!((v1 - 3000.0).abs() < 50.0, "Expected ~3000 dp/s, got {v1}");

        // Glide for 150 ms
        for _ in 0..9 {
            chained.step(1.0 / 60.0);
        }
        // Second gesture in the same direction (3000 dp/s over 80 ms)
        chained.on_pointer_down(600.0, 0.23);
        chained.on_pointer_move(480.0, 0.27);
        chained.on_pointer_move(360.0, 0.31);
        chained.on_pointer_up(0.31);
        let v2 = chained.velocity;
        assert!(
            v2 > v1 * 1.25,
            "Second chained fling should stack velocity: v1={v1:.1}, v2={v2:.1}"
        );
        let (_, _) = simulate_until_stop(&mut chained, 1.0 / 60.0);
        assert!(
            chained.offset > dist_one * 1.3,
            "Two flings traveled {:.1} dp vs single {:.1} dp",
            chained.offset,
            dist_one
        );
    }

    #[test]
    fn touching_stops_fling_and_bounds_never_bounce() {
        let mut s = FlingScroll::new();
        s.set_bounds(1200.0, 600.0); // max_offset = 600
        s.apply_impulse(3000.0);
        assert!(s.step(1.0 / 60.0));
        assert!(s.velocity > 1000.0);

        // Touch down -> immediately stops
        s.on_pointer_down(300.0, 0.50);
        assert_eq!(s.velocity, 0.0);
        // Lift without moving -> stays stopped
        s.on_pointer_up(0.55);
        assert_eq!(s.velocity, 0.0);
        assert!(!s.step(1.0 / 60.0));

        // Strong fling into bottom edge -> clamps cleanly at max_offset, velocity = 0
        s.apply_impulse(4000.0);
        let (_, _) = simulate_until_stop(&mut s, 1.0 / 60.0);
        assert_eq!(s.offset, 600.0);
        assert_eq!(s.velocity, 0.0);
    }

    #[test]
    fn visible_item_range_virtualizes_correctly() {
        let tops: Vec<f32> = (0..100).map(|i| i as f32 * 42.0).collect();
        let heights = vec![42.0; 100];
        let range = visible_item_range(&tops, &heights, 840.0, 420.0, 42.0);
        // Scroll at 840 = row 20, viewport 420 = 10 rows (20..30), overscan 42 = 1 row each side
        assert!(range.start <= 20 && range.start >= 18);
        assert!(range.end >= 30 && range.end <= 33);
        assert!(range.len() < 16, "Should only draw visible rows, got {}", range.len());
    }
}
