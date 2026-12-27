struct P { dir: vec2<f32>, sigma: f32, sat: f32 };
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var s: sampler;
@group(0) @binding(2) var<uniform> p: P;

struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let q = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: V;
    o.pos = vec4<f32>(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0, 0.0, 1.0);
    o.uv = q;
    return o;
}

@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(t));
    var c = vec3<f32>(0.0);
    if (p.sigma <= 0.0) {
        // Downsample: 4 bilinear taps spread over the destination pixel (`dir` = offset in texels)
        for (var i = 0; i < 4; i++) {
            let o = vec2<f32>(f32(i & 1) * 2.0 - 1.0, f32(i >> 1) * 2.0 - 1.0) * p.dir * px;
            c += textureSampleLevel(t, s, v.uv + o, 0.0).rgb * 0.25;
        }
        return vec4<f32>(c, 1.0);
    }
    var w = 0.0;
    let r = i32(ceil(p.sigma * 2.6));
    for (var i = -r; i <= r; i++) {
        let k = exp(-0.5 * f32(i * i) / (p.sigma * p.sigma));
        c += textureSampleLevel(t, s, v.uv + p.dir * px * f32(i), 0.0).rgb * k;
        w += k;
    }
    c = c / w;
    let l = dot(c, vec3<f32>(0.213, 0.715, 0.072));
    return vec4<f32>(clamp(mix(vec3<f32>(l), c, p.sat), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
