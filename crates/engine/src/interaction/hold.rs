//! One press of the mining button keeps to one kind of block (`block::mine_kind`): the first block it works on sets
//! the kind, and while the button stays held a block of another kind is not worked at all, so felling a tree or
//! breaking a belt never digs on into the ground under it. A fresh press starts over. Local hands state only; the
//! core never sees it.

use crate::block;
use crate::raycast::RayHit;
use crate::Game;

impl Game {
    /// Whether this press may work `hit`: it sets the press's kind on its first block, then refuses other kinds.
    pub(super) fn hold_allows(&mut self, hit: &RayHit) -> bool {
        let kind = block::mine_kind(hit.id);
        *self.mine_hold.get_or_insert(kind) == kind
    }

    /// The button is up (or newly pressed): the next block worked sets the kind again.
    pub(crate) fn release_mine_hold(&mut self) {
        self.mine_hold = None;
    }
}
