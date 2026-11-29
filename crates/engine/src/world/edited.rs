//! Which chunks hold edits (core state): for one-off passes over what a save carries, such as clearing a felled
//! tree's leftovers from older saves (`sim/felling/stray.rs`).
//!
//! Invariant: the list is sorted by coordinate (x, y, z), so a pass over it runs the same on every peer.

use crate::math::{sort_small_by_key, IVec3};

use super::World;

impl World {
    /// Every edited chunk, loaded or stored, that holds any of `kinds` (`chunk::HOLDS_*` bits), sorted.
    pub fn edited_chunks(&self, kinds: u8) -> Vec<IVec3> {
        let loaded = self.chunks.iter().filter(|(_, e)| e.chunk.modified).map(|(&c, e)| (c, &e.chunk));
        let mut out: Vec<IVec3> = loaded
            .chain(self.saved.iter().map(|(&c, k)| (c, k)))
            .filter(|(_, k)| k.holds(kinds))
            .map(|(c, _)| c)
            .collect();
        sort_small_by_key(&mut out, |c| (c.x, c.y, c.z));
        out
    }
}
