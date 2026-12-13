//! Item buffers: the stacks a machine holds (a box's slots, a miner's output, a processing
//! machine's inputs and outputs). The slot count comes from the machine table (`MACHINES`) and never
//! changes. Stacks follow the item's stack size, and filling tops up matching stacks first.

use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::{add_to_slots, Stack};
use crate::item::{stack_size, ItemId};
use crate::math::IVec3;
use crate::tools;
use crate::wood;

use super::belt::Belt;
use super::provenance::Tag;

#[derive(Clone)]
pub struct Buffer {
    pub slots: Vec<Stack>,
    /// A storage box's slot locks (`box_locks.rs`): empty when none was ever set (every machine), else one per slot,
    /// what a locked slot keeps or an empty stack for an unlocked one.
    pub locks: Vec<Stack>,
}

impl Buffer {
    pub fn new(slots: usize) -> Buffer {
        Buffer { slots: vec![Stack::default(); slots], locks: Vec::new() }
    }

    /// Adds up to `n` of `item`; returns what didn't fit.
    pub fn add(&mut self, item: ItemId, n: u32) -> u32 {
        if self.locks.is_empty() {
            add_to_slots(&mut self.slots, item, n)
        } else {
            self.add_locked(item, n)
        }
    }

    /// Whether one more `item` fits.
    pub fn can_accept(&self, item: ItemId) -> bool {
        if !self.locks.is_empty() {
            return self.space_for(item) > 0;
        }
        self.slots.iter().any(|s| s.is_empty() || (s.item == item && s.count < stack_size(item)))
    }

    /// Whether `n` more `item` fit (a tool's uses all at once).
    pub fn can_hold(&self, item: ItemId, n: u32) -> bool {
        self.space_for(item) >= n
    }

    /// How many of `item` it holds.
    /// How many of its slots hold nothing.
    pub fn empty_slots(&self) -> u32 {
        self.slots.iter().filter(|s| s.is_empty()).count() as u32
    }

    pub fn count(&self, item: ItemId) -> u32 {
        self.slots.iter().filter(|s| !s.is_empty() && s.item == item).map(|s| s.count).sum()
    }

    /// How many of `want` it holds, any wood's item of the same form counting for an oak item (`wood.rs`).
    pub fn count_like(&self, want: ItemId) -> u32 {
        wood::kinds(want).map(|i| self.count(i)).sum()
    }

    /// Removes `n` of `want` (it must hold that many) from oak's items first, then by wood number; returns what it took.
    pub fn remove_like(&mut self, want: ItemId, n: u32) -> Vec<Stack> {
        let mut left = n;
        let mut taken = Vec::new();
        for item in wood::kinds(want) {
            let k = left.min(self.count(item));
            if k > 0 {
                self.remove(item, k);
                taken.push(Stack { item, count: k });
                left -= k;
            }
        }
        taken
    }

    /// How many items it holds in all.
    pub fn total(&self) -> u32 {
        self.slots.iter().map(|s| s.count).sum()
    }

    /// How full it is, 0..=100: each slot counts by its share of a full stack, an empty one as nothing.
    pub fn fullness(&self) -> u8 {
        let held: u64 = self
            .slots
            .iter()
            .filter(|s| !s.is_empty())
            .map(|s| s.count as u64 * 10_000 / stack_size(s.item) as u64)
            .sum();
        (held / (self.slots.len().max(1) as u64 * 100)).min(100) as u8
    }

    /// Room left for `item` across all slots.
    pub fn space_for(&self, item: ItemId) -> u32 {
        if !self.locks.is_empty() {
            return (0..self.slots.len()).map(|i| self.room_locked(i, item)).sum();
        }
        let max = stack_size(item);
        let room = |s: &Stack| {
            if s.is_empty() {
                max
            } else if s.item == item {
                max.saturating_sub(s.count)
            } else {
                0
            }
        };
        self.slots.iter().map(room).sum()
    }

    /// Removes `n` items from `slot` (which must hold at least that many).
    pub fn take(&mut self, slot: usize, n: u32) {
        let s = &mut self.slots[slot];
        s.count -= n;
        if s.count == 0 {
            *s = Stack::default();
        }
    }

    /// Removes `n` of `item` (it must hold that many), from the first matching slots.
    pub fn remove(&mut self, item: ItemId, mut n: u32) {
        for i in 0..self.slots.len() {
            let s = self.slots[i];
            if n > 0 && !s.is_empty() && s.item == item {
                let k = n.min(s.count);
                self.take(i, k);
                n -= k;
            }
        }
    }

    /// Offers every stack to `take(item, count)`, which returns how many it accepted.
    pub fn drain(&mut self, mut take: impl FnMut(ItemId, u32) -> u32) {
        for s in self.slots.iter_mut().filter(|s| !s.is_empty()) {
            s.count -= take(s.item, s.count).min(s.count);
            if s.count == 0 {
                *s = Stack::default();
            }
        }
    }

    /// The non-empty stacks (what it drops when the machine is removed).
    pub fn contents(&self) -> Vec<Stack> {
        self.slots.iter().filter(|s| !s.is_empty()).copied().collect()
    }

    /// Pushes one item (a tool, with all its uses) from its last non-empty unlocked slot into the next belt in `outs`
    /// that accepts it, round-robin from `next_out`. How boxes and processing machines feed belts leading away;
    /// `from` is the machine's cell, the origin the item's tag starts with.
    pub fn feed(&mut self, outs: &[u32], next_out: &mut usize, belts: &mut [Belt], from: IVec3) {
        let free = |i: usize| !self.slots[i].is_empty() && !self.locked(i);
        let Some(src) = (0..self.slots.len()).rev().find(|&i| free(i)) else { return };
        let item = self.slots[src].item;
        let lot = tools::lot(item, self.slots[src].count);
        let n = outs.len();
        for i in 0..n {
            let slot = (*next_out + i) % n;
            if belts[outs[slot] as usize].accept(item, lot, Tag::made_at(from), false, 0.0) {
                self.take(src, lot);
                *next_out = (slot + 1) % n;
                return;
            }
        }
    }

    /// Every slot in order.
    pub fn write_state(&self, w: &mut ByteWriter) {
        self.slots.iter().for_each(|s| s.write_state(w));
    }

    pub fn read_state(r: &mut ByteReader, slots: usize) -> Option<Buffer> {
        let mut b = Buffer::new(slots);
        for s in &mut b.slots {
            *s = Stack::read_state(r)?;
        }
        Some(b)
    }
}
