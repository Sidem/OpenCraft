//! Power Belts (`block::POWER_BELT`, `Shape::Power`): tiered conveyor belts with a single-pole power terminal that
//! bridge power grids losslessly across any contiguous belt network (flat belts, bends, ramps, lifts, underpasses,
//! splitters, filters and mergers).
//!
//! All bridging is derived during `Factory::relink` via an undirected union-find over belts and routers (zero per-tick
//! cost and zero saved bridge state). Each Power Belt wires to at most one pole via the ordinary machine hook path
//! (`wiring.rs`); when two or more wired Power Belts lie on the same connected belt network, `Power::rebuild` merges
//! their poles' grids before `pole_side` numbering so power flows losslessly in both directions.
//!
//! Invariants: parallel unlinked belts and non-belt machines (storage boxes, processors) never conduct power; breaking
//! any belt or router between two taps sets `dirty = true` and splits the grids on the next relink.

use std::f32::consts::FRAC_PI_2;

use crate::block::tex;
use crate::math::{IVec3, Vec3};

use super::belt::Belt;
use super::links::{Link, Slot};
use super::render::{push_box, push_round, Axis};
use super::router::Router;
use super::Factory;

/// Right-rail centre (local +x) and wire attachment height (above cell bottom) of a Power Belt's terminal post.
pub(super) const TAP_X: f32 = 0.44;
pub(super) const TAP_Y: f64 = 0.84;

/// Derived belt-network bridging computed during `Power::rebuild`.
pub(super) struct BeltPower {
    /// Pole index pairs united losslessly by contiguous belt networks.
    pub bridges: Vec<(u32, u32)>,
    /// Per belt index: `(wired_taps, belt_segments)` on that belt's network (non-zero for Power Belts).
    pub stats: Vec<(u16, u32)>,
}

/// World-space wire attachment point on top of Power Belt `b`'s copper insulator cap.
pub(super) fn tap_point(b: &Belt) -> Vec3 {
    let yaw = f64::from(b.dir) * std::f64::consts::FRAC_PI_2;
    let (s, c) = yaw.sin_cos();
    b.pos.as_vec3() + Vec3::new(0.5 + c * f64::from(TAP_X), TAP_Y, 0.5 + s * f64::from(TAP_X))
}

/// Computes lossless pole-to-pole bridges across contiguous belt + router networks.
pub(super) fn belt_bridges(belts: &[Belt], routers: &[Router], belt_pole: &[Option<u32>]) -> BeltPower {
    let nb = belts.len();
    let has_power_belt = belts.iter().any(|b| b.shape.is_power());
    if !has_power_belt {
        return BeltPower { bridges: Vec::new(), stats: Vec::new() };
    }
    let total = nb + routers.len();
    let mut parent: Vec<u32> = (0..total as u32).collect();
    for (i, b) in belts.iter().enumerate() {
        match b.out {
            Link::Belt { belt: j, .. } => union(&mut parent, i as u32, j),
            Link::Machine(Slot::Router(r)) => union(&mut parent, i as u32, nb as u32 + r),
            _ => {}
        }
    }
    for (r, router) in routers.iter().enumerate() {
        let rn = nb as u32 + r as u32;
        for j in router.outs.into_iter().chain(router.ins).flatten() {
            union(&mut parent, rn, j);
        }
    }
    let mut segs = vec![0u32; total];
    for i in 0..nb {
        segs[find(&mut parent, i as u32) as usize] += 1;
    }
    let mut first_pole = vec![u32::MAX; total];
    let mut taps = vec![0u16; total];
    let mut bridges = Vec::new();
    for (i, pole) in belt_pole.iter().enumerate() {
        let Some(p) = *pole else { continue };
        let root = find(&mut parent, i as u32) as usize;
        taps[root] = taps[root].saturating_add(1);
        if first_pole[root] == u32::MAX {
            first_pole[root] = p;
        } else if first_pole[root] != p {
            bridges.push((first_pole[root], p));
        }
    }
    let mut stats = vec![(0u16, 0u32); nb];
    for (i, b) in belts.iter().enumerate() {
        if b.shape.is_power() {
            let root = find(&mut parent, i as u32) as usize;
            stats[i] = (taps[root], segs[root]);
        }
    }
    BeltPower { bridges, stats }
}

/// Static side-mounted copper terminal post on the right rail of a Power Belt (`Shape::Power`).
pub(super) fn draw_terminal(out: &mut Vec<f32>, at: &dyn Fn(f32, f32, f32) -> Vec3, yaw: f32) {
    // Mounting clamp flush on top of the right rail (y: 0.26..0.42), clear of riding items.
    push_box(out, at(TAP_X, 0.34, 0.0), yaw, [0.10, 0.16, 0.22], 0.0, [tex::FRAME; 3], false);
    // Copper conduit post (y: 0.42..0.79) and top terminal cap (y: 0.78..0.84).
    push_round(out, at(TAP_X, 0.605, 0.0), yaw, Axis::Up, [0.06, 0.37, 0.06], 1.0, [tex::COPPER_WIRE; 3], false);
    push_round(out, at(TAP_X, 0.81, 0.0), yaw, Axis::Up, [0.09, 0.06, 0.09], 1.0, [tex::COPPER_WIRE; 3], false);
}

/// Grid-coloured ceramic insulator collar wrapping the terminal post (y: 0.70..0.76).
pub(super) fn draw_collar(out: &mut Vec<f32>, b: &Belt, rel: Vec3, layer: u16) {
    let base = rel - Vec3::new(0.0, 0.5, 0.0);
    let yaw = b.dir as f32 * FRAC_PI_2;
    let (s, c) = yaw.sin_cos();
    let at = base + Vec3::new((c * TAP_X) as f64, 0.73, (s * TAP_X) as f64);
    push_round(out, at, yaw, Axis::Up, [0.12, 0.06, 0.12], 1.0, [layer; 3], false);
}

/// Power status lines prepended to a Power Belt's target readout.
pub(super) fn describe_tap(f: &Factory, pos: IVec3) -> Option<String> {
    if f.dirty {
        return None;
    }
    let Some(&Slot::Belt(idx)) = f.at.get(&pos) else { return None };
    let pole = f.power.belt_pole.get(idx as usize).copied().flatten();
    let (taps, segs) = f.power.belt_stats.get(idx as usize).copied().unwrap_or((0, 0));
    let Some(p) = pole else {
        return Some(format!(
            "{}\nWire to a power pole in reach to energize this belt line",
            super::describe::hud_status("off", "Not wired")
        ));
    };
    let badge = f.power.grid_badge(p);
    let bar = f.power.grid_bar(Some(p));
    let seg_word = if segs == 1 { "segment" } else { "segments" };
    let note = if taps >= 2 {
        format!("Bridging {taps} power belts across {segs} belt {seg_word} (lossless)")
    } else {
        format!("Wired to 1 pole ({segs} belt {seg_word}) · wire another Power Belt on this line to bridge grids")
    };
    Some(format!("{badge}\n{bar}\n{note}"))
}

impl Factory {
    /// World-space wire attachment point if `pos` holds a Power Belt (`power_tools/wire.rs` preview).
    pub fn belt_tap_point(&self, pos: IVec3) -> Option<Vec3> {
        let &Slot::Belt(i) = self.at.get(&pos)? else { return None };
        let b = &self.belts[i as usize];
        b.shape.is_power().then(|| tap_point(b))
    }

    /// Grid-coloured insulator collar for Power Belt `i` at offset-relative `rel`.
    pub(super) fn write_belt_accent(&self, out: &mut Vec<f32>, i: usize, rel: Vec3) {
        let b = &self.belts[i];
        if b.shape.is_power() {
            draw_collar(out, b, rel, self.power.belt_layer(i as u32));
        }
    }
}

fn find(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        parent[i as usize] = parent[parent[i as usize] as usize];
        i = parent[i as usize];
    }
    i
}

fn union(parent: &mut [u32], a: u32, b: u32) {
    let (ra, rb) = (find(parent, a), find(parent, b));
    if ra != rb {
        parent[ra as usize] = rb;
    }
}

#[cfg(test)]
mod tests;
