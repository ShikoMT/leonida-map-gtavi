//! Frame rate limit chosen by the user and the on-screen meter.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FpsLimit {
    /// Synced with the monitor (VSync): the smoothest option and the default.
    Monitor,
    Max(u32),
    Unlimited,
}

impl FpsLimit {
    pub const ALL: [FpsLimit; 5] = [
        FpsLimit::Monitor,
        FpsLimit::Max(30),
        FpsLimit::Max(60),
        FpsLimit::Max(120),
        FpsLimit::Unlimited,
    ];

    pub fn label(self) -> String {
        match self {
            FpsLimit::Monitor => "Pantalla".to_string(),
            FpsLimit::Max(n) => n.to_string(),
            FpsLimit::Unlimited => "Sin límite".to_string(),
        }
    }

    /// Value stored in `usuario/progreso.json`: -1 = monitor, 0 = unlimited, n = limit.
    pub fn to_saved(self) -> i64 {
        match self {
            FpsLimit::Monitor => -1,
            FpsLimit::Max(n) => i64::from(n),
            FpsLimit::Unlimited => 0,
        }
    }

    pub fn from_saved(v: i64) -> Self {
        Self::ALL
            .into_iter()
            .find(|l| l.to_saved() == v)
            .unwrap_or(FpsLimit::Monitor)
    }

    pub fn interval(self) -> Option<Duration> {
        match self {
            FpsLimit::Max(n) => Some(Duration::from_secs_f64(1.0 / f64::from(n.max(1)))),
            _ => None,
        }
    }
}

/// When the next frame is due. Steps by exact intervals so the average matches the limit,
/// without trying to catch up after a pause.
pub fn next_due(prev_due: Instant, now: Instant, interval: Duration) -> Instant {
    let due = prev_due + interval;
    if due <= now { now + interval } else { due.min(now + interval) }
}

/// Averages real frame times. Only counts frames drawn in a row: the pauses in which
/// nothing moves (and nothing is drawn) are not slow frames.
#[derive(Default)]
pub struct FpsMeter {
    dts: VecDeque<f32>,
    total: f32,
    since_refresh: f32,
    pub fps: f32,
    pub ms: f32,
    pub worst_ms: f32,
}

impl FpsMeter {
    pub fn push(&mut self, dt: f32) {
        self.dts.push_back(dt);
        self.total += dt;
        while self.total > 1.0 && self.dts.len() > 2 {
            self.total -= self.dts.pop_front().unwrap_or(0.0);
        }
        // Refresh the numbers 4 times per second so they can be read
        self.since_refresh += dt;
        if self.since_refresh >= 0.25 || self.fps == 0.0 {
            self.since_refresh = 0.0;
            let sum: f32 = self.dts.iter().sum();
            self.total = sum;
            if sum > 0.0 {
                self.ms = sum / self.dts.len() as f32 * 1000.0;
                self.fps = 1000.0 / self.ms;
                self.worst_ms = self.dts.iter().copied().fold(0.0, f32::max) * 1000.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_survives_save_and_load() {
        for l in FpsLimit::ALL {
            assert_eq!(FpsLimit::from_saved(l.to_saved()), l);
        }
        assert_eq!(FpsLimit::from_saved(77), FpsLimit::Monitor);
    }

    #[test]
    fn schedule_keeps_the_average_and_does_not_catch_up() {
        let iv = Duration::from_millis(10);
        let t0 = Instant::now();
        // Frame drawn 2 ms late: the next one is still due on the original grid
        assert_eq!(next_due(t0, t0 + Duration::from_millis(2), iv), t0 + iv);
        // After a long pause: one interval from now, not a burst
        let late = t0 + Duration::from_secs(5);
        assert_eq!(next_due(t0, late, iv), late + iv);
    }

    #[test]
    fn meter_reports_average_and_worst() {
        let mut m = FpsMeter::default();
        for i in 0..200 {
            m.push(if i == 199 { 0.030 } else { 0.010 });
        }
        for _ in 0..30 {
            m.push(0.010);
        }
        assert!((m.fps - 98.0).abs() < 3.0, "{}", m.fps);
        assert!((m.worst_ms - 30.0).abs() < 0.1);
    }
}
