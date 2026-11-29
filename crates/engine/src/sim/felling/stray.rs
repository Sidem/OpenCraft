//! Tree wood left floating (core, pure reads): wood joined to no trunk on the ground. Generated trees grow some limbs
//! apart from their own wood, and where crowns touch a limb can lie nearer another trunk than its own, so felling a
//! tree can leave wood hanging in the air, and that wood holds its leaves for good (`sim::leaf_held_by_tree`).
//! `tree::take` takes such wood with the tree; `clear_strays` takes what older saves were left with.
//!
//! Invariants: a stray is floating wood whose canopy (the leaves and tree wood joined to it across faces, edges and
//! corners) reaches no wood standing on the ground, so a standing tree's own loose limbs are never strays (checked
//! on generated forests: `tests.rs`). Anything unknown counts as standing: a cell `get` can't read (`None`), one past
//! the bounds below, or a check that grows past `MOST` cells. Floods go in a fixed order, so results are the same on
//! every peer.

use rustc_hash::FxHashSet;

use super::Sim;
use crate::block::{is_leaves, is_tree_wood, BlockId, AIR};
use crate::chunk::{CHUNK_SIZE, HOLDS_LOGS};
use crate::math::IVec3;

/// How far from where a check starts it reads: across, down (to a tall trunk's foot) and up.
const ACROSS: i32 = 24;
const BELOW: i32 = 72;
const ABOVE: i32 = 24;
/// Most cells one check visits before it counts the wood as standing.
const MOST: usize = 32_768;
const DOWN: IVec3 = IVec3::new(0, -1, 0);

/// Whether tree wood on `below` stands on the ground: not on wood, leaves or air.
pub fn on_ground(below: BlockId) -> bool {
    !is_tree_wood(below) && !is_leaves(below) && below != AIR
}

/// The tree wood joined to `start` (faces, edges, corners) and whether any of it stands on the ground or runs into
/// something unknown. `get` reads; `None` is unknown.
pub fn wood_of(mut get: impl FnMut(IVec3) -> Option<BlockId>, start: IVec3) -> (Vec<IVec3>, bool) {
    let mut get = bounded(&mut get, start);
    let mut seen = FxHashSet::default();
    seen.insert(start);
    let mut wood = vec![start];
    let mut standing = false;
    let mut i = 0;
    while i < wood.len() {
        let p = wood[i];
        i += 1;
        standing |= get(p + DOWN).is_none_or(on_ground);
        for n in around(p) {
            match get(n) {
                None => standing = true,
                Some(b) if is_tree_wood(b) && seen.insert(n) => wood.push(n),
                Some(_) => {}
            }
        }
        if wood.len() > MOST {
            return (wood, true);
        }
    }
    (wood, standing)
}

/// Whether the floating wood `wood` (from `wood_of`, not standing) is a stray: its canopy reaches no standing wood.
pub fn stray(mut get: impl FnMut(IVec3) -> Option<BlockId>, wood: &[IVec3]) -> bool {
    let Some(&start) = wood.first() else { return false };
    let mut get = bounded(&mut get, start);
    let mut seen: FxHashSet<IVec3> = wood.iter().copied().collect();
    let mut canopy = wood.to_vec();
    let mut i = 0;
    while i < canopy.len() {
        let p = canopy[i];
        i += 1;
        for n in around(p) {
            if seen.contains(&n) {
                continue;
            }
            let Some(b) = get(n) else { return false };
            if is_tree_wood(b) && get(n + DOWN).is_none_or(on_ground) {
                return false;
            }
            if (is_tree_wood(b) || is_leaves(b)) && seen.insert(n) {
                canopy.push(n);
            }
        }
        if canopy.len() > MOST {
            return false;
        }
    }
    true
}

impl Sim {
    /// Takes the strays in the world's edited chunks out (felled trees leave none since save 95), and lets the
    /// leaves they held decay. Run once when an older save loads (`sim/state.rs`).
    pub(crate) fn clear_strays(&mut self) {
        let mut done: FxHashSet<IVec3> = FxHashSet::default();
        const S: i32 = CHUNK_SIZE;
        for c in self.world.edited_chunks(HOLDS_LOGS) {
            for i in 0..S * S * S {
                let p = c * S + IVec3::new(i % S, i / (S * S), i / S % S);
                if done.contains(&p) || !is_tree_wood(self.block(p)) {
                    continue;
                }
                let world = &mut self.world;
                let (wood, standing) = wood_of(|q| Some(world.block_anywhere_or_generate(q)), p);
                done.extend(wood.iter().copied());
                if standing || !stray(|q| Some(world.block_anywhere_or_generate(q)), &wood) {
                    continue;
                }
                let (mut lo, mut hi) = (p, p);
                for &q in &wood {
                    let old = self.block(q);
                    self.world.set_block_anywhere_later(q, AIR);
                    self.block_changed_but_leaves(q, old);
                    lo = IVec3::new(lo.x.min(q.x), lo.y.min(q.y), lo.z.min(q.z));
                    hi = IVec3::new(hi.x.max(q.x), hi.y.max(q.y), hi.z.max(q.z));
                }
                self.logs_removed(lo, hi);
            }
        }
    }
}

/// `get` limited to the bounds round `start`: past them is unknown.
fn bounded<'a>(
    get: &'a mut impl FnMut(IVec3) -> Option<BlockId>,
    start: IVec3,
) -> impl FnMut(IVec3) -> Option<BlockId> + 'a {
    move |p: IVec3| {
        let near = (p.x - start.x).abs() <= ACROSS && (p.z - start.z).abs() <= ACROSS;
        (near && (start.y - BELOW..=start.y + ABOVE).contains(&p.y)).then(|| get(p)).flatten()
    }
}

/// The 26 cells round `p`.
fn around(p: IVec3) -> impl Iterator<Item = IVec3> {
    (0..27).filter(|&k| k != 13).map(move |k| p + IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1))
}

#[cfg(test)]
mod tests;
