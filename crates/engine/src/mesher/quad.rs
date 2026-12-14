//! Per-corner and per-quad helpers for the mesher: ambient occlusion, corner light, the greedy merge key
//! and writing a finished quad. Invariant: a key holds everything that must match for two faces to merge.

use crate::block::{BlockId, OPAQUE};
/// Classic voxel AO: two occluding sides fully darken the corner regardless of the diagonal.
#[inline]
fn ao(side1: bool, side2: bool, corner: bool) -> u32 {
    if side1 && side2 {
        0
    } else {
        3 - (side1 as u32 + side2 as u32 + corner as u32)
    }
}

/// The merge key: 4 corners of `CORNER_BITS` (AO 2 bits, light 8 bits, then 2 bits only a liquid corner uses:
/// the high bits of its drop, `water.rs`), then 12-bit layer, cutout, liquid, translucent, flag.
pub(super) const CORNER_BITS: usize = 12;
pub(super) const KEY_LAYER: usize = 4 * CORNER_BITS;
pub(super) const KEY_CUTOUT: usize = KEY_LAYER + 12;
pub(super) const KEY_LIQUID: usize = KEY_CUTOUT + 1;
pub(super) const KEY_TRANSLUCENT: usize = KEY_LIQUID + 1;
pub(super) const KEY_FLAG: u64 = 1 << 63;

pub struct MeshOutput {
    /// The vertices, opaque quads first, then cutout, liquid, translucent; then one `u32` per vertex
    /// (`[light, paint | (layer >> 9) << 5, r | g << 4, b | sky_tint << 4]`, little-endian) in the same order.
    pub verts: Vec<u32>,
    pub opaque_quads: u32,
    pub cutout_quads: u32,
    pub liquid_quads: u32,
    pub translucent_quads: u32,
    /// The shaped list (`shaped.rs`): opaque quads, then cutout, then translucent, three `u32` a vertex.
    pub shaped: Vec<u32>,
    pub shaped_opaque: u32,
    pub shaped_cutout: u32,
    pub shaped_translucent: u32,
    /// Far-LOD leaf cards (`mesher/foliage.rs`, GFX-LEAF): fewer, larger cards for canopies past 64 blocks.
    pub shaped_far: Vec<u32>,
}

#[cfg(test)]
impl MeshOutput {
    pub fn vertex_count(&self) -> usize {
        (self.opaque_quads + self.cutout_quads + self.liquid_quads + self.translucent_quads) as usize * 4
    }

    /// The light byte of vertex `i`.
    pub fn light(&self, i: usize) -> u8 {
        self.verts[self.vertex_count() + i] as u8
    }

    /// The packed RGB block-light and stained-glass sky tint word (`r:4 | g:4 | b:4 | sky_tint:4`) of vertex `i`.
    pub fn light_rgb(&self, i: usize) -> u16 {
        (self.verts[self.vertex_count() + i] >> 16) as u16
    }

    /// The paint palette index (`0..=16`) of vertex `i`.
    pub fn paint(&self, i: usize) -> u8 {
        ((self.verts[self.vertex_count() + i] >> 8) as u8) & 31
    }

    /// The 12-bit texture array layer (`0..=4095`) of non-liquid vertex `i`.
    pub fn layer(&self, i: usize) -> u16 {
        let lo = (self.verts[i] >> 23) as u16;
        let hi = (((self.verts[self.vertex_count() + i] >> 8) as u8) >> 5) as u16;
        lo | (hi << 9)
    }
}

pub(super) fn corners_of(key: u64) -> [u32; 4] {
    std::array::from_fn(|i| (key >> (i * CORNER_BITS)) as u32 & ((1 << CORNER_BITS) - 1))
}

/// AO | light << 2 for the face corner towards (`du`, `dv`) of air cell `q`. The light is the
/// average of the non-opaque cells among `q`, its two sides and the diagonal between them (the
/// diagonal only when a side is open), sky and block light each rounded to a nibble.
#[inline]
pub(super) fn corner(pad: &[BlockId], light: &[u8], q: usize, du: isize, dv: isize) -> u32 {
    let at = |off: isize| (q as isize + off) as usize;
    let (side1, side2, diag) = (at(du), at(dv), at(du + dv));
    let (o1, o2, od) = (OPAQUE[pad[side1] as usize], OPAQUE[pad[side2] as usize], OPAQUE[pad[diag] as usize]);
    let (mut sky, mut block, mut n) = (0u32, 0u32, 0u32);
    for (cell, open) in [(q, true), (side1, !o1), (side2, !o2), (diag, !(od || (o1 && o2)))] {
        if open {
            sky += u32::from(light[cell] & 15);
            block += u32::from(light[cell] >> 4);
            n += 1;
        }
    }
    let l = ((sky + n / 2) / n) | (((block + n / 2) / n) << 4);
    ao(o1, o2, od) | (l << 2)
}

/// Averages the RGB block light and stained-glass sky tint across the open corner cells around `q` (GFX-RGB).
#[inline]
pub(super) fn corner_rgb(pad: &[BlockId], rgb: &[u16], q: usize, du: isize, dv: isize) -> u16 {
    let at = |off: isize| (q as isize + off) as usize;
    let (side1, side2, diag) = (at(du), at(dv), at(du + dv));
    let (o1, o2, od) = (OPAQUE[pad[side1] as usize], OPAQUE[pad[side2] as usize], OPAQUE[pad[diag] as usize]);
    let (mut sr, mut sg, mut sb, mut n) = (0u32, 0u32, 0u32, 0u32);
    let mut tint = 0u16;
    for (cell, open) in [(q, true), (side1, !o1), (side2, !o2), (diag, !(od || (o1 && o2)))] {
        if open {
            let v = rgb[cell];
            let c = v & 0x0FFF;
            if c != 0 {
                sr += u32::from(c & 15);
                sg += u32::from((c >> 4) & 15);
                sb += u32::from((c >> 8) & 15);
                n += 1;
            }
            if tint == 0 {
                tint = v >> 12;
            }
        }
    }
    let colour = if let Some(r) = (sr + n / 2).checked_div(n) {
        let g = (sg + n / 2) / n;
        let b = (sb + n / 2) / n;
        (r.min(15) as u16) | ((g.min(15) as u16) << 4) | ((b.min(15) as u16) << 8)
    } else {
        0
    };
    colour | (tint << 12)
}

/// How far the quad at (bu, bv) of a slice's `n` × `n` mask of `(key, paint, rgb_corners)` entries merges along u, then v
/// (only where its corners' AO, light and RGB stay the same that way and neither cell is marked in `no_merge`), clearing
/// the cells it covers. Returns (width, height).
pub(super) fn grow(
    mask: &mut [(u64, u8, u64)],
    no_merge: &[u32],
    (bu, bv): (usize, usize),
    n: usize,
) -> (usize, usize) {
    let blocked = |u: usize, v: usize| !no_merge.is_empty() && (no_merge[v] >> u) & 1 != 0;
    if blocked(bu, bv) {
        mask[bu + bv * n] = (0, 0, 0);
        return (1, 1);
    }
    let entry = mask[bu + bv * n];
    let [c00, c10, c11, c01] = corners_of(entry.0);
    let [r00, r10, r11, r01] = [entry.2 as u16, (entry.2 >> 16) as u16, (entry.2 >> 32) as u16, (entry.2 >> 48) as u16];
    let mut w = 1;
    if c00 == c10 && c01 == c11 && r00 == r10 && r01 == r11 {
        while bu + w < n && !blocked(bu + w, bv) && mask[bu + w + bv * n] == entry {
            w += 1;
        }
    }
    let mut h = 1;
    if c00 == c01 && c10 == c11 && r00 == r01 && r10 == r11 {
        while bv + h < n && (0..w).all(|k| !blocked(bu + k, bv + h) && mask[bu + k + (bv + h) * n] == entry) {
            h += 1;
        }
    }
    for dv in 0..h {
        mask[bu + (bv + dv) * n..bu + w + (bv + dv) * n].fill((0, 0, 0));
    }
    (w, h)
}

pub(super) fn emit_quad(
    (out, lights): (&mut Vec<u32>, &mut Vec<u32>),
    face: usize,
    (d, u, v): (usize, usize, usize),
    plane: u32,
    (bu, bv): (u32, u32),
    (w, h): (u32, u32),
    (key, paint, rgb_corners): (u64, u8, u64),
) {
    let layer = (key >> KEY_LAYER) as u32 & 0xFFF; // for a liquid quad: kind and direction, then its ice (`water.rs`)
    let (lo, attr) = if key & (1 << KEY_LIQUID) != 0 {
        (layer & 31, (layer >> 5) as u8)
    } else {
        (layer & 0x1FF, (paint & 31) | (((layer >> 9) as u8) << 5))
    };
    let corner = corners_of(key);
    let corners = [(bu, bv), (bu + w, bv), (bu + w, bv + h), (bu, bv + h)];
    let mut vs = [0u32; 4];
    let mut ls = [0u32; 4];
    let mut bright = [0u32; 4];
    for i in 0..4 {
        let mut c = [0u32; 3];
        c[d] = plane;
        c[u] = corners[i].0;
        c[v] = corners[i].1;
        let (a, l) = (corner[i] & 3, (corner[i] >> 2) as u8);
        let low = lo | (corner[i] >> 10) << 5; // a liquid vertex's layer bits hold its drop's high bits
        vs[i] = c[0] | (c[1] << 6) | (c[2] << 12) | ((face as u32) << 18) | (a << 21) | (low << 23);
        let rgb = ((rgb_corners >> (i * 16)) & 0xFFFF) as u32;
        ls[i] = u32::from(l) | (u32::from(attr) << 8) | (rgb << 16);
        bright[i] = a * 16 + u32::from((l & 15).max(l >> 4));
    }
    // Split the quad along the brighter diagonal to avoid the anisotropic AO and light seam.
    if bright[0] + bright[2] < bright[1] + bright[3] {
        out.extend_from_slice(&[vs[1], vs[2], vs[3], vs[0]]);
        lights.extend_from_slice(&[ls[1], ls[2], ls[3], ls[0]]);
    } else {
        out.extend_from_slice(&vs);
        lights.extend_from_slice(&ls);
    }
}
