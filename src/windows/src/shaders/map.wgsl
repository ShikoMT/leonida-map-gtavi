struct Uniforms {
    view: mat4x4<f32>,
    proj: mat4x4<f32>,
    fog_color: vec4<f32>, // xyz = sRGB fog color, w = fog_near
    params: vec4<f32>,    // x = cam_dist, y = day, z = dusk, w = fog_far
    flags: vec4<f32>,     // x = show_bld, y = show_routes, z = is_srgb_surface, w = unused
    style: vec4<f32>,     // x = minimap colors
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

const B_RANKS: array<f32, 10> = array<f32, 10>(0.0, 1.0, 2.0, 3.0, 7.0, 3.5, 4.0, 3.5, 5.0, 6.0);

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) nrm_layer: vec4<i32>,
    @location(2) color0: vec4<f32>,
    @location(3) color1: vec4<u32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) c0: vec4<f32>,
    @location(2) c1: vec4<f32>,
    @location(3) layer: f32,
    @location(4) world_pos: vec3<f32>,
    @location(5) depth: f32,
};

fn srgb_to_linear_channel(c: f32) -> f32 {
    let clamped = clamp(c, 0.0, 1.0);
    if (clamped <= 0.04045) {
        return clamped / 12.92;
    }
    return pow((clamped + 0.055) / 1.055, 2.4);
}

fn srgb_to_linear(col: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_to_linear_channel(col.x),
        srgb_to_linear_channel(col.y),
        srgb_to_linear_channel(col.z),
    );
}

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;

    let nrm_f = vec4<f32>(in.nrm_layer);
    let c1_f = vec4<f32>(in.color1);
    let layer = nrm_f.w;
    let cam_dist = u.params.x;
    let show_bld = u.flags.x;
    let show_routes = u.flags.y;
    let disable_flicker_fix = u.flags.w > 0.5;

    out.layer = layer;
    out.normal = normalize(nrm_f.xyz / 127.0 + vec3<f32>(0.0001, 0.0001, 0.0001));
    out.c0 = in.color0;
    out.c1 = c1_f;

    var p = in.position;
    let w_idx = floor(c1_f.x / 10.0 + 0.5);

    // Adaptive separation for water layers (layers 0..2)
    let w_sep = clamp(cam_dist * 0.00055, 0.12, 6.0);
    if (layer <= 2.5) {
        if (w_idx > 3.5) {
            p.y -= w_sep * 4.0;
        } else if (p.y < 1.2) {
            if (w_idx > 1.5 && w_idx < 2.5) {
                p.y -= w_sep * 3.0;
            } else if (w_idx < 1.5) {
                p.y -= w_sep * 2.0;
            } else {
                p.y -= w_sep * 1.0;
            }
        } else {
            p.y += 0.15;
        }
    } else if (layer > 3.5 && layer < 4.5) {
        if (disable_flicker_fix) {
            p.y += clamp(cam_dist * 0.00014, 0.08, 0.72);
        }
    } else if (layer >= 5.0 && layer <= 12.0) {
        let r_sep = clamp(cam_dist * 0.00018, 0.035, 0.35);
        var mark_boost = 0.0;
        if (w_idx > 7.5) {
            mark_boost = 2.5;
        } else if (layer > 11.5) {
            mark_boost = 4.0;
        }
        p.y += 0.35 + (c1_f.y + mark_boost) * r_sep + (layer - 5.0) * r_sep * 0.14;
        if (show_routes < 0.5) {
            p.y = -99999.0;
        }
    } else if (layer >= 13.0) {
        p.y += 0.15;
        if (show_bld < 0.5) {
            p.y = -99999.0;
        }
    }

    let wp = vec4<f32>(p, 1.0);
    out.world_pos = wp.xyz;
    let mv = u.view * wp;
    out.depth = -mv.z;
    var clip = u.proj * mv;

    // View-space depth pull (without moving geometry x, y or w) to eliminate z-fighting
    if (disable_flicker_fix) {
        if (layer >= 14.0 && w_idx > 3.5 && w_idx < 4.5) {
            clip.z -= 0.0000175 * clip.w;
        }
    } else {
        // Order bottom-to-top:
        //   Terrain: layer 3 < layer 4 type 1 < layer 4 types 0, 2, 3 < roads (layers 5..12)
        //   Buildings (layer >= 13): always above terrain base; types 0, 1, 2, 3, 6, 8, 9, 4
        //   (+ c1.z sub-priority for coplanar type 4)
        // Order bottom-to-top:
        //   Sea-level water (p_orig.y < 1.2) -> already separated via p.y -= w_sep; zero pull so it stays below land
        //   Base terrain layer 3 -> small pull
        //   Inland water (p_orig.y >= 1.2) -> cleanly above layer 3 and ordered by (w_rank, layer)
        //   Terrain layer 4 type 1 -> cleanly above inland water & layer 3
        //   Terrain layer 4 types 0, 2, 3 -> cleanly above layer 4 type 1
        //   Buildings (layer >= 13): base right above layer 4, ordered 0, 1, 2, 3, 6, 8, 9, 4 (+ c1.z sub-priority)
        //   Roads (layers 5..12): cleanly above terrain & building bases
        let orig_y = in.position.y;
        let view_d = max(-mv.z, 1.0);
        var acercar = 0.0;
        if (layer <= 2.5) {
            var w_rank = 2.0;
            if (w_idx > 3.5) {
                w_rank = 0.0;
            } else if (w_idx > 1.5 && w_idx < 2.5) {
                w_rank = 1.0;
            } else if (w_idx < 0.5) {
                w_rank = 2.0;
            } else if (w_idx < 1.5) {
                w_rank = 2.5;
            } else {
                w_rank = 3.0;
            }
            let w_sub = w_rank + layer * 0.25;
            if (orig_y >= 1.2) {
                // Inland rivers/lakes/swamps: strictly above base layer 3 and below layer 4
                acercar = clamp(view_d * 0.00032, 0.16, 1.05)
                    + w_sub * clamp(view_d * 0.00005, 0.025, 0.16);
            } else {
                // Sea-level water: tiny pull strictly below layer 3
                acercar = w_sub * clamp(view_d * 0.000025, 0.01, 0.08);
            }
        } else if (layer > 2.5 && layer < 3.5) {
            // Base terrain layer 3: strictly above max sea-level water pull (3.5 * 0.000025 = 0.0000875)
            acercar = clamp(view_d * 0.00018, 0.08, 0.58);
        } else if (layer > 3.5 && layer < 4.5) {
            if (w_idx > 0.5 && w_idx < 1.5) {
                acercar = clamp(view_d * 0.00068, 0.30, 2.20);
            } else {
                acercar = clamp(view_d * 0.00105, 0.48, 3.40);
            }
        } else if (layer >= 5.0 && layer <= 12.0) {
            var mark_boost = 0.0;
            if (w_idx > 7.5) {
                mark_boost = 2.5;
            } else if (layer > 11.5) {
                mark_boost = 4.0;
            }
            acercar = clamp(view_d * 0.00145, 0.68, 4.60)
                + (c1_f.y + mark_boost + (layer - 5.0) * 0.22) * clamp(view_d * 0.00010, 0.04, 0.35);
        } else if (layer >= 13.0) {
            let bi = min(u32(max(w_idx, 0.0)), 9u);
            let b_rank = B_RANKS[bi];
            // Keep buildings strictly above layer 4 terrain, with enough step to clear 4-6cm coplanar gaps
            let b_base = clamp(view_d * 0.00112, 0.52, 3.60);
            let b_step = clamp(view_d * 0.00009, 0.065, 0.32);
            let sub_step = clamp(view_d * 0.00012, 0.095, 0.42);
            acercar = b_base + b_rank * b_step + c1_f.z * sub_step;
        }

        if (acercar > 0.0) {
            let safe_pull = min(acercar, max(0.0, (-mv.z) - 2.0));
            let z_pull = mv.z + safe_pull;
            let qz = u.proj[2][2] * z_pull + u.proj[3][2];
            let qw = u.proj[2][3] * z_pull + u.proj[3][3];
            clip.z = (qz / qw) * clip.w;
        }
    }
    out.clip_pos = clip;
    return out;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    if (in.world_pos.y < -5000.0) {
        discard;
    }

    let day = u.params.y;
    let dusk = u.params.z;
    let fog_near = u.fog_color.w;
    let fog_far = u.params.w;

    // In WGSL framebuffer Y points down, opposite to WebGL, so cross(dpdy, dpdx) matches WebGL cross(dFdx, dFdy)
    let raw_fn = cross(dpdy(in.world_pos), dpdx(in.world_pos));
    let fn_len = length(raw_fn);
    var fn_n = select(vec3<f32>(0.0, 1.0, 0.0), raw_fn / fn_len, fn_len > 1e-6);
    if (!front_facing) {
        fn_n = -fn_n;
    }
    let n = normalize(in.normal);
    let idx = floor(in.c1.x / 10.0 + 0.5);
    let sub = in.c1.y;

    let light_dir = normalize(mix(vec3<f32>(-0.55, 0.78, 0.32), vec3<f32>(-0.35, 0.88, 0.42), day));
    let ndl = clamp(dot(n, light_dir), 0.0, 1.0);
    let fndl = clamp(dot(fn_n, light_dir), 0.0, 1.0);

    var col = vec3<f32>(0.23, 0.21, 0.46);

    // ---- LAYERS 0..2: UNIFIED OCEAN, SHALLOWS & INLAND WATER ----
    if (in.layer < 2.5) {
        var c_n: vec3<f32>;
        var c_d: vec3<f32>;
        if (idx > 3.5) {
            c_n = vec3<f32>(0.220, 0.196, 0.439);
            c_d = vec3<f32>(0.180, 0.533, 0.722);
        } else if (idx > 1.5 && idx < 2.5) {
            c_n = vec3<f32>(0.233, 0.214, 0.468);
            c_d = vec3<f32>(0.224, 0.588, 0.769);
        } else if (idx < 1.5) {
            c_n = vec3<f32>(0.248, 0.236, 0.498);
            c_d = vec3<f32>(0.278, 0.648, 0.816);
        } else {
            c_n = vec3<f32>(0.264, 0.260, 0.528);
            c_d = vec3<f32>(0.353, 0.710, 0.855);
        }
        col = mix(c_n, c_d, day);
    }
    // ---- LAYERS 3..4: TERRAIN & TERRAIN DETAIL ----
    else if (in.layer < 4.5) {
        var b_n: vec3<f32>;
        var b_d: vec3<f32>;
        if (idx < 0.5) {
            b_n = vec3<f32>(0.068, 0.355, 0.330);
            b_d = vec3<f32>(0.322, 0.612, 0.416);
        } else if (idx < 1.5) {
            b_n = vec3<f32>(0.115, 0.455, 0.325);
            b_d = vec3<f32>(0.404, 0.706, 0.447);
        } else if (idx < 2.5) {
            b_n = vec3<f32>(0.048, 0.278, 0.285);
            b_d = vec3<f32>(0.259, 0.525, 0.365);
        } else if (idx < 3.5) {
            b_n = vec3<f32>(0.325, 0.268, 0.212);
            b_d = vec3<f32>(0.831, 0.753, 0.541);
        } else if (idx < 4.5) {
            b_n = vec3<f32>(0.068, 0.084, 0.184);
            b_d = vec3<f32>(0.678, 0.722, 0.800);
        } else {
            b_n = vec3<f32>(0.095, 0.365, 0.335);
            b_d = vec3<f32>(0.353, 0.612, 0.431);
        }
        let base_col = mix(b_n, b_d, day);
        var hill: f32;
        if (idx > 3.5 && idx < 4.5) {
            hill = 0.95 + 0.08 * ndl;
        } else {
            hill = 0.86 + 0.26 * ndl + clamp(in.world_pos.y * 0.0012, -0.04, 0.14);
        }
        col = base_col * hill;
    }
    // ---- LAYERS 5..12: ROUTES, HIGHWAYS, BRIDGES, RUNWAYS, RAILS ----
    else if (in.layer < 12.5) {
        var r_n: vec3<f32>;
        var r_d: vec3<f32>;
        if (in.layer > 11.5) {
            r_n = vec3<f32>(0.32, 0.36, 0.52);
            r_d = vec3<f32>(0.62, 0.68, 0.78);
        } else if (idx > 7.5) {
            r_n = vec3<f32>(0.62, 0.64, 0.72);
            r_d = vec3<f32>(0.96, 0.94, 0.80);
        } else if (idx > 3.5 && sub < 15.0) {
            r_n = vec3<f32>(0.085, 0.102, 0.205);
            r_d = vec3<f32>(0.576, 0.627, 0.714);
        } else if (idx < 0.5) {
            r_n = vec3<f32>(0.515, 0.535, 0.618);
            r_d = vec3<f32>(0.929, 0.886, 0.651);
        } else if (idx < 1.5) {
            r_n = vec3<f32>(0.455, 0.475, 0.560);
            r_d = vec3<f32>(0.886, 0.851, 0.671);
        } else if (idx < 2.5) {
            r_n = vec3<f32>(0.355, 0.378, 0.470);
            r_d = vec3<f32>(0.839, 0.863, 0.910);
        } else {
            r_n = vec3<f32>(0.285, 0.308, 0.410);
            r_d = vec3<f32>(0.533, 0.620, 0.753);
        }
        col = mix(r_n, r_d, day);
        let shade = 0.92 + 0.14 * fndl;
        col *= shade * mix(0.88, 1.0, in.c0.x);
    }
    // ---- LAYERS 13..15: 3D BUILDINGS & DETAILED LANDMARKS ----
    else {
        let is_roof = smoothstep(0.52, 0.78, abs(fn_n.y));
        let wall_shade = 0.72 + 0.32 * fndl + 0.08 * abs(fn_n.x);
        let elev_boost = clamp(in.world_pos.y * 0.0020, 0.0, 0.16);

        if (idx > 5.5) {
            col = mix(vec3<f32>(0.42, 0.47, 0.64), vec3<f32>(0.70, 0.76, 0.86), day);
        } else if (idx > 3.5 && (in.c0.x < 0.96 || in.c0.y < 0.96 || in.c0.z < 0.96)) {
            let baked = in.c0.xyz;
            let t_n = mix(vec3<f32>(0.18, 0.22, 0.38), baked * 0.76, 0.70);
            let t_d = mix(vec3<f32>(0.72, 0.78, 0.86), baked * 1.04, 0.86);
            col = mix(t_n, t_d, day) * (0.84 + 0.24 * fndl);
        } else if (idx > 1.5 && idx < 3.5) {
            let roof_c = mix(vec3<f32>(0.270, 0.306, 0.455), vec3<f32>(0.620, 0.695, 0.810), day) + elev_boost * 0.26;
            let wall_c = mix(vec3<f32>(0.160, 0.188, 0.315), vec3<f32>(0.460, 0.545, 0.675), day) * wall_shade;
            col = mix(wall_c, roof_c, is_roof);
        } else {
            let roof_c = mix(vec3<f32>(0.228, 0.262, 0.405), vec3<f32>(0.573, 0.651, 0.769), day) + elev_boost * 0.26;
            let wall_c = mix(vec3<f32>(0.135, 0.160, 0.278), vec3<f32>(0.431, 0.514, 0.643), day) * wall_shade;
            col = mix(wall_c, roof_c, is_roof);
        }
    }

    // Minimapa: los colores del radar del juego, violeta oscuro de noche y gris claro de día
    if (u.style.x > 0.5) {
        var m_n = vec3<f32>(0.128, 0.116, 0.222);
        var m_d = vec3<f32>(0.590, 0.580, 0.572);
        if (in.layer < 2.5) {
            m_n = vec3<f32>(0.170, 0.158, 0.350);
            m_d = vec3<f32>(0.500, 0.560, 0.620);
        } else if (in.layer < 4.5) {
            if (idx < 2.5 || idx > 4.5) {
                m_n = vec3<f32>(0.112, 0.125, 0.215);
                m_d = vec3<f32>(0.480, 0.545, 0.480);
            } else if (idx < 3.5) {
                m_n = vec3<f32>(0.165, 0.145, 0.225);
                m_d = vec3<f32>(0.660, 0.630, 0.560);
            }
        } else if (in.layer < 12.5) {
            if (in.layer > 11.5) {
                m_n = vec3<f32>(0.225, 0.215, 0.300);
                m_d = vec3<f32>(0.640, 0.632, 0.625);
            } else if (idx > 3.5 && idx < 7.5 && sub < 15.0) {
                m_n = vec3<f32>(0.165, 0.155, 0.255);
                m_d = vec3<f32>(0.640, 0.632, 0.625);
            } else if (idx < 1.5) {
                m_n = vec3<f32>(0.330, 0.320, 0.395);
                m_d = vec3<f32>(0.800, 0.785, 0.770);
            } else {
                m_n = vec3<f32>(0.285, 0.275, 0.350);
                m_d = vec3<f32>(0.745, 0.732, 0.720);
            }
        }
        col = mix(m_n, m_d, day);
    }

    // Subtle sunset/sunrise warmth during day/night transitions
    if (dusk > 0.005) {
        col = mix(col, col * vec3<f32>(1.10, 0.95, 0.98) + vec3<f32>(0.055, 0.018, 0.032), dusk * 0.55);
    }

    // Distance atmospheric fog
    let fog_f = smoothstep(fog_near, fog_far, in.depth);
    col = mix(col, u.fog_color.xyz, fog_f * 0.85);

    // If rendering to an sRGB surface, convert sRGB palette result to linear so hardware encodes it back accurately
    if (u.flags.z > 0.5) {
        col = srgb_to_linear(col);
    }

    return vec4<f32>(col, 1.0);
}
