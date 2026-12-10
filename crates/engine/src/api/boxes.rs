//! Storage box and wagon screens (`web/src/ui/inventory.ts`, `box-label.ts`, `box-locks.ts`): the slots, the slot
//! clicks, Sort, the label (`factory/box_label.rs`) and the slot locks (`factory/box_locks.rs`). Methods only forward;
//! the clicks queue actions for the local player.

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::math::IVec3;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// The box's slots as flat (item, count) pairs; empty if there is no box there.
    pub fn box_slots(&self, x: i32, y: i32, z: i32) -> Vec<u32> {
        let slots = self.sim.factory.box_slots(IVec3::new(x, y, z)).unwrap_or_default();
        slots.iter().flat_map(|s| [s.item.0 as u32, s.count]).collect()
    }

    /// Box-screen click on box slot `slot` (with the cursor stack; `shift` moves it to the inventory).
    pub fn click_box(&mut self, x: i32, y: i32, z: i32, slot: u8, shift: bool) {
        self.act(Action::ClickBox { pos: IVec3::new(x, y, z), slot, shift });
    }

    /// Box-screen right-click on box slot `slot`: like `right_click_slot` (`place` for the shift-right-click).
    pub fn right_click_box(&mut self, x: i32, y: i32, z: i32, slot: u8, place: bool) {
        self.act(Action::RightClickBox { pos: IVec3::new(x, y, z), slot, shift: place });
    }

    /// Box-screen ctrl-click on box slot `slot`: takes one item of it onto the cursor.
    pub fn take_one_box(&mut self, x: i32, y: i32, z: i32, slot: u8) {
        self.act(Action::TakeOneBox { pos: IVec3::new(x, y, z), slot });
    }

    /// Box-screen Sort button: merges and orders the box's stacks (next tick).
    pub fn sort_box(&mut self, x: i32, y: i32, z: i32) {
        self.act(Action::SortBox { pos: IVec3::new(x, y, z) });
    }

    /// The label of the storage box at the cell (a `box_label_names` index), or -1 where there is none (a wagon).
    pub fn box_label(&self, x: i32, y: i32, z: i32) -> i32 {
        self.sim.factory.box_label(IVec3::new(x, y, z)).map_or(-1, i32::from)
    }

    /// Box-screen label chip: what the box's sides show (next tick).
    pub fn label_box(&mut self, x: i32, y: i32, z: i32, label: u8) {
        self.act(Action::LabelBox { pos: IVec3::new(x, y, z), label });
    }

    /// What each slot of the storage box at the cell keeps, as item and count pairs like `box_slots` (0, 0: unlocked);
    /// empty where slots cannot lock (a Mk1 box, a wagon: `factory/box_locks.rs`).
    pub fn box_locks(&self, x: i32, y: i32, z: i32) -> Vec<u32> {
        let locks = self.sim.factory.box_locks(IVec3::new(x, y, z)).unwrap_or_default();
        locks.iter().flat_map(|s| [s.item.0 as u32, s.count]).collect()
    }

    /// Locks box slot `slot` to what it holds (`on`), or unlocks it: a locked stack never leaves by belt.
    pub fn lock_box_slot(&mut self, x: i32, y: i32, z: i32, slot: u8, on: bool) {
        self.act(Action::LockBoxSlot { pos: IVec3::new(x, y, z), slot, on });
    }

    /// The first box tier (0 is Mk1) whose slots can lock.
    pub fn box_lock_tier(&self) -> u8 {
        crate::factory::box_locks::LOCK_FROM_TIER
    }

    /// The labels a box can have, one name a line; `box_label_icons` gives the item each shows (0: what it holds).
    pub fn box_label_names(&self) -> String {
        crate::factory::box_label::LABELS.map(|l| l.0).join("\n")
    }

    pub fn box_label_icons(&self) -> Vec<u16> {
        crate::factory::box_label::LABELS.iter().map(|l| l.1 .0).collect()
    }

    /// Box-screen shift-click on inventory slot `slot`: moves its stack into the box.
    pub fn store_slot(&mut self, x: i32, y: i32, z: i32, slot: u16) {
        self.act(Action::StoreSlot { pos: IVec3::new(x, y, z), slot });
    }

    /// Box-screen shift-right-click on inventory slot `slot`: moves every stack of its item into the box.
    pub fn store_all(&mut self, x: i32, y: i32, z: i32, slot: u16) {
        self.act(Action::StoreAll { pos: IVec3::new(x, y, z), slot });
    }

    /// Box-screen shift-right-click on box slot `slot`: moves every stack of its item into the inventory.
    pub fn take_all(&mut self, x: i32, y: i32, z: i32, slot: u8) {
        self.act(Action::TakeAll { pos: IVec3::new(x, y, z), slot });
    }
}
