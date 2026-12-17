//! The pickup filter (core): items a player doesn't want picked up just by walking near them. A loose item on the
//! list stays on the ground for that player until they aim at it and press I (`PickupChange::Grab`, `grab.rs`).
//!
//! - Kept per player key (`PlayerCore::key`), so the list stays with a player who leaves and comes back, sorted by
//!   key, at most [`MAX_ITEMS`] items each. Saved from version 127 at the end of the core (`sim/state.rs`).
//! - Changed only by `Action::Pickup`; the authority reads it when it steps loose items (`authority.rs`).
//!
//! To change what a list may hold: `PickupFilter::set`.

use crate::bytes::{ByteReader, ByteWriter};
use crate::item::ItemId;

/// The most items one player's list holds.
pub const MAX_ITEMS: usize = 64;

/// A change to the pickup filter, or a hand pickup (`Action::Pickup`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickupChange {
    /// Leave `item` on the ground (`skip`), or pick it up again by walking near it.
    Skip { item: ItemId, skip: bool },
    /// Pick up the loose item `id` (the authority's id, `entities.rs`) whatever the filter says.
    Grab { id: u32 },
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct PickupFilter {
    /// Per player key, the items left on the ground, each list sorted.
    lists: Vec<(u64, Vec<ItemId>)>,
}

impl PickupFilter {
    /// The items the player with `key` leaves on the ground.
    pub fn list(&self, key: u64) -> &[ItemId] {
        match self.lists.binary_search_by_key(&key, |l| l.0) {
            Ok(i) => &self.lists[i].1,
            Err(_) => &[],
        }
    }

    /// Adds or takes off `item` for the player with `key`; a full list takes no more.
    pub fn set(&mut self, key: u64, item: ItemId, skip: bool) {
        if item == ItemId::NONE {
            return;
        }
        let at = self.lists.binary_search_by_key(&key, |l| l.0);
        let i = match at {
            Ok(i) => i,
            Err(_) if !skip => return,
            Err(i) => {
                self.lists.insert(i, (key, Vec::new()));
                i
            }
        };
        let list = &mut self.lists[i].1;
        match (list.binary_search(&item), skip) {
            (Err(j), true) if list.len() < MAX_ITEMS => list.insert(j, item),
            (Ok(j), false) => {
                list.remove(j);
            }
            _ => {}
        }
        if list.is_empty() {
            self.lists.remove(i);
        }
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.count(self.lists.len());
        for (key, list) in &self.lists {
            w.u64(*key);
            w.count(list.len());
            list.iter().for_each(|&item| w.item(item));
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<PickupFilter> {
        let mut f = PickupFilter::default();
        for _ in 0..r.count()? {
            let key = r.u64()?;
            for _ in 0..r.count()? {
                f.set(key, r.item()?, true);
            }
        }
        Some(f)
    }
}

#[cfg(test)]
mod tests;
