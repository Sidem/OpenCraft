//! The inventory screen and hotbar readouts: slots, the cursor stack, worn gear, and pickup notifications.

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::equipment::{self, SLOTS, SLOT_NAMES};
use crate::inventory::{HOTBAR_SLOTS, MAX_SLOTS};
use crate::item::ItemId;
use crate::research::Unlock;
use crate::Game;

#[wasm_bindgen]
impl Game {
    pub fn inventory_version(&self) -> u32 {
        self.inventory().version
    }

    pub fn hotbar_size(&self) -> u32 {
        HOTBAR_SLOTS as u32
    }

    /// All slots in use: the hotbar (0..9) followed by the backpack (more with a hauler pack on).
    pub fn inventory_size(&self) -> u32 {
        self.inventory().capacity() as u32
    }

    /// The most slots there can be (the screen makes this many and hides those a pack has not opened).
    pub fn inventory_max_size(&self) -> u32 {
        MAX_SLOTS as u32
    }

    /// Equipment slots (back, boots, torso, tool belt), and the item worn in each (0 for nothing).
    pub fn gear_slots(&self) -> u32 {
        SLOTS as u32
    }

    pub fn gear_slot_name(&self, slot: u32) -> String {
        SLOT_NAMES.get(slot as usize).copied().unwrap_or_default().to_string()
    }

    /// What the equipment screen sketches in an empty slot: the first gear made for equipment `slot`, and a torch for
    /// `slot` = `gear_slots()` (the left hand).
    pub fn gear_slot_example(&self, slot: u32) -> u16 {
        let first = equipment::GEAR.iter().find(|g| g.slot == slot as usize).map(|g| g.item);
        first.unwrap_or(ItemId::from(crate::block::TORCH)).0
    }

    pub fn worn_item(&self, slot: u32) -> u16 {
        self.inventory().worn.get(slot as usize).map_or(0, |i| i.0)
    }

    /// What an item does when worn (empty for anything that is not gear).
    pub fn gear_blurb(&self, item: u16) -> String {
        equipment::gear(ItemId(item)).map_or_else(String::new, |g| g.blurb.to_string())
    }

    /// The in-place upgrade of what is worn in equipment `slot` (a pack, gloves or a Tool Belt): `[next tier, item it
    /// takes, how many, how many held, unlocked (0 or 1)]`, or empty when nothing there has a tier above.
    pub fn gear_upgrade(&self, slot: u32) -> Vec<u32> {
        let inv = self.inventory();
        let Some(&worn) = inv.worn.get(slot as usize) else { return Vec::new() };
        let Some((next, cost, n)) = equipment::next_tier(worn) else { return Vec::new() };
        let unlocked = self.sim.factory.research.has(Unlock::Recipe(next));
        vec![u32::from(next.0), u32::from(cost.0), n, inv.count(cost), u32::from(unlocked)]
    }

    /// Raises what is worn in equipment `slot` one tier in place (next tick).
    pub fn upgrade_gear(&mut self, slot: u32) {
        self.act(Action::UpgradeGear { slot: slot.min(u8::MAX as u32) as u8 });
    }

    /// Equipment-panel click (next tick): swaps the cursor stack with the gear in `slot`; `shift` takes it off.
    pub fn click_gear(&mut self, slot: u32, shift: bool) {
        self.act(Action::ClickGear { slot: slot.min(u8::MAX as u32) as u8, shift });
    }

    /// The left hand's stack (`offhand.rs`): its item (0 for nothing) and count.
    pub fn offhand_item(&self) -> u16 {
        self.inventory().offhand.item.0
    }

    pub fn offhand_count(&self) -> u32 {
        self.inventory().offhand.count
    }

    /// What `G` does with the left hand's item (`left_hand::LEFT_*`): 0 nothing, 1 scan, 2 drill, 3 telescope, 4 hook.
    pub fn left_use(&self) -> u8 {
        crate::left_hand::left_use_of(self.left_item())
    }

    /// Whether `item` may be placed in the left hand (`offhand::allowed`: left-hand tools and lights).
    pub fn offhand_allowed(&self, item: u16) -> bool {
        crate::offhand::allowed(ItemId(item))
    }

    /// Swaps the selected hotbar stack with the left hand's (next tick).
    pub fn swap_offhand(&mut self) {
        self.act(Action::Offhand { swap: true });
    }

    /// Inventory-screen click on the left hand (next tick): like a slot, with the cursor stack.
    pub fn click_offhand(&mut self) {
        self.act(Action::Offhand { swap: false });
    }

    pub fn slot_item(&self, slot: u32) -> u16 {
        self.inventory().slots.get(slot as usize).map_or(0, |s| s.item.0)
    }

    pub fn slot_count(&self, slot: u32) -> u32 {
        self.inventory().slots.get(slot as usize).map_or(0, |s| s.count)
    }

    pub fn selected_slot(&self) -> u32 {
        self.inventory().selected as u32
    }

    /// Inventory screen click (applied at the next tick; watch `inventory_version`). `shift` moves the
    /// stack between hotbar and backpack.
    pub fn click_slot(&mut self, slot: u32, shift: bool) {
        self.act(Action::ClickSlot { slot: slot.min(u32::from(u16::MAX)) as u16, shift });
    }

    /// Right-click on an inventory slot (next tick): takes half of it onto the cursor, or half of what is left onto a
    /// cursor holding the same item. With `place`, the shift-right-click while holding a stack: puts one item in.
    pub fn right_click_slot(&mut self, slot: u32, place: bool) {
        self.act(Action::RightClickSlot { slot: slot.min(u32::from(u16::MAX)) as u16, shift: place });
    }

    /// Ctrl-click on an inventory slot: takes one item of it onto the cursor (a tool whole).
    pub fn take_one_slot(&mut self, slot: u32) {
        self.act(Action::TakeOneSlot { slot: slot.min(u32::from(u16::MAX)) as u16 });
    }

    /// Shift-right-click outside the inventory screen while holding a stack: throws one item out.
    pub fn throw_cursor(&mut self) {
        self.act(Action::ThrowCursor);
    }

    /// A stack dragged out of the inventory screen and dropped outside it: throws the whole stack on the cursor.
    pub fn throw_cursor_all(&mut self) {
        self.act(Action::ThrowCursorAll);
    }

    /// Shift-right-click on an inventory slot: moves every stack of its item between hotbar and backpack.
    pub fn quick_move_all(&mut self, slot: u32) {
        self.act(Action::QuickMoveAll { slot: slot.min(u32::from(u16::MAX)) as u16 });
    }

    /// Sorts the backpack (next tick; the hotbar keeps its layout).
    pub fn sort_inventory(&mut self) {
        self.act(Action::SortInventory);
    }

    pub fn cursor_item(&self) -> u16 {
        self.inventory().cursor.item.0
    }

    pub fn cursor_count(&self) -> u32 {
        self.inventory().cursor.count
    }

    /// Closing the inventory screen: the stack on the cursor goes back (or is thrown if full).
    pub fn close_inventory(&mut self) {
        self.act(Action::CloseInventory);
    }

    pub fn item_total(&self, item: u16) -> u32 {
        self.inventory().count_like(ItemId(item))
    }

    /// Exact count of `item` in the player's inventory (hotbar, backpack, cursor, offhand, and worn gear).
    /// Tools count as one item per occupied slot rather than summing their remaining durability.
    pub fn item_inventory_count(&self, item: u16) -> u32 {
        let id = ItemId(item);
        if id == ItemId::NONE {
            return 0;
        }
        let inv = self.inventory();
        let is_tool = crate::tools::tool(id).is_some();
        let stack_n = |s: crate::inventory::Stack| -> u32 {
            if s.item == id && !s.is_empty() {
                if is_tool {
                    1
                } else {
                    s.count
                }
            } else {
                0
            }
        };
        let mut total: u32 = inv.open().iter().map(|&s| stack_n(s)).sum();
        total += stack_n(inv.cursor);
        total += stack_n(inv.offhand);
        total += inv.worn.iter().filter(|&&w| w == id).count() as u32;
        total
    }

    /// Total count of `item` stored across all storage boxes, silos, docks, landing pads, and train wagons.
    pub fn item_storage_count(&self, item: u16) -> u32 {
        self.sim.factory.storage_total(ItemId(item))
    }

    /// Pops the next pickup notification; read it with `pickup_item` / `pickup_count`.
    pub fn next_pickup(&mut self) -> bool {
        match self.pickups.pop_front() {
            Some(p) => {
                self.cur_pickup = p;
                true
            }
            None => false,
        }
    }

    pub fn pickup_item(&self) -> u16 {
        self.cur_pickup.0 .0
    }

    pub fn pickup_count(&self) -> u32 {
        self.cur_pickup.1
    }
}
