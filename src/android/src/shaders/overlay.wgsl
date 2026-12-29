struct OverlayUniforms {
    view_proj: mat4x4<f32>,
    color: vec4<f32>,  // sRGB rgb + alpha
    flags: vec4<f32>,  // x = is_srgb_surface, y = viewport_w, z = viewport_h, w = line_half_width_px
    extra: vec4<f32>,  // x = largo de cada raya con su hueco, en metros
};

@group(0) @binding(0)
var<uniform> u: OverlayUniforms;

@group(1) @binding(0)
var field_tex: texture_2d<f32>;
@group(1) @binding(1)
var field_smp: sampler;

fn srgb_to_linear_ch(c: f32) -> f32 {
    let cl = clamp(c, 0.0, 1.0);
    if (cl <= 0.04045) {
        return cl / 12.92;
    }
    return pow((cl + 0.055) / 1.055, 2.4);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_to_linear_ch(c.x),
        srgb_to_linear_ch(c.y),
        srgb_to_linear_ch(c.z),
    );
}

// ---- 1) Standard 3D flat overlay (chain dashed lines) ----
@vertex
fn vs_main(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return u.view_proj * vec4<f32>(position, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    var rgb = u.color.rgb;
    if (u.flags.x > 0.5) {
        rgb = srgb_to_linear(rgb);
    }
    return vec4<f32>(rgb, u.color.a);
}

// ---- 2) Todo lo que queda afuera del condado elegido, oscurecido ----
struct FieldOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_field(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>) -> FieldOut {
    var out: FieldOut;
    out.clip_pos = u.view_proj * vec4<f32>(position, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_field(in: FieldOut) -> @location(0) vec4<f32> {
    let raw = textureSample(field_tex, field_smp, in.uv).r;
    // Crisp, staircase-free anti-aliased edge around the 0.5 iso-contour
    let soft = max(fwidth(raw), 0.02);
    let mask = 1.0 - smoothstep(0.5 - soft, 0.5 + soft, raw);
    if (mask < 0.004) {
        discard;
    }
    var rgb = u.color.rgb;
    if (u.flags.x > 0.5) {
        rgb = srgb_to_linear(rgb);
    }
    return vec4<f32>(rgb, u.color.a * mask);
}

// ---- 3) Constant screen-width dashed border lines ----
@vertex
fn vs_screen_line(
    @location(0) p0: vec3<f32>,
    @location(1) p1: vec3<f32>,
    @location(2) side_t: vec2<f32>,
) -> @builtin(position) vec4<f32> {
    let c0 = u.view_proj * vec4<f32>(p0, 1.0);
    let c1 = u.view_proj * vec4<f32>(p1, 1.0);
    let vp = max(u.flags.yz, vec2<f32>(1.0, 1.0));
    let w0 = max(c0.w, 0.001);
    let w1 = max(c1.w, 0.001);
    let s0 = (c0.xy / w0) * vp * 0.5;
    let s1 = (c1.xy / w1) * vp * 0.5;
    let d = s1 - s0;
    let len = max(length(d), 0.001);
    let perp_px = vec2<f32>(-d.y, d.x) / len;
    let half_w = max(u.flags.w, 0.8);
    let base = mix(c0, c1, side_t.y);
    let offset_ndc = (perp_px * side_t.x * half_w) * (2.0 / vp);
    return vec4<f32>(base.xy + offset_ndc * base.w, base.z, base.w);
}

// ---- 4) Límites de condados: rayas parejas en pantalla, con los bordes suavizados ----
struct BorderOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) side: f32,  // px desde el centro de la línea
    @location(1) s: f32,     // metros recorridos
};

@vertex
fn vs_border(
    @location(0) p0: vec3<f32>,
    @location(1) p1: vec3<f32>,
    @location(2) side_t: vec2<f32>,
    @location(3) s: vec2<f32>,
) -> BorderOut {
    let c0 = u.view_proj * vec4<f32>(p0, 1.0);
    let c1 = u.view_proj * vec4<f32>(p1, 1.0);
    let vp = max(u.flags.yz, vec2<f32>(1.0, 1.0));
    let d = (c1.xy / max(c1.w, 0.001) - c0.xy / max(c0.w, 0.001)) * vp * 0.5;
    let perp = vec2<f32>(-d.y, d.x) / max(length(d), 0.001);
    let half_w = u.flags.w + 1.0;
    let base = mix(c0, c1, side_t.y);
    var out: BorderOut;
    out.clip_pos = vec4<f32>(base.xy + perp * side_t.x * half_w * (2.0 / vp) * base.w, base.z, base.w);
    out.side = side_t.x * half_w;
    out.s = mix(s.x, s.y, side_t.y);
    return out;
}

@fragment
fn fs_border(in: BorderOut) -> @location(0) vec4<f32> {
    let period = max(u.extra.x, 0.001);
    let t = in.s / period;
    let soft = max(fwidth(t), 0.0001);
    // Distancia a la raya (62 % del período), centrada en 0.31
    let far = abs(fract(t) - 0.31) - 0.31;
    let dash = 1.0 - smoothstep(-soft * 0.5, soft * 0.5, far);
    let edge = clamp(u.flags.w + 0.5 - abs(in.side), 0.0, 1.0);
    var rgb = u.color.rgb;
    if (u.flags.x > 0.5) {
        rgb = srgb_to_linear(rgb);
    }
    return vec4<f32>(rgb, u.color.a * dash * edge);
}
