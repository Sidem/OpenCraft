//! Liquid edits that undo themselves. A pump lifts a source out of the sea and the sea fills the hole a few ticks later
//! (`sim/water.rs`), again and again; each edit would mark every chunk in light's reach for lighting and meshing
//! (water and air light differently: 27 chunks), and nothing would show in the end.
//!
//! An edit made `later` that touches liquid waits here for [`SETTLE`] seconds of frame time (`World::advance_clock`,
//! from `Game::update`). If the block is back to what the meshes show by then, nothing is marked; otherwise the edit
//! is passed on as one change from what the meshes show. Render cache only, never core state: the block itself changes
//! at once, and a remesh of a chunk near a waiting edit passes it on first so a mesh never keeps a half-way state. A
//! chunk queued next to such an edit (growth beside a pump) waits up to [`HOLD`] for the cell to be back first.
//! To defer another kind of edit: add it to the test in `World::edit_loaded`.
//!
//! A plan being built puts down many pieces a second (`ghosts/build.rs`): [`World::share_meshes`] has the chunks they
//! land in mesh with the queue, once for all of them, where a block put down by hand is meshed at once.
//!
//! Growth (grass greening or dying, sod growing over a face: `sim/timers.rs`, `sim/sod.rs`) goes through
//! [`World::grow_block_anywhere`] and [`World::grow_bare_anywhere`]: the change is made at once, but a chunk it marks
//! waits [`GROWTH_WAIT`] seconds before it is meshed, so the growth that lands in it meanwhile shares one remesh. A lawn
//! spreading over a dug base otherwise remeshed its chunks about 170 times a second (2026-11-28, `factory.ocworld`).

use rustc_hash::FxHashMap;

use crate::block::BlockId;
use crate::math::IVec3;

use super::{chunk_of, streaming, World};

/// Seconds of frame time an edit waits: more than the 5 ticks (0.083 s) the water rules take to fill a pumped hole.
const SETTLE: f64 = 0.15;
/// Seconds a chunk marked only by growth waits before it is meshed again.
const GROWTH_WAIT: f64 = 3.0;
/// Seconds a queued chunk waits at most for a liquid edit next to it to be back to what the meshes show (a pumped
/// hole the sea fills again), instead of passing it on to mesh from the blocks as they are (`hold_for_liquid`).
const HOLD: f64 = 0.5;

/// A waiting edit: the block the meshes show at the cell, and when the cell last changed.
struct Waiting {
    shown: BlockId,
    at: f64,
}

#[derive(Default)]
pub(super) struct Settling {
    clock: f64,
    waiting: FxHashMap<IVec3, Waiting>,
    /// Chunks marked by growth and not yet passed on to `dirty`, with when the first growth landed.
    grown: FxHashMap<IVec3, f64>,
    /// Edits made now mesh with the queue (`share_meshes`).
    share: bool,
    /// Queued chunks next to an open liquid edit (`hold_for_liquid`), with when they began to wait.
    held: FxHashMap<IVec3, f64>,
}

impl World {
    /// Until it is turned off again, edits wait for the mesh queue instead of being meshed at once.
    pub fn share_meshes(&mut self, on: bool) {
        self.settling.share = on;
    }

    /// Advances the clock the waiting edits are timed by (presentation time: no core state reads it).
    pub fn advance_clock(&mut self, dt: f64) {
        self.settling.clock += dt.max(0.0);
    }

    /// Whether any edit is still waiting to reach the meshes.
    #[cfg(test)]
    pub(super) fn settling_count(&self) -> usize {
        self.settling.waiting.len()
    }

    /// Whether a liquid edit waits to settle where chunk `c`'s light comes from (`lit_pads.rs`).
    pub(super) fn liquid_waits_over(&self, c: IVec3) -> bool {
        self.settling.waiting.keys().any(|p| super::lit_pads::reaches(chunk_of(*p), c))
    }

    /// The block at `p` went from `old` to something else; `old` is what the meshes show unless an edit is already waiting.
    pub(super) fn settle_edit(&mut self, p: IVec3, old: BlockId) {
        let at = self.settling.clock;
        self.settling.waiting.entry(p).or_insert(Waiting { shown: old, at }).at = at;
    }

    /// Changes the block at `p` like [`World::set_block_anywhere_later`], for growth: its chunks mesh after
    /// [`GROWTH_WAIT`]. Only for edits that reach one block (not trees, not liquids).
    pub fn grow_block_anywhere(&mut self, p: IVec3, b: BlockId) -> bool {
        self.hold_growth(p, |w| w.set_block_anywhere_later(p, b))
    }

    /// Sets the bare turf faces at `p` like [`World::set_bare_anywhere`], for growth: its chunk meshes after
    /// [`GROWTH_WAIT`].
    pub fn grow_bare_anywhere(&mut self, p: IVec3, mask: u8) -> bool {
        self.hold_growth(p, |w| w.set_bare_anywhere(p, mask))
    }

    /// A growth-marked chunk is about to be meshed for another reason: that mesh shows the growth too.
    pub(super) fn growth_meshed(&mut self, c: IVec3) {
        self.settling.grown.remove(&c);
    }

    /// Passes on the waiting edits that have waited long enough (`begin_work`, every frame).
    pub(super) fn flush_settled(&mut self) {
        self.flush_grown();
        if self.settling.waiting.is_empty() {
            return;
        }
        let due = self.settling.clock - SETTLE;
        let ready: Vec<IVec3> = self.settling.waiting.iter().filter(|(_, w)| w.at <= due).map(|(&p, _)| p).collect();
        self.flush(ready);
    }

    /// Passes on the waiting edits in or next to chunk `c`, which is about to be meshed from the blocks as they are.
    pub(super) fn flush_near(&mut self, c: IVec3) {
        let ready: Vec<IVec3> = self.settling.waiting.keys().filter(|p| next_to(c, p)).copied().collect();
        self.flush(ready);
    }

    /// Takes out of the mesh queue being collected (`begin_work`) the chunks that wait a little: a waiting liquid edit
    /// next to one isn't back to what the meshes show, and it hasn't waited [`HOLD`] for it. Meshing it now would pass
    /// the edit on, and a pumped hole would mesh light's whole reach (27 chunks) twice, for the hole and for the sea
    /// filling it. While any chunk waits, the queue is collected again every frame ([`World::holding`]).
    pub(super) fn hold_for_liquid(&mut self, queue: &mut Vec<IVec3>) {
        let (waiting, clock) = (&self.settling.waiting, self.settling.clock);
        if waiting.is_empty() {
            self.settling.held.clear();
            return;
        }
        let open: Vec<IVec3> =
            waiting.iter().filter(|(p, w)| self.get_block(**p) != Some(w.shown)).map(|(p, _)| *p).collect();
        // Kept while next to an open edit, so one that has waited long enough isn't held again.
        let (was, mut held) = (std::mem::take(&mut self.settling.held), FxHashMap::default());
        queue.retain(|&c| {
            if !open.iter().any(|p| next_to(c, p)) {
                return true;
            }
            let since = was.get(&c).copied().unwrap_or(clock);
            held.insert(c, since);
            clock - since >= HOLD
        });
        self.settling.held = held;
    }

    /// Whether a chunk waits for a liquid edit (`hold_for_liquid`).
    pub(super) fn holding(&self) -> bool {
        !self.settling.held.is_empty()
    }

    /// Marks what the edit `old` to `b` at `p` changes for the render cache: the chunks to mesh again (at once for
    /// those its faces and corners touch if `remesh_now`; the rest of a canopy's reach (`mesher/foliage.rs`) with
    /// the queue) and the box light it can reach (`light_changed`).
    pub(super) fn invalidate(&mut self, p: IVec3, old: BlockId, b: BlockId, remesh_now: bool) {
        self.invalidate_shaped(p, old, 0, b, 0, remesh_now);
    }

    /// Like [`Self::invalidate`], accounting for shape modifier changes on the edited cell.
    pub(super) fn invalidate_shaped(
        &mut self,
        p: IVec3,
        old: BlockId,
        old_shape: u8,
        b: BlockId,
        new_shape: u8,
        remesh_now: bool,
    ) {
        let lit = self.light_reach(p, old, old_shape, b, new_shape);
        self.lit_pads.forget(&lit); // before the remeshes below light anything
        let near = streaming::chunks_around(p, 1);
        for c in streaming::chunks_around(p, mesh_reach(old, b)) {
            if self.chunks.contains_key(&c) {
                self.dirty.insert(c);
                if remesh_now && !self.settling.share && near.contains(&c) {
                    self.remesh(c);
                }
            }
        }
        self.light_changed(&lit);
        self.mesh_queue_stale = true;
    }

    /// Runs `edit` (one block's reach around `p`), then holds back the chunks it newly marked dirty.
    fn hold_growth(&mut self, p: IVec3, edit: impl FnOnce(&mut Self) -> bool) -> bool {
        let around = streaming::chunks_around(p, 1);
        let was: Vec<bool> = around.iter().map(|c| self.dirty.contains(c)).collect();
        let changed = edit(self);
        for (c, was) in around.into_iter().zip(was) {
            if !was && self.dirty.remove(&c) {
                self.settling.grown.entry(c).or_insert(self.settling.clock);
            }
        }
        changed
    }

    /// Passes the growth-marked chunks that have waited [`GROWTH_WAIT`] on to `dirty`.
    fn flush_grown(&mut self) {
        let due = self.settling.clock - GROWTH_WAIT;
        let ready: Vec<IVec3> = self.settling.grown.iter().filter(|(_, &at)| at <= due).map(|(&c, _)| c).collect();
        for c in ready {
            self.settling.grown.remove(&c);
            if self.chunks.contains_key(&c) {
                self.dirty.insert(c);
                self.mesh_queue_stale = true;
            }
        }
    }

    fn flush(&mut self, cells: Vec<IVec3>) {
        for p in cells {
            let Some(w) = self.settling.waiting.remove(&p) else { continue };
            if let Some(now) = self.get_block(p).filter(|&b| b != w.shown) {
                self.invalidate(p, w.shown, now, false);
            }
        }
    }
}

/// How far, in blocks, an edit from `old` to `new` can change the meshes around it: a cube's faces and corners reach
/// one block, a tree's drawing further (`mesher::TREE_REACH`).
fn mesh_reach(old: BlockId, new: BlockId) -> i32 {
    let tree = |b: BlockId| crate::block::is_leaves(b) || crate::block::is_log(b);
    if tree(old) || tree(new) {
        crate::mesher::TREE_REACH as i32
    } else {
        1
    }
}

/// Whether the cell `p` is in chunk `c` or one next to it.
fn next_to(c: IVec3, p: &IVec3) -> bool {
    let d = chunk_of(*p) - c;
    d.x.abs() <= 1 && d.y.abs() <= 1 && d.z.abs() <= 1
}

#[cfg(test)]
mod tests;
