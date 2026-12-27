//! Deterministic performance benchmarks:
//! - `normal` (30s): 2D pan -> Vice City 3D zoom -> 360 orbit -> zoom out (default POIs)
//! - `all_pois` (30s): same 30s tour with ALL 6,217 POIs enabled
//! - `filters_20s` (20s): open filter drawer, strong downward/upward flings, open subfilters, toggle categories
//! - `soak_10min` (600s): 20 cycles of the 30s tour for thermal throttling check
//!
//! IMPORTANT (A3): All frame times passed to `record_frame` MUST be UNCLAMPED real wall-clock `raw_dt`!

use crate::camera::{Camera, DEFAULT_DISTANCE, DEFAULT_TARGET, MAX_AUTO_PITCH, MIN_PITCH};
use glam::Vec3;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchMode {
    /// 30s tour with default POI categories enabled.
    Normal,
    /// 30s tour with ALL 6,217 POIs enabled.
    AllPois,
    /// 20s filter drawer fling-scroll + subfilter + category toggle stress test (A4).
    Filters20s,
    /// 10-minute continuous loop of the 30s tour (20 cycles) to measure thermal throttling.
    Soak10Min,
}

impl BenchMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "normal" | "default" => Some(Self::Normal),
            "all" | "all_pois" | "6217" => Some(Self::AllPois),
            "filters" | "filtros" | "filters_20s" => Some(Self::Filters20s),
            "soak" | "soak10" | "10min" => Some(Self::Soak10Min),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::AllPois => "all_pois",
            Self::Filters20s => "filters_20s",
            Self::Soak10Min => "soak_10min",
        }
    }

    pub fn duration_secs(self) -> f32 {
        match self {
            Self::Normal | Self::AllPois => 30.0,
            Self::Filters20s => 20.0,
            Self::Soak10Min => 600.0,
        }
    }
}

/// Scripted action emitted by `BenchRunner::poll_filter_script` during `BenchMode::Filters20s`.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterBenchAction {
    OpenDrawer,
    FlingDown(f32),
    FlingUp(f32),
    OpenSubfilters(&'static str),
    CloseSubfilters,
    ToggleCategory(&'static str),
}

#[derive(Debug, Clone, Serialize)]
pub struct BenchReport {
    pub mode: String,
    pub duration_s: f32,
    pub frames: usize,
    pub median_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub max_ms: f32,
    /// Same percentile without the first 2 s, when the map is still being loaded.
    pub p99_after_load_ms: f32,
    /// `second:ms` of every frame over 22 ms (at most 60).
    pub slow_frames: String,
    pub jank_over_100ms_after_2s: usize,
    pub first_map_visible_ms: Option<f32>,
    pub crisp_settle_ms: Option<f32>,
    pub first_min_median_ms: Option<f32>,
    pub last_min_median_ms: Option<f32>,
    pub thermal_degradation_pct: Option<f32>,
    pub poi_count: u32,
    pub peak_gpu_geom_mb: f32,
    pub render_dpr_min: f32,
    pub render_dpr_last: f32,
    pub msaa_4x: bool,
    pub backend: String,
}

pub struct BenchRunner {
    pub mode: BenchMode,
    pub elapsed_s: f32,
    pub finished: bool,
    frame_times_ms: Vec<f32>,
    frame_timestamps_s: Vec<f32>,
    peak_gpu_geom_mb: f32,
    render_dpr_min: f32,
    render_dpr_last: f32,
    msaa_4x: bool,
    poi_count: u32,
    script_step: usize,
}

const FILTER_SCRIPT: &[(f32, FilterBenchAction)] = &[
    (0.05, FilterBenchAction::OpenDrawer),
    (0.80, FilterBenchAction::FlingDown(3600.0)),
    (2.10, FilterBenchAction::FlingDown(3800.0)),
    (3.20, FilterBenchAction::FlingDown(3400.0)),
    (4.50, FilterBenchAction::FlingUp(4000.0)),
    (5.80, FilterBenchAction::FlingUp(3600.0)),
    (7.20, FilterBenchAction::OpenSubfilters("cartas")),
    (8.10, FilterBenchAction::ToggleCategory("saltos")),
    (8.90, FilterBenchAction::ToggleCategory("comercios")),
    (9.70, FilterBenchAction::OpenSubfilters("misterios")),
    (10.60, FilterBenchAction::CloseSubfilters),
    (11.20, FilterBenchAction::FlingDown(3800.0)),
    (12.30, FilterBenchAction::FlingDown(3800.0)),
    (13.60, FilterBenchAction::ToggleCategory("vuelos")),
    (14.30, FilterBenchAction::ToggleCategory("comercios")),
    (15.00, FilterBenchAction::OpenSubfilters("vehiculos")),
    (16.00, FilterBenchAction::CloseSubfilters),
    (16.50, FilterBenchAction::FlingUp(4200.0)),
    (17.70, FilterBenchAction::FlingUp(4200.0)),
    (18.80, FilterBenchAction::ToggleCategory("saltos")),
    (19.30, FilterBenchAction::ToggleCategory("vuelos")),
];

impl BenchRunner {
    pub fn new(mode: BenchMode) -> Self {
        Self {
            mode,
            elapsed_s: 0.0,
            finished: false,
            frame_times_ms: Vec::with_capacity(if mode == BenchMode::Soak10Min {
                40_000
            } else {
                2_400
            }),
            frame_timestamps_s: Vec::with_capacity(if mode == BenchMode::Soak10Min {
                40_000
            } else {
                2_400
            }),
            peak_gpu_geom_mb: 0.0,
            render_dpr_min: 10.0,
            render_dpr_last: 1.5,
            msaa_4x: false,
            poi_count: 0,
            script_step: 0,
        }
    }

    pub fn apply_camera(&self, camera: &mut Camera) {
        if self.mode == BenchMode::Filters20s {
            camera.set_exact(DEFAULT_TARGET, DEFAULT_DISTANCE, 0.0, MIN_PITCH);
            return;
        }
        let cycle_t = self.elapsed_s % 30.0;
        let start = DEFAULT_TARGET;
        let vice_city = Vec3::new(1450.0, 0.0, -750.0);

        let smooth = |t: f32| {
            let c = t.clamp(0.0, 1.0);
            c * c * (3.0 - 2.0 * c)
        };

        if cycle_t < 7.0 {
            let u = smooth(cycle_t / 7.0);
            let pos = start.lerp(vice_city, u);
            let dist = DEFAULT_DISTANCE + (6500.0 - DEFAULT_DISTANCE) * u;
            camera.set_exact(pos, dist, 0.0, MIN_PITCH);
        } else if cycle_t < 15.0 {
            let u = smooth((cycle_t - 7.0) / 8.0);
            let dist = 6500.0 + (950.0 - 6500.0) * u;
            let pitch = MIN_PITCH + (MAX_AUTO_PITCH - MIN_PITCH) * smooth((u - 0.35) / 0.65);
            camera.set_exact(vice_city, dist, 0.0, pitch);
        } else if cycle_t < 23.0 {
            let u = (cycle_t - 15.0) / 8.0;
            let yaw = u * std::f32::consts::TAU;
            let dist = 950.0 + 180.0 * (u * std::f32::consts::TAU).sin();
            camera.set_exact(vice_city, dist, yaw, MAX_AUTO_PITCH);
        } else {
            let u = smooth((cycle_t - 23.0) / 7.0);
            let pos = vice_city.lerp(start, u);
            let dist = 950.0 + (DEFAULT_DISTANCE - 950.0) * u;
            let pitch = MAX_AUTO_PITCH * (1.0 - smooth(u / 0.55)) + MIN_PITCH;
            camera.set_exact(pos, dist, 0.0, pitch);
        }
    }

    /// Emits any due scripted actions for `BenchMode::Filters20s`.
    pub fn poll_filter_actions(&mut self) -> Vec<FilterBenchAction> {
        if self.mode != BenchMode::Filters20s {
            return Vec::new();
        }
        let mut out = Vec::new();
        while self.script_step < FILTER_SCRIPT.len()
            && self.elapsed_s >= FILTER_SCRIPT[self.script_step].0
        {
            out.push(FILTER_SCRIPT[self.script_step].1.clone());
            self.script_step += 1;
        }
        out
    }

    /// Records a frame using **unclamped** real `raw_dt_s` (A3).
    pub fn record_frame(
        &mut self,
        raw_dt_s: f32,
        poi_count: u32,
        gpu_geom_mb: f32,
        render_dpr: f32,
        msaa_4x: bool,
    ) -> bool {
        if self.finished {
            return false;
        }
        let dt_s = raw_dt_s.max(0.0);
        self.elapsed_s += dt_s;
        let dt_ms = dt_s * 1000.0;
        self.frame_times_ms.push(dt_ms);
        self.frame_timestamps_s.push(self.elapsed_s);
        self.poi_count = poi_count;
        self.peak_gpu_geom_mb = self.peak_gpu_geom_mb.max(gpu_geom_mb);
        self.render_dpr_min = self.render_dpr_min.min(render_dpr);
        self.render_dpr_last = render_dpr;
        self.msaa_4x = msaa_4x;

        if self.elapsed_s >= self.mode.duration_secs() {
            self.finished = true;
            return true;
        }
        false
    }

    pub fn build_report(
        &self,
        first_map_visible_ms: Option<f32>,
        crisp_settle_ms: Option<f32>,
        backend: &str,
    ) -> BenchReport {
        let mut sorted = self.frame_times_ms.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let pct = |arr: &[f32], p: f32| -> f32 {
            if arr.is_empty() {
                return 0.0;
            }
            let idx = ((arr.len() - 1) as f32 * p).round() as usize;
            arr[idx.min(arr.len() - 1)]
        };

        let jank_over_100 = self
            .frame_times_ms
            .iter()
            .zip(self.frame_timestamps_s.iter())
            .filter(|&(&ms, &ts)| ts >= 2.0 && ms > 100.0)
            .count();

        let (first_min_med, last_min_med, deg_pct) = if self.mode == BenchMode::Soak10Min {
            let mut m1: Vec<f32> = self
                .frame_times_ms
                .iter()
                .zip(self.frame_timestamps_s.iter())
                .filter(|&(_, &ts)| ts >= 5.0 && ts <= 65.0)
                .map(|(&ms, _)| ms)
                .collect();
            let mut m_last: Vec<f32> = self
                .frame_times_ms
                .iter()
                .zip(self.frame_timestamps_s.iter())
                .filter(|&(_, &ts)| ts >= 540.0)
                .map(|(&ms, _)| ms)
                .collect();
            m1.sort_by(|a, b| a.total_cmp(b));
            m_last.sort_by(|a, b| a.total_cmp(b));
            let a = pct(&m1, 0.50);
            let b = pct(&m_last, 0.50);
            let deg = if a > 0.01 { ((b - a) / a) * 100.0 } else { 0.0 };
            (Some(a), Some(b), Some(deg))
        } else {
            (None, None, None)
        };

        let timed = || self.frame_times_ms.iter().zip(self.frame_timestamps_s.iter());
        let mut loaded: Vec<f32> = timed().filter(|&(_, &ts)| ts >= 2.0).map(|(&ms, _)| ms).collect();
        loaded.sort_by(|a, b| a.total_cmp(b));
        let slow_frames = timed()
            .filter(|&(&ms, _)| ms > 22.0)
            .take(60)
            .map(|(ms, ts)| format!("{ts:.1}:{ms:.0}"))
            .collect::<Vec<_>>()
            .join(" ");

        BenchReport {
            mode: self.mode.name().to_string(),
            duration_s: self.elapsed_s,
            frames: self.frame_times_ms.len(),
            median_ms: pct(&sorted, 0.50),
            p95_ms: pct(&sorted, 0.95),
            p99_ms: pct(&sorted, 0.99),
            max_ms: sorted.last().copied().unwrap_or(0.0),
            p99_after_load_ms: pct(&loaded, 0.99),
            slow_frames,
            jank_over_100ms_after_2s: jank_over_100,
            first_map_visible_ms,
            crisp_settle_ms,
            first_min_median_ms: first_min_med,
            last_min_median_ms: last_min_med,
            thermal_degradation_pct: deg_pct,
            poi_count: self.poi_count,
            peak_gpu_geom_mb: self.peak_gpu_geom_mb,
            render_dpr_min: if self.render_dpr_min > 9.0 {
                self.render_dpr_last
            } else {
                self.render_dpr_min
            },
            render_dpr_last: self.render_dpr_last,
            msaa_4x: self.msaa_4x,
            backend: backend.to_string(),
        }
    }

    pub fn save_report(
        &self,
        dir: &Path,
        first_map_visible_ms: Option<f32>,
        crisp_settle_ms: Option<f32>,
        backend: &str,
    ) -> BenchReport {
        let rep = self.build_report(first_map_visible_ms, crisp_settle_ms, backend);
        if let Ok(json) = serde_json::to_string_pretty(&rep) {
            log::info!("LEONIDA_BENCH_RESULT {}", json.replace('\n', " "));
            let out_path = dir.join(format!("bench_{}.json", self.mode.name()));
            let _ = std::fs::write(&out_path, &json);
        }
        rep
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unclamped_dt_records_spikes_over_100ms_honestly() {
        let mut b = BenchRunner::new(BenchMode::Normal);
        for _ in 0..200 {
            b.record_frame(0.016, 774, 40.0, 1.5, false);
        }
        // Inject a real 145 ms spike after 2s
        b.record_frame(0.145, 774, 40.0, 1.5, false);
        let rep = b.build_report(Some(600.0), Some(32.0), "Test");
        assert_eq!(rep.jank_over_100ms_after_2s, 1);
        assert!(rep.max_ms > 144.0, "max_ms was clipped: {}", rep.max_ms);
    }
}
