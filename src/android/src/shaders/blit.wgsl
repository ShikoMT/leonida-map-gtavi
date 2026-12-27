struct BlitUniforms {
    uv_scale: vec4<f32>, // xy = cur_w / max_w, cur_h / max_h; z = is_srgb_out (0 if offscreen already linear/srgb matched)
};

@group(0) @binding(0)
var<uniform> u: BlitUniforms;

@group(0) @binding(1)
var src_tex: texture_2d<f32>;

@group(0) @binding(2)
var src_sampler: sampler;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var out: VsOut;
    let x = select(-1.0, 3.0, vid == 1u);
    let y = select(-1.0, 3.0, vid == 2u);
    out.clip_pos = vec4<f32>(x, y, 0.0, 1.0);
    // Clip (-1, 1) is top-left -> UV (0, 0); Clip (1, -1) is bottom-right -> UV (1, 1)
    let raw_u = (x + 1.0) * 0.5;
    let raw_v = (1.0 - y) * 0.5;
    out.uv = vec2<f32>(raw_u * u.uv_scale.x, raw_v * u.uv_scale.y);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let clamped = clamp(in.uv, vec2<f32>(0.0), u.uv_scale.xy);
    return textureSample(src_tex, src_sampler, clamped);
}
