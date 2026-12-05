//! Leaves as cards: each leaf block of the chunk becomes a few cutout cards of leaves in the shaped list
//! (`shaped.rs`), not a cube and not one smooth mass. Cards overlap their neighbours, stray a little from the grid
//! and lie as the species' leaves do (`style.rs`: clumps facing out, flat sprays, hanging curtains, arching fronds),
//! so a crown has a ragged edge and gaps, and the branches inside show through them. Their light comes from the
//! crown's shape, not the card's: the normal points out of the crown (the open cells around the leaf), so a crown is
//! lit as one rounded volume, and a leaf deep inside it is shaded. Cards are drawn from both sides.
//!
//! Invariants: a leaf block's cards depend only on the blocks within `TreeGrid::REACH` of it (`tree_grid.rs`) and its world cell
//! (their scatter is a hash of it), so they are the same whichever chunk was meshed before; each chunk draws its own
//! leaves' cards and no others. To give a leaf block its own look: a row in `style.rs`.

use super::shaped::{pack, Shaped, Vert, KIND_CARD};
use super::tree_grid::{TreeGrid, STEP_Y, STEP_Z};
use super::{pidx, N};
use crate::block::{is_leaves, BlockId, ALT_TEX, FACE_TEX, PALM_LOG};
use crate::math::hash3;

mod phenology;
mod season;
mod style;
pub use season::{pack_foliage, pack_ground, season_layers, sheds_litter, species_of};
pub use style::{style_of, Lie, Style};

const SEED: u32 = 0x1EAF_CA2D;
/// How far round a leaf the crown's shape is read, in blocks.
const WINDOW: i32 = 2;
/// Far-LOD card scale (> 64 blocks from camera): fewer, larger cards keep the crown silhouette intact (GFX-LEAF).
const FAR_SCALE: f32 = 1.55;
const FACES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

/// Every leaf block of the chunk as cards, into `out`'s cutout list. `origin` is the chunk's lowest world block.
pub fn mesh_leaves(g: &TreeGrid, light: &[u8], origin: [i32; 3], out: &mut Shaped) {
    for y in 0..N as i32 {
        for z in 0..N as i32 {
            for x in 0..N as i32 {
                let b = g.at(x, y, z);
                if is_leaves(b) {
                    leaf(g, light, origin, [x, y, z], b, out);
                }
            }
        }
    }
}

/// What a leaf sees round it: its open faces, the way out of its crown, and how deep in it it is (0..1).
struct Around {
    open: usize,
    out: [f32; 3],
    depth: f32,
}

/// `around` for a leaf in the chunk (so its window lies in the grid), reading the grid's tree mask row by row.
fn around(g: &TreeGrid, c: [i32; 3]) -> Around {
    let centre = TreeGrid::index(c[0], c[1], c[2]);
    let tree = |d: [i32; 3]| {
        let off = d[1] as isize * STEP_Y as isize + d[2] as isize * STEP_Z as isize + d[0] as isize;
        g.tree_at((centre as isize + off) as usize)
    };
    let (mut o, mut full) = ([0f32; 3], 0u32);
    for dy in -WINDOW..=WINDOW {
        for dz in -WINDOW..=WINDOW {
            let row = TreeGrid::index(c[0] - WINDOW, c[1] + dy, c[2] + dz);
            for (k, dx) in (-WINDOW..=WINDOW).enumerate() {
                if g.tree_at(row + k) {
                    full += u32::from(dx != 0 || dy != 0 || dz != 0);
                } else {
                    let d2 = (dx * dx + dy * dy + dz * dz) as f32;
                    o[0] += dx as f32 / d2;
                    o[1] += dy as f32 / d2;
                    o[2] += dz as f32 / d2;
                }
            }
        }
    }
    let len = dot(o, o).sqrt();
    let out = if len < 0.3 { unit([o[0], o[1] + 0.3, o[2]]) } else { o.map(|v| v / len) };
    let side = (2 * WINDOW + 1) as f32;
    Around { open: FACES.iter().filter(|&&d| !tree(d)).count(), out, depth: full as f32 / (side * side * side - 1.0) }
}

#[inline(never)]
fn leaf(g: &TreeGrid, light: &[u8], origin: [i32; 3], c: [i32; 3], b: BlockId, out: &mut Shaped) {
    let a = around(g, c);
    let st = style_of(b);
    let count = if a.open == 0 { st.buried } else { st.cards };
    let w = [origin[0] + c[0], origin[1] + c[1], origin[2] + c[2]];
    let card = Card {
        cell: c,
        light: light[pidx(c[0] as usize + 1, c[1] as usize + 1, c[2] as usize + 1)],
        occlusion: (7.0 - ((a.depth - 0.3).max(0.0) * 9.0)).round().clamp(1.0, 7.0) as u32,
        lit: unit([a.out[0] * 0.75, a.out[1] * 0.75 + 0.25, a.out[2] * 0.75]),
        layer: (leaf_layer(b, w) & 0x7FF) | (u16::from(species_of(b)) << 11),
    };
    if st.lie == Lie::Fronds {
        let crown = palm_crown(g, c);
        card.palm_fronds(&st, a.out, crown, w, out);
        return;
    }
    for k in 0..count {
        let h = hash3(SEED ^ k.wrapping_mul(0x9E37_79B9), w[0], w[1], w[2]);
        let h2 = hash3(h, w[2], w[0], w[1]);
        card.flat(&st, a.out, h, h2, 1.0, false, out);
        // Far-LOD canopy: skip buried blocks and half of dense crown faces/edges (open <= 2 with high depth),
        // emitting one larger card per kept exposed block so distant crowns keep their silhouette at ~1/4..1/5 the vertices.
        if k == 0 && (a.open >= 3 || (a.open > 0 && (a.depth <= 0.40 || ((w[0] + w[1] + w[2]) & 1) == 0))) {
            card.flat(&st, a.out, h, h2, FAR_SCALE, true, out);
        }
    }
}

/// A value in -1..=1 from five bits of `h` (`i` picks which).
fn r(h: u32, i: u32) -> f32 {
    ((h >> (i * 5)) & 31) as f32 / 31.0 * 2.0 - 1.0
}

/// What a leaf block's cards share.
struct Card {
    cell: [i32; 3],
    light: u8,
    occlusion: u32,
    lit: [f32; 3],
    layer: u16,
}

impl Card {
    /// One flat card: clumps and sprays turn round their normal; hanging ones stay upright.
    #[allow(clippy::too_many_arguments)]
    fn flat(&self, st: &Style, out_dir: [f32; 3], h: u32, h2: u32, scale: f32, far: bool, out: &mut Shaped) {
        let mut centre = [0.5 + r(h, 0) * st.stray, 0.5 + r(h, 1) * st.stray, 0.5 + r(h, 2) * st.stray];
        let half = (st.size * scale * 0.5 * (1.0 + r(h, 3) * 0.15)).min(1.55);
        let jit = [r(h2, 0), r(h2, 1), r(h2, 2)];
        let (right, up, hh) = match st.lie {
            Lie::Hanging => {
                let (s, c) = (r(h, 4) * std::f32::consts::PI).sin_cos();
                centre[1] -= 0.3;
                ([c, 0.0, s], [0.0, 1.0, 0.0], (half * 1.4).min(1.50))
            }
            lie => {
                let n = if lie == Lie::Sprays {
                    unit([out_dir[0] * st.tilt + jit[0] * 0.2, 1.0, out_dir[2] * st.tilt + jit[2] * 0.2])
                } else {
                    unit(std::array::from_fn(|k| out_dir[k] + jit[k] * st.tilt))
                };
                let (e1, e2) = across(n);
                let (s, c) = (r(h, 4) * std::f32::consts::PI).sin_cos();
                let right = std::array::from_fn(|k| e1[k] * c + e2[k] * s);
                (right, cross(n, right), half)
            }
        };
        let at = |su: f32, sv: f32| std::array::from_fn(|k| centre[k] + right[k] * su * half + up[k] * sv * hh);
        let span = st.size * scale;
        let q = [(0, 0, at(-1.0, -1.0)), (1, 0, at(1.0, -1.0)), (1, 2, at(1.0, 1.0)), (0, 2, at(-1.0, 1.0))];
        let verts = q.map(|(u, v, p)| self.vert(p, u, v, h2, span));
        if far {
            out.packed_far(verts, self.layer);
        } else {
            out.packed(true, verts, self.layer);
        }
    }

    /// Palm fronds for one `PALM_FRONDS` block: when near a palm trunk's crown (`crown`), anchored directly into the
    /// trunk's crown hub and aligned radially along its arching arms with rolled 3D cross-sections; otherwise a
    /// standalone fallback. Also writes single-segment wider fronds into `out.leaves_far` for canopies past 64 blocks.
    fn palm_fronds(&self, st: &Style, out_dir: [f32; 3], crown: Option<[f32; 3]>, w: [i32; 3], out: &mut Shaped) {
        let Some(hub) = crown else {
            for k in 0..st.cards {
                let h = hash3(SEED ^ k.wrapping_mul(0x9E37_79B9), w[0], w[1], w[2]);
                let h2 = hash3(h, w[2], w[0], w[1]);
                self.frond_fallback(st, out_dir, h, h2, k == 0, out);
            }
            return;
        };
        let rel = [0.5 - hub[0], 0.5 - hub[1], 0.5 - hub[2]];
        let dist = (rel[0] * rel[0] + rel[2] * rel[2]).sqrt();
        if dist < 0.5 {
            // Crown cap directly atop the trunk: a 6-frond rosette emerging from inside the crown hub in all directions.
            let h0 = hash3(SEED, w[0], w[1], w[2]);
            let az0 = r(h0, 0) * std::f32::consts::PI;
            for k in 0..6u32 {
                let h = hash3(SEED ^ k.wrapping_mul(0x9E37_79B9), w[0], w[1], w[2]);
                let h2 = hash3(h, w[2], w[0], w[1]);
                let yaw = az0 + k as f32 * (std::f32::consts::TAU / 6.0) + r(h, 4) * 0.18;
                let (s, c) = yaw.sin_cos();
                let f = [c, 0.0, s];
                let lift = 0.5 + 0.5 * r(h2, 3).abs();
                let reach = 1.65 + r(h, 3) * 0.22;
                let p0 = [hub[0] - f[0] * 0.22, hub[1] - 0.10, hub[2] - f[2] * 0.22];
                let p1 = [hub[0] + f[0] * (reach * 0.52), hub[1] + 0.65 + lift * 0.20, hub[2] + f[2] * (reach * 0.52)];
                let p2 = [hub[0] + f[0] * reach, hub[1] + 0.25 - lift * 0.22, hub[2] + f[2] * reach];
                let roll = if k % 2 == 0 { 0.38 } else { -0.38 };
                self.emit_frond(f, roll, [p0, p1, p2], [0.28, 0.50, 0.20], reach, h2, k % 2 == 0, out);
            }
            return;
        }
        let base_yaw = rel[2].atan2(rel[0]);
        for k in 0..st.cards {
            let h = hash3(SEED ^ k.wrapping_mul(0x9E37_79B9), w[0], w[1], w[2]);
            let h2 = hash3(h, w[2], w[0], w[1]);
            let spread = if k % 2 == 0 { -1.0 } else { 1.0 };
            let lift = st.tilt * (0.5 + 0.5 * r(h2, 3).abs());
            if dist <= 1.85 {
                // Inner frond ring: root directly inside the trunk crown hub and arch smoothly through this block.
                let yaw = base_yaw + spread * 0.13 + r(h, 4) * 0.09;
                let (s, c) = yaw.sin_cos();
                let f = [c, 0.0, s];
                let p0 = [hub[0] - f[0] * 0.15, hub[1] - 0.05, hub[2] - f[2] * 0.15];
                let p1 = [0.5 + f[0] * 0.35, 0.5 + 0.22 + lift * 0.18, 0.5 + f[2] * 0.35];
                let out_len = 1.40 + r(h, 3) * 0.22;
                let p2 = [0.5 + f[0] * out_len, 0.5 - 0.12 - lift * 0.28, 0.5 + f[2] * out_len];
                let span = dist + out_len;
                self.emit_frond(f, spread * 0.42, [p0, p1, p2], [0.28, 0.56, 0.22], span, h2, k == 0, out);
            } else {
                // Outer frond arm: overlap back into the inner frond along the radial vector and droop to a tapered tip.
                let yaw = base_yaw + spread * 0.09 + r(h, 4) * 0.07;
                let (s, c) = yaw.sin_cos();
                let f = [c, 0.0, s];
                let back = (dist - 0.25).min(1.40);
                let p0 = [0.5 - f[0] * back, 0.5 + 0.18, 0.5 - f[2] * back];
                let p1 = [0.5 + r(h, 0) * 0.10, 0.5 + 0.10 + r(h, 1) * 0.08, 0.5 + r(h, 2) * 0.10];
                let out_len = 1.05 + r(h, 3) * 0.18;
                let droop = 0.85 + 0.45 * lift + (dist - 1.85).min(2.0) * 0.20;
                let p2 = [p1[0] + f[0] * out_len, p1[1] - droop, p1[2] + f[2] * out_len];
                let span = back + out_len;
                self.emit_frond(f, spread * 0.48, [p0, p1, p2], [0.34, 0.54, 0.12], span, h2, k == 0, out);
            }
        }
    }

    /// Fallback arching frond for a `PALM_FRONDS` block without a palm trunk nearby.
    fn frond_fallback(&self, st: &Style, out_dir: [f32; 3], h: u32, h2: u32, far: bool, out: &mut Shaped) {
        let flat = (out_dir[0] * out_dir[0] + out_dir[2] * out_dir[2]).sqrt();
        let yaw =
            if flat < 0.25 { r(h, 4) * std::f32::consts::PI } else { out_dir[2].atan2(out_dir[0]) + r(h, 4) * 0.5 };
        let (s, c) = yaw.sin_cos();
        let f = [c, 0.0, s];
        let len = st.size * 0.85 * (1.0 + r(h, 3) * 0.15);
        let lift = st.tilt * (0.5 + 0.5 * r(h2, 3).abs());
        let centre = [0.5 + r(h, 0) * st.stray, 0.5 + r(h, 1) * st.stray * 0.5, 0.5 + r(h, 2) * st.stray];
        let p0 = [centre[0] - f[0] * 0.25, centre[1], centre[2] - f[2] * 0.25];
        let p1 = [p0[0] + f[0] * (len * 0.5), p0[1] + len * 0.12 * lift, p0[2] + f[2] * (len * 0.5)];
        let p2 = [p1[0] + f[0] * (len * 0.42), p1[1] - len * 0.45 * (0.4 + lift), p1[2] + f[2] * (len * 0.42)];
        self.emit_frond(f, r(h2, 4) * 0.4, [p0, p1, p2], [0.22, len * 0.20, 0.08], len, h2, far, out);
    }

    /// Emits a two-segment rolled palm frond card along spine `[p0, p1, p2]` with half-widths `[w0, w1, w2]`, and when
    /// `far` is true also appends a single wider quad spanning `p0..p2` into `out.leaves_far`.
    #[allow(clippy::too_many_arguments)]
    fn emit_frond(
        &self,
        f: [f32; 3],
        roll: f32,
        p: [[f32; 3]; 3],
        w: [f32; 3],
        span: f32,
        h2: u32,
        far: bool,
        out: &mut Shaped,
    ) {
        let (sr, cr) = roll.sin_cos();
        let across = [-f[2] * cr, sr, f[0] * cr];
        let wide = |pt: [f32; 3], hw: f32, sgn: f32| std::array::from_fn(|k| pt[k] + across[k] * hw * sgn);
        for (a, b, wa, wb, va, vb) in [(p[0], p[1], w[0], w[1], 0, 1), (p[1], p[2], w[1], w[2], 1, 2)] {
            let q = [
                (0, va, wide(a, wa, -1.0)),
                (1, va, wide(a, wa, 1.0)),
                (1, vb, wide(b, wb, 1.0)),
                (0, vb, wide(b, wb, -1.0)),
            ];
            out.packed(true, q.map(|(u, v, pt)| self.vert(pt, u, v, h2, span)), self.layer);
        }
        if far {
            let (wa, wb) = (w[1] * 1.25, w[2] * 1.35);
            let q = [
                (0, 0, wide(p[0], wa, -1.0)),
                (1, 0, wide(p[0], wa, 1.0)),
                (1, 2, wide(p[2], wb, 1.0)),
                (0, 2, wide(p[2], wb, -1.0)),
            ];
            out.packed_far(q.map(|(u, v, pt)| self.vert(pt, u, v, h2, span)), self.layer);
        }
    }

    /// A card vertex: `u` 0 or 1 across, `v` 0, 1 or 2 halves along, `span` the blocks its texture covers.
    fn vert(&self, off: [f32; 3], u: u32, v: u32, h2: u32, span: f32) -> [u32; 3] {
        let bits = u | v << 1 | (h2 >> 20 & 15) << 3 | ((span * 8.0).round() as u32).min(31) << 7;
        let vert = Vert {
            cell: self.cell,
            off,
            normal: self.lit,
            u: bits as f32 / 256.0,
            kind: KIND_CARD,
            occlusion: self.occlusion,
            light: self.light,
            layer: 0,
        };
        let mut w = pack(&vert);
        // Bits 30..32 of word 0 carry 2 extra hash bits (paired with `part` in word 1) for gradual per-card leaf drop.
        w[0] |= (h2 >> 24 & 3) << 30;
        w
    }
}

/// The palm trunk's crown hub in `c`-local offset coordinates (where `c`'s centre is `[0.5; 3]`), found by searching
/// `TreeGrid` within 4 blocks horizontally for the nearest top `PALM_LOG` (no `PALM_LOG` in the 3×3 above it).
/// Reads only relative offsets inside `TreeGrid::REACH` (= 5), so neighbouring chunks always agree across a border.
fn palm_crown(g: &TreeGrid, c: [i32; 3]) -> Option<[f32; 3]> {
    let mut best: Option<([i32; 3], bool, i32)> = None;
    for dy in -3..=1 {
        for dz in -4..=4 {
            for dx in -4..=4 {
                let p = [c[0] + dx, c[1] + dy, c[2] + dz];
                if g.at(p[0], p[1], p[2]) != PALM_LOG {
                    continue;
                }
                let mut has_above = false;
                for az in -1..=1 {
                    for ax in -1..=1 {
                        if g.at(p[0] + ax, p[1] + 1, p[2] + az) == PALM_LOG {
                            has_above = true;
                        }
                    }
                }
                let is_top = !has_above;
                let d2 = dx * dx + dy * dy + dz * dz;
                let better = match best {
                    None => true,
                    Some((_, b_top, b_d2)) => (is_top && !b_top) || (is_top == b_top && d2 < b_d2),
                };
                if better {
                    best = Some(([dx, dy, dz], is_top, d2));
                }
            }
        }
    }
    let ([dx, dy, dz], _, _) = best?;
    let top = [c[0] + dx, c[1] + dy, c[2] + dz];
    let mut lean = [0.0f32, 1.0, 0.0];
    'below: for bz in -1..=1 {
        for bx in -1..=1 {
            if g.at(top[0] + bx, top[1] - 1, top[2] + bz) == PALM_LOG {
                lean = unit([-bx as f32, 1.0, -bz as f32]);
                break 'below;
            }
        }
    }
    Some([dx as f32 + 0.5 + lean[0] * 0.30, dy as f32 + 0.5 + lean[1] * 0.30, dz as f32 + 0.5 + lean[2] * 0.30])
}

/// The leaf texture of block `b` at world cell `w`: one of its alternates, by a hash of the cell.
fn leaf_layer(b: BlockId, w: [i32; 3]) -> u16 {
    let (base, alt) = (FACE_TEX[b as usize][0], ALT_TEX[b as usize][0]);
    match (alt, hash3(SEED, w[0], w[1], w[2]) >> 30) {
        (0, _) | (_, 0) => base,
        (alt, k) => alt + k as u16 - 1,
    }
}

/// Two unit vectors across `n`.
fn across(n: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let up = if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let e1 = unit(cross(up, n));
    (e1, cross(n, e1))
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(1e-6);
    a.map(|v| v / l)
}

#[cfg(test)]
mod tests;
