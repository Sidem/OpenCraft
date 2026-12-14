//! Per-identity first-entry starter food supplies (`HOME-START`, D-073):
//! - New normal worlds (with the workers' hut): 1 `PACKED_MEAL` on first entry per identity.
//! - Established normal worlds (no workers' hut, including migrated pre-v120 saves): 1 `PACKED_MEAL` + 4 `POTATO`
//!   so players immediately have plantable seed alongside the always-unlocked Camp Stove recipe, and a cherry sapling
//!   for a fruit tree of their own (`food/fruit.rs`), since such a world has no hut tree.
//! - Full-inventory safety: any items that do not fit stay in `pending` as a claimable grant (`Action::ClaimStarter`).
//! - Idempotent per identity key: reconnecting never duplicates supplies.
//!
//! Invariants: `granted_keys` and `pending` stay deterministically sorted for canonical saves and co-op `state_hash`.

use crate::bytes::{ByteReader, ByteWriter};
use crate::codex::Codex;
use crate::food::hunger::Hunger;
use crate::food::player::is_edible;
use crate::inventory::Inventory;
use crate::item::{stack_size, ItemId, PACKED_MEAL, POTATO};
use crate::sim::PlayerId;

/// Starter kit in a fresh normal world with a workers' hut (4 ripe potato cells stand outside the hut).
const HUT_KIT: &[(ItemId, u32)] = &[(PACKED_MEAL, 1)];
/// Starter kit in an established or migrated world without a workers' hut (plantable potatoes and a cherry sapling).
const ESTABLISHED_KIT: &[(ItemId, u32)] =
    &[(PACKED_MEAL, 1), (POTATO, 4), (ItemId::block(crate::block::CHERRY_SAPLING), 1)];
/// Cap on tracked identities so malformed saves cannot allocate unbounded memory.
const MAX_IDENTITIES: usize = 4_096;

/// One unclaimed starter item stack waiting for a player with a full inventory to claim.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PendingGrant {
    pub identity: u64,
    pub item: ItemId,
    pub count: u32,
}

/// World-wide record of per-identity first-entry starter supplies (`Sim::starter_grants`).
#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub struct StarterGrants {
    /// True in normal worlds with `HOME-START` enabled (new normal worlds and migrated pre-v120 normal worlds).
    pub active: bool,
    /// True when the world has no workers' hut (established/migrated world -> also grants plantable potatoes).
    pub established: bool,
    /// Sorted unique identity keys that have already been granted their starter kit.
    pub granted_keys: Vec<u64>,
    /// Unclaimed starter items for players whose inventory was full at first entry / migration.
    pub pending: Vec<PendingGrant>,
}

/// Canonical identity key for starter-grant deduplication: preserves non-zero co-op browser keys, and maps
/// unkeyed owner/local slots deterministically (`PlayerId(0)` -> `0`, unkeyed guest `n` -> `u64::MAX - n`).
#[inline]
pub const fn identity_key(player: PlayerId, key: u64) -> u64 {
    if key != 0 {
        key
    } else if player.0 == 0 {
        0
    } else {
        u64::MAX - (player.0 as u64)
    }
}

impl StarterGrants {
    /// Activates starter grants for this world (`established = true` adds plantable potatoes).
    pub fn activate(&mut self, established: bool) {
        self.active = true;
        self.established = established;
    }

    /// True if `identity` has already been processed for first-entry starter supplies.
    pub fn has_received(&self, identity: u64) -> bool {
        self.granted_keys.binary_search(&identity).is_ok()
    }

    /// Grants first-entry supplies to `identity` at most once. Edible meals go straight into `hunger.reserve` (the
    /// meal slot) when room exists so players start with empty hands and packed auto-eat ready; anything else enters
    /// `inv`, and overflow queues in `pending` for `claim`. Returns what was actually delivered.
    pub fn grant_on_entry(
        &mut self,
        identity: u64,
        inv: &mut Inventory,
        hunger: &mut Hunger,
        codex: &mut Codex,
    ) -> Vec<(ItemId, u32)> {
        if !self.active || self.has_received(identity) {
            return Vec::new();
        }
        let pos = self.granted_keys.binary_search(&identity).unwrap_or_else(|i| i);
        self.granted_keys.insert(pos, identity);
        let kit = if self.established { ESTABLISHED_KIT } else { HUT_KIT };
        let mut given = Vec::new();
        for &(item, count) in kit {
            let left = deliver_starter_item(item, count, inv, hunger);
            let added = count - left;
            if added > 0 {
                codex.record(item);
                given.push((item, added));
            }
            if left > 0 {
                self.push_pending(identity, item, left);
            }
        }
        given
    }

    /// Moves any pending claimable starter supplies for `identity` that fit into `hunger.reserve` (for meals) or `inv`.
    pub fn claim(
        &mut self,
        identity: u64,
        inv: &mut Inventory,
        hunger: &mut Hunger,
        codex: &mut Codex,
    ) -> Vec<(ItemId, u32)> {
        let mut claimed = Vec::new();
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].identity != identity {
                i += 1;
                continue;
            }
            let item = self.pending[i].item;
            let count = self.pending[i].count;
            let left = deliver_starter_item(item, count, inv, hunger);
            let taken = count - left;
            if taken > 0 {
                codex.record(item);
                claimed.push((item, taken));
            }
            if left == 0 {
                self.pending.remove(i);
            } else {
                self.pending[i].count = left;
                i += 1;
            }
        }
        claimed
    }

    /// Total unclaimed item count waiting for `identity`.
    pub fn pending_count(&self, identity: u64) -> u32 {
        self.pending.iter().filter(|p| p.identity == identity).map(|p| p.count).sum()
    }

    fn push_pending(&mut self, identity: u64, item: ItemId, count: u32) {
        if count == 0 {
            return;
        }
        match self.pending.binary_search_by_key(&(identity, item.0), |p| (p.identity, p.item.0)) {
            Ok(i) => self.pending[i].count = self.pending[i].count.saturating_add(count),
            Err(i) => self.pending.insert(i, PendingGrant { identity, item, count }),
        }
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.bool(self.active);
        w.bool(self.established);
        w.count(self.granted_keys.len());
        for &k in &self.granted_keys {
            w.u64(k);
        }
        w.count(self.pending.len());
        for p in &self.pending {
            w.u64(p.identity);
            w.item(p.item);
            w.u32(p.count);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<StarterGrants> {
        let active = r.bool()?;
        let established = r.bool()?;
        let n_keys = r.count()?;
        if n_keys > MAX_IDENTITIES {
            return None;
        }
        let mut granted_keys = Vec::with_capacity(n_keys);
        for _ in 0..n_keys {
            granted_keys.push(r.u64()?);
        }
        granted_keys.sort_unstable();
        granted_keys.dedup();
        let n_pend = r.count()?;
        if n_pend > MAX_IDENTITIES * 4 {
            return None;
        }
        let mut pending = Vec::with_capacity(n_pend);
        for _ in 0..n_pend {
            let identity = r.u64()?;
            let item = r.item()?;
            let count = r.u32()?;
            if count > 0 {
                pending.push(PendingGrant { identity, item, count });
            }
        }
        pending.sort_by_key(|p| (p.identity, p.item.0));
        Some(StarterGrants { active, established, granted_keys, pending })
    }
}

/// Places an edible starter meal into `hunger.reserve` first (if empty or matching with room), falling back to `inv`.
/// Returns how many items could not fit anywhere.
fn deliver_starter_item(item: ItemId, count: u32, inv: &mut Inventory, hunger: &mut Hunger) -> u32 {
    let mut left = count;
    if is_edible(item) && (hunger.reserve.is_empty() || hunger.reserve.item == item) {
        let room = stack_size(item).saturating_sub(hunger.reserve.count);
        let put = left.min(room);
        if put > 0 {
            hunger.reserve.item = item;
            hunger.reserve.count += put;
            left -= put;
        }
    }
    if left > 0 {
        inv.add(item, left)
    } else {
        0
    }
}
