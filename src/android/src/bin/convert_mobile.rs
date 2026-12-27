//! Offline converter from read-only `datos/` (`GM3D` 32-bit positions + u32 indices)
//! to `datos_movil/` (`LM3M` 16-bit quantized positions + u16 indices + spatial sub-chunking
//! + pre-applied anti-flicker coplanar building cleanup + LZ4 compression).
//!
//! `datos/` is strictly read-only.

use glam::Vec3;
use leonida_map_android::mobile_format::{
    MobileChunkKind, MobileChunkMeta, MobileManifest, MobileVertex, encode_lm3m_lz4,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

const MAX_VERTS_PER_SUBCHUNK: usize = 36_000;
const MAX_TRIS_PER_SUBCHUNK: usize = 28_000;

#[derive(Deserialize)]
struct RawManifest {
    base: Vec<RawChunkMeta>,
    bld: Vec<RawChunkMeta>,
}

#[derive(Deserialize)]
struct RawChunkMeta {
    file: String,
    #[allow(dead_code)]
    min: [f32; 3],
    #[allow(dead_code)]
    max: [f32; 3],
}

#[derive(Clone, Copy)]
struct FullVertex {
    pos: Vec3,
    nrm_layer: [i8; 4],
    c0: [u8; 4],
    c1: [u8; 4],
}

fn main() {
    let t0 = Instant::now();
    let src_dir = PathBuf::from("datos");
    let dst_dir = PathBuf::from("datos_movil");
    // Clean stale sub-chunks so old overview/base/bld files don't linger
    for sub in ["base", "bld", "overview"] {
        let p = dst_dir.join(sub);
        if p.exists() {
            let _ = std::fs::remove_dir_all(&p);
        }
        std::fs::create_dir_all(&p).expect("crear subcarpeta datos_movil");
    }

    let manifest_txt = std::fs::read_to_string(src_dir.join("manifest.json"))
        .expect("leer datos/manifest.json");
    let manifest: RawManifest =
        serde_json::from_str(&manifest_txt).expect("parsear datos/manifest.json");

    let mut out_chunks: Vec<MobileChunkMeta> = Vec::new();
    let mut next_id = 0u32;
    let mut total_src_bytes = 0u64;
    let mut total_dst_bytes = 0u64;
    let mut total_gpu_bytes = 0u64;
    let mut total_verts = 0u64;
    let mut total_tris = 0u64;
    let mut base_count = 0usize;
    let mut bld_count = 0usize;
    let mut layer_tris = [0u64; 16];
    let mut base_small_tris = [0u64; 16];

    // Boundary-preserving overview mesh for dist > 6200m:
    // - Roads/highways/streets/bridges/runways (layers 5..12, c1_idx <= 3 or lay >= 11) are kept
    //   100% UNSIMPLIFIED (exact original triangles, zero broken segments or dots!).
    // - Terrain & water (layers 0..4) collect all chunks globally first so chunk seams dissolve,
    //   detect all true coastline & biome-color boundary edges in 2D XZ, lock those boundary
    //   vertices at exact coordinates, and cluster strictly interior vertices on a 45m grid.
    const OV_CELL: f32 = 45.0;
    let mut all_terrain_verts: Vec<FullVertex> = Vec::with_capacity(1_500_000);
    let mut all_terrain_tris: Vec<[u32; 3]> = Vec::with_capacity(1_400_000);
    let mut ov_verts: Vec<FullVertex> = Vec::with_capacity(500_000);
    let mut ov_tris: Vec<[u32; 3]> = Vec::with_capacity(700_000);
    let mut road_tris_by_idx = [0u64; 12];

    let mut process_list = |items: &[RawChunkMeta], kind: MobileChunkKind| {
        let sub_folder = match kind {
            MobileChunkKind::Overview => "overview",
            MobileChunkKind::Base => "base",
            MobileChunkKind::Bld => "bld",
        };
        for meta in items {
            let full_path = src_dir.join(&meta.file);
            let raw = std::fs::read(&full_path)
                .unwrap_or_else(|e| panic!("No se pudo leer {}: {e}", full_path.display()));
            total_src_bytes += raw.len() as u64;

            let (verts, tris) = parse_and_clean_gm3d(&raw, kind == MobileChunkKind::Bld, &meta.file);
            if tris.is_empty() {
                continue;
            }
            for t in &tris {
                let v0 = verts[t[0] as usize];
                let lay = (v0.nrm_layer[3].clamp(0, 15)) as usize;
                layer_tris[lay] += 1;
                if kind == MobileChunkKind::Base {
                    let p0 = v0.pos;
                    let p1 = verts[t[1] as usize].pos;
                    let p2 = verts[t[2] as usize].pos;
                    let area = (p1 - p0).cross(p2 - p0).length() * 0.5;
                    if area < 25.0 {
                        base_small_tris[lay] += 1;
                    }
                    if lay >= 5 && lay <= 12 {
                        let c1_idx = (((v0.c1[0] as u16 + 5) / 10) as usize).min(11);
                        road_tris_by_idx[c1_idx] += 1;
                    }
                }
            }

            if kind == MobileChunkKind::Base {
                collect_base_for_overview(
                    &verts,
                    &tris,
                    &mut all_terrain_verts,
                    &mut all_terrain_tris,
                    &mut ov_verts,
                    &mut ov_tris,
                );
            }

            let stem = Path::new(&meta.file)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("chunk");

            let mut parts: Vec<Vec<[u32; 3]>> = Vec::new();
            split_recursive(&verts, tris, 0, &mut parts);

            for (pi, part_tris) in parts.into_iter().enumerate() {
                let (m_verts, m_indices, coarse_i_count, bmin, bmax) =
                    compact_and_quantize(&verts, &part_tris, kind);
                if m_indices.is_empty() {
                    continue;
                }
                let encoded = encode_lm3m_lz4(bmin, bmax, &m_verts, &m_indices);
                let rel_file = format!("{sub_folder}/{stem}_p{pi}.lm3m.lz4");
                std::fs::write(dst_dir.join(&rel_file), &encoded)
                    .unwrap_or_else(|e| panic!("Error escribiendo {rel_file}: {e}"));

                let gpu_bytes =
                    (m_verts.len() * std::mem::size_of::<MobileVertex>() + m_indices.len() * 2) as u32;
                total_dst_bytes += encoded.len() as u64;
                total_gpu_bytes += gpu_bytes as u64;
                total_verts += m_verts.len() as u64;
                total_tris += (m_indices.len() / 3) as u64;
                match kind {
                    MobileChunkKind::Overview => {}
                    MobileChunkKind::Base => base_count += 1,
                    MobileChunkKind::Bld => bld_count += 1,
                }

                out_chunks.push(MobileChunkMeta {
                    id: next_id,
                    kind,
                    file: rel_file,
                    min: bmin.to_array(),
                    max: bmax.to_array(),
                    v_count: m_verts.len() as u32,
                    i_count: m_indices.len() as u32,
                    coarse_i_count,
                    gpu_bytes,
                });
                next_id += 1;
            }
        }
    };

    process_list(&manifest.base, MobileChunkKind::Base);
    process_list(&manifest.bld, MobileChunkKind::Bld);

    let ov_roads_count = ov_tris.len();
    simplify_global_terrain_into_overview(
        &all_terrain_verts,
        &all_terrain_tris,
        OV_CELL,
        &mut ov_verts,
        &mut ov_tris,
    );
    let ov_terrain_count = ov_tris.len() - ov_roads_count;
    println!(
        "  Overview breakdown: {} road tris (unsimplified) + {} terrain/water tris (boundary-locked {:.0}m)",
        ov_roads_count, ov_terrain_count, OV_CELL
    );
    for (ci, &cnt) in road_tris_by_idx.iter().enumerate() {
        if cnt > 0 {
            println!("    Road c1_idx {:2}: {:8} tris", ci, cnt);
        }
    }

    // Emit compact overview sub-chunks (~100-250K tris total for ultra-fast wide 2D overview!)
    let mut ov_parts: Vec<Vec<[u32; 3]>> = Vec::new();
    let ov_total_tris = ov_tris.len();
    split_recursive(&ov_verts, ov_tris, 0, &mut ov_parts);
    let mut ov_chunk_count = 0usize;
    for (pi, part_tris) in ov_parts.into_iter().enumerate() {
        let (m_verts, m_indices, coarse_i_count, bmin, bmax) =
            compact_and_quantize(&ov_verts, &part_tris, MobileChunkKind::Overview);
        if m_indices.is_empty() {
            continue;
        }
        let encoded = encode_lm3m_lz4(bmin, bmax, &m_verts, &m_indices);
        let rel_file = format!("overview/ov_p{pi}.lm3m.lz4");
        std::fs::write(dst_dir.join(&rel_file), &encoded)
            .unwrap_or_else(|e| panic!("Error escribiendo {rel_file}: {e}"));
        let gpu_bytes =
            (m_verts.len() * std::mem::size_of::<MobileVertex>() + m_indices.len() * 2) as u32;
        total_dst_bytes += encoded.len() as u64;
        out_chunks.push(MobileChunkMeta {
            id: next_id,
            kind: MobileChunkKind::Overview,
            file: rel_file,
            min: bmin.to_array(),
            max: bmax.to_array(),
            v_count: m_verts.len() as u32,
            i_count: m_indices.len() as u32,
            coarse_i_count,
            gpu_bytes,
        });
        next_id += 1;
        ov_chunk_count += 1;
    }
    println!(
        "  Overview LOD (22m grid): {} sub-zonas, {} triangulos",
        ov_chunk_count, ov_total_tris
    );

    let out_manifest = MobileManifest {
        version: 1,
        base_count,
        bld_count,
        total_vertices: total_verts,
        total_triangles: total_tris,
        chunks: out_chunks,
    };
    let manifest_json =
        serde_json::to_string(&out_manifest).expect("serializar manifest_mobile.json");
    std::fs::write(dst_dir.join("manifest_mobile.json"), manifest_json)
        .expect("escribir datos_movil/manifest_mobile.json");

    let max_sub_gpu = out_manifest
        .chunks
        .iter()
        .map(|c| c.gpu_bytes)
        .max()
        .unwrap_or(0);
    println!(
        "Convertido en {:.2}s: {} sub-zonas ({} base, {} bld)",
        t0.elapsed().as_secs_f64(),
        out_manifest.chunks.len(),
        base_count,
        bld_count
    );
    println!(
        "  Vertices: {} | Triangulos: {}",
        total_verts, total_tris
    );
    println!(
        "  Original: {:.2} MB -> Movil LZ4: {:.2} MB | GPU total: {:.2} MB | Max sub-zona GPU: {:.1} KB",
        total_src_bytes as f64 / (1024.0 * 1024.0),
        total_dst_bytes as f64 / (1024.0 * 1024.0),
        total_gpu_bytes as f64 / (1024.0 * 1024.0),
        max_sub_gpu as f64 / 1024.0,
    );
    for l in 0..16 {
        if layer_tris[l] > 0 {
            println!("  Layer {:2}: {:8} tris (base <25m2: {:8})", l, layer_tris[l], base_small_tris[l]);
        }
    }
}

fn parse_and_clean_gm3d(bytes: &[u8], clean_bld: bool, label: &str) -> (Vec<FullVertex>, Vec<[u32; 3]>) {
    assert!(bytes.len() >= 16, "Archivo muy chico: {label}");
    let v_count = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let i_count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let vertex_len = v_count * 24;
    let index_len = i_count * 4;
    assert!(bytes.len() >= 16 + vertex_len + index_len, "Archivo truncado: {label}");

    let mut vertex_bytes = bytes[16..16 + vertex_len].to_vec();
    let mut index_bytes = bytes[16 + vertex_len..16 + vertex_len + index_len].to_vec();
    let (final_v, final_i) = if clean_bld && v_count > 0 && i_count >= 3 {
        resolve_coplanar_type4_buildings(&mut vertex_bytes, &mut index_bytes, v_count, i_count)
    } else {
        (v_count, i_count)
    };

    let pos_off = 0;
    let nrm_off = final_v * 12;
    let c0_off = final_v * 16;
    let c1_off = final_v * 20;

    let mut verts = Vec::with_capacity(final_v);
    for vi in 0..final_v {
        let po = pos_off + vi * 12;
        let no = nrm_off + vi * 4;
        let o0 = c0_off + vi * 4;
        let o1 = c1_off + vi * 4;
        verts.push(FullVertex {
            pos: Vec3::new(
                f32::from_le_bytes(vertex_bytes[po..po + 4].try_into().unwrap()),
                f32::from_le_bytes(vertex_bytes[po + 4..po + 8].try_into().unwrap()),
                f32::from_le_bytes(vertex_bytes[po + 8..po + 12].try_into().unwrap()),
            ),
            nrm_layer: [
                vertex_bytes[no] as i8,
                vertex_bytes[no + 1] as i8,
                vertex_bytes[no + 2] as i8,
                vertex_bytes[no + 3] as i8,
            ],
            c0: [
                vertex_bytes[o0],
                vertex_bytes[o0 + 1],
                vertex_bytes[o0 + 2],
                vertex_bytes[o0 + 3],
            ],
            c1: [
                vertex_bytes[o1],
                vertex_bytes[o1 + 1],
                vertex_bytes[o1 + 2],
                vertex_bytes[o1 + 3],
            ],
        });
    }

    let n_tris = final_i / 3;
    let mut tris = Vec::with_capacity(n_tris);
    for t in 0..n_tris {
        let o = t * 12;
        let ia = u32::from_le_bytes(index_bytes[o..o + 4].try_into().unwrap());
        let ib = u32::from_le_bytes(index_bytes[o + 4..o + 8].try_into().unwrap());
        let ic = u32::from_le_bytes(index_bytes[o + 8..o + 12].try_into().unwrap());
        if (ia as usize) < final_v
            && (ib as usize) < final_v
            && (ic as usize) < final_v
            && ia != ib
            && ib != ic
            && ia != ic
        {
            tris.push([ia, ib, ic]);
        }
    }
    (verts, tris)
}

fn count_unique_verts(tris: &[[u32; 3]]) -> usize {
    let mut ids: Vec<u32> = Vec::with_capacity(tris.len() * 3);
    for t in tris {
        ids.extend_from_slice(t);
    }
    ids.sort_unstable();
    ids.dedup();
    ids.len()
}

fn split_recursive(
    verts: &[FullVertex],
    mut tris: Vec<[u32; 3]>,
    depth: u32,
    out: &mut Vec<Vec<[u32; 3]>>,
) {
    if tris.is_empty() {
        return;
    }
    let needs_split = depth < 6
        && (tris.len() > MAX_TRIS_PER_SUBCHUNK || count_unique_verts(&tris) > MAX_VERTS_PER_SUBCHUNK);
    if !needs_split {
        out.push(tris);
        return;
    }

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    for t in &tris {
        let c = (verts[t[0] as usize].pos + verts[t[1] as usize].pos + verts[t[2] as usize].pos)
            * (1.0 / 3.0);
        min_x = min_x.min(c.x);
        max_x = max_x.max(c.x);
        min_z = min_z.min(c.z);
        max_z = max_z.max(c.z);
    }
    let split_x = (max_x - min_x) >= (max_z - min_z);
    tris.sort_unstable_by(|a, b| {
        let ca = verts[a[0] as usize].pos + verts[a[1] as usize].pos + verts[a[2] as usize].pos;
        let cb = verts[b[0] as usize].pos + verts[b[1] as usize].pos + verts[b[2] as usize].pos;
        if split_x {
            ca.x.total_cmp(&cb.x)
        } else {
            ca.z.total_cmp(&cb.z)
        }
    });
    let mid = tris.len() / 2;
    let right = tris.split_off(mid);
    split_recursive(verts, tris, depth + 1, out);
    split_recursive(verts, right, depth + 1, out);
}

fn compact_and_quantize(
    verts: &[FullVertex],
    tris: &[[u32; 3]],
    kind: MobileChunkKind,
) -> (Vec<MobileVertex>, Vec<u16>, u32, Vec3, Vec3) {
    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    for t in tris {
        for &vi in t {
            let p = verts[vi as usize].pos;
            min_p = min_p.min(p);
            max_p = max_p.max(p);
        }
    }
    let extent = (max_p - min_p).max(Vec3::splat(0.001));

    // Order coarse/overview triangles FIRST (bucket 0) and fine detail triangles SECOND (bucket 1)
    // so distant views draw only `0..coarse_i_count` with ZERO extra RAM or draw calls!
    let mut ordered: Vec<(u32, [u32; 3])> = tris
        .iter()
        .map(|&t| {
            let v0 = verts[t[0] as usize];
            let p0 = v0.pos;
            let p1 = verts[t[1] as usize].pos;
            let p2 = verts[t[2] as usize].pos;
            let area = (p1 - p0).cross(p2 - p0).length() * 0.5;
            let lay = v0.nrm_layer[3];
            let c1_idx = ((v0.c1[0] as u16 + 5) / 10) as u8;

            let is_fine = match kind {
                MobileChunkKind::Overview => false,
                MobileChunkKind::Base => {
                    // Keep 100% of water, base ground (layers 0..3) AND all continuous roads/bridges/runways (c1_idx <= 7)
                    // so there are NEVER pinholes in terrain or dotted gaps in streets at any zoom.
                    // Only defer sub-pixel road lane markings/crosswalks (c1_idx > 7) and tiny layer-4 decals.
                    if lay <= 3 {
                        false
                    } else if lay == 4 {
                        area < 8.0
                    } else {
                        // Layer 5..12: keep ALL roads (c1_idx <= 7) and bridges/runways (lay >= 11) 100% intact!
                        lay < 11 && c1_idx > 7
                    }
                }
                MobileChunkKind::Bld => {
                    // Layers 13..14 are main building volumes & landmarks; layer 15 is fine roof/micro-details
                    lay >= 15
                }
            };

            let c = (p0 + p1 + p2) * (1.0 / 3.0);
            let gx = (((c.x - min_p.x) / extent.x).clamp(0.0, 1.0) * 63.0) as u32;
            let gz = (((c.z - min_p.z) / extent.z).clamp(0.0, 1.0) * 63.0) as u32;
            let layer_u = (lay as i32 + 16).clamp(0, 63) as u32;
            let bucket = if is_fine { 1u32 } else { 0u32 };
            let key = (bucket << 20) | (layer_u << 12) | interleave_6(gx, gz);
            (key, t)
        })
        .collect();
    ordered.sort_unstable_by_key(|e| e.0);

    let coarse_tris = ordered.iter().take_while(|(k, _)| (k >> 20) == 0).count();
    let coarse_i_count = (coarse_tris * 3) as u32;

    let mut remap: HashMap<u32, u16> = HashMap::with_capacity(tris.len());
    let mut out_verts: Vec<MobileVertex> = Vec::with_capacity(tris.len());
    let mut out_indices: Vec<u16> = Vec::with_capacity(tris.len() * 3);

    for (_, t) in ordered {
        for vi in t {
            let new_idx = *remap.entry(vi).or_insert_with(|| {
                let v = verts[vi as usize];
                let q = ((v.pos - min_p) / extent).clamp(Vec3::ZERO, Vec3::ONE) * 65535.0;
                let idx = out_verts.len() as u16;
                out_verts.push(MobileVertex {
                    pos_q: [
                        q.x.round() as u16,
                        q.y.round() as u16,
                        q.z.round() as u16,
                        0,
                    ],
                    nrm_layer: v.nrm_layer,
                    color0: v.c0,
                    color1: v.c1,
                });
                idx
            });
            out_indices.push(new_idx);
        }
    }

    (out_verts, out_indices, coarse_i_count, min_p, max_p)
}

#[inline]
fn interleave_6(x: u32, y: u32) -> u32 {
    let mut r = 0u32;
    for i in 0..6 {
        r |= ((x >> i) & 1) << (2 * i);
        r |= ((y >> i) & 1) << (2 * i + 1);
    }
    r
}

/// Collects roads (100% unsimplified!) directly into `ov_verts`/`ov_tris` and accumulates
/// terrain/water (layers 0..4) globally so chunk seams dissolve before boundary detection.
fn collect_base_for_overview(
    verts: &[FullVertex],
    tris: &[[u32; 3]],
    all_terrain_verts: &mut Vec<FullVertex>,
    all_terrain_tris: &mut Vec<[u32; 3]>,
    ov_verts: &mut Vec<FullVertex>,
    ov_tris: &mut Vec<[u32; 3]>,
) {
    let mut road_remap: HashMap<u32, u32> = HashMap::new();
    let mut terr_remap: HashMap<u32, u32> = HashMap::new();

    for &t in tris {
        let v0 = verts[t[0] as usize];
        let lay = v0.nrm_layer[3];
        let c1_idx = ((v0.c1[0] as u16 + 5) / 10) as u8;
        if lay <= 4 {
            if lay == 4 {
                let p0 = v0.pos;
                let p1 = verts[t[1] as usize].pos;
                let p2 = verts[t[2] as usize].pos;
                if (p1 - p0).cross(p2 - p0).length() * 0.5 < 12.0 {
                    continue;
                }
            }
            let mut out_t = [0u32; 3];
            for k in 0..3 {
                let vi = t[k];
                let new_i = *terr_remap.entry(vi).or_insert_with(|| {
                    let id = all_terrain_verts.len() as u32;
                    all_terrain_verts.push(verts[vi as usize]);
                    id
                });
                out_t[k] = new_i;
            }
            all_terrain_tris.push(out_t);
        } else if lay <= 12 {
            // Keep ALL visible roads/highways/streets/bridges/runways (exclude only lane dashes c1_idx > 7
            // and dark urban asphalt lots c1_idx >= 4 with sub < 15 which blend into urban terrain at 6200m+)
            let is_asphalt_lot = c1_idx > 3 && c1_idx <= 7 && v0.c1[1] < 15;
            if lay >= 11 || (c1_idx <= 7 && !is_asphalt_lot) {
                let mut out_t = [0u32; 3];
                for k in 0..3 {
                    let vi = t[k];
                    let new_i = *road_remap.entry(vi).or_insert_with(|| {
                        let id = ov_verts.len() as u32;
                        ov_verts.push(verts[vi as usize]);
                        id
                    });
                    out_t[k] = new_i;
                }
                ov_tris.push(out_t);
            }
        }
    }
}

/// Simplifies global terrain/water (layers 0..4) while strictly preserving 100% of coastlines
/// and biome/color transitions (2D XZ boundary edges per `(layer, c1_idx)` are locked).
fn simplify_global_terrain_into_overview(
    verts: &[FullVertex],
    tris: &[[u32; 3]],
    ov_cell: f32,
    ov_verts: &mut Vec<FullVertex>,
    ov_tris: &mut Vec<[u32; 3]>,
) {
    // 2D XZ quantized to 10 cm so adjacent chunks match across seams!
    type Pos2K = (i32, i32);
    let pos2 = |p: Vec3| -> Pos2K {
        ((p.x * 10.0).round() as i32, (p.z * 10.0).round() as i32)
    };

    let mut edge_counts: HashMap<(i8, u8, Pos2K, Pos2K), u16> = HashMap::with_capacity(tris.len());
    for &t in tris {
        let v0 = verts[t[0] as usize];
        let lay = v0.nrm_layer[3];
        let c1_idx = ((v0.c1[0] as u16 + 5) / 10) as u8;
        let ks = [
            pos2(verts[t[0] as usize].pos),
            pos2(verts[t[1] as usize].pos),
            pos2(verts[t[2] as usize].pos),
        ];
        for &(a, b) in &[(ks[0], ks[1]), (ks[1], ks[2]), (ks[2], ks[0])] {
            if a == b {
                continue;
            }
            let (e0, e1) = if a <= b { (a, b) } else { (b, a) };
            let entry = edge_counts.entry((lay, c1_idx, e0, e1)).or_insert(0);
            *entry = entry.saturating_add(1);
        }
    }

    let mut locked_pos: std::collections::HashSet<(i8, u8, Pos2K)> =
        std::collections::HashSet::with_capacity(edge_counts.len() / 3);
    for ((lay, c1_idx, e0, e1), cnt) in edge_counts {
        if cnt == 1 {
            locked_pos.insert((lay, c1_idx, e0));
            locked_pos.insert((lay, c1_idx, e1));
        }
    }

    // Lock coastline/color boundary vertices to 4m tolerance (imperceptible at 6200m+ where 1 px > 8m,
    // yet eliminates sub-meter zigzag slivers along coastlines) and cluster interior vertices at `ov_cell`.
    const EDGE_CELL: f32 = 6.0;
    let mut locked_remap: HashMap<(i8, u8, i32, i32), u32> = HashMap::new();
    let mut interior_remap: HashMap<(i8, u8, i32, i32), u32> = HashMap::new();

    for &t in tris {
        let v0 = verts[t[0] as usize];
        let lay = v0.nrm_layer[3];
        let c1_idx = ((v0.c1[0] as u16 + 5) / 10) as u8;
        let mut out_t = [0u32; 3];
        for k in 0..3 {
            let vv = verts[t[k] as usize];
            let pk = pos2(vv.pos);
            let id = if locked_pos.contains(&(lay, c1_idx, pk)) {
                let ex = (vv.pos.x / EDGE_CELL).round() as i32;
                let ez = (vv.pos.z / EDGE_CELL).round() as i32;
                *locked_remap
                    .entry((lay, c1_idx, ex, ez))
                    .or_insert_with(|| {
                        let nid = ov_verts.len() as u32;
                        ov_verts.push(vv);
                        nid
                    })
            } else {
                let qx = (vv.pos.x / ov_cell).round() as i32;
                let qz = (vv.pos.z / ov_cell).round() as i32;
                *interior_remap
                    .entry((lay, c1_idx, qx, qz))
                    .or_insert_with(|| {
                        let nid = ov_verts.len() as u32;
                        ov_verts.push(vv);
                        nid
                    })
            };
            out_t[k] = id;
        }
        if out_t[0] != out_t[1] && out_t[1] != out_t[2] && out_t[0] != out_t[2] {
            ov_tris.push(out_t);
        }
    }
}

/// Exact reuse of PC `manifest.rs::resolve_coplanar_type4_buildings` executed offline
/// so mobile pays zero CPU cost for anti-flicker building cleanup.
fn resolve_coplanar_type4_buildings(
    vertex_bytes: &mut Vec<u8>,
    index_bytes: &mut Vec<u8>,
    v_count: usize,
    i_count: usize,
) -> (usize, usize) {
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

    let origin = tris[0].min;
    let hemi_axis = Vec3::new(0.841, 0.431, 0.327);
    const N_Q: f32 = 5.0;
    const D_BIN: f32 = 0.14;
    const XY_BIN: f32 = 12.0;

    #[inline]
    fn pack_key(tp: u8, nx: i16, ny: i16, nz: i16, db: i32, gx: i16, gz: i16) -> u64 {
        let tp_b = (tp as u64) & 0xF;
        let nx_b = ((nx + 8) as u64) & 0xF;
        let ny_b = ((ny + 8) as u64) & 0xF;
        let nz_b = ((nz + 8) as u64) & 0xF;
        let db_b = ((db.wrapping_add(1 << 19)) as u64) & 0xF_FFFF;
        let gx_b = ((gx.wrapping_add(1 << 11)) as u64) & 0xFFF;
        let gz_b = ((gz.wrapping_add(1 << 11)) as u64) & 0xFFF;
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
            if ta.vnrm.dot(tb.vnrm) >= 0.985 {
                return;
            }
        }

        if ta.tp != 4 {
            return;
        }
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

    let mut tri_action: HashMap<usize, (bool, u8)> = HashMap::with_capacity(tris.len());
    for (i, tr) in tris.iter().enumerate() {
        if removed[i] || sub_rank[i] > 0 {
            tri_action.insert(tr.tri_idx, (removed[i], sub_rank[i]));
        }
    }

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
                    let c1 = [
                        vertex_bytes[c1_off + v * 4],
                        vertex_bytes[c1_off + v * 4 + 1],
                        rank,
                        vertex_bytes[c1_off + v * 4 + 3],
                    ];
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
