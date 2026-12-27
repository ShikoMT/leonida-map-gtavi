struct PoiUniforms {
    view_proj: mat4x4<f32>,
    viewport: vec4<f32>,   // x = width, y = height, z = atlas_cols, w = atlas_rows
    flags: vec4<f32>,      // x = is_srgb_surface, y = cam_dist, z = dpi_scale, w = unused
    sizes: vec4<f32>,      // icon size: common, dense category, portal step
};

@group(0) @binding(0)
var<uniform> u: PoiUniforms;

@group(0) @binding(1)
var atlas_tex: texture_2d<f32>;

@group(0) @binding(2)
var atlas_sampler: sampler;

struct InstIn {
    @location(0) world_pos: vec3<f32>,
    @location(1) atlas_slot: f32,
    // rgb = sRGB fill color from GTA_PIN_FILL / SUBFILTER_PIN_FILL / VEH_METHOD_INFO
    // a = bit-packed integer flags:
    //   bit 0 (1):    selected
    //   bit 1 (2):    is_silhouette (already baked into atlas for containers; used by loose icons)
    //   bits 2..3:    shape (0=sq, 1=ro, 2=oc, 3=li)
    //   bit 4 (16):   found (0.62 alpha + top-right green checkmark badge)
    //   bit 5 (32):   is_dense (cajas_fuertes, lugares, bares_comida, atms)
    //   bit 6 (64):   is_portal_step (Portal or open mystery step)
    //   bit 7 (128):  hovered
    @location(2) color_flags: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_uv: vec2<f32>, // 0..1 across quad (includes small margin for checkmark)
    @location(1) color: vec3<f32>,
    @location(2) atlas_slot: f32,
    @location(3) selected: f32,
    @location(4) hovered: f32,
    @location(5) shape: f32,
    @location(6) found: f32,
    @location(7) is_portal_step: f32,
    @location(8) is_dot_only: f32,
};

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

fn sample_atlas(slot: f32, uv: vec2<f32>) -> vec4<f32> {
    let cols = u.viewport.z;
    let rows = u.viewport.w;
    let s = floor(slot + 0.5);
    let col_i = s % cols;
    let row_i = floor(s / cols);
    let pad = 0.01;
    let au = (col_i + mix(pad, 1.0 - pad, uv.x)) / cols;
    let av = (row_i + mix(pad, 1.0 - pad, uv.y)) / rows;
    return textureSampleLevel(atlas_tex, atlas_sampler, vec2<f32>(au, av), 0.0);
}

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, inst: InstIn) -> VsOut {
    var out: VsOut;

    let flags_u = u32(inst.color_flags.w + 0.5);
    let selected = select(0.0, 1.0, (flags_u & 1u) != 0u);
    let shape_u = (flags_u >> 2u) & 3u;
    let found = select(0.0, 1.0, (flags_u & 16u) != 0u);
    let is_dense = (flags_u & 32u) != 0u;
    let is_portal_step = (flags_u & 64u) != 0u;
    let hovered = select(0.0, 1.0, (flags_u & 128u) != 0u);

    out.color = inst.color_flags.rgb;
    out.atlas_slot = inst.atlas_slot;
    out.selected = selected;
    out.hovered = hovered;
    out.shape = f32(shape_u);
    out.found = found;
    out.is_portal_step = select(0.0, 1.0, is_portal_step);

    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let uv = corners[vid];
    out.local_uv = uv;

    let clip = u.view_proj * vec4<f32>(inst.world_pos, 1.0);
    // En el minimapa los íconos lejanos no se dibujan: se amontonarían en el horizonte
    if (clip.w <= 1e-4 || (u.flags.w > 0.0 && clip.w > u.flags.w)) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    let ndc = clip.xyz / clip.w;
    if (ndc.x < -1.12 || ndc.x > 1.12 || ndc.y < -1.12 || ndc.y > 1.12 || ndc.z < 0.0 || ndc.z > 1.0) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }

    let dpi = max(u.flags.z, 1.0);
    var sz = select(select(u.sizes.x, u.sizes.y, is_dense), u.sizes.z, is_portal_step);
    if (selected > 0.5 || hovered > 0.5) {
        sz += 5.0;
    }

    let is_free = shape_u == 3u;
    let is_dot = !is_free && sz < 14.0;
    out.is_dot_only = select(0.0, 1.0, is_dot);

    let box_sz = select(sz + 5.0, round(sz * 1.36), is_free);
    // Tight quad bounds to minimize transparent overdraw on mobile GPUs:
    // - Dot-only: exact 0.90x circle area (6x fewer fragments)
    // - Found/selected/hovered: 1.35x room for checkmark badge & ring
    // - Standard icon: 1.02x (43% fewer fragments vs 1.35x)
    let pad_scale = select(select(1.02, 1.35, found > 0.5 || selected > 0.5 || hovered > 0.5), 0.90, is_dot);
    let quad_px = box_sz * pad_scale * dpi;

    // Centered directly on the POI position (no tail!)
    let px_off_x = (uv.x - 0.5) * quad_px;
    let px_off_y = (0.5 - uv.y) * quad_px;

    // Pass box_uv directly from vertex shader so fragment shader needs no rescale!
    out.local_uv = (uv - vec2<f32>(0.5, 0.5)) * pad_scale + vec2<f32>(0.5, 0.5);

    let ndc_x = ndc.x + (px_off_x / u.viewport.x) * 2.0;
    let ndc_y = ndc.y + (px_off_y / u.viewport.y) * 2.0;
    let ndc_z = select(select(0.05, 0.02, hovered > 0.5), 0.01, selected > 0.5);

    out.clip_pos = vec4<f32>(ndc_x, ndc_y, ndc_z, 1.0);
    return out;
}

fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let shape_i = u32(in.shape + 0.5);
    let box_uv = in.local_uv;

    // Fast path for distant dense dots: zero texture fetches!
    if (in.is_dot_only > 0.5) {
        let d = length(box_uv - vec2<f32>(0.5, 0.5));
        if (d > 0.46) {
            discard;
        }
        let aa = max(fwidth(d), 0.04);
        let outer = 1.0 - smoothstep(0.42 - aa, 0.42 + aa, d);
        if (outer < 0.02) {
            discard;
        }
        let inner = 1.0 - smoothstep(0.30 - aa, 0.30 + aa, d);
        var rgb = mix(vec3<f32>(0.086, 0.094, 0.133), in.color, inner);
        if (u.flags.x > 0.5) {
            rgb = srgb_to_linear(rgb);
        }
        return vec4<f32>(rgb, outer);
    }

    var rgb = vec3<f32>(0.0);
    var alpha = 0.0;

    // Soft selection / hover highlight halo
    var halo_a = 0.0;
    if (in.selected > 0.5 || in.hovered > 0.5) {
        let d_c = length(box_uv - vec2<f32>(0.5, 0.5));
        let ring = 1.0 - smoothstep(0.45, 0.62, d_c);
        halo_a = ring * select(0.45, 0.80, in.selected > 0.5);
    }

    if (box_uv.x >= 0.0 && box_uv.x <= 1.0 && box_uv.y >= 0.0 && box_uv.y <= 1.0) {
        if (shape_i == 3u) {
            // Loose icon (`li`): atlas stores black-outlined white silhouette or native-outline icon
            let texel = sample_atlas(in.atlas_slot, box_uv);
            alpha = texel.a;
            if (alpha > 0.01) {
                rgb = texel.rgb * in.color;
            }
        } else {
            // Container pin (`sq`=0, `ro`=1, `oc`=2): flat blip_*_bg.png (NO tail) + full-size icon
            let bg = sample_atlas(f32(shape_i), box_uv);
            alpha = bg.a;
            if (alpha > 0.01) {
                rgb = bg.rgb * in.color;
                // Only sample interior icon inside the opaque container bounds!
                if (in.is_portal_step < 0.5) {
                    let ico = sample_atlas(in.atlas_slot, box_uv);
                    if (ico.a > 0.01) {
                        let out_a = ico.a + alpha * (1.0 - ico.a);
                        if (out_a > 1e-4) {
                            rgb = (ico.rgb * ico.a + rgb * alpha * (1.0 - ico.a)) / out_a;
                        }
                        alpha = out_a;
                    }
                }
            }
        }
    }

    if (halo_a > 0.01) {
        let halo_col = select(vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(1.0, 0.36, 0.66), in.selected > 0.5);
        let out_a = alpha + halo_a * (1.0 - alpha);
        if (out_a > 1e-4) {
            rgb = (rgb * alpha + halo_col * halo_a * (1.0 - alpha)) / out_a;
        }
        alpha = out_a;
    }

    // Found checkmark circle at top-right (matches lines 4474-4491 of visor_gtavi.html)
    // Center at (0.94, 0.06) in box_uv space, radius 0.19: #161822 fill, #ffffff border, #49e2a8 tick
    var badge_a = 0.0;
    var badge_rgb = vec3<f32>(0.0);
    if (in.found > 0.5 && in.is_dot_only < 0.5) {
        let bc = vec2<f32>(0.92, 0.08);
        let bp = box_uv - bc;
        let br = 0.19;
        let bd = length(bp);
        let baa = max(fwidth(bd), 0.02);
        let outer_b = 1.0 - smoothstep(br - baa, br + baa, bd);
        if (outer_b > 0.01) {
            let inner_b = 1.0 - smoothstep(br - 0.045 - baa, br - 0.045 + baa, bd);
            var col_b = mix(vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(0.086, 0.094, 0.133), inner_b);
            // Green checkmark (#49e2a8)
            let t0 = vec2<f32>(-br * 0.42, 0.0);
            let t1 = vec2<f32>(-br * 0.08, br * 0.34);
            let t2 = vec2<f32>(br * 0.45, -br * 0.34);
            let td = min(sd_segment(bp, t0, t1), sd_segment(bp, t1, t2));
            let tick = 1.0 - smoothstep(0.028 - baa, 0.028 + baa, td);
            col_b = mix(col_b, vec3<f32>(0.286, 0.886, 0.659), tick * inner_b);
            badge_rgb = col_b;
            badge_a = outer_b;
        }
    }

    // Found items dim the pin to 0.62 opacity (unless selected/hovered), then draw crisp badge on top
    if (in.found > 0.5 && in.selected < 0.5 && in.hovered < 0.5) {
        alpha *= 0.62;
    }

    if (badge_a > 0.01) {
        let out_a = badge_a + alpha * (1.0 - badge_a);
        if (out_a > 1e-4) {
            rgb = (badge_rgb * badge_a + rgb * alpha * (1.0 - badge_a)) / out_a;
        }
        alpha = out_a;
    }

    if (alpha < 0.02) {
        discard;
    }

    if (u.flags.x > 0.5) {
        rgb = srgb_to_linear(rgb);
    }

    return vec4<f32>(rgb, alpha);
}
