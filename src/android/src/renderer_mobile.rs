//! Mobile-optimized `wgpu` renderer for Android:
//! - Vulkan primary with OpenGL ES 3 fallback, requesting adapter's own limits.
//! - Surface loss/recreation across `Suspended` / `Resumed` / rotation WITHOUT reloading chunks or losing state.
//! - Dynamic 3D map resolution scaling (starts at 1.5 DPR, adapts automatically) with ZERO mid-drag allocations.
//! - Tile-GPU friendly `StoreOp::Discard` on both depth and MSAA attachments.
//! - Full native-resolution rendering for county borders, place labels, instanced POIs, and egui UI.
//! - Per-frame GPU upload budget (1 MB or 2 ms) + LRU/distance chunk eviction under memory cap.

use crate::camera::{Camera, Frustum};
use crate::icons::IconAtlas;
use crate::mobile_format::{DecodedMobileChunk, MobileChunkKind, MobileVertex};
use crate::streaming::{BLD_STREAM_MAX_DIST, ChunkStreamer};
use crate::world_data::{BorderVert, CountyData, LayerVisibility, ScreenLineVert};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use wgpu::util::DeviceExt;
use winit::window::Window;

/// Minimum moving 3D render DPR (A2.3). Climbs up to full `native_dpr` when GPU has headroom.
pub const MIN_MOVING_DPR: f32 = 1.25;

/// Max GPU geometry memory before evicting far non-visible chunks (keeps total PSS well below 400 MB).
const GPU_GEOM_BUDGET_BYTES: usize = 120 * 1024 * 1024;
const GPU_GEOM_EVICT_TARGET_BYTES: usize = 96 * 1024 * 1024;

/// Per-frame GPU upload limits (Paso 2): keep single-frame spikes well below 11.1 ms @ 90 Hz.
const UPLOAD_BUDGET_BYTES: usize = 512 * 1024; // 512 KB
const UPLOAD_BUDGET_MS: f32 = 1.2;

const MAX_CHUNK_SLOTS: usize = 1024;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MapUniforms {
    view: [[f32; 4]; 4],
    proj: [[f32; 4]; 4],
    fog_color: [f32; 4],
    params: [f32; 4],
    flags: [f32; 4],
    style: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ChunkBoundsUniform {
    min_pos: [f32; 4],
    extent: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlitUniforms {
    uv_scale: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PoiUniforms {
    view_proj: [[f32; 4]; 4],
    viewport: [f32; 4],
    flags: [f32; 4],
    sizes: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PoiInstance {
    pub world_pos: [f32; 3],
    pub atlas_slot: f32,
    pub color_flags: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OverlayUniforms {
    view_proj: [[f32; 4]; 4],
    color: [f32; 4],
    flags: [f32; 4],
    extra: [f32; 4],
}

pub struct GpuMobileChunk {
    pub id: u32,
    pub kind: MobileChunkKind,
    pub min: Vec3,
    pub max: Vec3,
    pub index_count: u32,
    pub coarse_index_count: u32,
    pub gpu_bytes: usize,
    pub bounds_slot: u32,
    pub vertex_buf: wgpu::Buffer,
    pub index_buf: wgpu::Buffer,
}

struct OffscreenTargets {
    max_w: u32,
    max_h: u32,
    _color_tex: wgpu::Texture,
    color_view: wgpu::TextureView,
    blit_bg: wgpu::BindGroup,
    _depth_tex: wgpu::Texture,
    depth_view: wgpu::TextureView,
    _msaa_tex: Option<wgpu::Texture>,
    msaa_view: Option<wgpu::TextureView>,
    _msaa_depth_tex: Option<wgpu::Texture>,
    msaa_depth_view: Option<wgpu::TextureView>,
}

struct SurfaceState {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

pub struct UiDrawData {
    pub names: Vec<egui::ClippedPrimitive>,
    pub names_textures: egui::TexturesDelta,
    pub main: Vec<egui::ClippedPrimitive>,
    pub main_textures: egui::TexturesDelta,
    pub screen: egui_wgpu::ScreenDescriptor,
}

struct GpuTimerSlot {
    query_set: wgpu::QuerySet,
    resolve_buf: wgpu::Buffer,
    readback_buf: wgpu::Buffer,
    in_flight: bool,
    map_ready: Arc<AtomicBool>,
}

struct GpuTimer {
    slots: Vec<GpuTimerSlot>,
    next_slot: usize,
    timestamp_period_ns: f32,
    last_gpu_ms: Arc<Mutex<Option<f32>>>,
}

impl GpuTimer {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let mut slots = Vec::with_capacity(3);
        for i in 0..3 {
            let query_set = device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some(if i == 0 {
                    "gpu_ts_0"
                } else if i == 1 {
                    "gpu_ts_1"
                } else {
                    "gpu_ts_2"
                }),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            });
            let resolve_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("gpu_ts_resolve"),
                size: 16,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let readback_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("gpu_ts_readback"),
                size: 16,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            slots.push(GpuTimerSlot {
                query_set,
                resolve_buf,
                readback_buf,
                in_flight: false,
                map_ready: Arc::new(AtomicBool::new(false)),
            });
        }
        Self {
            slots,
            next_slot: 0,
            timestamp_period_ns: queue.get_timestamp_period(),
            last_gpu_ms: Arc::new(Mutex::new(None)),
        }
    }

    fn poll_completed(&mut self, device: &wgpu::Device) {
        device.poll(wgpu::Maintain::Poll);
        let period_ns = self.timestamp_period_ns;
        for slot in &mut self.slots {
            if slot.in_flight && slot.map_ready.load(Ordering::Acquire) {
                {
                    let slice = slot.readback_buf.slice(..);
                    let view = slice.get_mapped_range();
                    if view.len() >= 16 {
                        let t0 = u64::from_le_bytes(view[0..8].try_into().unwrap());
                        let t1 = u64::from_le_bytes(view[8..16].try_into().unwrap());
                        if t1 > t0 {
                            let ms = ((t1 - t0) as f64 * period_ns as f64) / 1_000_000.0;
                            if ms > 0.05 && ms < 250.0 {
                                if let Ok(mut g) = self.last_gpu_ms.lock() {
                                    *g = Some(ms as f32);
                                }
                            }
                        }
                    }
                }
                slot.readback_buf.unmap();
                slot.in_flight = false;
                slot.map_ready.store(false, Ordering::Release);
            }
        }
    }

    fn acquire_slot(&mut self) -> Option<usize> {
        for _ in 0..self.slots.len() {
            let idx = self.next_slot;
            self.next_slot = (self.next_slot + 1) % self.slots.len();
            if !self.slots[idx].in_flight {
                return Some(idx);
            }
        }
        None
    }

    fn resolve_into_encoder(&self, slot_idx: usize, encoder: &mut wgpu::CommandEncoder) {
        let slot = &self.slots[slot_idx];
        encoder.resolve_query_set(&slot.query_set, 0..2, &slot.resolve_buf, 0);
        encoder.copy_buffer_to_buffer(&slot.resolve_buf, 0, &slot.readback_buf, 0, 16);
    }

    fn submit_map_async(&mut self, slot_idx: usize) {
        let slot = &mut self.slots[slot_idx];
        slot.in_flight = true;
        slot.map_ready.store(false, Ordering::Release);
        let flag = slot.map_ready.clone();
        slot.readback_buf
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |res| {
                if res.is_ok() {
                    flag.store(true, Ordering::Release);
                }
            });
    }

    fn last_ms(&self) -> Option<f32> {
        self.last_gpu_ms.lock().ok().and_then(|g| *g)
    }
}

pub struct GpuCountyField {
    pub id: String,
    pub vertex_buf: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
    /// Su contorno dentro de `border_vertex_buf`
    pub border: std::ops::Range<u32>,
}

pub struct GpuScreenLineBatch {
    pub vertex_buf: wgpu::Buffer,
    pub vertex_count: u32,
    pub color: [f32; 3],
    pub width_dp: f32,
}

const MAX_OVERLAY_SLOTS: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
struct MapSceneKey {
    target_bits: [u32; 3],
    dist_bits: u32,
    yaw_bits: u32,
    pitch_bits: u32,
    day_bits: u32,
    dusk_bits: u32,
    flags: u8,
    chunks_gen: u64,
    swap_w: u32,
    swap_h: u32,
}

pub struct MobileRenderer {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    surface_state: Option<SurfaceState>,

    pub backend_name: String,
    pub adapter_name: String,
    surface_format: wgpu::TextureFormat,
    is_srgb_surface: bool,
    egui_format: wgpu::TextureFormat,
    map_format: wgpu::TextureFormat,
    pub supports_msaa_4x: bool,
    pub use_msaa_4x: bool,

    // Dynamic 3D map resolution scaling (A2: min 1.25 moving, up to full native_dpr)
    pub native_dpr: f32,
    pub render_dpr: f32,
    ema_work_ms: f32,
    scale_cooldown: u32,
    gpu_timer: Option<GpuTimer>,
    pub last_gpu_ms: Option<f32>,
    using_overview: bool,
    chunks_gen: u64,
    cached_map_key: Option<MapSceneKey>,
    map_drawn_at: Instant,
    cached_map_crisp: bool,
    cached_map_uv: [f32; 2],
    last_pass1_ran: bool,

    offscreen: OffscreenTargets,
    blit_bgl: wgpu::BindGroupLayout,
    blit_sampler: wgpu::Sampler,
    blit_uniform_buf: wgpu::Buffer,
    blit_pipeline: wgpu::RenderPipeline,

    map_pipeline_1x: wgpu::RenderPipeline,
    map_pipeline_4x: Option<wgpu::RenderPipeline>,
    map_uniform_buf: wgpu::Buffer,
    map_bind_group: wgpu::BindGroup,
    chunk_bounds_buf: wgpu::Buffer,
    chunk_bounds_bg: wgpu::BindGroup,
    chunk_bounds_align: u64,
    free_bounds_slots: Vec<u32>,

    poi_pipeline: wgpu::RenderPipeline,
    poi_uniform_buf: wgpu::Buffer,
    poi_bind_group: wgpu::BindGroup,
    poi_instance_buf: wgpu::Buffer,
    poi_instance_capacity: usize,
    pub poi_instance_count: u32,
    atlas_cols: f32,
    atlas_rows: f32,

    border_line_pipeline: wgpu::RenderPipeline,
    border_pipeline: wgpu::RenderPipeline,
    county_field_pipeline: wgpu::RenderPipeline,
    overlay_uniform_buf: wgpu::Buffer,
    overlay_uniform_align: u64,
    overlay_bind_group: wgpu::BindGroup,
    border_vertex_buf: wgpu::Buffer,
    border_all: std::ops::Range<u32>,
    county_fields: Vec<GpuCountyField>,
    pub active_county_id: Option<String>,
    chain_line_batches: Vec<GpuScreenLineBatch>,
    route_line_batch: Option<GpuScreenLineBatch>,

    egui_names_renderer: egui_wgpu::Renderer,
    egui_renderer: egui_wgpu::Renderer,

    sea_chunk: GpuMobileChunk,
    pub chunks: HashMap<u32, GpuMobileChunk>,
    pub loaded_ids: HashSet<u32>,
    pub total_gpu_bytes: usize,
    pub loaded_overview: usize,
    pub expected_overview: usize,
    pub loaded_base: usize,
    pub loaded_bld: usize,
    pub visible_chunks_last: usize,
}

impl MobileRenderer {
    pub fn new(
        window: Arc<Window>,
        atlas: &IconAtlas,
        counties: &CountyData,
        native_dpr: f32,
    ) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        // Step 1: Vulkan first, fallback to OpenGL ES 3 if Vulkan is unavailable.
        let (instance, surface, adapter) = create_instance_surface_adapter(window)?;
        let info = adapter.get_info();
        let backend_name = format!("{:?}", info.backend);
        let adapter_name = format!("{} ({:?})", info.name, info.backend);
        log::info!("GPU elegida: {adapter_name}");

        // Request adapter's own limits + TIMESTAMP_QUERY if supported (for real GPU work scaling, A2.1).
        let limits = adapter.limits();
        let has_ts_query = adapter
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY);
        let required_features = if has_ts_query {
            wgpu::Features::TIMESTAMP_QUERY
        } else {
            wgpu::Features::empty()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("leonida_mobile_device"),
                required_features,
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            },
            None,
        ))
        .map_err(|e| format!("Error creando device wgpu: {e}"))?;
        // By default wgpu aborts the app on a validation error: losing one frame is better.
        device.on_uncaptured_error(Box::new(|e| log::error!("LEONIDA_WGPU_ERROR {e}")));
        let gpu_timer = if has_ts_query {
            Some(GpuTimer::new(&device, &queue))
        } else {
            None
        };
        log::info!("GPU timestamp_query soportado={has_ts_query}");

        let caps = surface.get_capabilities(&adapter);
        let supports_svf = adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS);
        let surface_format = if supports_svf {
            caps.formats
                .iter()
                .copied()
                .find(|f| f.is_srgb())
                .unwrap_or(caps.formats[0])
        } else {
            caps.formats
                .iter()
                .copied()
                .find(|f| !f.is_srgb())
                .unwrap_or(caps.formats[0])
        };
        let is_srgb_surface = surface_format.is_srgb();
        let egui_format = if supports_svf {
            surface_format.remove_srgb_suffix()
        } else {
            surface_format
        };
        // Keep offscreen map target matching swapchain sRGB/non-sRGB semantics so blit is 1:1
        let map_format = surface_format;

        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
            wgpu::PresentMode::Fifo
        } else {
            caps.present_modes[0]
        };

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | if cfg!(target_os = "android") { wgpu::TextureUsages::empty() } else { caps.usages & wgpu::TextureUsages::COPY_SRC },
            format: surface_format,
            width,
            height,
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: if supports_svf && egui_format != surface_format {
                vec![egui_format]
            } else {
                vec![]
            },
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let supports_msaa_4x = adapter
            .get_texture_format_features(map_format)
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4);
        // Moving uses 1x MSAA (fast dynamic res >= 1.25 DPR); idle crisp frame uses pre-allocated 4x MSAA at 100% native res!
        let use_msaa_4x = false;
        log::info!(
            "Surface {:?}, MSAA4x soportado={} (preasignado para cuadro nitido en reposo)",
            surface_format,
            supports_msaa_4x,
        );

        let native_dpr = native_dpr.clamp(1.0, 4.0);
        let min_dpr = MIN_MOVING_DPR.min(native_dpr);
        let render_dpr = 1.45_f32.clamp(min_dpr, native_dpr);

        // ---- Blit pipeline (offscreen dynamic-res map -> full-res swapchain) ----
        let blit_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blit_uniforms"),
            size: std::mem::size_of::<BlitUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let blit_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("blit_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blit_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blit_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/blit.wgsl").into()),
        });
        let blit_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blit_pl"),
            bind_group_layouts: &[&blit_bgl],
            push_constant_ranges: &[],
        });
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit_pipeline"),
            layout: Some(&blit_pl),
            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let (off_w, off_h) = compute_offscreen_max_dims(
            width,
            height,
            device.limits().max_texture_dimension_2d,
        );
        // Pre-allocate BOTH 1x AND 4x MSAA full-res targets here (at startup / rotation) so
        // switching between moving (1x dynamic res) and idle crisp (4x native res) does ZERO allocations!
        let offscreen = create_offscreen_targets(
            &device,
            map_format,
            off_w,
            off_h,
            supports_msaa_4x,
            &blit_bgl,
            &blit_uniform_buf,
            &blit_sampler,
        );

        // ---- Map pipeline (16-bit quantized MobileVertex + u16 indices) ----
        let map_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("map_uniforms"),
            size: std::mem::size_of::<MapUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let map_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let map_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map_bg"),
            layout: &map_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: map_uniform_buf.as_entire_binding(),
            }],
        });

        let align = (device.limits().min_uniform_buffer_offset_alignment as u64).max(32);
        let chunk_bounds_align =
            align.max(std::mem::size_of::<ChunkBoundsUniform>() as u64).next_multiple_of(align);
        let chunk_bounds_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("chunk_bounds_dyn"),
            size: chunk_bounds_align * MAX_CHUNK_SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let chunk_bounds_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("chunk_bounds_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(
                        std::mem::size_of::<ChunkBoundsUniform>() as u64,
                    ),
                },
                count: None,
            }],
        });
        let chunk_bounds_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("chunk_bounds_bg"),
            layout: &chunk_bounds_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &chunk_bounds_buf,
                    offset: 0,
                    size: std::num::NonZeroU64::new(
                        std::mem::size_of::<ChunkBoundsUniform>() as u64,
                    ),
                }),
            }],
        });

        let map_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("map_mobile_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/map_mobile.wgsl").into()),
        });
        let map_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("map_mobile_pl"),
            bind_group_layouts: &[&map_bgl, &chunk_bounds_bgl],
            push_constant_ranges: &[],
        });

        let mobile_vbl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<MobileVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Unorm16x4,
                },
                wgpu::VertexAttribute {
                    offset: 8,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Sint8x4,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Unorm8x4,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Uint8x4,
                },
            ],
        };

        let make_map_pipeline = |samples: u32, lbl: &'static str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(lbl),
                layout: Some(&map_pl),
                vertex: wgpu::VertexState {
                    module: &map_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[mobile_vbl.clone()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &map_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: map_format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            })
        };

        let map_pipeline_1x = make_map_pipeline(1, "map_mobile_1x");
        let map_pipeline_4x = if supports_msaa_4x {
            Some(make_map_pipeline(4, "map_mobile_4x"))
        } else {
            None
        };

        // ---- POI instanced pipeline (full native res!) ----
        let atlas_size = wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
        };
        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("poi_icon_atlas"),
            size: atlas_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &atlas_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &atlas.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(atlas.width * 4),
                rows_per_image: Some(atlas.height),
            },
            atlas_size,
        );
        let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("poi_atlas_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let poi_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("poi_uniforms"),
            size: std::mem::size_of::<PoiUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let poi_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("poi_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let poi_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("poi_bg"),
            layout: &poi_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: poi_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&atlas_sampler),
                },
            ],
        });
        let poi_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("poi_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/poi.wgsl").into()),
        });
        let poi_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("poi_pl"),
            bind_group_layouts: &[&poi_bgl],
            push_constant_ranges: &[],
        });
        let poi_inst_vbl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PoiInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        };
        let poi_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("poi_pipeline"),
            layout: Some(&poi_pl),
            vertex: wgpu::VertexState {
                module: &poi_shader,
                entry_point: Some("vs_main"),
                buffers: &[poi_inst_vbl],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &poi_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let poi_instance_capacity = 8192usize;
        let poi_instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("poi_instances"),
            size: (poi_instance_capacity * std::mem::size_of::<PoiInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // ---- County borders, smooth county shading, chain circuits & pink street route (full native res!) ----
        let overlay_align = (device.limits().min_uniform_buffer_offset_alignment as u64)
            .max(std::mem::size_of::<OverlayUniforms>() as u64)
            .next_multiple_of((device.limits().min_uniform_buffer_offset_alignment as u64).max(32));
        let overlay_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay_uniforms"),
            size: overlay_align * MAX_OVERLAY_SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let overlay_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(
                        std::mem::size_of::<OverlayUniforms>() as u64,
                    ),
                },
                count: None,
            }],
        });
        let overlay_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay_bg"),
            layout: &overlay_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &overlay_uniform_buf,
                    offset: 0,
                    size: std::num::NonZeroU64::new(
                        std::mem::size_of::<OverlayUniforms>() as u64,
                    ),
                }),
            }],
        });
        let field_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("county_field_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let overlay_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/overlay.wgsl").into()),
        });
        let overlay_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay_pl"),
            bind_group_layouts: &[&overlay_bgl],
            push_constant_ranges: &[],
        });
        let field_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("county_field_pl"),
            bind_group_layouts: &[&overlay_bgl, &field_bgl],
            push_constant_ranges: &[],
        });
        let field_vbl = wgpu::VertexBufferLayout {
            array_stride: 20,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        };
        let county_field_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("county_field_pipeline"),
            layout: Some(&field_pl),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_field"),
                buffers: &[field_vbl],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_field"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let field_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("county_field_smp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let border_lines = counties.build_border_lines();
        let mut county_fields = Vec::new();
        for cf in counties.build_area_fields() {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("county_field_tex"),
                size: wgpu::Extent3d {
                    width: cf.width.max(1),
                    height: cf.height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &cf.alpha,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(cf.width.max(1)),
                    rows_per_image: Some(cf.height.max(1)),
                },
                wgpu::Extent3d {
                    width: cf.width.max(1),
                    height: cf.height.max(1),
                    depth_or_array_layers: 1,
                },
            );
            let tv = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("county_field_bg"),
                layout: &field_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&tv),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&field_sampler),
                    },
                ],
            });
            let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("county_field_vb"),
                contents: bytemuck::cast_slice(&cf.quad_verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
            county_fields.push(GpuCountyField {
                border: border_lines.one.get(&cf.id).cloned().unwrap_or(0..0),
                id: cf.id,
                vertex_buf: vb,
                bind_group: bg,
            });
        }
        let border_vbl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ScreenLineVert>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        };
        let border_line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("border_line_pipeline"),
            layout: Some(&overlay_pl),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_screen_line"),
                buffers: &[border_vbl],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Límites de condados: con el recorrido, para que el punteado siga en las curvas
        let border_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("border_pipeline"),
            layout: Some(&overlay_pl),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_border"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<BorderVert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_border"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let border_verts = &border_lines.verts;
        let border_vertex_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("county_borders_vb"),
            contents: if border_verts.is_empty() {
                &[0u8; std::mem::size_of::<BorderVert>()]
            } else {
                bytemuck::cast_slice(border_verts)
            },
            usage: wgpu::BufferUsages::VERTEX,
        });

        let egui_names_renderer = egui_wgpu::Renderer::new(&device, egui_format, None, 1, false);
        let egui_renderer = egui_wgpu::Renderer::new(&device, egui_format, None, 1, false);

        // Slot 0 is reserved permanently for the sea plane
        let mut free_bounds_slots: Vec<u32> = (1..MAX_CHUNK_SLOTS as u32).rev().collect();
        let sea_chunk = build_sea_plane(&device, &queue, &chunk_bounds_buf, chunk_bounds_align);
        let _ = &mut free_bounds_slots;

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface_state: Some(SurfaceState { surface, config }),
            backend_name,
            adapter_name,
            surface_format,
            is_srgb_surface,
            egui_format,
            map_format,
            supports_msaa_4x,
            use_msaa_4x,
            native_dpr,
            render_dpr,
            ema_work_ms: 9.0,
            scale_cooldown: 24,
            gpu_timer,
            last_gpu_ms: None,
            using_overview: true,
            chunks_gen: 0,
            cached_map_key: None,
            map_drawn_at: Instant::now(),
            cached_map_crisp: false,
            cached_map_uv: [1.0, 1.0],
            last_pass1_ran: false,
            offscreen,
            blit_bgl,
            blit_sampler,
            blit_uniform_buf,
            blit_pipeline,
            map_pipeline_1x,
            map_pipeline_4x,
            map_uniform_buf,
            map_bind_group,
            chunk_bounds_buf,
            chunk_bounds_bg,
            chunk_bounds_align,
            free_bounds_slots,
            poi_pipeline,
            poi_uniform_buf,
            poi_bind_group,
            poi_instance_buf,
            poi_instance_capacity,
            poi_instance_count: 0,
            atlas_cols: atlas.cols as f32,
            atlas_rows: atlas.rows as f32,
            border_line_pipeline,
            border_pipeline,
            county_field_pipeline,
            overlay_uniform_buf,
            overlay_uniform_align: overlay_align,
            overlay_bind_group,
            border_vertex_buf,
            border_all: border_lines.all,
            county_fields,
            active_county_id: None,
            chain_line_batches: Vec::new(),
            route_line_batch: None,
            egui_names_renderer,
            egui_renderer,
            sea_chunk,
            chunks: HashMap::with_capacity(256),
            loaded_ids: HashSet::with_capacity(256),
            total_gpu_bytes: 0,
            loaded_overview: 0,
            expected_overview: 0,
            loaded_base: 0,
            loaded_bld: 0,
            visible_chunks_last: 0,
        })
    }

    /// Called on Android `Suspended`: drops ONLY the window surface while keeping GPU device,
    /// pipelines, icon atlas, and all loaded map chunks intact in memory!
    pub fn suspend_surface(&mut self) {
        self.surface_state = None;
    }

    /// Called on Android `Resumed`: recreates the surface on the existing device without reloading the map!
    pub fn resume_surface(&mut self, window: Arc<Window>, native_dpr: f32) -> Result<(), String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);
        let surface = self
            .instance
            .create_surface(window)
            .map_err(|e| format!("Error recreando surface al volver: {e}"))?;
        let caps = surface.get_capabilities(&self.adapter);
        let format = if caps.formats.contains(&self.surface_format) {
            self.surface_format
        } else {
            caps.formats[0]
        };
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
            wgpu::PresentMode::Fifo
        } else {
            caps.present_modes[0]
        };
        let supports_svf = self
            .adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: if supports_svf && self.egui_format != format {
                vec![self.egui_format]
            } else {
                vec![]
            },
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&self.device, &config);
        self.surface_state = Some(SurfaceState { surface, config });
        self.native_dpr = native_dpr.clamp(1.0, 4.0);
        self.cached_map_key = None;
        self.ensure_offscreen_size(width, height);
        Ok(())
    }

    pub fn surface_size(&self) -> Option<(u32, u32)> {
        self.surface_state
            .as_ref()
            .map(|s| (s.config.width, s.config.height))
    }

    pub fn has_surface(&self) -> bool {
        self.surface_state.is_some()
    }

    pub fn resize(&mut self, width: u32, height: u32, native_dpr: f32) {
        if width == 0 || height == 0 {
            return;
        }
        self.native_dpr = native_dpr.clamp(1.0, 4.0);
        if let Some(ss) = &mut self.surface_state {
            if ss.config.width != width || ss.config.height != height {
                ss.config.width = width;
                ss.config.height = height;
                ss.surface.configure(&self.device, &ss.config);
            }
        }
        self.ensure_offscreen_size(width, height);
    }

    fn ensure_offscreen_size(&mut self, width: u32, height: u32) {
        let (off_w, off_h) = compute_offscreen_max_dims(
            width,
            height,
            self.device.limits().max_texture_dimension_2d,
        );
        if self.offscreen.max_w != off_w || self.offscreen.max_h != off_h {
            self.cached_map_key = None;
            self.offscreen = create_offscreen_targets(
                &self.device,
                self.map_format,
                off_w,
                off_h,
                self.supports_msaa_4x,
                &self.blit_bgl,
                &self.blit_uniform_buf,
                &self.blit_sampler,
            );
        }
        let min_dpr = MIN_MOVING_DPR.min(self.native_dpr);
        self.render_dpr = self.render_dpr.clamp(min_dpr, self.native_dpr);
    }

    /// Dynamically adapts `render_dpr` while moving (`MIN_MOVING_DPR (1.25) ..= native_dpr`).
    /// A2.1: Uses real GPU execution time (`TIMESTAMP_QUERY`) when supported; otherwise compares
    /// against actual display refresh budget (`1000 / display_hz`) so 60 Hz (16.7 ms) never falsely downscales!
    /// Changes ONLY viewport/blit UV — NEVER allocates textures while moving!
    pub fn record_frame_time_for_scaling(
        &mut self,
        raw_frame_ms: f32,
        cpu_submit_ms: f32,
        display_hz: f32,
        is_moving: bool,
    ) {
        if !is_moving || !self.last_pass1_ran || raw_frame_ms <= 0.1 || raw_frame_ms > 250.0 {
            return;
        }
        let hz = display_hz.clamp(30.0, 240.0);
        let budget_ms = 1000.0 / hz; // e.g. 16.67 ms @ 60 Hz, 11.11 ms @ 90 Hz
        let min_dpr = MIN_MOVING_DPR.min(self.native_dpr);
        let max_dpr = self.native_dpr;

        if let Some(gpu_ms) = self.last_gpu_ms {
            // Real GPU work time from hardware timestamp queries!
            self.ema_work_ms = self.ema_work_ms * 0.85 + gpu_ms * 0.15;
            if self.scale_cooldown > 0 {
                self.scale_cooldown -= 1;
                return;
            }
            if self.ema_work_ms > budget_ms * 0.78 {
                if self.render_dpr > min_dpr + 0.01 {
                    // Far over budget: drop quickly instead of staying slow for a second
                    let far = self.ema_work_ms > budget_ms * 1.3;
                    self.render_dpr = (self.render_dpr - if far { 0.15 } else { 0.10 }).max(min_dpr);
                    self.scale_cooldown = if far { 8 } else { 24 };
                    log::info!(
                        "Auto-scale (GPU {:.1}ms / {:.1}ms@{:.0}Hz): render_dpr -> {:.2}",
                        self.ema_work_ms,
                        budget_ms,
                        hz,
                        self.render_dpr
                    );
                }
            } else if self.ema_work_ms < budget_ms * 0.52 && self.render_dpr < max_dpr - 0.02 {
                self.render_dpr = (self.render_dpr + 0.08).min(max_dpr);
                self.scale_cooldown = 28;
            }
        } else {
            // Fallback without GPU timestamp queries: compare against real display Hz budget
            // (at 60 Hz, normal vsync is 16.67 ms -> never downscale unless actually missing vsync > 19.2 ms!)
            let work_signal = if raw_frame_ms > budget_ms * 1.15 {
                raw_frame_ms
            } else {
                // Inside vsync: use CPU+submit work as headroom indicator
                cpu_submit_ms * 1.45
            };
            self.ema_work_ms = self.ema_work_ms * 0.88 + work_signal * 0.12;
            if self.scale_cooldown > 0 {
                self.scale_cooldown -= 1;
                return;
            }
            if self.ema_work_ms > budget_ms * 1.12 {
                if self.render_dpr > min_dpr + 0.01 {
                    self.render_dpr = (self.render_dpr - 0.10).max(min_dpr);
                    self.scale_cooldown = 24;
                    log::info!(
                        "Auto-scale (Hz {:.0}, ema {:.1}ms): render_dpr -> {:.2}",
                        hz,
                        self.ema_work_ms,
                        self.render_dpr
                    );
                }
            } else if self.ema_work_ms < budget_ms * 0.58 && self.render_dpr < max_dpr - 0.02 {
                self.render_dpr = (self.render_dpr + 0.08).min(max_dpr);
                self.scale_cooldown = 28;
            }
        }
    }

    /// Uploads decoded chunks from background threads with a strict per-frame time/byte budget.
    /// Returns number of chunks uploaded this frame.
    pub fn upload_chunks_budgeted(&mut self, streamer: &mut ChunkStreamer) -> usize {
        if self.expected_overview == 0 {
            self.expected_overview = streamer
                .manifest
                .chunks
                .iter()
                .filter(|c| c.kind == MobileChunkKind::Overview)
                .count();
        }
        let t0 = Instant::now();
        let mut uploaded = 0usize;
        let mut bytes_this_frame = 0usize;

        while let Some(chunk) = streamer.try_recv() {
            if self.loaded_ids.contains(&chunk.id) {
                continue;
            }
            let Some(slot) = self.free_bounds_slots.pop() else {
                break;
            };
            let chunk_bytes = chunk.vertex_bytes.len() + chunk.index_bytes.len();
            self.upload_one_chunk(chunk, slot);
            uploaded += 1;
            bytes_this_frame += chunk_bytes;

            let elapsed_ms = t0.elapsed().as_secs_f32() * 1000.0;
            if bytes_this_frame >= UPLOAD_BUDGET_BYTES || elapsed_ms >= UPLOAD_BUDGET_MS {
                break;
            }
        }
        uploaded
    }

    fn upload_one_chunk(&mut self, chunk: DecodedMobileChunk, slot: u32) {
        let vertex_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("m_chunk_vb"),
                contents: &chunk.vertex_bytes,
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("m_chunk_ib"),
                contents: &chunk.index_bytes,
                usage: wgpu::BufferUsages::INDEX,
            });
        let bounds = ChunkBoundsUniform {
            min_pos: [chunk.min.x, chunk.min.y, chunk.min.z, 0.0],
            extent: [chunk.extent.x, chunk.extent.y, chunk.extent.z, 0.0],
        };
        self.queue.write_buffer(
            &self.chunk_bounds_buf,
            slot as u64 * self.chunk_bounds_align,
            bytemuck::bytes_of(&bounds),
        );

        let gpu_bytes = chunk.vertex_bytes.len() + chunk.index_bytes.len();
        self.total_gpu_bytes += gpu_bytes;
        match chunk.kind {
            MobileChunkKind::Overview => self.loaded_overview += 1,
            MobileChunkKind::Base => self.loaded_base += 1,
            MobileChunkKind::Bld => self.loaded_bld += 1,
        }
        self.loaded_ids.insert(chunk.id);
        self.chunks_gen += 1;
        self.chunks.insert(
            chunk.id,
            GpuMobileChunk {
                id: chunk.id,
                kind: chunk.kind,
                min: chunk.min,
                max: chunk.max,
                index_count: chunk.i_count,
                coarse_index_count: chunk.coarse_i_count,
                gpu_bytes,
                bounds_slot: slot,
                vertex_buf,
                index_buf,
            },
        );
    }

    /// Evicts farthest non-visible chunks (buildings first) when GPU geometry exceeds memory cap.
    pub fn evict_if_over_budget(&mut self, camera: &Camera, frustum: &Frustum) {
        if self.total_gpu_bytes <= GPU_GEOM_BUDGET_BYTES {
            return;
        }
        let cx = camera.target.x;
        let cz = camera.target.z;
        let bld_far = camera.distance >= BLD_STREAM_MAX_DIST;

        // Sort candidates by eviction priority (buildings first, then farthest distance)
        let mut candidates: Vec<(u8, f32, u32)> = Vec::new();
        for ch in self.chunks.values() {
            if ch.kind == MobileChunkKind::Overview {
                continue; // Never evict tiny overview LOD
            }
            let visible = frustum.intersects_aabb(ch.min, ch.max);
            if visible && !(ch.kind == MobileChunkKind::Bld && bld_far) {
                continue;
            }
            let mx = 0.5 * (ch.min.x + ch.max.x) - cx;
            let mz = 0.5 * (ch.min.z + ch.max.z) - cz;
            let dist_sq = mx * mx + mz * mz;
            let tier = if ch.kind == MobileChunkKind::Bld { 1 } else { 0 };
            candidates.push((tier, dist_sq, ch.id));
        }
        candidates.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.total_cmp(&a.1)));

        for (_, _, id) in candidates {
            if self.total_gpu_bytes <= GPU_GEOM_EVICT_TARGET_BYTES {
                break;
            }
            if let Some(removed) = self.chunks.remove(&id) {
                self.chunks_gen += 1;
                self.loaded_ids.remove(&id);
                self.free_bounds_slots.push(removed.bounds_slot);
                self.total_gpu_bytes = self.total_gpu_bytes.saturating_sub(removed.gpu_bytes);
                match removed.kind {
                    MobileChunkKind::Overview => {
                        self.loaded_overview = self.loaded_overview.saturating_sub(1)
                    }
                    MobileChunkKind::Base => self.loaded_base = self.loaded_base.saturating_sub(1),
                    MobileChunkKind::Bld => self.loaded_bld = self.loaded_bld.saturating_sub(1),
                }
            }
        }
    }

    pub fn update_poi_instances(&mut self, instances: &[PoiInstance]) {
        if instances.len() > self.poi_instance_capacity {
            self.poi_instance_capacity = instances.len().next_power_of_two();
            self.poi_instance_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("poi_instances"),
                size: (self.poi_instance_capacity * std::mem::size_of::<PoiInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !instances.is_empty() {
            self.queue
                .write_buffer(&self.poi_instance_buf, 0, bytemuck::cast_slice(instances));
        }
        self.poi_instance_count = instances.len() as u32;
    }

    /// Updates Portal / Mystery neon dashed circuit lines.
    pub fn update_chain_lines(&mut self, chains: &[(Vec<ScreenLineVert>, [f32; 3])]) {
        self.chain_line_batches.clear();
        for (verts, color) in chains {
            if verts.is_empty() {
                continue;
            }
            let vb = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("chain_lines_vb"),
                    contents: bytemuck::cast_slice(verts),
                    usage: wgpu::BufferUsages::VERTEX,
                });
            self.chain_line_batches.push(GpuScreenLineBatch {
                vertex_buf: vb,
                vertex_count: verts.len() as u32,
                color: *color,
                width_dp: 2.2,
            });
        }
    }

    /// Updates the pink street route polyline to the active destination.
    pub fn update_route_lines(&mut self, verts: &[ScreenLineVert]) {
        if verts.is_empty() {
            self.route_line_batch = None;
            return;
        }
        let vb = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("route_lines_vb"),
                contents: bytemuck::cast_slice(verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        self.route_line_batch = Some(GpuScreenLineBatch {
            vertex_buf: vb,
            vertex_count: verts.len() as u32,
            color: [1.0, 0.33, 0.65],
            width_dp: 3.0,
        });
    }

    pub fn gpu_geom_mb(&self) -> f32 {
        self.total_gpu_bytes as f32 / (1024.0 * 1024.0)
    }

    pub fn render_frame(
        &mut self,
        camera: &Camera,
        day: f32,
        dusk: f32,
        layers: LayerVisibility,
        ui: UiDrawData,
        crisp_idle: bool,
    ) -> Result<(), wgpu::SurfaceError> {
        if let Some(timer) = &mut self.gpu_timer {
            timer.poll_completed(&self.device);
            self.last_gpu_ms = timer.last_ms();
        }
        let Some(ss) = &self.surface_state else {
            return Ok(());
        };
        let swap_w = ss.config.width.max(1);
        let swap_h = ss.config.height.max(1);
        let frame = ss.surface.get_current_texture()?;
        let swap_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let egui_view = if self.egui_format == self.surface_format {
            frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default())
        } else {
            frame.texture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(self.egui_format),
                ..Default::default()
            })
        };

        let show_bld_now = layers.buildings && camera.distance < BLD_STREAM_MAX_DIST;
        let scene_key = MapSceneKey {
            target_bits: [
                camera.target.x.to_bits(),
                camera.target.y.to_bits(),
                camera.target.z.to_bits(),
            ],
            dist_bits: camera.distance.to_bits(),
            yaw_bits: camera.yaw.to_bits(),
            pitch_bits: camera.pitch.to_bits(),
            day_bits: day.to_bits(),
            dusk_bits: dusk.to_bits(),
            flags: (show_bld_now as u8) | ((layers.roads as u8) << 1),
            chunks_gen: self.chunks_gen,
            swap_w,
            swap_h,
        };
        // While tiles stream in behind a still camera, redrawing the whole map for each one made the
        // UI stutter: refresh it a few times per second instead.
        let only_new_tiles = !crisp_idle
            && self.map_drawn_at.elapsed().as_millis() < 120
            && self
                .cached_map_key
                .is_some_and(|k| MapSceneKey { chunks_gen: scene_key.chunks_gen, ..k } == scene_key);
        let reuse_cached_map = only_new_tiles
            || (self.cached_map_key == Some(scene_key) && (self.cached_map_crisp || !crisp_idle));

        // Crisp idle frame renders at 100% native screen resolution + MSAA 4x (pre-allocated!).
        // Moving frame renders at dynamic `render_dpr` (>= 1.25) + MSAA 1x into the same offscreen target.
        let (cur_w, cur_h) = if crisp_idle {
            (self.offscreen.max_w as f32, self.offscreen.max_h as f32)
        } else {
            let logical_w = swap_w as f32 / self.native_dpr;
            let logical_h = swap_h as f32 / self.native_dpr;
            let w = (logical_w * self.render_dpr)
                .round()
                .clamp(1.0, self.offscreen.max_w as f32);
            let h = (logical_h * self.render_dpr)
                .round()
                .clamp(1.0, self.offscreen.max_h as f32);
            (w, h)
        };

        let (uv_x, uv_y) = if reuse_cached_map {
            (self.cached_map_uv[0], self.cached_map_uv[1])
        } else {
            (
                cur_w / self.offscreen.max_w as f32,
                cur_h / self.offscreen.max_h as f32,
            )
        };
        let blit_u = BlitUniforms {
            uv_scale: [uv_x, uv_y, 0.0, 0.0],
        };
        self.queue
            .write_buffer(&self.blit_uniform_buf, 0, bytemuck::bytes_of(&blit_u));

        // Update uniforms
        let view = camera.view_matrix();
        let proj = camera.proj_matrix();
        let vp = proj * view;
        let fog = fog_color_srgb(day, dusk);

        let map_u = MapUniforms {
            view: view.to_cols_array_2d(),
            proj: proj.to_cols_array_2d(),
            fog_color: [fog[0], fog[1], fog[2], 16000.0],
            params: [camera.distance, day, dusk, 44000.0],
            flags: [
                if show_bld_now { 1.0 } else { 0.0 },
                if layers.roads { 1.0 } else { 0.0 },
                if self.is_srgb_surface { 1.0 } else { 0.0 },
                0.0,
            ],
            style: [0.0; 4],
        };
        self.queue
            .write_buffer(&self.map_uniform_buf, 0, bytemuck::bytes_of(&map_u));

        let poi_scale = if self.poi_instance_count > 2000 {
            (self.native_dpr * 0.70).max(1.0)
        } else {
            (self.native_dpr * 0.80).max(1.0)
        } * camera.far_scale(self.native_dpr).max(0.62);
        let poi_u = PoiUniforms {
            view_proj: vp.to_cols_array_2d(),
            viewport: [
                swap_w as f32,
                swap_h as f32,
                self.atlas_cols,
                self.atlas_rows,
            ],
            flags: [
                if self.is_srgb_surface { 1.0 } else { 0.0 },
                camera.distance,
                poi_scale,
                0.0,
            ],
            sizes: {
                let [a, b, c] = crate::pois::icon_sizes(camera.distance, self.poi_instance_count);
                [a, b, c, 0.0]
            },
        };
        self.queue
            .write_buffer(&self.poi_uniform_buf, 0, bytemuck::bytes_of(&poi_u));

        // Write dynamic overlay slots:
        // Slot 0 = county borders, Slot 1 = outside of the active county, Slot 2 = its outline,
        // Slots 3.. = chain halo+core & street route halo+core
        let mut next_ov_slot = 3usize;
        // Raya y hueco: entre 11 y 22 px. Salta de a doble para que no corran al hacer zoom.
        let mpp = 2.0 * camera.distance * (crate::camera::FOV_Y_DEG.to_radians() * 0.5).tan() / swap_h.max(1) as f32;
        let dash = (mpp * 11.0 * self.native_dpr).max(0.5).log2().ceil().exp2();
        let write_ov = |queue: &wgpu::Queue, slot: usize, color: [f32; 4], half_w_px: f32| {
            let ov_u = OverlayUniforms {
                view_proj: vp.to_cols_array_2d(),
                color,
                flags: [
                    if self.is_srgb_surface { 1.0 } else { 0.0 },
                    swap_w as f32,
                    swap_h as f32,
                    half_w_px,
                ],
                extra: [dash, 0.0, 0.0, 0.0],
            };
            queue.write_buffer(
                &self.overlay_uniform_buf,
                slot as u64 * self.overlay_uniform_align,
                bytemuck::bytes_of(&ov_u),
            );
        };
        // El condado elegido queda con su contorno y lo de afuera se oscurece; de cerca se va
        let picked = self.active_county_id.as_ref().and_then(|id| self.county_fields.iter().find(|f| f.id == *id)).filter(|_| layers.borders);
        let near = ((camera.distance - 700.0) / 1800.0).clamp(0.0, 1.0);
        let mut border_draws: Vec<(std::ops::Range<u32>, usize)> = Vec::new();
        if layers.borders {
            let base = if day >= 0.5 { 0.80 } else { 0.66 };
            let all = if picked.is_some() { base * (1.0 - near) } else { base };
            if all > 0.003 && !self.border_all.is_empty() {
                write_ov(&self.queue, 0, [1.0, 1.0, 1.0, all], self.native_dpr);
                border_draws.push((self.border_all.clone(), 0));
            }
        }
        let picked = picked.filter(|_| near > 0.003);
        if let Some(cf) = picked {
            let (dn, dd) = ([0.027, 0.020, 0.082, 0.56_f32], [0.031, 0.129, 0.212, 0.46_f32]);
            let shade: [f32; 4] = std::array::from_fn(|i| dn[i] + (dd[i] - dn[i]) * day);
            write_ov(&self.queue, 1, [shade[0], shade[1], shade[2], shade[3] * near], 1.0);
            if !cf.border.is_empty() {
                write_ov(&self.queue, 2, [1.0, 1.0, 1.0, 0.96 * near], 1.2 * self.native_dpr);
                border_draws.push((cf.border.clone(), 2));
            }
        }
        let mut chain_slots: Vec<(usize, usize, usize)> = Vec::new();
        for (bi, batch) in self.chain_line_batches.iter().enumerate() {
            if next_ov_slot + 2 > MAX_OVERLAY_SLOTS {
                break;
            }
            let halo_s = next_ov_slot;
            let core_s = next_ov_slot + 1;
            next_ov_slot += 2;
            write_ov(
                &self.queue,
                halo_s,
                [batch.color[0], batch.color[1], batch.color[2], 0.34],
                batch.width_dp * 2.1 * self.native_dpr,
            );
            write_ov(
                &self.queue,
                core_s,
                [batch.color[0], batch.color[1], batch.color[2], 0.94],
                batch.width_dp * 0.75 * self.native_dpr,
            );
            chain_slots.push((bi, halo_s, core_s));
        }
        let route_slots = if let Some(rb) = &self.route_line_batch {
            if next_ov_slot + 2 <= MAX_OVERLAY_SLOTS {
                let hs = next_ov_slot;
                let cs = next_ov_slot + 1;
                write_ov(
                    &self.queue,
                    hs,
                    [rb.color[0], rb.color[1], rb.color[2], 0.35],
                    rb.width_dp * 2.0 * self.native_dpr,
                );
                write_ov(
                    &self.queue,
                    cs,
                    [rb.color[0], rb.color[1], rb.color[2], 0.96],
                    rb.width_dp * 0.85 * self.native_dpr,
                );
                Some((hs, cs))
            } else {
                None
            }
        } else {
            None
        };

        // Update egui textures & buffers (separate renderers for under-POI names and over-POI UI!)
        for (id, delta) in &ui.names_textures.set {
            self.egui_names_renderer
                .update_texture(&self.device, &self.queue, *id, delta);
        }
        for (id, delta) in &ui.main_textures.set {
            self.egui_renderer
                .update_texture(&self.device, &self.queue, *id, delta);
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mobile_frame_enc"),
            });

        self.egui_names_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &ui.names,
            &ui.screen,
        );
        self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &ui.main,
            &ui.screen,
        );

        let frustum = Frustum::from_view_proj(vp);
        let ocean_srgb = ocean_color_srgb(day, dusk);
        let clear = if self.is_srgb_surface {
            wgpu::Color {
                r: srgb_to_linear_f64(ocean_srgb[0] as f64),
                g: srgb_to_linear_f64(ocean_srgb[1] as f64),
                b: srgb_to_linear_f64(ocean_srgb[2] as f64),
                a: 1.0,
            }
        } else {
            wgpu::Color {
                r: ocean_srgb[0] as f64,
                g: ocean_srgb[1] as f64,
                b: ocean_srgb[2] as f64,
                a: 1.0,
            }
        };

        // ---- Pass 1: 3D Map (skipped completely when camera/chunks unchanged, reusing cached offscreen!) ----
        let msaa_active = (crisp_idle || self.use_msaa_4x)
            && self.map_pipeline_4x.is_some()
            && self.offscreen.msaa_view.is_some()
            && self.offscreen.msaa_depth_view.is_some();
        let ts_slot = if reuse_cached_map {
            None
        } else {
            self.gpu_timer.as_mut().and_then(|t| t.acquire_slot())
        };
        self.last_pass1_ran = !reuse_cached_map;
        if !reuse_cached_map {
            self.cached_map_key = Some(scene_key);
            self.map_drawn_at = Instant::now();
            self.cached_map_crisp = crisp_idle;
            self.cached_map_uv = [uv_x, uv_y];
            let (color_att, depth_view) = if msaa_active {
                (
                    wgpu::RenderPassColorAttachment {
                        view: self.offscreen.msaa_view.as_ref().unwrap(),
                        resolve_target: Some(&self.offscreen.color_view),
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear),
                            store: wgpu::StoreOp::Discard,
                        },
                    },
                    self.offscreen.msaa_depth_view.as_ref().unwrap(),
                )
            } else {
                (
                    wgpu::RenderPassColorAttachment {
                        view: &self.offscreen.color_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear),
                            store: wgpu::StoreOp::Store,
                        },
                    },
                    &self.offscreen.depth_view,
                )
            };

            let ts_writes = ts_slot.and_then(|idx| {
                self.gpu_timer.as_ref().map(|t| wgpu::RenderPassTimestampWrites {
                    query_set: &t.slots[idx].query_set,
                    beginning_of_pass_write_index: Some(0),
                    end_of_pass_write_index: Some(1),
                })
            });

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mobile_map_pass"),
                color_attachments: &[Some(color_att)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: ts_writes,
                occlusion_query_set: None,
            });

            pass.set_viewport(0.0, 0.0, cur_w, cur_h, 0.0, 1.0);
            pass.set_scissor_rect(0, 0, cur_w as u32, cur_h as u32);
            if msaa_active {
                pass.set_pipeline(self.map_pipeline_4x.as_ref().unwrap());
            } else {
                pass.set_pipeline(&self.map_pipeline_1x);
            }
            pass.set_bind_group(0, &self.map_bind_group, &[]);

            draw_mobile_chunk(
                &mut pass,
                &self.sea_chunk,
                &self.chunk_bounds_bg,
                self.chunk_bounds_align,
                false,
            );

            // Smooth LOD hysteresis between boundary-preserving Overview and detailed Base (A2.5):
            // Both share identical intact roads and coastlines, eliminating pop on crossing!
            let overview_ready =
                self.expected_overview > 0 && self.loaded_overview >= self.expected_overview;
            if !overview_ready {
                self.using_overview = false;
            } else if camera.distance > 6800.0 {
                self.using_overview = true;
            } else if camera.distance < 5800.0 && self.loaded_base > 0 {
                self.using_overview = false;
            }
            let use_overview = self.using_overview && overview_ready;
            let base_coarse = !crisp_idle && camera.distance > 4200.0;
            let bld_coarse = !crisp_idle && camera.distance > 1650.0;

            let mut visible = 0usize;
            if use_overview {
                for ch in self.chunks.values() {
                    if ch.kind != MobileChunkKind::Overview {
                        continue;
                    }
                    if frustum.intersects_aabb(ch.min, ch.max) {
                        draw_mobile_chunk(
                            &mut pass,
                            ch,
                            &self.chunk_bounds_bg,
                            self.chunk_bounds_align,
                            false,
                        );
                        visible += 1;
                    }
                }
            } else {
                for ch in self.chunks.values() {
                    if ch.kind != MobileChunkKind::Base {
                        continue;
                    }
                    if frustum.intersects_aabb(ch.min, ch.max) {
                        draw_mobile_chunk(
                            &mut pass,
                            ch,
                            &self.chunk_bounds_bg,
                            self.chunk_bounds_align,
                            base_coarse,
                        );
                        visible += 1;
                    }
                }
            }
            if show_bld_now {
                let bld_max_d2 = (camera.distance * 1.95).clamp(1400.0, 3800.0).powi(2);
                let cx = camera.target.x;
                let cz = camera.target.z;
                for ch in self.chunks.values() {
                    if ch.kind != MobileChunkKind::Bld {
                        continue;
                    }
                    let mx = 0.5 * (ch.min.x + ch.max.x) - cx;
                    let mz = 0.5 * (ch.min.z + ch.max.z) - cz;
                    if mx * mx + mz * mz > bld_max_d2 {
                        continue;
                    }
                    if frustum.intersects_aabb(ch.min, ch.max) {
                        draw_mobile_chunk(
                            &mut pass,
                            ch,
                            &self.chunk_bounds_bg,
                            self.chunk_bounds_align,
                            bld_coarse,
                        );
                        visible += 1;
                    }
                }
            }
            self.visible_chunks_last = visible;
        }

        // ---- Pass 2: Merged single swapchain pass (Blit + Borders + Names + POIs + UI) ----
        // Eliminates 3 full-screen GMEM Load/Store flushes (~62 MB/frame) on tile-based mobile GPUs!
        if self.egui_format == self.surface_format {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("mobile_merged_swapchain_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &swap_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                })
                .forget_lifetime();

            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &self.offscreen.blit_bg, &[]);
            pass.draw(0..3, 0..1);

            if let Some(cf) = picked {
                pass.set_pipeline(&self.county_field_pipeline);
                pass.set_bind_group(
                    0,
                    &self.overlay_bind_group,
                    &[self.overlay_uniform_align as u32],
                );
                pass.set_bind_group(1, &cf.bind_group, &[]);
                pass.set_vertex_buffer(0, cf.vertex_buf.slice(..));
                pass.draw(0..6, 0..1);
            }

            for (range, slot) in &border_draws {
                pass.set_pipeline(&self.border_pipeline);
                pass.set_bind_group(0, &self.overlay_bind_group, &[(*slot as u64 * self.overlay_uniform_align) as u32]);
                pass.set_vertex_buffer(0, self.border_vertex_buf.slice(..));
                pass.draw(range.clone(), 0..1);
            }

            for &(bi, halo_s, core_s) in &chain_slots {
                let batch = &self.chain_line_batches[bi];
                pass.set_pipeline(&self.border_line_pipeline);
                pass.set_vertex_buffer(0, batch.vertex_buf.slice(..));
                pass.set_bind_group(
                    0,
                    &self.overlay_bind_group,
                    &[(halo_s as u64 * self.overlay_uniform_align) as u32],
                );
                pass.draw(0..batch.vertex_count, 0..1);
                pass.set_bind_group(
                    0,
                    &self.overlay_bind_group,
                    &[(core_s as u64 * self.overlay_uniform_align) as u32],
                );
                pass.draw(0..batch.vertex_count, 0..1);
            }

            if let (Some(rb), Some((hs, cs))) = (&self.route_line_batch, route_slots) {
                pass.set_pipeline(&self.border_line_pipeline);
                pass.set_vertex_buffer(0, rb.vertex_buf.slice(..));
                pass.set_bind_group(
                    0,
                    &self.overlay_bind_group,
                    &[(hs as u64 * self.overlay_uniform_align) as u32],
                );
                pass.draw(0..rb.vertex_count, 0..1);
                pass.set_bind_group(
                    0,
                    &self.overlay_bind_group,
                    &[(cs as u64 * self.overlay_uniform_align) as u32],
                );
                pass.draw(0..rb.vertex_count, 0..1);
            }

            if !ui.names.is_empty() {
                self.egui_names_renderer
                    .render(&mut pass, &ui.names, &ui.screen);
                // Restore full-screen viewport & scissor after egui_names_renderer
                pass.set_viewport(0.0, 0.0, swap_w as f32, swap_h as f32, 0.0, 1.0);
                pass.set_scissor_rect(0, 0, swap_w, swap_h);
            }

            if self.poi_instance_count > 0 {
                pass.set_pipeline(&self.poi_pipeline);
                pass.set_bind_group(0, &self.poi_bind_group, &[]);
                pass.set_vertex_buffer(0, self.poi_instance_buf.slice(..));
                pass.draw(0..6, 0..self.poi_instance_count);
            }

            if !ui.main.is_empty() {
                self.egui_renderer
                    .render(&mut pass, &ui.main, &ui.screen);
            }
        } else {
            // Fallback when swapchain uses separate sRGB/non-sRGB view formats
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("mobile_composite_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &swap_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.blit_pipeline);
                pass.set_bind_group(0, &self.offscreen.blit_bg, &[]);
                pass.draw(0..3, 0..1);
                if let Some(cf) = picked {
                    pass.set_pipeline(&self.county_field_pipeline);
                    pass.set_bind_group(
                        0,
                        &self.overlay_bind_group,
                        &[self.overlay_uniform_align as u32],
                    );
                    pass.set_bind_group(1, &cf.bind_group, &[]);
                    pass.set_vertex_buffer(0, cf.vertex_buf.slice(..));
                    pass.draw(0..6, 0..1);
                }
                for (range, slot) in &border_draws {
                    pass.set_pipeline(&self.border_pipeline);
                    pass.set_bind_group(0, &self.overlay_bind_group, &[(*slot as u64 * self.overlay_uniform_align) as u32]);
                    pass.set_vertex_buffer(0, self.border_vertex_buf.slice(..));
                    pass.draw(range.clone(), 0..1);
                }
                for &(bi, halo_s, core_s) in &chain_slots {
                    let batch = &self.chain_line_batches[bi];
                    pass.set_pipeline(&self.border_line_pipeline);
                    pass.set_vertex_buffer(0, batch.vertex_buf.slice(..));
                    pass.set_bind_group(
                        0,
                        &self.overlay_bind_group,
                        &[(halo_s as u64 * self.overlay_uniform_align) as u32],
                    );
                    pass.draw(0..batch.vertex_count, 0..1);
                    pass.set_bind_group(
                        0,
                        &self.overlay_bind_group,
                        &[(core_s as u64 * self.overlay_uniform_align) as u32],
                    );
                    pass.draw(0..batch.vertex_count, 0..1);
                }
                if let (Some(rb), Some((hs, cs))) = (&self.route_line_batch, route_slots) {
                    pass.set_pipeline(&self.border_line_pipeline);
                    pass.set_vertex_buffer(0, rb.vertex_buf.slice(..));
                    pass.set_bind_group(
                        0,
                        &self.overlay_bind_group,
                        &[(hs as u64 * self.overlay_uniform_align) as u32],
                    );
                    pass.draw(0..rb.vertex_count, 0..1);
                    pass.set_bind_group(
                        0,
                        &self.overlay_bind_group,
                        &[(cs as u64 * self.overlay_uniform_align) as u32],
                    );
                    pass.draw(0..rb.vertex_count, 0..1);
                }
            }
            if !ui.names.is_empty() {
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("egui_names_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &egui_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                self.egui_names_renderer
                    .render(&mut pass.forget_lifetime(), &ui.names, &ui.screen);
            }
            if self.poi_instance_count > 0 {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("mobile_poi_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &swap_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.poi_pipeline);
                pass.set_bind_group(0, &self.poi_bind_group, &[]);
                pass.set_vertex_buffer(0, self.poi_instance_buf.slice(..));
                pass.draw(0..6, 0..self.poi_instance_count);
            }
            if !ui.main.is_empty() {
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("egui_ui_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &egui_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                self.egui_renderer
                    .render(&mut pass.forget_lifetime(), &ui.main, &ui.screen);
            }
        }

        if let (Some(timer), Some(slot_idx)) = (&self.gpu_timer, ts_slot) {
            timer.resolve_into_encoder(slot_idx, &mut encoder);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        if let (Some(timer), Some(slot_idx)) = (&mut self.gpu_timer, ts_slot) {
            timer.submit_map_async(slot_idx);
        }
        #[cfg(not(target_os = "android"))]
        crate::vista::save_if_asked(&self.device, &self.queue, &frame.texture);
        frame.present();

        for id in &ui.names_textures.free {
            self.egui_names_renderer.free_texture(id);
        }
        for id in &ui.main_textures.free {
            self.egui_renderer.free_texture(id);
        }

        Ok(())
    }
}

fn create_instance_surface_adapter(
    window: Arc<Window>,
) -> Result<(wgpu::Instance, wgpu::Surface<'static>, wgpu::Adapter), String> {
    // Try Vulkan first, then fall back to OpenGL ES 3 (GL).
    for (label, backends) in [
        ("Vulkan", wgpu::Backends::VULKAN),
        ("OpenGL ES 3", wgpu::Backends::GL),
    ] {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let Ok(surface) = instance.create_surface(window.clone()) else {
            log::warn!("No se pudo crear surface con {label}");
            continue;
        };
        if let Some(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            }))
        {
            return Ok((instance, surface, adapter));
        }
        log::warn!("Sin adaptador compatible para {label}");
    }
    Err("No se encontró GPU compatible (ni Vulkan ni OpenGL ES 3)".to_string())
}

fn compute_offscreen_max_dims(
    swap_w: u32,
    swap_h: u32,
    max_tex_dim: u32,
) -> (u32, u32) {
    // Full native screen resolution (clamped only by GPU max_texture_dimension_2d)
    // so idle crisp frames render at 100% native pixels with MSAA 4x and zero allocation!
    let cap = max_tex_dim.max(2048);
    let mut w = swap_w.max(1);
    let mut h = swap_h.max(1);
    if w > cap || h > cap {
        let f = cap as f32 / w.max(h) as f32;
        w = ((w as f32 * f).round() as u32).max(1);
        h = ((h as f32 * f).round() as u32).max(1);
    }
    (w, h)
}

#[allow(clippy::too_many_arguments)]
fn create_offscreen_targets(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    #[allow(dead_code)]
    supports_msaa_4x: bool,
    blit_bgl: &wgpu::BindGroupLayout,
    blit_uniform_buf: &wgpu::Buffer,
    blit_sampler: &wgpu::Sampler,
) -> OffscreenTargets {
    let size = wgpu::Extent3d {
        width: width.max(1),
        height: height.max(1),
        depth_or_array_layers: 1,
    };
    let color_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen_map_color"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let color_view = color_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let blit_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("blit_bg"),
        layout: blit_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: blit_uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&color_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(blit_sampler),
            },
        ],
    });
    let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen_depth_1x"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let (msaa_tex, msaa_view, msaa_depth_tex, msaa_depth_view) = if supports_msaa_4x {
        let mt = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen_msaa_4x"),
            size,
            mip_level_count: 1,
            sample_count: 4,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let mv = mt.create_view(&wgpu::TextureViewDescriptor::default());
        let dt = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen_depth_4x"),
            size,
            mip_level_count: 1,
            sample_count: 4,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let dv = dt.create_view(&wgpu::TextureViewDescriptor::default());
        (Some(mt), Some(mv), Some(dt), Some(dv))
    } else {
        (None, None, None, None)
    };

    OffscreenTargets {
        max_w: width.max(1),
        max_h: height.max(1),
        _color_tex: color_tex,
        color_view,
        blit_bg,
        _depth_tex: depth_tex,
        depth_view,
        _msaa_tex: msaa_tex,
        msaa_view,
        _msaa_depth_tex: msaa_depth_tex,
        msaa_depth_view,
    }
}

fn draw_mobile_chunk<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    chunk: &'a GpuMobileChunk,
    bounds_bg: &'a wgpu::BindGroup,
    bounds_align: u64,
    use_coarse: bool,
) {
    let count = if use_coarse {
        chunk.coarse_index_count
    } else {
        chunk.index_count
    };
    if count == 0 {
        return;
    }
    let dyn_off = (chunk.bounds_slot as u64 * bounds_align) as u32;
    pass.set_bind_group(1, bounds_bg, &[dyn_off]);
    pass.set_vertex_buffer(0, chunk.vertex_buf.slice(..));
    pass.set_index_buffer(chunk.index_buf.slice(..), wgpu::IndexFormat::Uint16);
    pass.draw_indexed(0..count, 0, 0..1);
}

fn build_sea_plane(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bounds_buf: &wgpu::Buffer,
    bounds_align: u64,
) -> GpuMobileChunk {
    let min = Vec3::new(-45000.0, -5.0, -45000.0);
    let max = Vec3::new(45000.0, -4.0, 45000.0);
    let extent = max - min;
    let bounds = ChunkBoundsUniform {
        min_pos: [min.x, min.y, min.z, 0.0],
        extent: [extent.x, extent.y, extent.z, 0.0],
    };
    queue.write_buffer(bounds_buf, 0 * bounds_align, bytemuck::bytes_of(&bounds));

    let verts = [
        MobileVertex {
            pos_q: [0, 0, 0, 0],
            nrm_layer: [0, 127, 0, 0],
            color0: [255, 255, 255, 255],
            color1: [40, 0, 0, 0],
        },
        MobileVertex {
            pos_q: [65535, 0, 0, 0],
            nrm_layer: [0, 127, 0, 0],
            color0: [255, 255, 255, 255],
            color1: [40, 0, 0, 0],
        },
        MobileVertex {
            pos_q: [65535, 0, 65535, 0],
            nrm_layer: [0, 127, 0, 0],
            color0: [255, 255, 255, 255],
            color1: [40, 0, 0, 0],
        },
        MobileVertex {
            pos_q: [0, 0, 65535, 0],
            nrm_layer: [0, 127, 0, 0],
            color0: [255, 255, 255, 255],
            color1: [40, 0, 0, 0],
        },
    ];
    let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
    let vertex_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("sea_vb"),
        contents: bytemuck::cast_slice(&verts),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("sea_ib"),
        contents: bytemuck::cast_slice(&indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    GpuMobileChunk {
        id: u32::MAX,
        kind: MobileChunkKind::Base,
        min,
        max,
        index_count: 6,
        coarse_index_count: 6,
        gpu_bytes: 0,
        bounds_slot: 0,
        vertex_buf,
        index_buf,
    }
}

fn ocean_color_srgb(day: f32, dusk: f32) -> [f32; 3] {
    let night = Vec3::new(0.220, 0.196, 0.439);
    let day_c = Vec3::new(0.180, 0.533, 0.722);
    let dusk_c = Vec3::new(0.322, 0.231, 0.478);
    let c = night.lerp(day_c, day).lerp(dusk_c, dusk * 0.45);
    [c.x, c.y, c.z]
}

fn fog_color_srgb(day: f32, dusk: f32) -> [f32; 3] {
    let night = Vec3::new(0.212, 0.188, 0.424);
    let day_c = Vec3::new(0.180, 0.533, 0.722);
    let dusk_c = Vec3::new(0.322, 0.231, 0.478);
    let c = night.lerp(day_c, day).lerp(dusk_c, dusk * 0.45);
    [c.x, c.y, c.z]
}

fn srgb_to_linear_f64(c: f64) -> f64 {
    let cl = c.clamp(0.0, 1.0);
    if cl <= 0.04045 {
        cl / 12.92
    } else {
        ((cl + 0.055) / 1.055).powf(2.4)
    }
}
