//! Priority-based background chunk streamer for mobile 3D map geometry.
//!
//! - Reads & LZ4-decompresses `LM3M` sub-chunks on 2 background worker threads.
//! - Loads visible base terrain first, then nearby buildings only when zoomed in (`dist < 3800 m`).
//! - Never blocks the UI/render thread; pairs with per-frame GPU upload budget and LRU eviction.

use crate::assets::AssetStore;
use crate::camera::{Camera, Frustum};
use crate::mobile_format::{
    DecodedMobileChunk, MobileChunkKind, MobileChunkMeta, MobileManifest, decode_lm3m_lz4,
};
use glam::Vec3;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

/// Distance below which 3D buildings start streaming and drawing.
pub const BLD_STREAM_MAX_DIST: f32 = 3800.0;

struct SharedQueue {
    /// Ordered highest priority first (popped from back after sorting ascending, or index 0).
    pending: Vec<u32>,
    in_flight: HashSet<u32>,
    shutdown: bool,
}

pub struct ChunkStreamer {
    pub manifest: Arc<MobileManifest>,
    queue: Arc<(Mutex<SharedQueue>, Condvar)>,
    rx: Receiver<DecodedMobileChunk>,
    queued_or_inflight: HashSet<u32>,
    paused: Arc<AtomicBool>,
}

impl ChunkStreamer {
    pub fn start(
        assets: AssetStore,
        manifest: MobileManifest,
        on_chunk_ready: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let manifest = Arc::new(manifest);
        let queue = Arc::new((
            Mutex::new(SharedQueue {
                pending: Vec::new(),
                in_flight: HashSet::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let paused = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let notify = Arc::new(on_chunk_ready);

        // 2 worker threads keep decompression blazing fast without starving the render thread
        // or causing unnecessary thermal load on mobile SoCs.
        for _ in 0..2 {
            let assets = assets.clone();
            let manifest = manifest.clone();
            let queue = queue.clone();
            let paused = paused.clone();
            let tx = tx.clone();
            let notify = notify.clone();

            thread::spawn(move || {
                loop {
                    let chunk_id = {
                        let (lock, cvar) = &*queue;
                        let mut guard = lock.lock().unwrap();
                        loop {
                            if guard.shutdown {
                                return;
                            }
                            if !paused.load(Ordering::Relaxed) {
                                if let Some(id) = guard.pending.pop() {
                                    guard.in_flight.insert(id);
                                    break id;
                                }
                            }
                            guard = cvar.wait(guard).unwrap();
                        }
                    };

                    if let Some(meta) = manifest.chunks.get(chunk_id as usize) {
                        let asset_path = format!("movil/{}", meta.file);
                        match assets
                            .read_bytes(&asset_path)
                            .and_then(|raw| decode_lm3m_lz4(&raw, meta))
                        {
                            Ok(decoded) => {
                                if tx.send(decoded).is_err() {
                                    break;
                                }
                                notify();
                            }
                            Err(e) => {
                                log::warn!("Error cargando sub-zona {}: {e}", meta.file);
                            }
                        }
                    }

                    let (lock, _) = &*queue;
                    let mut guard = lock.lock().unwrap();
                    guard.in_flight.remove(&chunk_id);
                }
            });
        }

        Self {
            manifest,
            queue,
            rx,
            queued_or_inflight: HashSet::new(),
            paused,
        }
    }

    pub fn set_paused(&self, is_paused: bool) {
        self.paused.store(is_paused, Ordering::Relaxed);
        if !is_paused {
            self.queue.1.notify_all();
        }
    }

    /// Recomputes streaming priorities based on current camera view & frustum.
    /// Visible base terrain always comes first, then nearby visible buildings when zoomed in.
    pub fn update_priorities(
        &mut self,
        camera: &Camera,
        frustum: &Frustum,
        loaded_ids: &HashSet<u32>,
        show_buildings: bool,
    ) {
        let want_bld = show_buildings && camera.distance < BLD_STREAM_MAX_DIST;
        let bld_radius = (camera.distance * 2.5).clamp(1800.0, 5200.0);
        let bld_radius_sq = bld_radius * bld_radius;
        let base_radius = (camera.distance * 3.8).clamp(4500.0, 26000.0);
        let base_radius_sq = base_radius * base_radius;

        let cx = camera.target.x;
        let cz = camera.target.z;

        // Higher score = loaded sooner (we sort ascending so `.pop()` pops highest score!)
        let mut scored: Vec<(f32, u32)> = Vec::with_capacity(128);
        for meta in &self.manifest.chunks {
            if loaded_ids.contains(&meta.id) {
                continue;
            }
            let min = Vec3::from_array(meta.min);
            let max = Vec3::from_array(meta.max);
            let mx = 0.5 * (min.x + max.x) - cx;
            let mz = 0.5 * (min.z + max.z) - cz;
            let dist_sq = mx * mx + mz * mz;
            let visible = frustum.intersects_aabb(min, max);

            match meta.kind {
                MobileChunkKind::Overview => {
                    // Highest priority: loads whole-state overview in <200ms!
                    scored.push((5_000_000.0 - dist_sq.sqrt(), meta.id));
                }
                MobileChunkKind::Base => {
                    if !visible && dist_sq > base_radius_sq {
                        continue;
                    }
                    let base_bonus = if visible { 2_000_000.0 } else { 500_000.0 };
                    scored.push((base_bonus - dist_sq.sqrt(), meta.id));
                }
                MobileChunkKind::Bld => {
                    if !want_bld {
                        continue;
                    }
                    if dist_sq > bld_radius_sq && !visible {
                        continue;
                    }
                    if dist_sq > (bld_radius * 1.35).powi(2) {
                        continue;
                    }
                    let bld_bonus = if visible { 1_000_000.0 } else { 100_000.0 };
                    scored.push((bld_bonus - dist_sq.sqrt(), meta.id));
                }
            }
        }

        // Ascending sort so `.pop()` takes the highest-priority item in O(1)
        scored.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));

        let (lock, cvar) = &*self.queue;
        let mut guard = lock.lock().unwrap();
        guard.pending.clear();
        self.queued_or_inflight.clear();
        for (_, id) in scored {
            if !guard.in_flight.contains(&id) {
                guard.pending.push(id);
                self.queued_or_inflight.insert(id);
            } else {
                self.queued_or_inflight.insert(id);
            }
        }
        if !guard.pending.is_empty() && !self.paused.load(Ordering::Relaxed) {
            cvar.notify_all();
        }
    }

    pub fn try_recv(&mut self) -> Option<DecodedMobileChunk> {
        let item = self.rx.try_recv().ok()?;
        self.queued_or_inflight.remove(&item.id);
        Some(item)
    }

    pub fn has_pending(&self) -> bool {
        let (lock, _) = &*self.queue;
        if let Ok(guard) = lock.lock() {
            !guard.pending.is_empty() || !guard.in_flight.is_empty()
        } else {
            false
        }
    }

    pub fn meta(&self, id: u32) -> Option<&MobileChunkMeta> {
        self.manifest.chunks.get(id as usize)
    }
}

impl Drop for ChunkStreamer {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.queue;
        if let Ok(mut guard) = lock.lock() {
            guard.shutdown = true;
            guard.pending.clear();
        }
        cvar.notify_all();
    }
}
