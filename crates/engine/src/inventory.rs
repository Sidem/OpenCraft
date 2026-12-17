//! Player inventory: a 9-slot hotbar (slots 0..9) plus a 45-slot backpack page (5 rows of 9; more with a worn hauler
//! pack: `capacity`, `equipment.rs`, which also owns the `worn` gear), and the stack held by
//! the mouse cursor while the inventory screen is open. `version` increments on every change so
//! the UI redraws only when needed. The stack operations shared with storage boxes (`add_to_slots`,
//! `click_stack`, `split_stack`, `place_one`, `sort_stacks`) are in `inventory/stacks.rs`.

use crate::bytes::{ByteReader, ByteWriter};
use crate::equipment::{self, SLOTS};
use crate::item::{stack_size, ItemId};
use crate::tools;
use crate::wood;

pub const HOTBAR_SLOTS: usize = 9;
/// Sentinel value for `Inventory::selected` meaning no hotbar slot is selected (empty hands).
pub const NO_SLOT: usize = HOTBAR_SLOTS;
/// Slots without gear: 9 hotbar + 45 backpack (5 rows of 9). A hauler pack opens up to `MAX_SLOTS - INVENTORY_SLOTS` more.
pub const INVENTORY_SLOTS: usize = 54;
/// The base slots and the Mk5 pack's 225 (+45 per pack tier, 6 backpack pages of 45; a test checks the two agree).
pub const MAX_SLOTS: usize = 279;
/// Base and max slots saves before version 106 held (9 hotbar + 27 base + 99 pack).
pub(crate) const LEGACY_INVENTORY_SLOTS: usize = 36;
pub(crate) const LEGACY_MAX_SLOTS: usize = 135;
/// The pack rows saves before version 42 held (the Mk2 pack's 18).
const LEGACY_PACK_ROWS: usize = 18;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    pub item: ItemId,
    pub count: u32,
}

impl Stack {
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Item and count; every empty stack writes as (`ItemId::NONE`, 0), whatever item it last held.
    pub fn write_state(&self, w: &mut ByteWriter) {
        w.item(if self.is_empty() { ItemId::NONE } else { self.item });
        w.u32(self.count);
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Stack> {
        let (item, count) = (r.item()?, r.u32()?);
        let count = if r.version < 128
            && matches!(item.places(), Some(crate::block::UNDERPASS_IN | crate::block::UNDERPASS_OUT))
        {
            count.div_ceil(2)
        } else {
            count
        };
        match count {
            0 => Some(Stack::default()),
            n if item != ItemId::NONE && n <= stack_size(item) => Some(Stack { item, count }),
            _ => None,
        }
    }
}

pub mod kinds;
mod stacks;
pub use stacks::{add_to_slots, click_stack, move_all_of, place_one, sort_stacks, split_stack, take_one};

#[derive(Clone)]
pub struct Inventory {
    /// Only the first `capacity()` are in use; the rest are always empty.
    pub slots: [Stack; MAX_SLOTS],
    /// Worn gear, one item per equipment slot (`equipment.rs`); `ItemId::NONE` for nothing.
    pub worn: [ItemId; SLOTS],
    /// The stack in the left hand (`offhand.rs`); empty for nothing.
    pub offhand: Stack,
    pub selected: usize,
    /// Held by the mouse in the inventory screen.
    pub cursor: Stack,
    /// Bumped on every change so the UI can skip redundant redraws.
    pub version: u32,
}

impl Default for Inventory {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl Inventory {
    pub const EMPTY: Inventory = {
        let none = Stack { item: ItemId::NONE, count: 0 };
        Inventory {
            slots: [none; MAX_SLOTS],
            worn: [ItemId::NONE; SLOTS],
            offhand: none,
            selected: 0,
            cursor: none,
            version: 0,
        }
    };

    /// Core state: slots, cursor and selection (not `version`, which only serves the UI), then the pack rows and
    /// the worn gear (version 29 on; 18 rows before version 42, `MAX_SLOTS - INVENTORY_SLOTS` since) and the
    /// off-hand stack (version 60 on).
    pub fn write_state(&self, w: &mut ByteWriter) {
        for s in &self.slots[..INVENTORY_SLOTS] {
            s.write_state(w);
        }
        self.cursor.write_state(w);
        w.u8(self.selected as u8);
        for s in &self.slots[INVENTORY_SLOTS..] {
            s.write_state(w);
        }
        for &item in &self.worn {
            w.item(item);
        }
        self.offhand.write_state(w);
    }

    /// Writes the pre-save-106 layout (36 base + 99 pack slots) for legacy-save migration tests.
    #[cfg(test)]
    pub(crate) fn write_state_v104(&self, w: &mut ByteWriter) {
        for s in &self.slots[..LEGACY_INVENTORY_SLOTS] {
            s.write_state(w);
        }
        self.cursor.write_state(w);
        w.u8(self.selected as u8);
        for s in &self.slots[LEGACY_INVENTORY_SLOTS..LEGACY_MAX_SLOTS] {
            s.write_state(w);
        }
        for &item in &self.worn {
            w.item(item);
        }
        self.offhand.write_state(w);
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Inventory> {
        let mut inv = Inventory::default();
        let base = if r.version >= 106 { INVENTORY_SLOTS } else { LEGACY_INVENTORY_SLOTS };
        for s in &mut inv.slots[..base] {
            *s = Stack::read_state(r)?;
        }
        inv.cursor = Stack::read_state(r)?;
        inv.selected = r.u8()? as usize;
        if r.version >= 29 {
            let rows = if r.version >= 106 {
                MAX_SLOTS - INVENTORY_SLOTS
            } else if r.version >= 42 {
                LEGACY_MAX_SLOTS - LEGACY_INVENTORY_SLOTS
            } else {
                LEGACY_PACK_ROWS
            };
            for s in &mut inv.slots[base..base + rows] {
                *s = Stack::read_state(r)?;
            }
            // Four slots before version 43 (the jetpack slot came after them), five before version 44 (gloves), six
            // before version 78 (head).
            let worn = match r.version {
                78.. => SLOTS,
                44..=77 => equipment::GLOVES_SLOTS,
                43 => equipment::JETPACK_SLOTS,
                _ => equipment::LEGACY_SLOTS,
            };
            for (slot, item) in inv.worn.iter_mut().enumerate().take(worn) {
                *item = r.item()?;
                // Before 87 the Tool belt slot held the Mining Rig, which `belt_from_tools` turns into a belt below.
                let rig = r.version < 87 && slot == equipment::BELT && *item == crate::item::MINING_RIG;
                if *item != ItemId::NONE && !rig && !equipment::gear(*item).is_some_and(|g| g.slot == slot) {
                    return None;
                }
            }
        }
        if r.version < 43 {
            inv.wear_old_jetpack();
        }
        if r.version >= 60 {
            inv.offhand = Stack::read_state(r)?;
        }
        if r.version < 87 {
            inv.belt_from_tools();
        }
        let valid_sel = inv.selected < HOTBAR_SLOTS || (r.version >= 124 && inv.selected == NO_SLOT);
        (valid_sel && !inv.stranded()).then_some(inv)
    }

    /// The slots in use.
    pub fn open(&self) -> &[Stack] {
        &self.slots[..self.capacity()]
    }

    pub fn open_mut(&mut self) -> &mut [Stack] {
        let n = self.capacity();
        &mut self.slots[..n]
    }

    /// Room left for `item` across all slots.
    pub fn space_for(&self, item: ItemId) -> u32 {
        let max = stack_size(item);
        self.open()
            .iter()
            .map(|s| match s {
                s if s.is_empty() => max,
                s if s.item == item => max.saturating_sub(s.count),
                _ => 0,
            })
            .sum()
    }

    /// Adds items: tops up existing stacks anywhere, then fills empty hotbar slots before the
    /// backpack. Returns what didn't fit.
    pub fn add(&mut self, item: ItemId, count: u32) -> u32 {
        if item == ItemId::NONE || count == 0 {
            return count;
        }
        let left = add_to_slots(self.open_mut(), item, count);
        if left != count {
            self.version += 1;
        }
        left
    }

    /// Total number of `item` held.
    pub fn count(&self, item: ItemId) -> u32 {
        self.open().iter().filter(|s| s.item == item).map(|s| s.count).sum()
    }

    /// How many of `want` it holds, counting any wood's item of the same form when `want` is an oak item (`wood.rs`).
    pub fn count_like(&self, want: ItemId) -> u32 {
        wood::kinds(want).map(|i| self.count(i)).sum()
    }

    /// Removes `n` of `want` or another wood's item of its form: oak's first, then by wood number (`wood::kinds`).
    /// Returns what was taken; empty (and nothing removed) when there are fewer than `n`.
    pub fn remove_like(&mut self, want: ItemId, n: u32) -> Vec<Stack> {
        if self.count_like(want) < n {
            return Vec::new();
        }
        let mut left = n;
        let mut taken = Vec::new();
        for item in wood::kinds(want) {
            let k = left.min(self.count(item));
            if k > 0 && self.remove(item, k) {
                taken.push(Stack { item, count: k });
                left -= k;
            }
        }
        taken
    }

    /// Removes `n` of `item`, backpack first so the hotbar keeps its layout. All or nothing.
    pub fn remove(&mut self, item: ItemId, mut n: u32) -> bool {
        if self.count(item) < n {
            return false;
        }
        for s in self.open_mut().iter_mut().rev().filter(|s| s.item == item && !s.is_empty()) {
            let k = n.min(s.count);
            s.count -= k;
            n -= k;
            if s.count == 0 {
                *s = Stack::default();
            }
            if n == 0 {
                break;
            }
        }
        self.version += 1;
        true
    }

    pub fn selected_stack(&self) -> Stack {
        if self.selected < HOTBAR_SLOTS {
            self.slots[self.selected]
        } else {
            Stack::default()
        }
    }

    /// Removes up to `n` items from `slot`, returning the item id and amount taken.
    pub fn take_slot(&mut self, slot: usize, n: u32) -> Option<(ItemId, u32)> {
        let s = self.open_mut().get_mut(slot)?;
        if s.is_empty() || n == 0 {
            return None;
        }
        let taken = n.min(s.count);
        let item = s.item;
        s.count -= taken;
        if s.count == 0 {
            *s = Stack::default();
        }
        self.version += 1;
        Some((item, taken))
    }

    /// Consumes up to `n` items from `slot` (e.g. placing a block). When a hotbar slot runs out and the
    /// backpack holds another stack of the same item, moves that stack into the same hotbar slot.
    pub fn consume_slot(&mut self, slot: usize, n: u32) -> Option<(ItemId, u32)> {
        let (item, taken) = self.take_slot(slot, n)?;
        if slot < HOTBAR_SLOTS && self.slots[slot].is_empty() {
            self.refill_hotbar(slot, item);
        }
        Some((item, taken))
    }

    /// Moves the first stack of `item` from the backpack into the empty hotbar `slot`, if one is there.
    pub(crate) fn refill_hotbar(&mut self, slot: usize, item: ItemId) {
        let cap = self.capacity();
        if slot >= HOTBAR_SLOTS || !self.slots[slot].is_empty() {
            return;
        }
        let Some(src) = (HOTBAR_SLOTS..cap).find(|&s| self.slots[s].item == item && !self.slots[s].is_empty()) else {
            return;
        };
        self.slots[slot] = std::mem::take(&mut self.slots[src]);
        self.version += 1;
    }

    pub fn select(&mut self, slot: usize) {
        if slot <= HOTBAR_SLOTS && slot != self.selected {
            self.selected = slot;
            self.version += 1;
        }
    }

    /// Cycles through the 9 hotbar slots and the empty-hands stop (`NO_SLOT`).
    pub fn scroll(&mut self, delta: i32) {
        if delta == 0 {
            return;
        }
        let n = (HOTBAR_SLOTS + 1) as i32;
        self.select((self.selected as i32 + delta).rem_euclid(n) as usize);
    }

    /// Inventory-screen click: pick up, put down, merge or swap with the cursor stack.
    pub fn click(&mut self, slot: usize) {
        let capacity = self.capacity();
        let Some(s) = self.slots[..capacity].get_mut(slot) else { return };
        if click_stack(s, &mut self.cursor) {
            self.version += 1;
        }
    }

    /// Inventory-screen right-click (`split_stack`), or with `place` the shift-right-click (`place_one`).
    pub fn right_click(&mut self, slot: usize, place: bool) {
        let capacity = self.capacity();
        let Some(s) = self.slots[..capacity].get_mut(slot) else { return };
        let changed = if place { place_one(s, &mut self.cursor) } else { split_stack(s, &mut self.cursor) };
        if changed {
            self.version += 1;
        }
    }

    /// Ctrl-click on `slot`: moves one item (a tool whole) from the slot onto the cursor.
    pub fn take_one(&mut self, slot: usize) {
        let capacity = self.capacity();
        let Some(s) = self.slots[..capacity].get_mut(slot) else { return };
        if take_one(s, &mut self.cursor) {
            self.version += 1;
        }
    }

    /// Takes what a shift-right-click outside the screen throws from the cursor: one item, or a tool whole.
    pub fn take_cursor_one(&mut self) -> Option<Stack> {
        let c = &mut self.cursor;
        if c.is_empty() {
            return None;
        }
        let n = if tools::tool(c.item).is_some() { c.count } else { 1 };
        let thrown = Stack { item: c.item, count: n };
        c.count -= n;
        if c.is_empty() {
            *c = Stack::default();
        }
        self.version += 1;
        Some(thrown)
    }

    /// Takes the whole cursor stack out to be thrown (a stack dragged out of the inventory screen).
    pub fn take_cursor_all(&mut self) -> Option<Stack> {
        let thrown = std::mem::take(&mut self.cursor);
        if thrown.is_empty() {
            return None;
        }
        self.version += 1;
        Some(thrown)
    }

    /// Removes `n` items from the cursor stack (what a machine took from it).
    pub fn take_from_cursor(&mut self, n: u32) {
        let c = &mut self.cursor;
        c.count = c.count.saturating_sub(n);
        if c.is_empty() {
            *c = Stack::default();
        }
        self.version += 1;
    }

    /// Shift-click: moves a stack between the hotbar and the backpack.
    pub fn quick_move(&mut self, slot: usize) {
        let capacity = self.capacity();
        if slot >= capacity || self.slots[slot].is_empty() {
            return;
        }
        let s = std::mem::take(&mut self.slots[slot]);
        let target = if slot < HOTBAR_SLOTS { HOTBAR_SLOTS..capacity } else { 0..HOTBAR_SLOTS };
        let left = add_to_slots(&mut self.slots[target], s.item, s.count);
        if left > 0 {
            self.slots[slot] = Stack { item: s.item, count: left };
        }
        self.version += 1;
    }

    /// Shift-right-click: moves every stack of the item in `slot` between the hotbar and the backpack.
    pub fn quick_move_all(&mut self, slot: usize) {
        let Some(item) = self.open().get(slot).map(|s| s.item) else { return };
        let (hotbar, backpack) = self.open_mut().split_at_mut(HOTBAR_SLOTS);
        let moved =
            if slot < HOTBAR_SLOTS { move_all_of(hotbar, backpack, item) } else { move_all_of(backpack, hotbar, item) };
        if moved {
            self.version += 1;
        }
    }

    /// Sorts the backpack (the hotbar keeps the layout the player made).
    pub fn sort(&mut self) {
        let before = self.slots;
        let capacity = self.capacity();
        sort_stacks(&mut self.slots[HOTBAR_SLOTS..capacity]);
        if self.slots != before {
            self.version += 1;
        }
    }

    /// Puts the cursor stack back into the inventory. Returns whatever didn't fit.
    pub fn return_cursor(&mut self) -> Stack {
        let c = std::mem::take(&mut self.cursor);
        if c.is_empty() {
            return c;
        }
        self.version += 1;
        let left = add_to_slots(self.open_mut(), c.item, c.count);
        Stack { item: if left > 0 { c.item } else { ItemId::NONE }, count: left }
    }
}

#[cfg(test)]
mod tests;
