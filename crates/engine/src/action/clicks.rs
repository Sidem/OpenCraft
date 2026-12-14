//! The inventory-screen and box-screen clicks (`Action::ClickSlot`, `ClickBox`, `ClickGear`, `Offhand`, the shift-clicks, the ctrl-clicks that take one, the
//! right-clicks that split a stack or place one item, and the sorts): what each does to the player's inventory and the box they touch. To add one: its arm below, and a
//! line naming it in `Sim::apply_to_player`.

use crate::inventory::{click_stack, move_all_of, place_one, split_stack, take_one, Stack};
use crate::item::ItemId;
use crate::sim::{PlayerId, Sim, SimEvent};

use super::Action;

impl Sim {
    /// Applies one of the click actions listed in `apply_to_player` (any other does nothing).
    pub(super) fn apply_click(&mut self, player: PlayerId, action: Action) {
        let Some(Some(core)) = self.players.get_mut(player.0 as usize) else { return };
        let inv = &mut core.inventory;
        match action {
            Action::ClickGear { slot, shift } => inv.click_gear(slot as usize, shift),
            Action::Offhand { swap: true } => inv.swap_offhand(),
            Action::Offhand { swap: false } => inv.click_offhand(),
            Action::ClickSlot { slot, shift: true } => {
                // A ready-to-eat stack goes to the meal slot first (`food/hunger.rs`), as gear is worn.
                if core.hunger.pack_from(inv, slot as usize, u32::MAX) > 0 {
                    return;
                }
                if !inv.wear_from(slot as usize) {
                    inv.quick_move(slot as usize);
                }
            }
            Action::ClickSlot { slot, shift: false } => inv.click(slot as usize),
            Action::ClickBox { pos, slot, shift } => {
                let Some(s) = self.factory.box_slots_mut(pos).and_then(|b| b.get_mut(slot as usize)) else { return };
                if shift && !s.is_empty() {
                    s.count = inv.add(s.item, s.count);
                    if s.is_empty() {
                        *s = Stack::default();
                    }
                } else if !shift && click_stack(s, &mut inv.cursor) {
                    inv.version += 1;
                }
            }
            Action::RightClickSlot { slot, shift } => inv.right_click(slot as usize, shift),
            Action::RightClickBox { pos, slot, shift } => {
                let Some(s) = self.factory.box_slots_mut(pos).and_then(|b| b.get_mut(slot as usize)) else { return };
                let changed = if shift { place_one(s, &mut inv.cursor) } else { split_stack(s, &mut inv.cursor) };
                if changed {
                    inv.version += 1;
                }
            }
            Action::TakeOneSlot { slot } => inv.take_one(slot as usize),
            Action::TakeOneBox { pos, slot } => {
                let Some(s) = self.factory.box_slots_mut(pos).and_then(|b| b.get_mut(slot as usize)) else { return };
                if take_one(s, &mut inv.cursor) {
                    inv.version += 1;
                }
            }
            Action::ThrowCursor => {
                if let Some(Stack { item, count }) = inv.take_cursor_one() {
                    self.events.push(SimEvent::Thrown { player, item, count });
                }
            }
            Action::ThrowCursorAll => {
                if let Some(Stack { item, count }) = inv.take_cursor_all() {
                    self.events.push(SimEvent::Thrown { player, item, count });
                }
            }
            Action::StoreSlot { pos, slot } => {
                if self.factory.box_slots(pos).is_none() {
                    return;
                }
                let Some((item, n)) = inv.take_slot(slot as usize, u32::MAX) else { return };
                let left = self.factory.box_store(pos, item, n);
                if left > 0 {
                    inv.slots[slot as usize] = Stack { item, count: left };
                }
            }
            Action::QuickMoveAll { slot } => inv.quick_move_all(slot as usize),
            Action::StoreAll { pos, slot } => {
                let item = inv.open().get(slot as usize).map_or(ItemId::NONE, |s| s.item);
                if self.factory.box_slots(pos).is_none() || item == ItemId::NONE {
                    return;
                }
                // Like `move_all_of`, through the box's own add so its locked slots take only their kind.
                let mut moved = false;
                for s in inv.open_mut().iter_mut().filter(|s| s.item == item && !s.is_empty()) {
                    let left = self.factory.box_store(pos, item, s.count);
                    moved |= left != s.count;
                    *s = if left == 0 { Stack::default() } else { Stack { item, count: left } };
                    if left > 0 {
                        break; // the box is full of this item
                    }
                }
                if moved {
                    inv.version += 1;
                }
            }
            Action::TakeAll { pos, slot } => {
                let Some(b) = self.factory.box_slots_mut(pos) else { return };
                let item = b.get(slot as usize).map_or(ItemId::NONE, |s| s.item);
                if move_all_of(b, inv.open_mut(), item) {
                    inv.version += 1;
                }
            }
            Action::SortInventory => inv.sort(),
            Action::SortBox { pos } => self.factory.sort_box(pos),
            _ => {}
        }
    }
}
