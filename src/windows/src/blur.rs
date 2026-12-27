//! Blurred copies of the screen for the backdrop of the windows (CSS `backdrop-filter`).
//! `back` = blur(3px) at half size; `window` = blur(40px) saturate(1.5) at 1/8 size.

use wgpu::util::DeviceExt;

pub struct Blur {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    pub full: wgpu::Texture,
    pub back: wgpu::TextureView,
    pub window: wgpu::TextureView,
    passes: Vec<(wgpu::BindGroup, wgpu::TextureView)>,
}

impl Blur {
    pub fn new(
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        format: wgpu::TextureFormat,
        w: u32,
        h: u32,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("blur.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blur"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(
                    2,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blur"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blur"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (full, back, window, passes) =
            Self::build(device, &layout, &sampler, surface_format, format, w, h);
        Self { pipeline, layout, sampler, format, full, back, window, passes }
    }

    pub fn resize(&mut self, device: &wgpu::Device, surface_format: wgpu::TextureFormat, w: u32, h: u32) {
        let (full, back, window, passes) =
            Self::build(device, &self.layout, &self.sampler, surface_format, self.format, w, h);
        self.full = full;
        self.back = back;
        self.window = window;
        self.passes = passes;
    }

    #[allow(clippy::type_complexity)]
    fn build(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        surface_format: wgpu::TextureFormat,
        format: wgpu::TextureFormat,
        w: u32,
        h: u32,
    ) -> (
        wgpu::Texture,
        wgpu::TextureView,
        wgpu::TextureView,
        Vec<(wgpu::BindGroup, wgpu::TextureView)>,
    ) {
        let tex = |label, div: u32, f: wgpu::TextureFormat| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w.div_ceil(div).max(1),
                    height: h.div_ceil(div).max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: f,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[format, format.add_srgb_suffix()],
            })
        };
        let raw = |t: &wgpu::Texture| {
            t.create_view(&wgpu::TextureViewDescriptor { format: Some(format), ..Default::default() })
        };
        let full = tex("blur_full", 1, surface_format);
        let (a, b) = (tex("blur_a", 2, format), tex("blur_b", 2, format));
        let (c, d) = (tex("blur_c", 8, format), tex("blur_d", 8, format));
        let pass = |src: &wgpu::Texture, dst: &wgpu::Texture, dir: [f32; 2], sigma: f32, sat: f32| {
            let ub = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("blur_params"),
                contents: bytemuck::cast_slice(&[dir[0], dir[1], sigma, sat]),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("blur"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&raw(src)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry { binding: 2, resource: ub.as_entire_binding() },
                ],
            });
            (bg, raw(dst))
        };
        let passes = vec![
            pass(&full, &a, [0.5, 0.5], 0.0, 1.0),
            pass(&a, &b, [1.0, 0.0], 1.5, 1.0),
            pass(&b, &a, [0.0, 1.0], 1.5, 1.0),
            pass(&a, &c, [1.0, 1.0], 0.0, 1.0),
            pass(&c, &d, [1.0, 0.0], 5.0, 1.0),
            pass(&d, &c, [0.0, 1.0], 5.0, 1.5),
        ];
        // egui espera texturas sRGB: con la vista cruda convertiría dos veces y el fondo saldría lavado
        let shown = |t: &wgpu::Texture| {
            t.create_view(&wgpu::TextureViewDescriptor { format: Some(format.add_srgb_suffix()), ..Default::default() })
        };
        (full, shown(&a), shown(&c), passes)
    }

    pub fn run(&self, encoder: &mut wgpu::CommandEncoder) {
        for (bg, view) in &self.passes {
            let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blur"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            p.set_pipeline(&self.pipeline);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        }
    }
}
