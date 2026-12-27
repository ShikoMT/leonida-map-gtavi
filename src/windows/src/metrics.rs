use glam::Vec3;
use serde::Serialize;
use std::path::Path;

pub const BENCH_DURATION_SECS: f64 = 30.0;

#[derive(Debug, Clone, Copy)]
pub struct CameraPose {
    pub target: Vec3,
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub day: f32,
    pub dusk: f32,
}

/// Deterministic 30-second camera flythrough across Leonida (overview -> 3D Vice City -> Airport -> Grassrivers -> Night orbit).
pub fn benchmark_pose(elapsed_secs: f64) -> CameraPose {
    let t = elapsed_secs.clamp(0.0, BENCH_DURATION_SECS) as f32;

    let (target, distance, yaw, pitch) = if t < 5.0 {
        let u = smoothstep(0.0, 5.0, t);
        (
            Vec3::new(-3400.0, 0.0, -2100.0).lerp(Vec3::new(1350.0, 0.0, -700.0), u),
            lerp(14500.0, 1600.0, u),
            lerp(0.0, -0.35, u),
            lerp(0.002, 0.78, u),
        )
    } else if t < 12.0 {
        let u = smoothstep(5.0, 12.0, t);
        (
            Vec3::new(1350.0, 0.0, -700.0).lerp(Vec3::new(-750.0, 0.0, -350.0), u),
            lerp(1600.0, 950.0, u),
            lerp(-0.35, 0.85, u),
            lerp(0.78, 0.92, u),
        )
    } else if t < 19.0 {
        let u = smoothstep(12.0, 19.0, t);
        (
            Vec3::new(-750.0, 0.0, -350.0).lerp(Vec3::new(-2800.0, 0.0, 2100.0), u),
            lerp(950.0, 2200.0, u),
            lerp(0.85, -0.60, u),
            lerp(0.92, 0.68, u),
        )
    } else if t < 25.0 {
        let u = smoothstep(19.0, 25.0, t);
        (
            Vec3::new(-2800.0, 0.0, 2100.0).lerp(Vec3::new(-4600.0, 0.0, -3600.0), u),
            lerp(2200.0, 4800.0, u),
            lerp(-0.60, 0.35, u),
            lerp(0.68, 0.52, u),
        )
    } else {
        let u = smoothstep(25.0, 30.0, t);
        (
            Vec3::new(-4600.0, 0.0, -3600.0).lerp(Vec3::new(-1800.0, 0.0, -1200.0), u),
            lerp(4800.0, 11500.0, u),
            lerp(0.35, 0.0, u),
            lerp(0.52, 0.15, u),
        )
    };

    // Smooth day/night transitions during the 30s tour (night -> day at 8..10s, day -> night at 21..23s)
    let day = if t < 8.0 {
        0.0
    } else if t < 10.0 {
        smoothstep(8.0, 10.0, t)
    } else if t < 21.0 {
        1.0
    } else if t < 23.0 {
        1.0 - smoothstep(21.0, 23.0, t)
    } else {
        0.0
    };
    let dusk = (day * std::f32::consts::PI).sin();

    CameraPose {
        target,
        distance,
        yaw,
        pitch,
        day,
        dusk,
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Debug, Serialize)]
pub struct MedicionReport {
    pub resolucion: String,
    pub gpu: String,
    pub present_mode: String,
    pub duracion_seg: f64,
    pub cuadros_totales: usize,
    pub fps_promedio: f64,
    pub fps_1_porciento_mas_lento: f64,
    pub tiempo_primer_cuadro_ms: f64,
    pub tiempo_carga_completa_ms: f64,
    pub memoria_proceso_mb: f64,
    pub memoria_pico_mb: f64,
    pub zonas_totales: usize,
    pub pois_activos: u32,
}

impl MedicionReport {
    pub fn compute_and_save(
        path: &Path,
        width: u32,
        height: u32,
        gpu: String,
        present_mode: String,
        duration_secs: f64,
        frame_dts: &[f64],
        first_frame_ms: f64,
        full_load_ms: f64,
        zonas_totales: usize,
        pois_activos: u32,
    ) -> Result<Self, String> {
        let count = frame_dts.len();
        let fps_avg = if duration_secs > 0.0 {
            count as f64 / duration_secs
        } else {
            0.0
        };

        // 1% low FPS = 1 / (average frame time of the slowest 1% frames)
        let mut sorted: Vec<f64> = frame_dts.to_vec();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let k = ((count as f64) * 0.01).ceil().max(1.0) as usize;
        let k = k.min(sorted.len().max(1));
        let avg_worst_dt = if !sorted.is_empty() {
            sorted[..k].iter().sum::<f64>() / k as f64
        } else {
            0.0
        };
        let fps_1pct_low = if avg_worst_dt > 1e-9 {
            1.0 / avg_worst_dt
        } else {
            0.0
        };

        let (mem_mb, peak_mb) = process_memory_mb();

        let report = Self {
            resolucion: format!("{width}x{height}"),
            gpu,
            present_mode,
            duracion_seg: round2(duration_secs),
            cuadros_totales: count,
            fps_promedio: round2(fps_avg),
            fps_1_porciento_mas_lento: round2(fps_1pct_low),
            tiempo_primer_cuadro_ms: round2(first_frame_ms),
            tiempo_carga_completa_ms: round2(full_load_ms),
            memoria_proceso_mb: round2(mem_mb),
            memoria_pico_mb: round2(peak_mb),
            zonas_totales,
            pois_activos,
        };

        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("Error serializando JSON: {e}"))?;
        std::fs::write(path, json)
            .map_err(|e| format!("Error escribiendo {}: {e}", path.display()))?;
        Ok(report)
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

// ---- Windows process memory & CPU time FFI (zero extra dependencies) ----

#[cfg(windows)]
mod win_metrics {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    impl FileTime {
        fn to_u64(self) -> u64 {
            ((self.high as u64) << 32) | (self.low as u64)
        }
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
        fn GetProcessTimes(
            process: *mut c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
    }

    pub fn memory_mb() -> (f64, f64) {
        let mut pmc = ProcessMemoryCounters {
            cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
            ..Default::default()
        };
        let ok = unsafe {
            let h = GetCurrentProcess();
            K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb)
        };
        if ok != 0 {
            let mb = 1024.0 * 1024.0;
            (
                pmc.working_set_size as f64 / mb,
                pmc.peak_working_set_size as f64 / mb,
            )
        } else {
            (0.0, 0.0)
        }
    }

    /// Returns total process CPU time (kernel + user) in seconds.
    pub fn process_cpu_secs() -> f64 {
        let mut c = FileTime::default();
        let mut e = FileTime::default();
        let mut k = FileTime::default();
        let mut u = FileTime::default();
        let ok = unsafe {
            let h = GetCurrentProcess();
            GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u)
        };
        if ok != 0 {
            // FILETIME is in 100-nanosecond intervals
            (k.to_u64() + u.to_u64()) as f64 * 1e-7
        } else {
            0.0
        }
    }
}

pub fn process_memory_mb() -> (f64, f64) {
    #[cfg(windows)]
    {
        win_metrics::memory_mb()
    }
    #[cfg(not(windows))]
    {
        (0.0, 0.0)
    }
}

pub fn process_cpu_secs() -> f64 {
    #[cfg(windows)]
    {
        win_metrics::process_cpu_secs()
    }
    #[cfg(not(windows))]
    {
        0.0
    }
}

pub fn logical_cpus() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}
