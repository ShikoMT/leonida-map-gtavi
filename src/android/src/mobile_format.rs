//! Compact mobile 3D geometry format (`LM3M`) for Leonida Map Android.
//!
//! Layout inside each `.lm3m.lz4` (decompressed):
//! - Header (40 bytes):
//!   - magic: [u8; 4] = b"LM3M"
//!   - version: u32 = 1
//!   - v_count: u32 (always <= 65535 so indices are u16)
//!   - i_count: u32
//!   - min: [f32; 3] (12 bytes)
//!   - extent: [f32; 3] (12 bytes, max - min clamped >= 0.001)
//! - Vertices: `v_count` interleaved `MobileVertex` (20 bytes each)
//! - Indices: `i_count` x `u16` (2 bytes each, padded to 4-byte boundary)

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use serde::{Deserialize, Serialize};

pub const LM3M_MAGIC: &[u8; 4] = b"LM3M";
pub const LM3M_VERSION: u32 = 1;
pub const LM3M_HEADER_LEN: usize = 40;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct MobileVertex {
    /// 16-bit normalized position inside `[min, min + extent]`. `w` is 0.
    pub pos_q: [u16; 4],
    /// Signed 8-bit normal xyz + map layer w (exact match to GM3D).
    pub nrm_layer: [i8; 4],
    /// Baked color0 (Unorm8x4).
    pub color0: [u8; 4],
    /// Material/type/subrank flags color1 (Uint8x4).
    pub color1: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MobileChunkKind {
    Overview,
    Base,
    Bld,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobileChunkMeta {
    pub id: u32,
    pub kind: MobileChunkKind,
    pub file: String,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub v_count: u32,
    pub i_count: u32,
    /// Prefix of `indices` containing coarse/overview triangles (drawn at far zoom with zero extra RAM).
    #[serde(default)]
    pub coarse_i_count: u32,
    pub gpu_bytes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MobileManifest {
    pub version: u32,
    pub base_count: usize,
    pub bld_count: usize,
    pub total_vertices: u64,
    pub total_triangles: u64,
    pub chunks: Vec<MobileChunkMeta>,
}

pub struct DecodedMobileChunk {
    pub id: u32,
    pub kind: MobileChunkKind,
    pub min: Vec3,
    pub max: Vec3,
    pub extent: Vec3,
    pub v_count: u32,
    pub i_count: u32,
    pub coarse_i_count: u32,
    pub vertex_bytes: Vec<u8>,
    pub index_bytes: Vec<u8>,
}

pub fn encode_lm3m_lz4(
    min: Vec3,
    max: Vec3,
    vertices: &[MobileVertex],
    indices: &[u16],
) -> Vec<u8> {
    let extent = (max - min).max(Vec3::splat(0.001));
    let v_bytes = bytemuck::cast_slice::<MobileVertex, u8>(vertices);
    let i_bytes = bytemuck::cast_slice::<u16, u8>(indices);
    let pad = (4 - (i_bytes.len() % 4)) % 4;
    let total = LM3M_HEADER_LEN + v_bytes.len() + i_bytes.len() + pad;
    let mut raw = Vec::with_capacity(total);

    raw.extend_from_slice(LM3M_MAGIC);
    raw.extend_from_slice(&LM3M_VERSION.to_le_bytes());
    raw.extend_from_slice(&(vertices.len() as u32).to_le_bytes());
    raw.extend_from_slice(&(indices.len() as u32).to_le_bytes());
    for v in min.to_array() {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    for v in extent.to_array() {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    raw.extend_from_slice(v_bytes);
    raw.extend_from_slice(i_bytes);
    for _ in 0..pad {
        raw.push(0);
    }

    lz4_flex::compress_prepend_size(&raw)
}

pub fn decode_lm3m_lz4(compressed: &[u8], meta: &MobileChunkMeta) -> Result<DecodedMobileChunk, String> {
    let raw = lz4_flex::decompress_size_prepended(compressed)
        .map_err(|e| format!("Error descomprimiendo {}: {e}", meta.file))?;
    if raw.len() < LM3M_HEADER_LEN {
        return Err(format!("Header LM3M truncado en {}", meta.file));
    }
    if &raw[0..4] != LM3M_MAGIC {
        return Err(format!("Magic LM3M invalido en {}", meta.file));
    }
    let v_count = u32::from_le_bytes(raw[8..12].try_into().unwrap());
    let i_count = u32::from_le_bytes(raw[12..16].try_into().unwrap());
    let min = Vec3::new(
        f32::from_le_bytes(raw[16..20].try_into().unwrap()),
        f32::from_le_bytes(raw[20..24].try_into().unwrap()),
        f32::from_le_bytes(raw[24..28].try_into().unwrap()),
    );
    let extent = Vec3::new(
        f32::from_le_bytes(raw[28..32].try_into().unwrap()),
        f32::from_le_bytes(raw[32..36].try_into().unwrap()),
        f32::from_le_bytes(raw[36..40].try_into().unwrap()),
    );

    let v_len = v_count as usize * std::mem::size_of::<MobileVertex>();
    let i_len = i_count as usize * 2;
    let i_padded = (i_len + 3) & !3;
    if raw.len() < LM3M_HEADER_LEN + v_len + i_len {
        return Err(format!(
            "Datos LM3M truncados en {}: {} < {}",
            meta.file,
            raw.len(),
            LM3M_HEADER_LEN + v_len + i_len
        ));
    }

    let vertex_bytes = raw[LM3M_HEADER_LEN..LM3M_HEADER_LEN + v_len].to_vec();
    let mut index_bytes = Vec::with_capacity(i_padded);
    index_bytes.extend_from_slice(&raw[LM3M_HEADER_LEN + v_len..LM3M_HEADER_LEN + v_len + i_len]);
    while index_bytes.len() < i_padded {
        index_bytes.push(0);
    }

    Ok(DecodedMobileChunk {
        id: meta.id,
        kind: meta.kind,
        min,
        max: Vec3::from_array(meta.max),
        extent,
        v_count,
        i_count,
        coarse_i_count: if meta.coarse_i_count > 0 && meta.coarse_i_count <= i_count {
            meta.coarse_i_count
        } else {
            i_count
        },
        vertex_bytes,
        index_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lm3m_lz4_roundtrip_preserves_geometry() {
        let min = Vec3::new(-100.0, 0.0, -200.0);
        let max = Vec3::new(300.0, 50.0, 200.0);
        let verts = [
            MobileVertex {
                pos_q: [0, 0, 0, 0],
                nrm_layer: [0, 127, 0, 3],
                color0: [255, 128, 64, 255],
                color1: [10, 0, 0, 0],
            },
            MobileVertex {
                pos_q: [65535, 32768, 65535, 0],
                nrm_layer: [0, 127, 0, 14],
                color0: [100, 150, 200, 255],
                color1: [40, 2, 1, 0],
            },
            MobileVertex {
                pos_q: [1000, 2000, 3000, 0],
                nrm_layer: [127, 0, 0, 5],
                color0: [10, 20, 30, 255],
                color1: [20, 1, 0, 0],
            },
        ];
        let indices: [u16; 3] = [0, 1, 2];
        let encoded = encode_lm3m_lz4(min, max, &verts, &indices);
        let meta = MobileChunkMeta {
            id: 7,
            kind: MobileChunkKind::Bld,
            file: "bld/test.lm3m.lz4".into(),
            min: min.to_array(),
            max: max.to_array(),
            v_count: 3,
            i_count: 3,
            coarse_i_count: 3,
            gpu_bytes: 66,
        };
        let dec = decode_lm3m_lz4(&encoded, &meta).unwrap();
        assert_eq!(dec.id, 7);
        assert_eq!(dec.v_count, 3);
        assert_eq!(dec.i_count, 3);
        assert_eq!(dec.vertex_bytes.len(), 3 * std::mem::size_of::<MobileVertex>());
        assert_eq!(dec.index_bytes.len(), 8); // 3*2=6 padded to 8 (4-byte aligned for wgpu!)
    }
}
