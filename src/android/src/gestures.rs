//! Multi-touch gesture recognizer for Android:
//! - 1-finger pan with exponential velocity inertia (2.4/s decay, 90 ms velocity window)
//! - 2-finger simultaneous pinch-zoom (anchored at midpoint), midpoint pan, twist rotate, and tilt
//! - Double-tap zoom in
//! - Single-tap POI pick (>= 28 dp tolerance)
//! - Long-press detection (>= 500 ms) for adding custom markers
//! - Swipe-to-close gestures for the left category drawer and bottom POI sheet
//! - Strict UI isolation: touches starting over UI never move the map

use glam::Vec2;
use std::collections::{HashMap, VecDeque};
use std::time::Instant;

/// Velocity sampling window for 1-finger map pan release (80-100 ms).
const PAN_SAMPLE_WINDOW_S: f32 = 0.095;
/// If finger paused longer than this before lift, launch no inertia.
const PAN_STALE_LIFT_S: f32 = 0.085;
/// Exponential deceleration rate for map pan inertia (1/s, target range 2..3).
pub const MAP_INERTIA_DECEL: f32 = 2.4;
/// Long-press threshold in seconds.
pub const LONG_PRESS_SECS: f32 = 0.50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchOwner {
    Map,
    Ui,
    DrawerSwipe,
    SheetSwipe,
    /// Window (settings, help, photo...): slides down to close, like the card
    ModalSwipe,
}

/// What two fingers are doing; decided once, after a few dp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TwoMode {
    Undecided,
    /// Pinch, twist and move
    Transform,
    /// Both fingers up or down together
    Tilt,
}

#[derive(Debug, Clone, Copy)]
struct Pointer {
    id: u64,
    start_px: Vec2,
    pos_px: Vec2,
    prev_px: Vec2,
    start_time: Instant,
    moved_max_dp: f32,
    long_press_fired: bool,
}

#[derive(Debug, Clone)]
pub enum GestureAction {
    /// 1-finger ground pan `(prev_px, curr_px)`
    Pan { prev_px: Vec2, curr_px: Vec2 },
    /// 2-finger transform around midpoint
    TwoFinger {
        prev_mid: Vec2,
        curr_mid: Vec2,
        scale_ratio: f32,
        angle_delta: f32,
        tilt_delta_rad: f32,
    },
    /// Single tap on map (physical px)
    Tap(Vec2),
    /// Double tap on map (physical px)
    DoubleTap(Vec2),
    /// Long press on map (physical px) — opens custom marker editor
    LongPress(Vec2),
    /// Swipe to the right that began on the left edge
    OpenDrawer,
}

pub struct GestureEngine {
    pointers: HashMap<u64, Pointer>,
    /// Fingers that egui is following: it must hear their end, whatever the first finger was doing.
    ui_fingers: Vec<u64>,
    owner: Option<TouchOwner>,

    // 1-finger pan velocity ring buffer (last ~100 ms) in physical px
    pan_samples: VecDeque<(Instant, Vec2)>,
    pre_touch_inertia_px: Vec2,
    touch_down_time: Option<Instant>,
    pub inertia_vel_px: Vec2,

    // Double-tap tracking
    last_tap_pos_px: Option<Vec2>,
    last_tap_time: Option<Instant>,

    // 2-finger deadzones so pure pinch doesn't accidentally rotate or tilt
    two_finger_rot_unlocked: bool,
    two_finger_rot_accum: f32,
    two_mode: TwoMode,
    /// Fingers when the second one landed, and at the last applied step
    two_start: Option<[(u64, Vec2); 2]>,
    two_last: [Vec2; 2],
    /// Finger already moved in this step: Android reports them one by one
    two_pending: Option<u64>,

    /// The touch began on the left edge and may still open the filters
    edge_pending: bool,
    edge_done: bool,

    // Panel swipe state (logical dp)
    /// Negative offset as drawer is dragged left (`<= 0.0`).
    pub drawer_drag_dp: f32,
    pub drawer_dragging: bool,
    drawer_vel_dp: f32,

    /// Positive offset as sheet is dragged down (`>= 0.0`).
    pub sheet_drag_dp: f32,
    pub sheet_dragging: bool,
    sheet_vel_dp: f32,
    sheet_drag_locked: Option<bool>, // Some(true) = closing sheet, Some(false) = scrolling content
    drawer_drag_locked: Option<bool>,
    last_move_time: Option<Instant>,
}

impl Default for GestureEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl GestureEngine {
    pub fn new() -> Self {
        Self {
            pointers: HashMap::new(),
            ui_fingers: Vec::new(),
            owner: None,
            pan_samples: VecDeque::with_capacity(32),
            pre_touch_inertia_px: Vec2::ZERO,
            touch_down_time: None,
            inertia_vel_px: Vec2::ZERO,
            last_tap_pos_px: None,
            last_tap_time: None,
            two_finger_rot_unlocked: false,
            two_finger_rot_accum: 0.0,
            two_mode: TwoMode::Undecided,
            two_start: None,
            two_last: [Vec2::ZERO; 2],
            two_pending: None,
            edge_pending: false,
            edge_done: false,
            drawer_drag_dp: 0.0,
            drawer_dragging: false,
            drawer_vel_dp: 0.0,
            sheet_drag_dp: 0.0,
            sheet_dragging: false,
            sheet_vel_dp: 0.0,
            sheet_drag_locked: None,
            drawer_drag_locked: None,
            last_move_time: None,
        }
    }

    pub fn is_active(&self) -> bool {
        !self.pointers.is_empty() || self.inertia_vel_px.length_squared() > 16.0
    }

    pub fn has_map_touch_or_inertia(&self) -> bool {
        (self.owner == Some(TouchOwner::Map) && !self.pointers.is_empty())
            || self.inertia_vel_px.length_squared() > 16.0
    }

    pub fn owner(&self) -> Option<TouchOwner> {
        self.owner
    }

    pub fn cancel_inertia(&mut self) {
        self.inertia_vel_px = Vec2::ZERO;
        self.pre_touch_inertia_px = Vec2::ZERO;
    }

    /// A still finger may become a long press: frames must keep coming until it does.
    pub fn awaiting_long_press(&self) -> bool {
        self.owner == Some(TouchOwner::Map)
            && self.pointers.len() == 1
            && self
                .pointers
                .values()
                .all(|p| !p.long_press_fired && p.moved_max_dp < 10.0)
    }

    /// Checks whether a stationary 1-finger map hold has crossed the long-press threshold.
    pub fn poll_long_press(&mut self) -> Option<Vec2> {
        if self.owner != Some(TouchOwner::Map) || self.pointers.len() != 1 {
            return None;
        }
        let p = self.pointers.values_mut().next()?;
        if !p.long_press_fired
            && p.moved_max_dp < 10.0
            && p.start_time.elapsed().as_secs_f32() >= LONG_PRESS_SECS
        {
            p.long_press_fired = true;
            return Some(p.pos_px);
        }
        None
    }

    /// A finger that landed on a panel. True when the map already has another one: this finger is
    /// then only for the panel, and must not zoom or turn the map.
    pub fn start_ui_finger(&mut self, id: u64) -> bool {
        self.ui_fingers.retain(|&f| f != id);
        self.ui_fingers.push(id);
        let extra = self.owner == Some(TouchOwner::Map) && !self.pointers.is_empty();
        if extra {
            // The finger resting on the map is just holding the tablet: no marker and no tap from it
            self.pointers.values_mut().for_each(|p| p.long_press_fired = true);
        }
        extra
    }

    pub fn is_ui_finger(&self, id: u64) -> bool {
        self.ui_fingers.contains(&id)
    }

    /// True if egui was following this finger.
    pub fn end_ui_finger(&mut self, id: u64) -> bool {
        let n = self.ui_fingers.len();
        self.ui_fingers.retain(|&f| f != id);
        self.ui_fingers.len() != n
    }

    /// The window went away with fingers down: their end will never arrive.
    pub fn forget_fingers(&mut self) -> Vec<u64> {
        self.pointers.clear();
        self.owner = None;
        self.drawer_dragging = false;
        self.sheet_dragging = false;
        self.cancel_inertia();
        std::mem::take(&mut self.ui_fingers)
    }

    /// Starts a touch pointer. Caller passes what hit-test zone the touch landed in.
    pub fn on_touch_start(&mut self, id: u64, pos_px: Vec2, hit_owner: TouchOwner) {
        let now = Instant::now();
        if hit_owner == TouchOwner::Map {
            self.pre_touch_inertia_px = self.inertia_vel_px;
            self.inertia_vel_px = Vec2::ZERO;
        }
        if self.pointers.is_empty() {
            self.owner = Some(hit_owner);
            self.touch_down_time = Some(now);
            self.last_move_time = Some(now);
            self.pan_samples.clear();
            self.pan_samples.push_back((now, pos_px));
            self.two_finger_rot_unlocked = false;
            self.two_finger_rot_accum = 0.0;
            self.two_start = None;
            self.edge_pending = false;
            self.edge_done = false;
            self.drawer_drag_locked = None;
            self.sheet_drag_locked = None;
            self.drawer_vel_dp = 0.0;
            self.sheet_vel_dp = 0.0;
        } else if self.pointers.len() == 1 && self.owner == Some(TouchOwner::Map) {
            // Second finger joined map gesture
            self.pan_samples.clear();
            self.pre_touch_inertia_px = Vec2::ZERO;
            self.two_finger_rot_unlocked = false;
            self.two_finger_rot_accum = 0.0;
            self.edge_pending = false;
            let first = self.pointers.values().next().map(|p| (p.id, p.pos_px)).unwrap_or((id, pos_px));
            self.two_start = Some([first, (id, pos_px)]);
            self.two_last = [first.1, pos_px];
            self.two_pending = None;
            self.two_mode = TwoMode::Undecided;
        } else {
            // A third finger: start over when two remain
            self.two_start = None;
        }

        self.pointers.insert(
            id,
            Pointer {
                id,
                start_px: pos_px,
                pos_px,
                prev_px: pos_px,
                start_time: now,
                moved_max_dp: 0.0,
                long_press_fired: false,
            },
        );
    }

    /// The touch that just started is on the left edge: swiping right opens the filters.
    pub fn arm_edge(&mut self) {
        self.edge_pending = self.pointers.len() == 1 && self.owner == Some(TouchOwner::Map);
    }

    /// Moves a pointer. Returns optional map gesture action and whether egui should swallow/ignore.
    /// `sheet_at_top`: true if the POI sheet's inner scroll is at y==0 (or drag started on handle).
    pub fn on_touch_move(
        &mut self,
        id: u64,
        pos_px: Vec2,
        dpi: f32,
        sheet_at_top: bool,
    ) -> (Option<GestureAction>, bool) {
        let dpi = dpi.max(1.0);
        let now = Instant::now();
        let dt = self
            .last_move_time
            .map(|t| now.duration_since(t).as_secs_f32().clamp(0.002, 0.08))
            .unwrap_or(0.016);
        self.last_move_time = Some(now);

        let Some(p) = self.pointers.get_mut(&id) else {
            return (None, false);
        };
        let prev_px = p.pos_px;
        p.prev_px = prev_px;
        p.pos_px = pos_px;
        let total_dp = (pos_px - p.start_px) / dpi;
        p.moved_max_dp = p.moved_max_dp.max(total_dp.length());
        let delta_px = pos_px - prev_px;
        let delta_dp = delta_px / dpi;

        match self.owner {
            Some(TouchOwner::DrawerSwipe) => {
                // Decide once movement exceeds 10 dp whether horizontal left-swipe (close) or vertical scroll
                if self.drawer_drag_locked.is_none() && total_dp.length() > 10.0 {
                    let is_horiz_left =
                        total_dp.x < -8.0 && total_dp.x.abs() > total_dp.y.abs() * 1.35;
                    self.drawer_drag_locked = Some(is_horiz_left);
                    if is_horiz_left {
                        self.drawer_dragging = true;
                    }
                }
                if self.drawer_drag_locked == Some(true) {
                    self.drawer_drag_dp = (self.drawer_drag_dp + delta_dp.x).min(0.0);
                    self.drawer_vel_dp = self.drawer_vel_dp * 0.5 + (delta_dp.x / dt) * 0.5;
                    return (None, true);
                }
                (None, false)
            }
            Some(TouchOwner::SheetSwipe | TouchOwner::ModalSwipe) => {
                if self.sheet_drag_locked.is_none() && total_dp.length() > 10.0 {
                    let is_down = sheet_at_top
                        && total_dp.y > 8.0
                        && total_dp.y.abs() > total_dp.x.abs() * 1.15;
                    self.sheet_drag_locked = Some(is_down);
                    if is_down {
                        self.sheet_dragging = true;
                    }
                }
                if self.sheet_drag_locked == Some(true) {
                    self.sheet_drag_dp = (self.sheet_drag_dp + delta_dp.y).max(0.0);
                    self.sheet_vel_dp = self.sheet_vel_dp * 0.5 + (delta_dp.y / dt) * 0.5;
                    return (None, true);
                }
                (None, false)
            }
            Some(TouchOwner::Ui) => (None, false),
            Some(TouchOwner::Map) => {
                if self.edge_done {
                    return (None, true);
                }
                if self.edge_pending {
                    if total_dp.length() < 10.0 {
                        return (None, true);
                    }
                    self.edge_pending = false;
                    if total_dp.x > total_dp.y.abs() * 1.2 {
                        self.edge_done = true;
                        return (Some(GestureAction::OpenDrawer), true);
                    }
                }
                if self.pointers.len() == 1 {
                    self.pan_samples.push_back((now, pos_px));
                    while let Some(&(t, _)) = self.pan_samples.front() {
                        if now.duration_since(t).as_secs_f32() > PAN_SAMPLE_WINDOW_S + 0.025
                            && self.pan_samples.len() > 2
                        {
                            self.pan_samples.pop_front();
                        } else {
                            break;
                        }
                    }
                    return (
                        Some(GestureAction::Pan {
                            prev_px,
                            curr_px: pos_px,
                        }),
                        true,
                    );
                }
                (self.two_finger_step(id, dpi), true)
            }
            None => (None, false),
        }
    }

    /// One step of a two-finger gesture, once both fingers have reported their move.
    fn two_finger_step(&mut self, id: u64, dpi: f32) -> Option<GestureAction> {
        if self.pointers.len() != 2 {
            return None;
        }
        // Back from three fingers: the remaining two start again
        if self.two_start.is_none_or(|s| s.iter().any(|f| !self.pointers.contains_key(&f.0))) {
            let mut it = self.pointers.values().map(|p| (p.id, p.pos_px));
            let s = [it.next()?, it.next()?];
            self.two_start = Some(s);
            self.two_last = [s[0].1, s[1].1];
            self.two_mode = TwoMode::Undecided;
            self.two_finger_rot_unlocked = false;
            self.two_finger_rot_accum = 0.0;
            self.two_pending = None;
        }
        if self.two_pending.is_none() {
            self.two_pending = Some(id);
            return None;
        }
        self.two_pending = None;

        let [(ia, sa), (ib, sb)] = self.two_start?;
        let (a, b) = (self.pointers.get(&ia)?.pos_px, self.pointers.get(&ib)?.pos_px);
        let angle = |from: Vec2, to: Vec2| {
            let d = to.y.atan2(to.x) - from.y.atan2(from.x);
            (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
        };

        if self.two_mode == TwoMode::Undecided {
            let (da, db) = ((a - sa) / dpi, (b - sb) / dpi);
            let (v0, v1) = ((sb - sa) / dpi, (b - a) / dpi);
            let spread = (v1.length() - v0.length()).abs();
            let arc = angle(v0, v1).abs() * v0.length() * 0.5;
            let mid = (da + db) * 0.5;
            let (lo, hi) = (da.y.abs().min(db.y.abs()), da.y.abs().max(db.y.abs()));
            let together = da.y * db.y > 0.0 && lo > hi * 0.5 && mid.y.abs() > mid.x.abs() * 1.3;
            if together && lo > 8.0 && spread < lo {
                self.two_mode = TwoMode::Tilt;
            } else if !together && (spread > 6.0 || arc > 6.0 || mid.length() > 8.0) || spread > 14.0 {
                self.two_mode = TwoMode::Transform;
            } else {
                return None;
            }
            self.two_last = [sa, sb];
        }

        let [la, lb] = self.two_last;
        self.two_last = [a, b];
        if self.two_mode == TwoMode::Tilt {
            // Fingers up: the view leans to 3D. The map stays under the middle point
            let mid = (sa + sb) * 0.5;
            return Some(GestureAction::TwoFinger {
                prev_mid: mid,
                curr_mid: mid,
                scale_ratio: 1.0,
                angle_delta: 0.0,
                tilt_delta_rad: -((a.y - la.y) + (b.y - lb.y)) * 0.5 / dpi * 0.0085,
            });
        }
        let turn = angle(lb - la, b - a);
        // Same sign as the fingers: the map turns with them
        let angle_delta = if self.two_finger_rot_unlocked {
            turn
        } else {
            self.two_finger_rot_accum += turn;
            self.two_finger_rot_unlocked = self.two_finger_rot_accum.abs() > 0.085;
            if self.two_finger_rot_unlocked { turn } else { 0.0 }
        };
        Some(GestureAction::TwoFinger {
            prev_mid: (la + lb) * 0.5,
            curr_mid: (a + b) * 0.5,
            scale_ratio: ((b - a).length().max(1.0) / (lb - la).length().max(1.0)).clamp(0.5, 2.0),
            angle_delta,
            tilt_delta_rad: 0.0,
        })
    }

    fn compute_pan_release_vel(&self, now: Instant) -> Vec2 {
        let Some(&(last_t, last_pos)) = self.pan_samples.back() else {
            return Vec2::ZERO;
        };
        if now.duration_since(last_t).as_secs_f32() > PAN_STALE_LIFT_S {
            return Vec2::ZERO;
        }
        let mut first = (last_t, last_pos);
        for &(t, pos) in self.pan_samples.iter().rev() {
            first = (t, pos);
            if last_t.duration_since(t).as_secs_f32() >= PAN_SAMPLE_WINDOW_S {
                break;
            }
        }
        let dt = last_t.duration_since(first.0).as_secs_f32();
        if dt < 0.004 {
            return Vec2::ZERO;
        }
        (last_pos - first.1) / dt
    }

    /// Ends or cancels a pointer. Returns `(map_action, close_drawer, close_sheet)`.
    pub fn on_touch_end(
        &mut self,
        id: u64,
        dpi: f32,
        cancelled: bool,
        drawer_width_dp: f32,
        sheet_height_dp: f32,
    ) -> (Option<GestureAction>, bool, bool) {
        let dpi = dpi.max(1.0);
        let now = Instant::now();
        let ended = self.pointers.remove(&id);
        let mut action = None;
        let mut close_drawer = false;
        let mut close_sheet = false;

        if self.pointers.is_empty() {
            match self.owner {
                Some(TouchOwner::Map) if !cancelled => {
                    if let Some(p) = ended {
                        let elapsed = p.start_time.elapsed().as_secs_f32();
                        if p.long_press_fired || self.edge_done {
                            // Long press already fired while holding; do not fire Tap or inertia
                        } else if p.moved_max_dp < 12.0 && elapsed < 0.35 {
                            let is_double = self
                                .last_tap_time
                                .zip(self.last_tap_pos_px)
                                .map(|(t, prev)| {
                                    now.duration_since(t).as_secs_f32() < 0.32
                                        && (p.pos_px - prev).length() / dpi < 36.0
                                })
                                .unwrap_or(false);
                            if is_double {
                                self.last_tap_time = None;
                                self.last_tap_pos_px = None;
                                action = Some(GestureAction::DoubleTap(p.pos_px));
                            } else {
                                self.last_tap_time = Some(now);
                                self.last_tap_pos_px = Some(p.pos_px);
                                action = Some(GestureAction::Tap(p.pos_px));
                            }
                        } else if p.moved_max_dp >= 12.0 {
                            let mut vel = self.compute_pan_release_vel(now);
                            let hold_s = self
                                .touch_down_time
                                .map(|t| now.duration_since(t).as_secs_f32())
                                .unwrap_or(1.0);
                            // Stack velocity for quick consecutive flicks in the same direction
                            if hold_s <= 0.32
                                && vel.length() > 80.0 * dpi
                                && self.pre_touch_inertia_px.length() > 80.0 * dpi
                            {
                                let dir_dot = vel
                                    .normalize_or_zero()
                                    .dot(self.pre_touch_inertia_px.normalize_or_zero());
                                if dir_dot > 0.35 {
                                    vel += self.pre_touch_inertia_px * 0.55;
                                }
                            }
                            let speed = vel.length();
                            if speed > 60.0 * dpi {
                                let max_speed = 6000.0 * dpi;
                                self.inertia_vel_px = if speed > max_speed {
                                    vel * (max_speed / speed)
                                } else {
                                    vel
                                };
                            }
                        }
                    }
                }
                Some(TouchOwner::DrawerSwipe) => {
                    if self.drawer_dragging {
                        if self.drawer_drag_dp < -drawer_width_dp * 0.28
                            || self.drawer_vel_dp < -480.0
                        {
                            close_drawer = true;
                        }
                        self.drawer_dragging = false;
                    }
                    self.drawer_drag_locked = None;
                }
                Some(TouchOwner::SheetSwipe | TouchOwner::ModalSwipe) => {
                    if self.sheet_dragging {
                        if self.sheet_drag_dp > (sheet_height_dp * 0.26).min(110.0) || self.sheet_vel_dp > 480.0
                        {
                            close_sheet = true;
                        }
                        self.sheet_dragging = false;
                    }
                    self.sheet_drag_locked = None;
                }
                _ => {}
            }
            self.owner = None;
            self.pan_samples.clear();
            self.pre_touch_inertia_px = Vec2::ZERO;
        } else {
            self.pan_samples.clear();
            self.pre_touch_inertia_px = Vec2::ZERO;
        }

        (action, close_drawer, close_sheet)
    }

    /// Advances map inertia & snaps panel drag offsets smoothly when not dragging.
    /// Returns `(pan_delta_px, still_animating)`.
    pub fn step(&mut self, dt: f32) -> (Option<Vec2>, bool) {
        let dt = dt.clamp(0.0, 0.05);
        let mut animating = false;
        let mut inertia_delta = None;

        if self.pointers.is_empty() && self.inertia_vel_px.length_squared() > 16.0 {
            let decay = (-MAP_INERTIA_DECEL * dt).exp();
            // Exact analytical integral of exponential decay over [0, dt]
            inertia_delta = Some(self.inertia_vel_px * ((1.0 - decay) / MAP_INERTIA_DECEL));
            self.inertia_vel_px *= decay;
            if self.inertia_vel_px.length_squared() <= 16.0 {
                self.inertia_vel_px = Vec2::ZERO;
            } else {
                animating = true;
            }
        }

        let snap = 1.0 - (-18.0 * dt).exp();
        if !self.drawer_dragging && self.drawer_drag_dp.abs() > 0.25 {
            self.drawer_drag_dp *= 1.0 - snap;
            if self.drawer_drag_dp.abs() <= 0.25 {
                self.drawer_drag_dp = 0.0;
            } else {
                animating = true;
            }
        }
        if !self.sheet_dragging && self.sheet_drag_dp.abs() > 0.25 {
            self.sheet_drag_dp *= 1.0 - snap;
            if self.sheet_drag_dp.abs() <= 0.25 {
                self.sheet_drag_dp = 0.0;
            } else {
                animating = true;
            }
        }

        (inertia_delta, animating)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawer_left_swipe_swallows_and_closes_while_vertical_scroll_does_not() {
        let mut g = GestureEngine::new();
        g.on_touch_start(1, Vec2::new(200.0, 400.0), TouchOwner::DrawerSwipe);
        let (_, swallow) = g.on_touch_move(1, Vec2::new(202.0, 520.0), 2.0, true);
        assert!(!swallow);
        assert!(!g.drawer_dragging);
        let (_, close_d, _) = g.on_touch_end(1, 2.0, false, 300.0, 400.0);
        assert!(!close_d);

        g.on_touch_start(2, Vec2::new(400.0, 400.0), TouchOwner::DrawerSwipe);
        let (_, swallow2) = g.on_touch_move(2, Vec2::new(150.0, 404.0), 2.0, true);
        assert!(swallow2);
        assert!(g.drawer_dragging);
        assert!(g.drawer_drag_dp < -100.0);
        let (_, close_d2, _) = g.on_touch_end(2, 2.0, false, 300.0, 400.0);
        assert!(close_d2);
    }

    #[test]
    fn sheet_down_swipe_only_closes_when_scroll_at_top() {
        let mut g = GestureEngine::new();
        g.on_touch_start(1, Vec2::new(300.0, 600.0), TouchOwner::SheetSwipe);
        let (_, sw) = g.on_touch_move(1, Vec2::new(302.0, 820.0), 2.0, false);
        assert!(!sw);
        assert!(!g.sheet_dragging);
        let (_, _, close_s) = g.on_touch_end(1, 2.0, false, 300.0, 350.0);
        assert!(!close_s);

        g.on_touch_start(2, Vec2::new(300.0, 600.0), TouchOwner::SheetSwipe);
        let (_, sw2) = g.on_touch_move(2, Vec2::new(300.0, 860.0), 2.0, true);
        assert!(sw2);
        assert!(g.sheet_dragging);
        let (_, _, close_s2) = g.on_touch_end(2, 2.0, false, 300.0, 350.0);
        assert!(close_s2);
    }

    /// Moves two fingers the way Android does: one report per finger and frame.
    fn two_fingers(from: [Vec2; 2], to: [Vec2; 2]) -> (f32, f32, f32) {
        let mut g = GestureEngine::new();
        g.on_touch_start(1, from[0], TouchOwner::Map);
        g.on_touch_start(2, from[1], TouchOwner::Map);
        let (mut zoom, mut turn, mut tilt) = (1.0, 0.0, 0.0);
        for i in 1..=30 {
            let t = i as f32 / 30.0;
            for f in 0..2 {
                if let (Some(GestureAction::TwoFinger { scale_ratio, angle_delta, tilt_delta_rad, .. }), _) =
                    g.on_touch_move(f as u64 + 1, from[f].lerp(to[f], t), 2.0, true)
                {
                    zoom *= scale_ratio;
                    turn += angle_delta;
                    tilt += tilt_delta_rad;
                }
            }
        }
        (zoom, turn, tilt)
    }

    #[test]
    fn two_fingers_tilt_twist_and_pinch_do_not_mix() {
        let v = Vec2::new;
        // Together upwards: only tilt
        let (z, r, t) = two_fingers([v(300.0, 900.0), v(600.0, 920.0)], [v(305.0, 600.0), v(600.0, 640.0)]);
        assert!(t > 0.8 && r == 0.0 && z == 1.0, "tilt: {z} {r} {t}");
        // Twist: turns, no tilt, hardly any zoom
        let (z, r, t) = two_fingers([v(300.0, 800.0), v(700.0, 800.0)], [v(400.0, 650.0), v(600.0, 950.0)]);
        assert!(r.abs() > 0.6 && t == 0.0 && (z - 1.0).abs() < 0.2, "twist: {z} {r} {t}");
        // Pinch: only zoom
        let (z, r, t) = two_fingers([v(400.0, 800.0), v(600.0, 800.0)], [v(200.0, 800.0), v(800.0, 800.0)]);
        assert!(z > 2.8 && r == 0.0 && t == 0.0, "pinch: {z} {r} {t}");
    }

    /// The point of the map under each finger stays under it while they turn.
    #[test]
    fn the_map_turns_with_the_fingers() {
        let v = Vec2::new;
        for to in [[v(400.0, 650.0), v(600.0, 950.0)], [v(400.0, 950.0), v(600.0, 650.0)]] {
            let from = [v(300.0, 800.0), v(700.0, 800.0)];
            let mut cam = crate::camera::Camera::new(1000, 1600);
            cam.force_2d = true;
            let under = cam.screen_to_ground(from[1], true).unwrap();
            let (_, turn, _) = two_fingers(from, to);
            let mid = v(500.0, 800.0);
            cam.touch_two_finger(mid, mid, 1.0, turn, 0.0);
            let now = [cam.screen_to_ground(to[0], true).unwrap(), cam.screen_to_ground(to[1], true).unwrap()];
            assert!((now[1] - under).length() < (now[0] - under).length() * 0.5, "{turn}");
        }
    }

    /// One finger on the map and another on the panel: egui hears the whole second touch,
    /// also when the map finger leaves first. Otherwise the panel stops answering.
    #[test]
    fn a_panel_finger_is_always_released() {
        let mut g = GestureEngine::new();
        g.on_touch_start(0, Vec2::new(900.0, 500.0), TouchOwner::Map);
        assert!(!g.end_ui_finger(0));
        assert!(g.start_ui_finger(1), "the map keeps its own finger");
        assert!(g.on_touch_move(1, Vec2::new(90.0, 300.0), 2.0, true).0.is_none());
        g.on_touch_end(0, 2.0, false, 300.0, 350.0);
        assert!(g.is_ui_finger(1) && g.end_ui_finger(1) && !g.end_ui_finger(1));
        // Alone on the panel: a normal touch, and forgetting it leaves nothing behind
        assert!(!g.start_ui_finger(0));
        g.on_touch_start(0, Vec2::new(90.0, 300.0), TouchOwner::DrawerSwipe);
        assert_eq!(g.forget_fingers(), vec![0]);
        assert!(g.owner().is_none() && !g.is_active());
    }

    #[test]
    fn left_edge_swipe_opens_the_filters_once_and_never_moves_the_map() {
        let mut g = GestureEngine::new();
        g.on_touch_start(1, Vec2::new(10.0, 900.0), TouchOwner::Map);
        g.arm_edge();
        let mut opened = 0;
        for x in [14.0, 24.0, 60.0, 120.0, 300.0] {
            match g.on_touch_move(1, Vec2::new(x, 905.0), 2.0, true).0 {
                Some(GestureAction::OpenDrawer) => opened += 1,
                None => {}
                Some(a) => panic!("{a:?}"),
            }
        }
        assert_eq!(opened, 1);
        assert!(g.on_touch_end(1, 2.0, false, 300.0, 400.0).0.is_none());
        // Vertical from the edge is a normal map drag
        g.on_touch_start(2, Vec2::new(10.0, 900.0), TouchOwner::Map);
        g.arm_edge();
        let (a, _) = g.on_touch_move(2, Vec2::new(14.0, 1000.0), 2.0, true);
        assert!(matches!(a, Some(GestureAction::Pan { .. })));
    }

    #[test]
    fn ui_touch_never_produces_map_pan() {
        let mut g = GestureEngine::new();
        g.on_touch_start(1, Vec2::new(100.0, 100.0), TouchOwner::Ui);
        let (act, _) = g.on_touch_move(1, Vec2::new(250.0, 250.0), 2.0, true);
        assert!(act.is_none());
        let (end_act, _, _) = g.on_touch_end(1, 2.0, false, 300.0, 350.0);
        assert!(end_act.is_none());
    }

    #[test]
    fn map_inertia_glides_smoothly_with_exponential_decay_2_to_3() {
        let mut g = GestureEngine::new();
        g.inertia_vel_px = Vec2::new(2400.0, 0.0);
        let mut total_px = 0.0f32;
        for _ in 0..300 {
            let (delta, anim) = g.step(1.0 / 60.0);
            if let Some(d) = delta {
                total_px += d.x;
            }
            if !anim {
                break;
            }
        }
        // Analytical integral: 2400 / 2.4 = 1000 px (minus tail below 4 px/s)
        assert!(
            total_px > 950.0 && total_px < 1020.0,
            "Map inertia traveled {total_px:.1} px (expected ~998 px)"
        );
    }
}
