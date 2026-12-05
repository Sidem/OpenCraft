//! Storage box slot locks (boxes from `LOCK_FROM_TIER` up). A lock holds what the slot held when it was locked: its
//! stack never leaves the box by belt (`Buffer::feed` skips it), and belts, miners and drones refill it with that item,
//! up to that count and never past it. So a slot of 20 copper wire, locked, keeps 20 wire in the box and lets only
//! the rest out, topping the 20 up again after the player takes some. Sort leaves locked slots where they are. The
//! player's own clicks still move anything in or out of a locked slot: putting more in raises what it keeps, another
//! item makes it keep that one (`Buffer::sync_locks`, each box step). An empty slot cannot be locked.
//!
//! Invariants: `Buffer::locks` is empty (no lock ever set: every machine) or as long as `slots`, an empty `Stack`
//! for an unlocked slot. A locked slot holding a stack keeps that stack's item (`lock_of`). Saved after the box's label
//! from `SAVE_VERSION` 98: a count, then (slot, item, count) each. Only belts are held back: drones and the player
//! take freely.

use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::{add_to_slots, sort_stacks, Stack};
use crate::item::{stack_size, ItemId};
use crate::math::IVec3;

use super::buffer::Buffer;
use super::{Factory, Slot};

/// The first box tier (0 is Mk1) whose slots can be locked.
pub const LOCK_FROM_TIER: u8 = 1;

impl Factory {
    /// What each slot of the box at `pos` keeps (an empty stack: unlocked), or `None` where there is no box whose slots
    /// can lock (a Mk1 box, a wagon, nothing).
    pub fn box_locks(&self, pos: IVec3) -> Option<Vec<Stack>> {
        let Some(&Slot::Storage(i)) = self.at.get(&pos) else { return None };
        let s = &self.storages[i as usize];
        (s.tier >= LOCK_FROM_TIER).then(|| (0..s.buf.slots.len()).map(|k| s.buf.lock_of(k)).collect())
    }

    /// Locks (`on`) slot `slot` of the box at `pos` to what it holds, or unlocks it. Nothing happens for a Mk1 box, a
    /// wagon, a slot past the end, or locking an empty slot.
    pub fn lock_box_slot(&mut self, pos: IVec3, slot: usize, on: bool) {
        let Some(&Slot::Storage(i)) = self.at.get(&pos) else { return };
        let s = &mut self.storages[i as usize];
        if s.tier >= LOCK_FROM_TIER {
            s.buf.set_lock(slot, on);
        }
    }

    /// Makes slot `slot` of the box at `pos` keep `stack`, empty as it may be (a box built from a plan).
    pub fn keep_in_slot(&mut self, pos: IVec3, slot: usize, stack: Stack) {
        let Some(&Slot::Storage(i)) = self.at.get(&pos) else { return };
        let s = &mut self.storages[i as usize];
        let (n, held) = (s.buf.slots.len(), s.buf.slots.get(slot).copied().unwrap_or_default());
        if s.tier < LOCK_FROM_TIER || slot >= n || !held.is_empty() && held.item != stack.item {
            return;
        }
        if s.buf.locks.is_empty() {
            s.buf.locks = vec![Stack::default(); n];
        }
        s.buf.locks[slot] = stack;
    }

    /// Adds `n` of `item` to the box or wagon at `pos` as a click stores it; returns what didn't fit (all of it where
    /// there is neither).
    pub fn box_store(&mut self, pos: IVec3, item: ItemId, n: u32) -> u32 {
        match self.at.get(&pos) {
            Some(&Slot::Storage(i)) => self.storages[i as usize].receive(item, n),
            _ => self.car_slots_mut(pos).map_or(n, |b| add_to_slots(b, item, n)),
        }
    }

    /// Sorts the box or wagon at `pos` (`sort_stacks`), a box's locked slots staying where they are.
    pub fn sort_box(&mut self, pos: IVec3) {
        match self.at.get(&pos) {
            Some(&Slot::Storage(i)) => self.storages[i as usize].buf.sort_unlocked(),
            _ => {
                if let Some(b) = self.car_slots_mut(pos) {
                    sort_stacks(b);
                }
            }
        }
    }
}

impl Buffer {
    /// What slot `i` keeps: the item and the count it refills to; an empty stack when it is unlocked.
    pub fn lock_of(&self, i: usize) -> Stack {
        let Some(&lock) = self.locks.get(i).filter(|l| !l.is_empty()) else { return Stack::default() };
        let s = self.slots[i];
        if s.is_empty() {
            lock
        } else {
            Stack { item: s.item, count: lock.count }
        }
    }

    /// Whether slot `i` is locked.
    pub fn locked(&self, i: usize) -> bool {
        self.locks.get(i).is_some_and(|l| !l.is_empty())
    }

    /// Fits each lock to the stack its slot holds: another item is kept instead, more than it kept raises the count.
    pub(super) fn sync_locks(&mut self) {
        for (l, s) in self.locks.iter_mut().zip(&self.slots) {
            if l.is_empty() || s.is_empty() {
                continue;
            }
            l.count = if l.item == s.item { l.count.max(s.count) } else { s.count };
            l.item = s.item;
        }
    }

    /// Room for `item` in slot `i`: a locked slot takes its own item up to the count it keeps.
    pub(super) fn room_locked(&self, i: usize, item: ItemId) -> u32 {
        let s = self.slots[i];
        let lock = self.lock_of(i);
        if !lock.is_empty() {
            return if lock.item == item { lock.count.min(stack_size(item)).saturating_sub(s.count) } else { 0 };
        }
        if s.is_empty() || s.item == item {
            stack_size(item).saturating_sub(s.count)
        } else {
            0
        }
    }

    /// `add` once a slot was ever locked: the item's own locked slots first, then its unlocked stacks, then empty
    /// unlocked slots. Returns what didn't fit.
    pub(super) fn add_locked(&mut self, item: ItemId, mut n: u32) -> u32 {
        if item == ItemId::NONE {
            return n;
        }
        for pass in 0..3 {
            for i in 0..self.slots.len() {
                let s = self.slots[i];
                let (locked, kept) = (self.locked(i), self.lock_of(i).item);
                let fits = match pass {
                    0 => locked && kept == item,
                    1 => !locked && !s.is_empty() && s.item == item,
                    _ => !locked && s.is_empty(),
                };
                let k = if fits { n.min(self.room_locked(i, item)) } else { 0 };
                if k > 0 {
                    self.slots[i] = Stack { item, count: s.count + k };
                    n -= k;
                }
            }
        }
        n
    }

    /// Sorts the unlocked slots among themselves (`sort_stacks`); locked slots stay put.
    pub(super) fn sort_unlocked(&mut self) {
        let free: Vec<usize> = (0..self.slots.len()).filter(|&i| !self.locked(i)).collect();
        let mut stacks: Vec<Stack> = free.iter().map(|&i| self.slots[i]).collect();
        sort_stacks(&mut stacks);
        for (&i, s) in free.iter().zip(stacks) {
            self.slots[i] = s;
        }
    }

    /// Locks slot `slot` to what it holds, or unlocks it (nothing for a slot past the end or an empty one to lock).
    fn set_lock(&mut self, slot: usize, on: bool) {
        let Some(s) = self.slots.get(slot).copied() else { return };
        if on && s.is_empty() || !on && self.locks.is_empty() {
            return;
        }
        if self.locks.is_empty() {
            self.locks = vec![Stack::default(); self.slots.len()];
        }
        self.locks[slot] = if on { s } else { Stack::default() };
    }

    /// Writes the locks (a box's, after its label): how many slots are locked, then each slot and what it keeps.
    pub(super) fn write_locks(&self, w: &mut ByteWriter) {
        let locked: Vec<usize> = (0..self.slots.len()).filter(|&i| self.locked(i)).collect();
        w.u8(locked.len() as u8);
        for i in locked {
            let lock = self.lock_of(i);
            w.u8(i as u8);
            w.item(lock.item);
            w.u32(lock.count);
        }
    }

    /// Reads what `write_locks` wrote (nothing before save 98); `None` for a slot past the end or an empty lock.
    pub(super) fn read_locks(&mut self, r: &mut ByteReader) -> Option<()> {
        if r.version < 98 {
            return Some(());
        }
        for _ in 0..r.u8()? {
            let (slot, item, count) = (r.u8()? as usize, r.item()?, r.u32()?);
            if slot >= self.slots.len() || item == ItemId::NONE || count == 0 {
                return None;
            }
            if self.locks.is_empty() {
                self.locks = vec![Stack::default(); self.slots.len()];
            }
            self.locks[slot] = Stack { item, count };
        }
        Some(())
    }
}

#[cfg(test)]
mod tests;
