use crate::camera::{Camera, Frustum};
use crate::blur::Blur;
use crate::icons::IconAtlas;
use crate::manifest::{ChunkKind, ParsedChunk};
use crate::world_data::{CountyData, LayerVisibility};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::path::Path;
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

const MSAA_SAMPLES: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MapUniforms {
    view: [[f32; 4]; 4],
    proj: [[f32; 4]; 4],
    fog_color: [f32; 4], // xyz = sRGB fog, w = fog_near
    params: [f32; 4],    // x = cam_dist, y = day, z = dusk, w = fog_far
    flags: [f32; 4],     // x = show_bld, y = show_routes, z = is_srgb_surface, w = 0
    style: [f32; 4],     // x = colores del minimapa
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PoiUniforms {
    view_proj: [[f32; 4]; 4],
    viewport: [f32; 4], // width, height, atlas_cols, atlas_rows
    flags: [f32; 4],    // is_srgb_surface, base_pin_px, 0, 0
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

const OVERLAY_ALIGN: u64 = 256;
const MAX_OVERLAY_SLOTS: usize = 32;

struct CountyMesh {
    id: String,
    vertex_buf: wgpu::Buffer,
    vertex_count: u32,
    field_bg: wgpu::BindGroup,
    _field_tex: wgpu::Texture,
    /// Su contorno dentro de `border_vertex_buf`
    border: std::ops::Range<u32>,
    opacity: f32,
}

struct ChainLineMesh {
    vertex_buf: wgpu::Buffer,
    vertex_count: u32,
    color: [f32; 3],
}

pub struct GpuChunk {
    pub kind: ChunkKind,
    pub min: Vec3,
    pub max: Vec3,
    pub vertex_count: u64,
    pub index_count: u32,
    pub vertex_buf: wgpu::Buffer,
    pub index_buf: wgpu::Buffer,
}

/// Tessellated interface of one frame, in drawing order.
pub struct UiFrame {
    /// Place names: under the points
    pub names: Vec<egui::ClippedPrimitive>,
    pub main: Vec<egui::ClippedPrimitive>,
    /// Open window and whatever goes above it: over the blurred screen
    pub over: Vec<egui::ClippedPrimitive>,
    pub textures: egui::TexturesDelta,
    pub screen: egui_wgpu::ScreenDescriptor,
}

pub struct Renderer {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub adapter_name: String,
    pub present_mode_name: String,
    present_modes: Vec<wgpu::PresentMode>,
    pub is_srgb_surface: bool,
    egui_format: wgpu::TextureFormat,

    msaa_texture: wgpu::Texture,
    msaa_view: wgpu::TextureView,
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,

    map_pipeline: wgpu::RenderPipeline,
    map_pipeline_1x: wgpu::RenderPipeline,
    map_uniform_buf: wgpu::Buffer,
    map_bind_group: wgpu::BindGroup,

    poi_pipeline: wgpu::RenderPipeline,
    poi_uniform_buf: wgpu::Buffer,
    poi_bind_group: wgpu::BindGroup,
    poi_instance_buf: wgpu::Buffer,
    poi_instance_capacity: usize,
    pub poi_instance_count: u32,
    atlas_cols: f32,
    atlas_rows: f32,

    overlay_pipeline: wgpu::RenderPipeline,
    county_field_pipeline: wgpu::RenderPipeline,
    border_line_pipeline: wgpu::RenderPipeline,
    border_pipeline: wgpu::RenderPipeline,
    overlay_uniform_buf: wgpu::Buffer,
    overlay_bind_group: wgpu::BindGroup,
    county_meshes: Vec<CountyMesh>,
    border_vertex_buf: wgpu::Buffer,
    border_all: std::ops::Range<u32>,
    /// Cuánto se ven los límites de todos (se apagan cuando hay uno elegido)
    border_all_on: f32,
    chain_lines: Vec<ChainLineMesh>,

    egui_renderer: egui_wgpu::Renderer,
    blur: Blur,

    sea_chunk: GpuChunk,
    pub chunks: Vec<GpuChunk>,
    pub loaded_base: usize,
    pub loaded_bld: usize,
    pub visible_chunks_last: usize,
    pub disable_flicker_fix: bool,
    /// Colores y alcance del minimapa (ventana flotante)
    pub mini: bool,
}

impl Renderer {
    pub fn new(
        window: Arc<Window>,
        atlas: &IconAtlas,
        counties: &CountyData,
        uncapped_present: bool,
    ) -> Result<Self, String> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("Error creando surface wgpu: {e}"))?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .ok_or_else(|| "No se encontró adaptador GPU compatible".to_string())?;

        let adapter_info = adapter.get_info();
        let adapter_name = format!("{} ({:?})", adapter_info.name, adapter_info.backend);

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("leonida_device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .map_err(|e| format!("Error creando device wgpu: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let is_srgb_surface = format.is_srgb();
        let egui_format = format.remove_srgb_suffix();

        let present_mode = if uncapped_present {
            if caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
                wgpu::PresentMode::Immediate
            } else if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
                wgpu::PresentMode::Mailbox
            } else {
                wgpu::PresentMode::AutoNoVsync
            }
        } else if caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
            wgpu::PresentMode::Fifo
        } else {
            caps.present_modes[0]
        };

        let present_mode_name = format!("{present_mode:?}");
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: if egui_format != format {
                vec![egui_format]
            } else {
                vec![]
            },
            // One queued frame: with two, dragging lagged one more screen refresh behind the mouse
            desired_maximum_frame_latency: 1,
        };
        surface.configure(&device, &config);

        let (msaa_texture, msaa_view) = create_msaa_texture(&device, format, width, height);
        let (depth_texture, depth_view) = create_depth_texture(&device, width, height);

        // ---- Map pipeline ----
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

        let map_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("map_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/map.wgsl").into()),
        });

        let map_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("map_pipeline_layout"),
            bind_group_layouts: &[&map_bgl],
            push_constant_ranges: &[],
        });

        let map_vertex_buffers = [
            wgpu::VertexBufferLayout {
                array_stride: 12,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                }],
            },
            wgpu::VertexBufferLayout {
                array_stride: 4,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Sint8x4,
                }],
            },
            wgpu::VertexBufferLayout {
                array_stride: 4,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Unorm8x4,
                }],
            },
            wgpu::VertexBufferLayout {
                array_stride: 4,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Uint8x4,
                }],
            },
        ];

        let map_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("map_pipeline"),
            layout: Some(&map_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &map_shader,
                entry_point: Some("vs_main"),
                buffers: &map_vertex_buffers,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &map_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLES,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let map_pipeline_1x = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("map_pipeline_1x"),
            layout: Some(&map_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &map_shader,
                entry_point: Some("vs_main"),
                buffers: &map_vertex_buffers,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &map_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        // ---- POI instanced pipeline + icon atlas ----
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
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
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

        let poi_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("poi_pipeline_layout"),
            bind_group_layouts: &[&poi_bgl],
            push_constant_ranges: &[],
        });

        let poi_instance_layout = wgpu::VertexBufferLayout {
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
            layout: Some(&poi_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &poi_shader,
                entry_point: Some("vs_main"),
                buffers: &[poi_instance_layout],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &poi_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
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

        // ---- 3D Overlay pipeline (county shade & county borders) ----
        let overlay_uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay_uniforms"),
            size: OVERLAY_ALIGN * MAX_OVERLAY_SLOTS as u64,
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
                    size: std::num::NonZeroU64::new(std::mem::size_of::<OverlayUniforms>() as u64),
                }),
            }],
        });
        let overlay_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/overlay.wgsl").into()),
        });
        let overlay_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("overlay_pipeline_layout"),
                bind_group_layouts: &[&overlay_bgl],
                push_constant_ranges: &[],
            });
        let overlay_vbl = wgpu::VertexBufferLayout {
            array_stride: 12,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            }],
        };
        let overlay_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay_pipeline"),
            layout: Some(&overlay_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_main"),
                buffers: &[overlay_vbl],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Smooth county-field pipeline (bilinear R8 mask + smoothstep contour)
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
        let field_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("county_field_smp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let field_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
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
        let county_field_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("county_field_pipeline"),
                layout: Some(&field_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &overlay_shader,
                    entry_point: Some("vs_field"),
                    buffers: &[field_vbl],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &overlay_shader,
                    entry_point: Some("fs_field"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // Constant screen-width dashed county border pipeline
        let border_line_vbl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<crate::world_data::ScreenLineVert>() as u64,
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
        let border_line_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("border_line_pipeline"),
                layout: Some(&overlay_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &overlay_shader,
                    entry_point: Some("vs_screen_line"),
                    buffers: &[border_line_vbl],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &overlay_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // Límites de condados: igual que la anterior, con el recorrido para el punteado
        let border_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("border_pipeline"),
            layout: Some(&overlay_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_border"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<crate::world_data::BorderVert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2],
                }],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_border"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let border_lines = counties.build_border_lines();
        let border_verts = &border_lines.verts;

        let mut county_meshes = Vec::new();
        for field in counties.build_area_fields() {
            let ext = wgpu::Extent3d {
                width: field.width.max(1),
                height: field.height.max(1),
                depth_or_array_layers: 1,
            };
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("county_field_tex"),
                size: ext,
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
                &field.alpha,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(field.width),
                    rows_per_image: Some(field.height),
                },
                ext,
            );
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let field_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("county_field_bg"),
                layout: &field_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&field_sampler),
                    },
                ],
            });
            let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("county_shade_vb"),
                contents: bytemuck::cast_slice(&field.quad_verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
            county_meshes.push(CountyMesh {
                border: border_lines.one.get(&field.id).cloned().unwrap_or(0..0),
                id: field.id,
                vertex_buf: vbuf,
                vertex_count: 6,
                field_bg,
                _field_tex: tex,
                opacity: 0.0,
            });
        }
        let border_vertex_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("county_borders_vb"),
            contents: if border_verts.is_empty() {
                &[0u8; std::mem::size_of::<crate::world_data::BorderVert>()]
            } else {
                bytemuck::cast_slice(border_verts)
            },
            usage: wgpu::BufferUsages::VERTEX,
        });

        let sea_chunk = build_sea_plane(&device);
        // Render egui into a non-sRGB view of the swapchain so semi-transparent panels
        // and overlays blend in sRGB space (matching CSS/browser compositing instead of washing out to grey).
        let mut egui_renderer = egui_wgpu::Renderer::new(&device, egui_format, None, 1, false);
        // Registered before anything else: kit::BLUR_BACK is User(0) and kit::BLUR_WINDOW, User(1)
        let blur = Blur::new(&device, format, egui_format, width, height);
        egui_renderer.register_native_texture(&device, &blur.back, wgpu::FilterMode::Linear);
        egui_renderer.register_native_texture(&device, &blur.window, wgpu::FilterMode::Linear);

        Ok(Self {
            surface,
            device,
            queue,
            config,
            adapter_name,
            present_mode_name,
            present_modes: caps.present_modes.clone(),
            is_srgb_surface,
            egui_format,
            msaa_texture,
            msaa_view,
            depth_texture,
            depth_view,
            map_pipeline,
            map_pipeline_1x,
            map_uniform_buf,
            map_bind_group,
            poi_pipeline,
            poi_uniform_buf,
            poi_bind_group,
            poi_instance_buf,
            poi_instance_capacity,
            poi_instance_count: 0,
            atlas_cols: atlas.cols as f32,
            atlas_rows: atlas.rows as f32,
            overlay_pipeline,
            county_field_pipeline,
            border_line_pipeline,
            border_pipeline,
            overlay_uniform_buf,
            overlay_bind_group,
            county_meshes,
            border_vertex_buf,
            border_all: border_lines.all,
            border_all_on: 1.0,
            chain_lines: Vec::new(),
            egui_renderer,
            blur,
            sea_chunk,
            chunks: Vec::with_capacity(192),
            loaded_base: 0,
            loaded_bld: 0,
            visible_chunks_last: 0,
            disable_flicker_fix: false,
            mini: false,
        })
    }

    /// Synced with the monitor, or free (Mailbox avoids tearing) so the FPS limit rules.
    pub fn set_vsync(&mut self, vsync: bool) {
        let wanted = if vsync {
            [wgpu::PresentMode::Fifo, wgpu::PresentMode::Fifo]
        } else {
            [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate]
        };
        let mode = wanted
            .into_iter()
            .find(|m| self.present_modes.contains(m))
            .unwrap_or(wgpu::PresentMode::Fifo);
        if mode != self.config.present_mode {
            self.config.present_mode = mode;
            self.present_mode_name = format!("{mode:?}");
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        let (mtex, mview) = create_msaa_texture(&self.device, self.config.format, width, height);
        self.msaa_texture = mtex;
        self.msaa_view = mview;
        let (tex, view) = create_depth_texture(&self.device, width, height);
        self.depth_texture = tex;
        self.depth_view = view;
        self.blur.resize(&self.device, self.config.format, width, height);
        for (id, view) in [
            (crate::ui::kit::BLUR_BACK, &self.blur.back),
            (crate::ui::kit::BLUR_WINDOW, &self.blur.window),
        ] {
            self.egui_renderer.update_egui_texture_from_wgpu_texture(
                &self.device,
                view,
                wgpu::FilterMode::Linear,
                id,
            );
        }
    }

    pub fn upload_chunk(&mut self, chunk: ParsedChunk) {
        let vertex_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("chunk_vb"),
                contents: &chunk.vertex_bytes,
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("chunk_ib"),
                contents: &chunk.index_bytes,
                usage: wgpu::BufferUsages::INDEX,
            });
        match chunk.kind {
            ChunkKind::Base => self.loaded_base += 1,
            ChunkKind::Bld => self.loaded_bld += 1,
        }
        self.chunks.push(GpuChunk {
            kind: chunk.kind,
            min: chunk.min,
            max: chunk.max,
            vertex_count: chunk.vertex_count as u64,
            index_count: chunk.index_count,
            vertex_buf,
            index_buf,
        });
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

    pub fn update_chain_lines(&mut self, lines: &[([f32; 3], Vec<crate::world_data::ScreenLineVert>)]) {
        self.chain_lines.clear();
        for (color, verts) in lines {
            if verts.is_empty() {
                continue;
            }
            let vertex_buf = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("chain_line_vb"),
                    contents: bytemuck::cast_slice(verts),
                    usage: wgpu::BufferUsages::VERTEX,
                });
            self.chain_lines.push(ChainLineMesh {
                vertex_buf,
                vertex_count: verts.len() as u32,
                color: *color,
            });
        }
    }

    fn ocean_color_srgb(day: f32, dusk: f32) -> [f32; 3] {
        let night = Vec3::new(0.220, 0.196, 0.439);
        let day_c = Vec3::new(0.180, 0.533, 0.722);
        let dusk_c = Vec3::new(0.322, 0.231, 0.478);
        let c = night.lerp(day_c, day).lerp(dusk_c, dusk * 0.45);
        [c.x, c.y, c.z]
    }

    fn mini_sky(day: f32) -> [f32; 3] {
        let c = Vec3::new(0.105, 0.095, 0.205).lerp(Vec3::new(0.520, 0.545, 0.560), day);
        [c.x, c.y, c.z]
    }

    fn fog_color_srgb(day: f32, dusk: f32) -> [f32; 3] {
        let night = Vec3::new(0.212, 0.188, 0.424);
        let day_c = Vec3::new(0.180, 0.533, 0.722);
        let dusk_c = Vec3::new(0.322, 0.231, 0.478);
        let c = night.lerp(day_c, day).lerp(dusk_c, dusk * 0.45);
        [c.x, c.y, c.z]
    }

    /// Smoothly updates county highlight opacities (time-based, returns true while animating).
    pub fn update_county_shade(
        &mut self,
        dt: f32,
        cam_dist: f32,
        selected_county: Option<&str>,
        hovered_county: Option<&str>,
        show_borders: bool,
    ) -> bool {
        // Bajo el mouse se marca solo con el mapa alejado: de cerca taparía lo que se está mirando
        let zoom_fade = if selected_county.is_some() {
            ((cam_dist - 700.0) / 1800.0).clamp(0.0, 1.0)
        } else {
            ((cam_dist - 3000.0) / 2000.0).clamp(0.0, 1.0)
        };
        let selected_county = selected_county.or(hovered_county);
        let alpha = 1.0 - 0.84_f32.powf(dt.clamp(0.0, 0.1) * 60.0);
        let mut animating = false;
        let mut go = |v: &mut f32, target: f32| {
            if *v != target {
                *v += (target - *v) * alpha;
                if (*v - target).abs() < 0.004 {
                    *v = target;
                }
                animating = true;
            }
        };
        for cm in &mut self.county_meshes {
            let on = show_borders && selected_county == Some(cm.id.as_str());
            go(&mut cm.opacity, if on { zoom_fade } else { 0.0 });
        }
        go(&mut self.border_all_on, if selected_county.is_some() { 1.0 - zoom_fade } else { 1.0 });
        animating
    }

    fn write_uniforms(
        &self,
        camera: &Camera,
        day: f32,
        dusk: f32,
        layers: LayerVisibility,
        dpi_scale: f32,
    ) {
        let fog = if self.mini { Self::mini_sky(day) } else { Self::fog_color_srgb(day, dusk) };
        // El minimapa se funde con el fondo a lo lejos
        let (near, far) = if self.mini { (camera.distance * 3.0, camera.distance * 10.0) } else { (16000.0, 44000.0) };
        let view = camera.view_matrix();
        let proj = camera.proj_matrix();
        let vp = proj * view;

        let map_u = MapUniforms {
            view: view.to_cols_array_2d(),
            proj: proj.to_cols_array_2d(),
            fog_color: [fog[0], fog[1], fog[2], near],
            params: [camera.distance, day, dusk, far],
            flags: [
                if layers.buildings { 1.0 } else { 0.0 },
                if layers.roads { 1.0 } else { 0.0 },
                if self.is_srgb_surface { 1.0 } else { 0.0 },
                if self.disable_flicker_fix { 1.0 } else { 0.0 },
            ],
            style: [if self.mini { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
        };
        self.queue
            .write_buffer(&self.map_uniform_buf, 0, bytemuck::bytes_of(&map_u));

        let poi_u = PoiUniforms {
            view_proj: vp.to_cols_array_2d(),
            viewport: [
                self.config.width as f32,
                self.config.height as f32,
                self.atlas_cols,
                self.atlas_rows,
            ],
            flags: [
                if self.is_srgb_surface { 1.0 } else { 0.0 },
                camera.distance,
                dpi_scale.max(1.0),
                if self.mini { camera.distance * 4.0 } else { 0.0 },
            ],
            sizes: {
                let [a, b, c] = crate::pois::icon_sizes(camera.distance, self.poi_instance_count);
                [a, b, c, 0.0]
            },
        };
        self.queue
            .write_buffer(&self.poi_uniform_buf, 0, bytemuck::bytes_of(&poi_u));
    }

    pub fn draw_scene_into_view(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        camera: &Camera,
        day: f32,
        dusk: f32,
        layers: LayerVisibility,
        dpi_scale: f32,
    ) {
        self.write_uniforms(camera, day, dusk, layers, dpi_scale);
        let vp = camera.view_proj_matrix();
        let frustum = Frustum::from_view_proj(vp);

        let ocean_srgb = if self.mini { Self::mini_sky(day) } else { Self::ocean_color_srgb(day, dusk) };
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

        // Pass 1: 3D Map (MSAA 4x resolved into color_view)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("map_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.msaa_view,
                    resolve_target: Some(color_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            pass.set_pipeline(&self.map_pipeline);
            pass.set_bind_group(0, &self.map_bind_group, &[]);
            draw_gpu_chunk(&mut pass, &self.sea_chunk);

            let mut visible = 0usize;
            for chunk in &self.chunks {
                if chunk.kind != ChunkKind::Base {
                    continue;
                }
                if frustum.intersects_aabb(chunk.min, chunk.max) {
                    draw_gpu_chunk(&mut pass, chunk);
                    visible += 1;
                }
            }
            if layers.buildings {
                for chunk in &self.chunks {
                    if chunk.kind != ChunkKind::Bld {
                        continue;
                    }
                    if frustum.intersects_aabb(chunk.min, chunk.max) {
                        draw_gpu_chunk(&mut pass, chunk);
                        visible += 1;
                    }
                }
            }
            self.visible_chunks_last = visible;
        }

        // Pass 2: County shaded areas + county borders + dashed mystery/portal chain lines
        let has_shade = layers.borders && self.county_meshes.iter().any(|c| c.opacity > 0.003);
        let draw_borders = layers.borders && !self.border_all.is_empty();
        let has_chains = !self.chain_lines.is_empty() && !self.mini;
        if has_shade || draw_borders || has_chains {
            let vp_arr = vp.to_cols_array_2d();
            let srgb_f = if self.is_srgb_surface { 1.0 } else { 0.0 };
            let mut slot = 0usize;
            let mut shade_draws: Vec<(usize, u32)> = Vec::new();

            // Afuera del condado elegido: azul profundo de día, casi negro de noche
            let (dn, dd) = ([0.027, 0.020, 0.082, 0.56_f32], [0.031, 0.129, 0.212, 0.46_f32]);
            let shade: [f32; 4] = std::array::from_fn(|i| dn[i] + (dd[i] - dn[i]) * day);
            if has_shade {
                for (i, cm) in self.county_meshes.iter().enumerate() {
                    if cm.opacity > 0.003 && slot < MAX_OVERLAY_SLOTS {
                        let u = OverlayUniforms {
                            view_proj: vp_arr,
                            color: [shade[0], shade[1], shade[2], shade[3] * cm.opacity],
                            flags: [srgb_f, 0.0, 0.0, 0.0],
                            extra: [0.0; 4],
                        };
                        self.queue.write_buffer(
                            &self.overlay_uniform_buf,
                            slot as u64 * OVERLAY_ALIGN,
                            bytemuck::bytes_of(&u),
                        );
                        shade_draws.push((i, (slot as u64 * OVERLAY_ALIGN) as u32));
                        slot += 1;
                    }
                }
            }

            // Primero los de todos y después el del elegido, cada uno con su opacidad
            let mut border_draws: Vec<(std::ops::Range<u32>, u32)> = Vec::new();
            if draw_borders {
                let base = if day >= 0.5 { 0.80 } else { 0.66 };
                let px = dpi_scale.max(1.0);
                // Raya y hueco: entre 11 y 22 px. Salta de a doble para que no corran al hacer zoom.
                let mpp = 2.0 * camera.distance * (crate::camera::FOV_Y_DEG.to_radians() * 0.5).tan()
                    / self.config.height.max(1) as f32;
                let period = (mpp * 11.0 * px).max(0.5).log2().ceil().exp2();
                let mut lines = vec![(self.border_all.clone(), base * self.border_all_on, 1.0)];
                lines.extend(self.county_meshes.iter().map(|c| (c.border.clone(), 0.96 * c.opacity, 1.2)));
                for (range, a, half) in lines {
                    if a < 0.003 || range.is_empty() || slot >= MAX_OVERLAY_SLOTS {
                        continue;
                    }
                    let u = OverlayUniforms {
                        view_proj: vp_arr,
                        color: [1.0, 1.0, 1.0, a],
                        flags: [srgb_f, self.config.width.max(1) as f32, self.config.height.max(1) as f32, half * px],
                        extra: [period, 0.0, 0.0, 0.0],
                    };
                    let off = slot as u64 * OVERLAY_ALIGN;
                    self.queue.write_buffer(&self.overlay_uniform_buf, off, bytemuck::bytes_of(&u));
                    border_draws.push((range, off as u32));
                    slot += 1;
                }
            }

            let mut chain_draws: Vec<(usize, u32)> = Vec::new();
            for (ci, cl) in self.chain_lines.iter().enumerate() {
                // Soft neon outer halo pass
                if slot < MAX_OVERLAY_SLOTS {
                    let u_glow = OverlayUniforms {
                        view_proj: vp_arr,
                        color: [cl.color[0], cl.color[1], cl.color[2], 0.30],
                        flags: [srgb_f, self.config.width as f32, self.config.height as f32, 3.4],
                        extra: [0.0; 4],
                    };
                    self.queue.write_buffer(
                        &self.overlay_uniform_buf,
                        slot as u64 * OVERLAY_ALIGN,
                        bytemuck::bytes_of(&u_glow),
                    );
                    chain_draws.push((ci, (slot as u64 * OVERLAY_ALIGN) as u32));
                    slot += 1;
                }
                // Crisp bright core pass
                if slot < MAX_OVERLAY_SLOTS {
                    let u_core = OverlayUniforms {
                        view_proj: vp_arr,
                        color: [cl.color[0], cl.color[1], cl.color[2], 0.96],
                        flags: [srgb_f, self.config.width as f32, self.config.height as f32, 1.45],
                        extra: [0.0; 4],
                    };
                    self.queue.write_buffer(
                        &self.overlay_uniform_buf,
                        slot as u64 * OVERLAY_ALIGN,
                        bytemuck::bytes_of(&u_core),
                    );
                    chain_draws.push((ci, (slot as u64 * OVERLAY_ALIGN) as u32));
                    slot += 1;
                }
            }

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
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
            if !shade_draws.is_empty() {
                pass.set_pipeline(&self.county_field_pipeline);
                for (mesh_idx, dyn_off) in shade_draws {
                    let cm = &self.county_meshes[mesh_idx];
                    pass.set_bind_group(0, &self.overlay_bind_group, &[dyn_off]);
                    pass.set_bind_group(1, &cm.field_bg, &[]);
                    pass.set_vertex_buffer(0, cm.vertex_buf.slice(..));
                    pass.draw(0..cm.vertex_count, 0..1);
                }
            }
            if !border_draws.is_empty() {
                pass.set_pipeline(&self.border_pipeline);
                pass.set_vertex_buffer(0, self.border_vertex_buf.slice(..));
                for (range, dyn_off) in border_draws {
                    pass.set_bind_group(0, &self.overlay_bind_group, &[dyn_off]);
                    pass.draw(range, 0..1);
                }
            }
            if !chain_draws.is_empty() {
                pass.set_pipeline(&self.border_line_pipeline);
                for (ci, dyn_off) in chain_draws {
                    let cl = &self.chain_lines[ci];
                    pass.set_bind_group(0, &self.overlay_bind_group, &[dyn_off]);
                    pass.set_vertex_buffer(0, cl.vertex_buf.slice(..));
                    pass.draw(0..cl.vertex_count, 0..1);
                }
            }
        }

    }

    /// Points of interest, on top of the map and of the place names.
    fn draw_pois_into_view(&self, encoder: &mut wgpu::CommandEncoder, color_view: &wgpu::TextureView) {
        if self.poi_instance_count > 0 {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("poi_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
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
    }

    /// Draws the whole frame into `target`: map, place names, points, interface and, if a window
    /// is open, that window over a blurred copy of everything else.
    #[allow(clippy::too_many_arguments)]
    fn compose(
        &mut self,
        target: &wgpu::Texture,
        camera: &Camera,
        day: f32,
        dusk: f32,
        layers: LayerVisibility,
        dpi_scale: f32,
        ui: Option<&UiFrame>,
        textures: bool,
    ) {
        let over = ui.is_some_and(|u| !u.over.is_empty());
        let full = self.blur.full.clone();
        let base = if over { &full } else { target };
        let view = base.create_view(&wgpu::TextureViewDescriptor::default());
        let raw_format = self.egui_format;
        let raw = |t: &wgpu::Texture| {
            t.create_view(&wgpu::TextureViewDescriptor {
                format: Some(raw_format),
                ..Default::default()
            })
        };
        let new_encoder = |d: &wgpu::Device| {
            d.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") })
        };

        if let (Some(ui), true) = (ui, textures) {
            for (id, delta) in &ui.textures.set {
                self.egui_renderer.update_texture(&self.device, &self.queue, *id, delta);
            }
        }

        let mut encoder = new_encoder(&self.device);
        self.draw_scene_into_view(&mut encoder, &view, camera, day, dusk, layers, dpi_scale);
        if let Some(ui) = ui {
            // Each batch is submitted on its own because they share egui's vertex buffer
            if !ui.names.is_empty() {
                self.draw_ui(&mut encoder, &raw(base), &ui.names, &ui.screen);
                self.queue.submit([encoder.finish()]);
                encoder = new_encoder(&self.device);
            }
            self.draw_pois_into_view(&mut encoder, &view);
            self.draw_ui(&mut encoder, &raw(base), &ui.main, &ui.screen);
            if over {
                self.blur.run(&mut encoder);
                self.queue.submit([encoder.finish()]);
                encoder = new_encoder(&self.device);
                self.draw_ui(&mut encoder, &raw(target), &ui.over, &ui.screen);
            }
        } else {
            self.draw_pois_into_view(&mut encoder, &view);
        }
        self.queue.submit([encoder.finish()]);

        if let (Some(ui), true) = (ui, textures) {
            for id in &ui.textures.free {
                self.egui_renderer.free_texture(id);
            }
        }
    }

    fn draw_ui(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        tris: &[egui::ClippedPrimitive],
        screen: &egui_wgpu::ScreenDescriptor,
    ) {
        let extra = self.egui_renderer.update_buffers(&self.device, &self.queue, encoder, tris, screen);
        if !extra.is_empty() {
            self.queue.submit(extra);
        }
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        self.egui_renderer.render(&mut pass.forget_lifetime(), tris, screen);
    }

    pub fn render(
        &mut self,
        camera: &Camera,
        day: f32,
        dusk: f32,
        layers: LayerVisibility,
        dpi_scale: f32,
        ui: Option<&UiFrame>,
    ) -> Result<(), wgpu::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        self.compose(&output.texture, camera, day, dusk, layers, dpi_scale, ui, true);
        output.present();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn capture_png(
        &mut self,
        path: &Path,
        camera: &Camera,
        day: f32,
        dusk: f32,
        layers: LayerVisibility,
        dpi_scale: f32,
        ui: Option<&UiFrame>,
    ) -> Result<(), String> {
        let view_fmts = [self.egui_format];
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture_tex"),
            size: wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: if self.egui_format != self.config.format { &view_fmts } else { &[] },
        });
        self.compose(&tex, camera, day, dusk, layers, dpi_scale, ui, false);
        let encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("capture") });
        self.readback_texture_to_png(&tex, encoder, path)
    }

    /// Offscreen map-only render (no UI / no POIs) at arbitrary `(width, height)`, returning RGBA8.
    /// Used by `--parpadeo` to measure surface z-fighting across hundreds of viewpoints quickly.
    pub fn render_map_offscreen_rgba(
        &mut self,
        width: u32,
        height: u32,
        camera: &Camera,
        day: f32,
        dusk: f32,
        layers: LayerVisibility,
        use_msaa: bool,
    ) -> Result<Vec<u8>, String> {
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen_color"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let msaa_pair = if use_msaa {
            Some(create_msaa_texture(&self.device, self.config.format, width, height))
        } else {
            None
        };
        let depth_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen_depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: if use_msaa { MSAA_SAMPLES } else { 1 },
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_v = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        self.write_uniforms(camera, day, dusk, layers, 1.0);
        let vp = camera.view_proj_matrix();
        let frustum = Frustum::from_view_proj(vp);

        let ocean_srgb = if self.mini { Self::mini_sky(day) } else { Self::ocean_color_srgb(day, dusk) };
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

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("flicker_encoder"),
            });
        {
            let (color_view, resolve_target, store_op) = if let Some((_, ref mv)) = msaa_pair {
                (mv, Some(&view), wgpu::StoreOp::Discard)
            } else {
                (&view, None, wgpu::StoreOp::Store)
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("flicker_map_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: store_op,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_v,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(if use_msaa {
                &self.map_pipeline
            } else {
                &self.map_pipeline_1x
            });
            pass.set_bind_group(0, &self.map_bind_group, &[]);
            draw_gpu_chunk(&mut pass, &self.sea_chunk);
            for chunk in &self.chunks {
                if chunk.kind != ChunkKind::Base {
                    continue;
                }
                if frustum.intersects_aabb(chunk.min, chunk.max) {
                    draw_gpu_chunk(&mut pass, chunk);
                }
            }
            if layers.buildings {
                for chunk in &self.chunks {
                    if chunk.kind != ChunkKind::Bld {
                        continue;
                    }
                    if frustum.intersects_aabb(chunk.min, chunk.max) {
                        draw_gpu_chunk(&mut pass, chunk);
                    }
                }
            }
        }

        let unpadded_bpr = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bpr = unpadded_bpr.div_ceil(align) * align;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("flicker_readback"),
            size: (padded_bpr * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(std::iter::once(encoder.finish()));

        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| format!("Channel error: {e}"))?
            .map_err(|e| format!("Buffer map error: {e:?}"))?;

        let data = slice.get_mapped_range();
        let is_bgra = matches!(
            self.config.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height as usize {
            let start = row * padded_bpr as usize;
            let row_slice = &data[start..start + unpadded_bpr as usize];
            if is_bgra {
                for px in row_slice.chunks_exact(4) {
                    rgba.push(px[2]);
                    rgba.push(px[1]);
                    rgba.push(px[0]);
                    rgba.push(255);
                }
            } else {
                for px in row_slice.chunks_exact(4) {
                    rgba.push(px[0]);
                    rgba.push(px[1]);
                    rgba.push(px[2]);
                    rgba.push(255);
                }
            }
        }
        drop(data);
        readback.unmap();
        Ok(rgba)
    }

    pub fn readback_texture_to_png(
        &self,
        tex: &wgpu::Texture,
        mut encoder: wgpu::CommandEncoder,
        path: &Path,
    ) -> Result<(), String> {
        let width = self.config.width;
        let height = self.config.height;
        let unpadded_bpr = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bpr = unpadded_bpr.div_ceil(align) * align;

        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture_readback"),
            size: (padded_bpr * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        self.queue.submit(std::iter::once(encoder.finish()));

        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| format!("Channel error: {e}"))?
            .map_err(|e| format!("Buffer map error: {e:?}"))?;

        let data = slice.get_mapped_range();
        let is_bgra = matches!(
            self.config.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );

        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height as usize {
            let start = row * padded_bpr as usize;
            let row_slice = &data[start..start + unpadded_bpr as usize];
            if is_bgra {
                for px in row_slice.chunks_exact(4) {
                    rgba.push(px[2]);
                    rgba.push(px[1]);
                    rgba.push(px[0]);
                    rgba.push(255);
                }
            } else {
                for px in row_slice.chunks_exact(4) {
                    rgba.push(px[0]);
                    rgba.push(px[1]);
                    rgba.push(px[2]);
                    rgba.push(255);
                }
            }
        }
        drop(data);
        readback.unmap();

        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        image::save_buffer(path, &rgba, width, height, image::ColorType::Rgba8)
            .map_err(|e| format!("Error guardando {}: {e}", path.display()))?;
        Ok(())
    }
}

fn draw_gpu_chunk<'a>(pass: &mut wgpu::RenderPass<'a>, chunk: &'a GpuChunk) {
    let v = chunk.vertex_count;
    let nrm_off = v * 12;
    let c0_off = v * 16;
    let c1_off = v * 20;
    let end_off = v * 24;

    pass.set_vertex_buffer(0, chunk.vertex_buf.slice(0..nrm_off));
    pass.set_vertex_buffer(1, chunk.vertex_buf.slice(nrm_off..c0_off));
    pass.set_vertex_buffer(2, chunk.vertex_buf.slice(c0_off..c1_off));
    pass.set_vertex_buffer(3, chunk.vertex_buf.slice(c1_off..end_off));
    pass.set_index_buffer(chunk.index_buf.slice(..), wgpu::IndexFormat::Uint32);
    pass.draw_indexed(0..chunk.index_count, 0, 0..1);
}

fn build_sea_plane(device: &wgpu::Device) -> GpuChunk {
    let half = 80000.0_f32;
    let y = -45.0_f32;
    let positions: [[f32; 3]; 4] = [
        [-half, y, -half],
        [half, y, -half],
        [half, y, half],
        [-half, y, half],
    ];
    let nrm_layers: [[i8; 4]; 4] = [[0, 127, 0, 0]; 4];
    let c0s: [[u8; 4]; 4] = [[255, 255, 255, 255]; 4];
    let c1s: [[u8; 4]; 4] = [[90, 0, 0, 0]; 4];
    let indices: [u32; 6] = [0, 2, 1, 0, 3, 2];

    let mut vbytes = Vec::with_capacity(4 * 24);
    vbytes.extend_from_slice(bytemuck::cast_slice(&positions));
    vbytes.extend_from_slice(bytemuck::cast_slice(&nrm_layers));
    vbytes.extend_from_slice(bytemuck::cast_slice(&c0s));
    vbytes.extend_from_slice(bytemuck::cast_slice(&c1s));

    let vertex_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("sea_vb"),
        contents: &vbytes,
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("sea_ib"),
        contents: bytemuck::cast_slice(&indices),
        usage: wgpu::BufferUsages::INDEX,
    });

    GpuChunk {
        kind: ChunkKind::Base,
        min: Vec3::new(-half, y - 1.0, -half),
        max: Vec3::new(half, y + 1.0, half),
        vertex_count: 4,
        index_count: 6,
        vertex_buf,
        index_buf,
    }
}

fn create_msaa_texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("msaa_tex"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: MSAA_SAMPLES,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

fn create_depth_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth_tex"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: MSAA_SAMPLES,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

fn srgb_to_linear_f64(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
