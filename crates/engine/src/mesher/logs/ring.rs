//! The wood's geometry: a stretch of bark between two rings (a cone when they differ), and a flat cut of end grain.
//! A ring's points come from its axis alone (`basis`, the same whichever way the stretch runs), so two stretches that
//! share a ring share its points exactly. To change how round thick wood is: `detail`.

use super::super::shaped::{pack, Shaped, Vert, KIND_END, KIND_SIDE};

/// The most sides a ring has; thinner wood takes every second or third of them (`detail`).
pub const MAX_SIDES: usize = 24;
const C15: f32 = 0.965_925_8;
const S15: f32 = 0.258_819;
const C30: f32 = 0.866_025_4;
const C45: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// (cos, sin) a 24th of a turn apart: a table, not `sin_cos` per vertex.
const TURN: [(f32, f32); MAX_SIDES] = [
    (1.0, 0.0),
    (C15, S15),
    (C30, 0.5),
    (C45, C45),
    (0.5, C30),
    (S15, C15),
    (0.0, 1.0),
    (-S15, C15),
    (-0.5, C30),
    (-C45, C45),
    (-C30, 0.5),
    (-C15, S15),
    (-1.0, 0.0),
    (-C15, -S15),
    (-C30, -0.5),
    (-C45, -C45),
    (-0.5, -C30),
    (-S15, -C15),
    (0.0, -1.0),
    (S15, -C15),
    (0.5, -C30),
    (C45, -C45),
    (C30, -0.5),
    (C15, -S15),
];

/// Sides of wood `r` blocks thick, and how many times its bark tiles round it.
pub fn detail(r: f32) -> (usize, f32) {
    // Few sides: a forest holds thousands of logs, and the smooth normals round them off.
    let sides = if r >= 0.9 {
        24
    } else if r >= 0.5 {
        12
    } else if r >= 0.25 {
        8
    } else if r >= 0.12 {
        6
    } else {
        4
    };
    (sides, (std::f32::consts::TAU * r).round().max(1.0))
}

/// What every vertex of one node shares: its light, shade and textures.
pub struct Ring {
    pub light: u8,
    pub occlusion: u32,
    pub side_layer: u16,
    pub end_layer: u16,
}

impl Ring {
    /// Bark from `p0` (radius `r0`) to `p1` (radius `r1`), chunk-local blocks.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn strip(&self, p0: [f32; 3], r0: f32, p1: [f32; 3], r1: f32, sides: usize, tiles: f32, out: &mut Shaped) {
        let d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len < 1e-4 {
            return;
        }
        self.strip_axis(p0, r0, p1, r1, d.map(|v| v / len), sides, tiles, out);
    }

    /// Bark from `p0` (radius `r0`) to `p1` (radius `r1`) using explicit unit direction `dir` for the ring basis, so
    /// collinear stretches (such as a trunk end and its tapered crown) share their meeting ring bit-for-bit.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn strip_axis(
        &self,
        p0: [f32; 3],
        r0: f32,
        p1: [f32; 3],
        r1: f32,
        dir: [f32; 3],
        sides: usize,
        tiles: f32,
        out: &mut Shaped,
    ) {
        let d = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len < 1e-4 {
            return;
        }
        let (a, axis, e1, e2) = basis(dir);
        // Low to high along the axis, so the quads face out.
        let (lo, hi) = if dot(axis, d) > 0.0 { ((p0, r0), (p1, r1)) } else { ((p1, r1), (p0, r0)) };
        let slope = (lo.1 - hi.1) / len;
        let k = 1.0 / (1.0 + slope * slope).sqrt();
        let step = MAX_SIDES / sides;
        let mut ring = [[[0u32; 3]; MAX_SIDES + 1]; 2];
        for (e, (p, r)) in [lo, hi].into_iter().enumerate() {
            for (i, slot) in ring[e].iter_mut().take(sides + 1).enumerate() {
                let (c, s) = TURN[(i * step) % MAX_SIDES];
                let radial: [f32; 3] = std::array::from_fn(|j| e1[j] * c + e2[j] * s);
                let delta = radial.map(|v| v * r);
                let normal = std::array::from_fn(|j| radial[j] * k + axis[j] * slope * k);
                *slot = self.vert(p, delta, normal, tiles * i as f32 / sides as f32, KIND_SIDE + a as u32);
            }
        }
        let [low, high] = &ring;
        for i in 0..sides {
            out.packed(false, [low[i], low[i + 1], high[i + 1], high[i]], self.side_layer);
        }
    }

    /// Bark from `p_join` (radius `r_join`, `join_sides`-sided ring perpendicular to the stretch so a neighbour across
    /// a chunk border meets it bit-for-bit) to `p_mid` (radius `r_mid`, `mid_sides`-sided ring on the canonical miter
    /// plane perpendicular to `miter_axis`, so both halves meeting at `p_mid` share the exact same vertices).
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn strip_miter(
        &self,
        p_join: [f32; 3],
        r_join: f32,
        p_mid: [f32; 3],
        r_mid: f32,
        miter_axis: [f32; 3],
        join_sides: usize,
        mid_sides: usize,
        tiles: f32,
        out: &mut Shaped,
    ) {
        let d = [p_mid[0] - p_join[0], p_mid[1] - p_join[1], p_mid[2] - p_join[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len < 1e-4 {
            return;
        }
        let (a, axis, e1, e2) = basis(d.map(|v| v / len));
        let (_, ma_canon, me1, me2) = basis(unit(miter_axis));
        // Match the miter ring's winding to `axis`, and align its start index to `e1` so bark quads never twist.
        let same_sense = dot(ma_canon, axis) >= 0.0;
        let ma = if same_sense { ma_canon } else { ma_canon.map(|v| -v) };
        let mid_step = MAX_SIDES / mid_sides;
        let mut best_k = 0usize;
        let mut best_dot = f32::NEG_INFINITY;
        for k in 0..mid_sides {
            let (c, s) = TURN[(k * mid_step) % MAX_SIDES];
            let rad = [me1[0] * c + me2[0] * s, me1[1] * c + me2[1] * s, me1[2] * c + me2[2] * s];
            let dp = dot(e1, rad);
            if dp > best_dot {
                best_dot = dp;
                best_k = k;
            }
        }
        let forward = dot(axis, d) > 0.0;
        let slope = if forward { (r_join - r_mid) / len } else { (r_mid - r_join) / len };
        let k_slope = 1.0 / (1.0 + slope * slope).sqrt();
        let join_step = MAX_SIDES / join_sides;
        let mut join_ring = [[0u32; 3]; MAX_SIDES + 1];
        for (i, slot) in join_ring.iter_mut().take(join_sides + 1).enumerate() {
            let (c, s) = TURN[(i * join_step) % MAX_SIDES];
            let radial: [f32; 3] = std::array::from_fn(|j| e1[j] * c + e2[j] * s);
            let delta = radial.map(|v| v * r_join);
            let normal = std::array::from_fn(|j| radial[j] * k_slope + axis[j] * slope * k_slope);
            *slot = self.vert(p_join, delta, normal, tiles * i as f32 / join_sides as f32, KIND_SIDE + a as u32);
        }
        let mut mid_ring = [[0u32; 3]; MAX_SIDES + 1];
        for (i, slot) in mid_ring.iter_mut().take(mid_sides + 1).enumerate() {
            let idx =
                if same_sense { (best_k + i) % mid_sides } else { (best_k + mid_sides - (i % mid_sides)) % mid_sides };
            let (c, s) = TURN[(idx * mid_step) % MAX_SIDES];
            let radial: [f32; 3] = std::array::from_fn(|j| me1[j] * c + me2[j] * s);
            let delta = radial.map(|v| v * r_mid);
            let normal = std::array::from_fn(|j| radial[j] * k_slope + ma[j] * slope * k_slope);
            *slot = self.vert(p_mid, delta, normal, tiles * i as f32 / mid_sides as f32, KIND_SIDE + a as u32);
        }
        let (low, n_lo, high, n_hi) = if forward {
            (&join_ring, join_sides, &mid_ring, mid_sides)
        } else {
            (&mid_ring, mid_sides, &join_ring, join_sides)
        };
        stitch(low, n_lo, high, n_hi, self.side_layer, out);
    }

    /// A flat cut at `p` facing `facing` (a unit vector), `r` blocks across: end grain.
    #[inline(never)]
    pub fn cap(&self, p: [f32; 3], facing: [f32; 3], r: f32, sides: usize, out: &mut Shaped) {
        let (a, axis, e1, e2) = basis(facing);
        let outward = dot(axis, facing) > 0.0;
        let step = MAX_SIDES / sides;
        let mut fan = [[0u32; 3]; MAX_SIDES + 1];
        for (i, slot) in fan.iter_mut().take(sides).enumerate() {
            let (c, s) = TURN[(i * step) % MAX_SIDES];
            let delta = std::array::from_fn(|j| (e1[j] * c + e2[j] * s) * r);
            *slot = self.vert(p, delta, facing, 0.0, KIND_END + a as u32);
        }
        fan[sides] = self.vert(p, [0.0; 3], facing, 0.0, KIND_END + a as u32);
        for i in (0..sides).step_by(2) {
            let [c, r0, r1, r2] = [fan[sides], fan[i], fan[i + 1], fan[(i + 2) % sides]];
            out.packed(false, if outward { [c, r0, r1, r2] } else { [c, r2, r1, r0] }, self.end_layer);
        }
    }

    fn vert(&self, p: [f32; 3], delta: [f32; 3], normal: [f32; 3], u: f32, kind: u32) -> [u32; 3] {
        let cell = p.map(|v| v.floor() as i32);
        let off = std::array::from_fn(|j| (p[j] - cell[j] as f32) + delta[j]);
        pack(&Vert { cell, off, normal, u, kind, occlusion: self.occlusion, light: self.light, layer: 0 })
    }
}

/// Connects two closed rings of `n_lo` and `n_hi` vertices watertightly (degenerate-quad triangles when side counts
/// differ, regular quads when equal).
fn stitch(low: &[[u32; 3]], n_lo: usize, high: &[[u32; 3]], n_hi: usize, layer: u16, out: &mut Shaped) {
    if n_lo >= n_hi {
        for i in 0..n_lo {
            let (j0, j1) = (i * n_hi / n_lo, (i + 1) * n_hi / n_lo);
            out.packed(false, [low[i], low[i + 1], high[j1], high[j0]], layer);
        }
    } else {
        for j in 0..n_hi {
            let (i0, i1) = (j * n_lo / n_hi, (j + 1) * n_lo / n_hi);
            out.packed(false, [low[i0], low[i1], high[j + 1], high[j]], layer);
        }
    }
}

/// For a direction: its main axis (0 x, 1 y, 2 z), the direction turned to point along that axis' positive side, and
/// two unit vectors across it with `e1 × e2` along it. The same for a direction and its opposite.
fn basis(d: [f32; 3]) -> (usize, [f32; 3], [f32; 3], [f32; 3]) {
    let a = if d[0].abs() >= d[1].abs() && d[0].abs() >= d[2].abs() {
        0
    } else if d[1].abs() >= d[2].abs() {
        1
    } else {
        2
    };
    let axis = if d[a] < 0.0 { d.map(|v| -v) } else { d };
    let up = if axis[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let e1 = unit(cross(up, axis));
    let e2 = cross(axis, e1);
    (a, axis, e1, e2)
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
