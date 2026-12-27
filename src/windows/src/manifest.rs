use glam::Vec3;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    #[serde(rename = "cellSize")]
    pub _cell_size: f32,
    pub base: Vec<ChunkMeta>,
    pub bld: Vec<ChunkMeta>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChunkMeta {
    pub file: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkKind {
    Base,
    Bld,
}

pub struct ParsedChunk {
    pub kind: ChunkKind,
    pub min: Vec3,
    pub max: Vec3,
    pub vertex_count: u32,
    pub index_count: u32,
    /// Raw vertex block from the `.bin` file:
    /// [pos: v*12][nrm_layer: v*4][c0: v*4][c1: v*4]
    pub vertex_bytes: Vec<u8>,
    /// Raw index block from the `.bin` file: [u32; index_count]
    pub index_bytes: Vec<u8>,
}

impl Manifest {
    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let path = data_dir.join("manifest.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
        serde_json::from_str(&text)
            .map_err(|e| format!("Error parseando {}: {e}", path.display()))
    }

    pub fn total_chunks(&self) -> usize {
        self.base.len() + self.bld.len()
    }
}

pub fn parse_gm3d(
    bytes: &[u8],
    kind: ChunkKind,
    meta: &ChunkMeta,
    clean_coplanar_bld: bool,
) -> Result<ParsedChunk, String> {
    if bytes.len() < 16 {
        return Err(format!("Archivo demasiado chico: {}", meta.file));
    }
    let v_count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let i_count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;

    let vertex_len = v_count * 24;
    let index_len = i_count * 4;
    let expected = 16 + vertex_len + index_len;
    if bytes.len() < expected {
        return Err(format!(
            "Archivo truncado {}: {} < {}",
            meta.file,
            bytes.len(),
            expected
        ));
    }

    let mut vertex_bytes = bytes[16..16 + vertex_len].to_vec();
    let mut index_bytes = bytes[16 + vertex_len..16 + vertex_len + index_len].to_vec();
    let mut final_v_count = v_count;
    let mut final_i_count = i_count;

    // Case 3 (ARREGLO_PARPADEO.md): resolve coplanar type-4 building triangles on background loader threads.
    if clean_coplanar_bld && kind == ChunkKind::Bld && v_count > 0 && i_count >= 3 {
        let (nv, ni) = resolve_coplanar_type4_buildings(
            &mut vertex_bytes,
            &mut index_bytes,
            v_count,
            i_count,
        );
        final_v_count = nv;
        final_i_count = ni;
    }

    Ok(ParsedChunk {
        kind,
        min: Vec3::from_array(meta.min),
        max: Vec3::from_array(meta.max),
        vertex_count: final_v_count as u32,
        index_count: final_i_count as u32,
        vertex_bytes,
        index_bytes,
    })
}

/// Resolves coplanar type-4 building triangles (within 4.5 cm on the same plane):
/// - Exact duplicate / completely covered triangles are removed from the index buffer.
/// - Smaller detail triangles sitting on top of larger ones receive a higher sub-priority
///   in `c1.z` so the shader renders details cleanly in front without deleting walls/roofs/windows.
fn resolve_coplanar_type4_buildings(
    vertex_bytes: &mut Vec<u8>,
    index_bytes: &mut Vec<u8>,
    v_count: usize,
    i_count: usize,
) -> (usize, usize) {
    use std::collections::HashMap;

    let pos_off = 0usize;
    let nrm_off = v_count * 12;
    let c0_off = v_count * 16;
    let c1_off = v_count * 20;

    let read_pos = |vi: usize| -> Vec3 {
        let o = pos_off + vi * 12;
        Vec3::new(
            f32::from_le_bytes(vertex_bytes[o..o + 4].try_into().unwrap()),
            f32::from_le_bytes(vertex_bytes[o + 4..o + 8].try_into().unwrap()),
            f32::from_le_bytes(vertex_bytes[o + 8..o + 12].try_into().unwrap()),
        )
    };
    let read_c0 = |vi: usize| -> [u8; 3] {
        let o = c0_off + vi * 4;
        [vertex_bytes[o], vertex_bytes[o + 1], vertex_bytes[o + 2]]
    };
    let read_vnrm = |vi: usize| -> Vec3 {
        let o = nrm_off + vi * 4;
        Vec3::new(
            vertex_bytes[o] as i8 as f32,
            vertex_bytes[o + 1] as i8 as f32,
            vertex_bytes[o + 2] as i8 as f32,
        )
        .normalize_or_zero()
    };
    let read_type = |vi: usize| -> u8 {
        let o = c1_off + vi * 4;
        ((vertex_bytes[o] as u16 + 5) / 10) as u8
    };

    let n_tris = i_count / 3;
    let mut indices = Vec::with_capacity(i_count);
    for t in 0..i_count {
        let o = t * 4;
        indices.push(u32::from_le_bytes(index_bytes[o..o + 4].try_into().unwrap()));
    }

    struct TriBld {
        tri_idx: usize,
        tp: u8,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        nrm: Vec3,
        vnrm: Vec3,
        d: f32,
        area: f32,
        col: [u8; 3],
        min: Vec3,
        max: Vec3,
    }

    let mut tris: Vec<TriBld> = Vec::new();
    for t in 0..n_tris {
        let ia = indices[t * 3] as usize;
        let ib = indices[t * 3 + 1] as usize;
        let ic = indices[t * 3 + 2] as usize;
        if ia >= v_count || ib >= v_count || ic >= v_count {
            continue;
        }
        let tp = read_type(ia);
        let p0 = read_pos(ia);
        let p1 = read_pos(ib);
        let p2 = read_pos(ic);
        let cross = (p1 - p0).cross(p2 - p0);
        let len = cross.length();
        // Keep fine details for type 4 (e.g. Jason's house), skip micro-slivers on generic LOD boxes
        let min_len = if tp == 4 { 0.002 } else { 0.12 };
        if len < min_len {
            continue;
        }
        let nrm = cross / len;
        let area = len * 0.5;
        let d = nrm.dot(p0);
        let min = p0.min(p1).min(p2);
        let max = p0.max(p1).max(p2);
        let col = read_c0(ia);
        let vnrm = (read_vnrm(ia) + read_vnrm(ib) + read_vnrm(ic)).normalize_or_zero();
        tris.push(TriBld {
            tri_idx: t,
            tp,
            p0,
            p1,
            p2,
            nrm,
            vnrm,
            d,
            area,
            col,
            min,
            max,
        });
    }

    if tris.len() < 2 {
        return (v_count, i_count);
    }

    // Fast O(N log N) plane-quantized spatial buckets using a flat sorted Vec<(u64, u32)>
    // (zero HashMap / per-bucket Vec heap allocations) with CHUNK-LOCAL coordinates.
    let origin = tris[0].min;
    let hemi_axis = Vec3::new(0.841, 0.431, 0.327);

    const N_Q: f32 = 5.0; // coarse normal bin; exact |dot| >= 0.965 checked per pair
    const D_BIN: f32 = 0.14;
    const XY_BIN: f32 = 12.0;

    #[inline]
    fn pack_key(tp: u8, nx: i16, ny: i16, nz: i16, db: i32, gx: i16, gz: i16) -> u64 {
        let tp_b = (tp as u64) & 0xF;
        let nx_b = ((nx + 8) as u64) & 0xF;
        let ny_b = ((ny + 8) as u64) & 0xF;
        let nz_b = ((nz + 8) as u64) & 0xF;
        let db_b = ((db.wrapping_add(1 << 19)) as u64) & 0xF_FFFF; // 20 bits
        let gx_b = ((gx.wrapping_add(1 << 11)) as u64) & 0xFFF; // 12 bits
        let gz_b = ((gz.wrapping_add(1 << 11)) as u64) & 0xFFF; // 12 bits
        (tp_b << 60)
            | (nx_b << 56)
            | (ny_b << 52)
            | (nz_b << 48)
            | (db_b << 28)
            | (gx_b << 16)
            | (gz_b << 4)
    }

    let mut entries: Vec<(u64, u32)> = Vec::with_capacity(tris.len() * 4);

    let mut insert_into_buckets = |ti: u32, cn: Vec3, tr: &TriBld| {
        let sx = cn.x * N_Q;
        let sy = cn.y * N_Q;
        let sz = cn.z * N_Q;
        let nx0 = sx.round() as i16;
        let ny0 = sy.round() as i16;
        let nz0 = sz.round() as i16;
        let mut nkeys = [(nx0, ny0, nz0); 4];
        let mut nlen = 1usize;
        if tr.tp == 4 {
            let alt = |s: f32, r: i16| -> Option<i16> {
                let frac = s - r as f32;
                if frac > 0.30 {
                    Some(r + 1)
                } else if frac < -0.30 {
                    Some(r - 1)
                } else {
                    None
                }
            };
            if let Some(ax) = alt(sx, nx0) {
                nkeys[nlen] = (ax, ny0, nz0);
                nlen += 1;
            }
            if let Some(ay) = alt(sy, ny0) {
                nkeys[nlen] = (nx0, ay, nz0);
                nlen += 1;
            }
            if let Some(az) = alt(sz, nz0) {
                nkeys[nlen] = (nx0, ny0, az);
                nlen += 1;
            }
        }
        let c = (tr.p0 + tr.p1 + tr.p2) * (1.0 / 3.0) - origin;
        let gx0 = ((tr.min.x - origin.x) / XY_BIN).floor() as i16;
        let gx1 = ((tr.max.x - origin.x) / XY_BIN).floor() as i16;
        let gz0 = ((tr.min.z - origin.z) / XY_BIN).floor() as i16;
        let gz1 = ((tr.max.z - origin.z) / XY_BIN).floor() as i16;
        let max_span = if tr.tp == 4 { 4 } else { 2 };
        for &(nx, ny, nz) in &nkeys[..nlen] {
            let qn = Vec3::new(nx as f32, ny as f32, nz as f32).normalize_or_zero();
            let d_val = qn.dot(c);
            let db = (d_val / D_BIN).floor() as i32;
            for gx in gx0..=gx1.min(gx0 + max_span) {
                for gz in gz0..=gz1.min(gz0 + max_span) {
                    entries.push((pack_key(tr.tp, nx, ny, nz, db, gx, gz), ti));
                    entries.push((pack_key(tr.tp, nx, ny, nz, db + 1, gx, gz), ti));
                }
            }
        }
    };

    for (ti, tr) in tris.iter().enumerate() {
        let hd = tr.nrm.dot(hemi_axis);
        let cn = if hd < 0.0 { -tr.nrm } else { tr.nrm };
        insert_into_buckets(ti as u32, cn, tr);
        if tr.tp == 4 && hd.abs() < 0.18 {
            insert_into_buckets(ti as u32, -cn, tr);
        }
    }

    entries.sort_unstable_by_key(|e| e.0);

    // Point-in-triangle test in 3D on the triangle's plane
    let point_in_tri = |tr: &TriBld, p: Vec3| -> bool {
        let e0 = tr.p1 - tr.p0;
        let e1 = tr.p2 - tr.p1;
        let e2 = tr.p0 - tr.p2;
        let s0 = e0.cross(p - tr.p0).dot(tr.nrm);
        let s1 = e1.cross(p - tr.p1).dot(tr.nrm);
        let s2 = e2.cross(p - tr.p2).dot(tr.nrm);
        s0 >= -0.035 && s1 >= -0.035 && s2 >= -0.035
    };

    let sample_points = |tr: &TriBld| -> [Vec3; 10] {
        let c = (tr.p0 + tr.p1 + tr.p2) * (1.0 / 3.0);
        [
            tr.p0,
            tr.p1,
            tr.p2,
            c,
            (tr.p0 + tr.p1) * 0.5,
            (tr.p1 + tr.p2) * 0.5,
            (tr.p2 + tr.p0) * 0.5,
            (tr.p0 + c) * 0.5,
            (tr.p1 + c) * 0.5,
            (tr.p2 + c) * 0.5,
        ]
    };

    let mut removed = vec![false; tris.len()];
    let mut sub_rank = vec![0u8; tris.len()];
    let mut behind_of: Vec<(usize, usize)> = Vec::new();

    // Color-coherence helper: if two coplanar surfaces share distinct colors (e.g. blue tarp vs grey roof),
    // prefer consistent ordering by (total surface area / color class) so a multi-triangle tarp isn't split!
    let process_pair = |a: usize,
                        b: usize,
                        removed: &mut [bool],
                        behind_of: &mut Vec<(usize, usize)>| {
        if removed[a] || removed[b] {
            return;
        }
        let ta = &tris[a];
        let tb = &tris[b];
        if ta.max.x + 0.08 < tb.min.x
            || tb.max.x + 0.08 < ta.min.x
            || ta.max.y + 0.08 < tb.min.y
            || tb.max.y + 0.08 < ta.min.y
            || ta.max.z + 0.08 < tb.min.z
            || tb.max.z + 0.08 < ta.min.z
        {
            return;
        }
        let ndot = ta.nrm.dot(tb.nrm);
        if ndot.abs() < 0.965 {
            return;
        }
        let ca = (ta.p0 + ta.p1 + ta.p2) * (1.0 / 3.0);
        let cb = (tb.p0 + tb.p1 + tb.p2) * (1.0 / 3.0);
        let dist_a_to_b = (tb.nrm.dot(ca) - tb.d).abs();
        let dist_b_to_a = (ta.nrm.dot(cb) - ta.d).abs();
        if dist_a_to_b > 0.08 && dist_b_to_a > 0.08 {
            return;
        }
        let d_min = (tb.nrm.dot(ta.p0) - tb.d)
            .abs()
            .min((tb.nrm.dot(ta.p1) - tb.d).abs())
            .min((tb.nrm.dot(ta.p2) - tb.d).abs());
        if d_min > 0.08 {
            return;
        }

        let col_diff = (ta.col[0] as i32 - tb.col[0] as i32).abs()
            + (ta.col[1] as i32 - tb.col[1] as i32).abs()
            + (ta.col[2] as i32 - tb.col[2] as i32).abs();

        let pts_a = sample_points(ta);
        let pts_b = sample_points(tb);
        let a_in_b = pts_a.iter().filter(|&&p| point_in_tri(tb, p)).count();
        let b_in_a = pts_b.iter().filter(|&&p| point_in_tri(ta, p)).count();
        if a_in_b == 0 && b_in_a == 0 {
            return;
        }

        let a_verts_in_b =
            point_in_tri(tb, ta.p0) && point_in_tri(tb, ta.p1) && point_in_tri(tb, ta.p2);
        let b_verts_in_a =
            point_in_tri(ta, tb.p0) && point_in_tri(ta, tb.p1) && point_in_tri(ta, tb.p2);

        // 1) Duplicate or fully overlapping identical piece (e.g. duplicate story-state roof/deck):
        // remove one deterministically so only one clean surface remains.
        if a_verts_in_b && b_verts_in_a && dist_a_to_b < 0.06 {
            let score = |c: [u8; 3]| -> u32 {
                let mx = c[0].max(c[1]).max(c[2]) as u32;
                let mn = c[0].min(c[1]).min(c[2]) as u32;
                let sat = mx - mn;
                sat * 3 + c[0] as u32 + c[1] as u32 + c[2] as u32
            };
            if score(ta.col) >= score(tb.col) {
                removed[b] = true;
            } else {
                removed[a] = true;
            }
            return;
        }

        if col_diff <= 14 {
            if a_verts_in_b && ta.area <= tb.area * 1.08 {
                removed[a] = true;
                return;
            } else if b_verts_in_a && tb.area <= ta.area * 1.08 {
                removed[b] = true;
                return;
            }
            // Same color AND same shading normal -> invisible even if overlapping.
            // Different vertex normals (e.g. bright vs dark shaded coplanar copy) -> order them.
            if ta.vnrm.dot(tb.vnrm) >= 0.985 {
                return;
            }
        }

        // 2) Distinct-color overlapping triangles on the same plane:
        // Only apply vertex sub-rank elevation to type 4 (Case 3: detailed buildings like Jason's house),
        // keeping generic LOD boxes fully indexed for maximum GPU vertex-cache speed.
        if ta.tp != 4 {
            return;
        }
        // Smaller detail goes in front of larger base wall/roof; for similar-sized triangles,
        // order consistently by color (higher saturation/luminance in front) so multi-triangle details stay whole.
        if ta.area < tb.area * 0.55 {
            behind_of.push((b, a));
        } else if tb.area < ta.area * 0.55 {
            behind_of.push((a, b));
        } else {
            let color_key = |c: [u8; 3]| -> u32 {
                let mx = c[0].max(c[1]).max(c[2]) as u32;
                let mn = c[0].min(c[1]).min(c[2]) as u32;
                let sat = mx - mn;
                (sat << 12) | ((c[0] as u32 + c[1] as u32 + c[2] as u32) << 2)
            };
            let ka = color_key(ta.col);
            let kb = color_key(tb.col);
            if ka != kb {
                if ka > kb {
                    behind_of.push((b, a));
                } else {
                    behind_of.push((a, b));
                }
            } else if a > b {
                behind_of.push((b, a));
            } else {
                behind_of.push((a, b));
            }
        }
    };

    let mut start = 0usize;
    while start < entries.len() {
        let key = entries[start].0;
        let mut end = start + 1;
        while end < entries.len() && entries[end].0 == key {
            end += 1;
        }
        let run_len = (end - start).min(512);
        if run_len >= 2 {
            for i in 0..run_len {
                let a = entries[start + i].1 as usize;
                if removed[a] {
                    continue;
                }
                for j in (i + 1)..run_len {
                    let b = entries[start + j].1 as usize;
                    if a == b {
                        continue;
                    }
                    process_pair(a, b, &mut removed, &mut behind_of);
                }
            }
        }
        start = end;
    }

    // Propagate sub-ranks (topological relaxation, max 8 passes, cap at 8)
    for _ in 0..8 {
        let mut changed = false;
        for &(back, front) in &behind_of {
            if removed[back] || removed[front] {
                continue;
            }
            let want = (sub_rank[back] + 1).min(8);
            if sub_rank[front] < want {
                sub_rank[front] = want;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let any_removed = removed.iter().any(|&r| r);
    let elevated_count = sub_rank
        .iter()
        .enumerate()
        .filter(|&(i, &r)| !removed[i] && r > 0)
        .count();

    if !any_removed && elevated_count == 0 {
        return (v_count, i_count);
    }

    // Map tri_idx -> (removed, rank)
    let mut tri_action: HashMap<usize, (bool, u8)> = HashMap::with_capacity(tris.len());
    for (i, tr) in tris.iter().enumerate() {
        if removed[i] || sub_rank[i] > 0 {
            tri_action.insert(tr.tri_idx, (removed[i], sub_rank[i]));
        }
    }

    // Rebuild SoA vertex arrays [pos: nv*12][nrm: nv*4][c0: nv*4][c1: nv*4] + filtered indices
    let new_v_count = v_count + elevated_count * 3;
    let mut new_pos = Vec::with_capacity(new_v_count * 12);
    let mut new_nrm = Vec::with_capacity(new_v_count * 4);
    let mut new_c0 = Vec::with_capacity(new_v_count * 4);
    let mut new_c1 = Vec::with_capacity(new_v_count * 4);

    new_pos.extend_from_slice(&vertex_bytes[pos_off..nrm_off]);
    new_nrm.extend_from_slice(&vertex_bytes[nrm_off..c0_off]);
    new_c0.extend_from_slice(&vertex_bytes[c0_off..c1_off]);
    new_c1.extend_from_slice(&vertex_bytes[c1_off..c1_off + v_count * 4]);

    let mut next_v = v_count as u32;
    let mut out_indices: Vec<u32> = Vec::with_capacity(i_count);

    for t in 0..n_tris {
        let ia = indices[t * 3];
        let ib = indices[t * 3 + 1];
        let ic = indices[t * 3 + 2];
        if let Some(&(is_rem, rank)) = tri_action.get(&t) {
            if is_rem {
                continue;
            }
            if rank > 0 {
                let mut cloned = [0u32; 3];
                for (k, &vi) in [ia, ib, ic].iter().enumerate() {
                    let v = vi as usize;
                    new_pos.extend_from_slice(&vertex_bytes[pos_off + v * 12..pos_off + v * 12 + 12]);
                    new_nrm.extend_from_slice(&vertex_bytes[nrm_off + v * 4..nrm_off + v * 4 + 4]);
                    new_c0.extend_from_slice(&vertex_bytes[c0_off + v * 4..c0_off + v * 4 + 4]);
                    let mut c1 = [
                        vertex_bytes[c1_off + v * 4],
                        vertex_bytes[c1_off + v * 4 + 1],
                        rank,
                        vertex_bytes[c1_off + v * 4 + 3],
                    ];
                    c1[2] = rank;
                    new_c1.extend_from_slice(&c1);
                    cloned[k] = next_v;
                    next_v += 1;
                }
                out_indices.extend_from_slice(&cloned);
                continue;
            }
        }
        out_indices.push(ia);
        out_indices.push(ib);
        out_indices.push(ic);
    }

    vertex_bytes.clear();
    vertex_bytes.reserve(new_v_count * 24);
    vertex_bytes.extend_from_slice(&new_pos);
    vertex_bytes.extend_from_slice(&new_nrm);
    vertex_bytes.extend_from_slice(&new_c0);
    vertex_bytes.extend_from_slice(&new_c1);

    index_bytes.clear();
    index_bytes.reserve(out_indices.len() * 4);
    for idx in &out_indices {
        index_bytes.extend_from_slice(&idx.to_le_bytes());
    }

    (new_v_count, out_indices.len())
}

/// Spawns background worker threads to load and parse all base + bld chunks
/// prioritized by proximity to the initial camera target `(-3400, -2100)`.
pub fn start_background_loader(
    data_dir: PathBuf,
    manifest: &Manifest,
    clean_coplanar_bld: bool,
    on_chunk_ready: impl Fn() + Send + Sync + 'static,
) -> Receiver<ParsedChunk> {
    let (tx, rx) = mpsc::channel();

    let center_x = -3400.0_f32;
    let center_z = -2100.0_f32;

    let mut base_items: Vec<(ChunkKind, ChunkMeta)> = manifest
        .base
        .iter()
        .cloned()
        .map(|m| (ChunkKind::Base, m))
        .collect();
    base_items.sort_by(|a, b| {
        let da = chunk_dist_sq(&a.1, center_x, center_z);
        let db = chunk_dist_sq(&b.1, center_x, center_z);
        da.total_cmp(&db)
    });

    let mut bld_items: Vec<(ChunkKind, ChunkMeta)> = manifest
        .bld
        .iter()
        .cloned()
        .map(|m| (ChunkKind::Bld, m))
        .collect();
    bld_items.sort_by(|a, b| {
        let da = chunk_dist_sq(&a.1, center_x, center_z);
        let db = chunk_dist_sq(&b.1, center_x, center_z);
        da.total_cmp(&db)
    });

    // Load base terrain first, then buildings
    let mut queue = base_items;
    queue.extend(bld_items);

    let queue = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::from(
        queue,
    )));
    let notify = std::sync::Arc::new(on_chunk_ready);

    // 8 worker threads parallelize SSD I/O + coplanar cleanup cleanly across modern CPUs
    let workers = 8usize;
    for _ in 0..workers {
        let queue = queue.clone();
        let tx = tx.clone();
        let data_dir = data_dir.clone();
        let notify = notify.clone();
        thread::spawn(move || {
            loop {
                let next = {
                    let mut guard = queue.lock().unwrap();
                    guard.pop_front()
                };
                let Some((kind, meta)) = next else {
                    break;
                };
                let full_path = data_dir.join(&meta.file);
                match std::fs::read(&full_path) {
                    Ok(raw) => match parse_gm3d(&raw, kind, &meta, clean_coplanar_bld) {
                        Ok(parsed) => {
                            if tx.send(parsed).is_err() {
                                break;
                            }
                            notify();
                        }
                        Err(e) => eprintln!("Error parseando {}: {e}", meta.file),
                    },
                    Err(e) => eprintln!("Error leyendo {}: {e}", full_path.display()),
                }
            }
        });
    }

    rx
}

fn chunk_dist_sq(meta: &ChunkMeta, cx: f32, cz: f32) -> f32 {
    let mx = 0.5 * (meta.min[0] + meta.max[0]) - cx;
    let mz = 0.5 * (meta.min[2] + meta.max[2]) - cz;
    mx * mx + mz * mz
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_jasons_house_coplanar() {
        let bytes = std::fs::read("datos/bld/c_-2_2.bin").expect("bld/c_-2_2.bin");
        let v_count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let i_count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let vb = &bytes[16..16 + v_count * 24];
        let ib = &bytes[16 + v_count * 24..16 + v_count * 24 + i_count * 4];

        let pos = |vi: usize| -> Vec3 {
            let o = vi * 12;
            Vec3::new(
                f32::from_le_bytes(vb[o..o + 4].try_into().unwrap()),
                f32::from_le_bytes(vb[o + 4..o + 8].try_into().unwrap()),
                f32::from_le_bytes(vb[o + 8..o + 12].try_into().unwrap()),
            )
        };
        let nrm_layer = |vi: usize| -> (i8, i8, i8, i8) {
            let o = v_count * 12 + vi * 4;
            (vb[o] as i8, vb[o + 1] as i8, vb[o + 2] as i8, vb[o + 3] as i8)
        };
        let c0 = |vi: usize| -> [u8; 3] {
            let o = v_count * 16 + vi * 4;
            [vb[o], vb[o + 1], vb[o + 2]]
        };
        let c1 = |vi: usize| -> [u8; 4] {
            let o = v_count * 20 + vi * 4;
            [vb[o], vb[o + 1], vb[o + 2], vb[o + 3]]
        };

        let mut jason_tris = 0usize;
        let mut by_type: std::collections::BTreeMap<(u8, i8), usize> = Default::default();
        let mut roof_tris = Vec::new();
        for t in 0..(i_count / 3) {
            let ia = u32::from_le_bytes(ib[t * 12..t * 12 + 4].try_into().unwrap()) as usize;
            let ib_i = u32::from_le_bytes(ib[t * 12 + 4..t * 12 + 8].try_into().unwrap()) as usize;
            let ic = u32::from_le_bytes(ib[t * 12 + 8..t * 12 + 12].try_into().unwrap()) as usize;
            let p0 = pos(ia);
            if p0.x >= -2375.0 && p0.x <= -2325.0 && p0.z >= 5510.0 && p0.z <= 5565.0 {
                jason_tris += 1;
                let tp = ((c1(ia)[0] as u16 + 5) / 10) as u8;
                let lay = nrm_layer(ia).3;
                *by_type.entry((tp, lay)).or_default() += 1;
                let p1 = pos(ib_i);
                let p2 = pos(ic);
                let cr = (p1 - p0).cross(p2 - p0);
                let area = cr.length() * 0.5;
                let n = cr.normalize_or_zero();
                if n.y.abs() > 0.7 && area > 0.5 {
                    roof_tris.push((t, tp, lay, area, p0.y, c0(ia), n));
                }
            }
        }
        println!("Casa Jason tris={jason_tris}, by (type,layer)={by_type:?}");
        // Inspect blue tarp & upper roof (y > 8.5)
        let mut tarp_cnt = 0usize;
        let mut upper_roof = Vec::new();
        for t in 0..(i_count / 3) {
            let ia = u32::from_le_bytes(ib[t * 12..t * 12 + 4].try_into().unwrap()) as usize;
            let ib_i = u32::from_le_bytes(ib[t * 12 + 4..t * 12 + 8].try_into().unwrap()) as usize;
            let ic = u32::from_le_bytes(ib[t * 12 + 8..t * 12 + 12].try_into().unwrap()) as usize;
            let p0 = pos(ia);
            if p0.x >= -2375.0 && p0.x <= -2325.0 && p0.z >= 5510.0 && p0.z <= 5565.0 && p0.y > 8.2
            {
                let p1 = pos(ib_i);
                let p2 = pos(ic);
                let cr = (p1 - p0).cross(p2 - p0);
                let area = cr.length() * 0.5;
                let n = cr.normalize_or_zero();
                let col = c0(ia);
                let tp = ((c1(ia)[0] as u16 + 5) / 10) as u8;
                let is_blue = col[2] as i32 > col[0] as i32 + 25;
                if is_blue {
                    tarp_cnt += 1;
                }
                if is_blue || (n.y.abs() > 0.7 && area > 2.0) {
                    upper_roof.push((t, tp, area, (p0.y + p1.y + p2.y) / 3.0, col, n, is_blue));
                }
            }
        }
        println!("Upper roof & blue tarp tris (tarp={tarp_cnt}, shown={}):", upper_roof.len());
        upper_roof.sort_by(|a, b| b.6.cmp(&a.6).then_with(|| b.2.total_cmp(&a.2)));
        for r in upper_roof.iter().take(25) {
            println!("  tri={} tp={} blue={} area={:.2} cy={:.3} col={:?} n=({:.2},{:.2},{:.2})",
                r.0, r.1, r.6, r.2, r.3, r.4, r.5.x, r.5.y, r.5.z);
        }
    }
}
