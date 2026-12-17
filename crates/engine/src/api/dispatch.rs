//! Power dispatch and the pickup filter, for the Power tab (`web/src/ui/power-order.ts`), the machine panel's priority
//! (`web/src/ui/power-priority.ts`) and the inventory's pickup list (`web/src/ui/pickup-list.ts`). Reads core state;
//! changes queue `Action::Dispatch` / `Action::Pickup` for the local player.

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::factory::dispatch::{DispatchChange, KINDS};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::pickup::PickupChange;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// The fuelled power sources a grid draws on in order, one name per line (indices for `power_order`).
    pub fn power_kinds(&self) -> String {
        KINDS.map(|k| k.name()).join("\n")
    }

    /// The fuelled power sources' colours as `0xRRGGBB`, as `power_kinds`.
    pub fn power_kind_colours(&self) -> Vec<u32> {
        KINDS.iter().map(|k| k.colour()).collect()
    }

    /// The world's order of the fuelled sources, first drawn on first, as indices into `power_kinds`.
    pub fn power_order(&self) -> Vec<u8> {
        self.sim.factory.dispatch.order_indices().to_vec()
    }

    /// Sets the world's order of the fuelled sources (indices into `power_kinds`, each once; next tick).
    pub fn set_power_order(&mut self, order: &[u8]) {
        if let Ok(order) = <[u8; 5]>::try_from(order) {
            self.act(Action::Dispatch(DispatchChange::Order(order)));
        }
    }

    /// The priority of the fuel-burning generator at a cell: 0 first, 1 normal, 2 last; -1 when it isn't one.
    pub fn power_priority(&self, x: i32, y: i32, z: i32) -> i32 {
        self.sim.factory.power_priority(IVec3::new(x, y, z)).map_or(-1, i32::from)
    }

    /// Sets the priority of the fuel-burning generator at a cell (0 first, 1 normal, 2 last; next tick).
    pub fn set_power_priority(&mut self, x: i32, y: i32, z: i32, level: u8) {
        self.act(Action::Dispatch(DispatchChange::Priority { pos: IVec3::new(x, y, z), level }));
    }

    /// The items the local player leaves on the ground until they aim at one and take it.
    pub fn pickup_skips(&self) -> Vec<u16> {
        let Some(core) = self.sim.player(self.local) else { return Vec::new() };
        self.sim.pickup.list(core.key).iter().map(|i| i.0).collect()
    }

    /// Leaves `item` on the ground (`skip`) or picks it up again by walking near it (next tick).
    pub fn set_pickup_skip(&mut self, item: u16, skip: bool) {
        self.act(Action::Pickup(PickupChange::Skip { item: ItemId(item), skip }));
    }

    /// The most items the pickup list holds.
    pub fn pickup_max(&self) -> usize {
        crate::pickup::MAX_ITEMS
    }
}
