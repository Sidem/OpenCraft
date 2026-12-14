//! What a processor takes in: how much of an item it has room and a use for (by what it makes, burns or stores),
//! and putting items where they belong (fuel, input or output buffer).

use crate::block::is_sapling;
use crate::item::{stack_size, ItemId, EMPTY_BARREL};
use crate::recipes::recycling::millicoins;
use crate::wood;

use super::{Energy, Pick, Processor};

impl Processor {
    /// How many of `item` it would take now, up to the room in its buffer. `unlocked`: which machine
    /// recipes research allows, by index.
    pub fn room_for(&self, item: ItemId, unlocked: &[bool]) -> u32 {
        if self.is_fuel(item) {
            return self.fuel.space_for(item);
        }
        if self.is_center() {
            return self.center_room(item);
        }
        if matches!(self.energy(), Energy::Diesel | Energy::Reactor) {
            return if item == self.generator_fuel() { self.input.space_for(item) } else { 0 };
        }
        if self.energy() == Energy::Gas {
            return if super::gas::gas_fuel_kj(item).is_some() {
                let cap = stack_size(item).saturating_sub(self.input.count(item));
                self.input.space_for(item).min(cap)
            } else {
                0
            };
        }
        if self.takes_pod(item) {
            return self.input.space_for(item);
        }
        if self.spec.pick == Pick::Depot {
            return self.depot_room(item);
        }
        if self.spec.pick == Pick::Bulk {
            return self.bulk_room(item);
        }
        if self.spec.pick.stores() {
            return self.out.space_for(item);
        }
        if self.spec.pick == Pick::Hangar {
            return self.hangar_room(item).min(self.input.space_for(item));
        }
        if self.spec.pick == Pick::Recycle {
            return if millicoins(item) > 0 && !crate::stock::is_breeding_pair(item) {
                self.input.space_for(item)
            } else {
                0
            };
        }
        if self.spec.pick == Pick::Eject {
            return self.eject_room(item);
        }
        if self.spec.pick == Pick::Grade {
            return self.grader_room(item);
        }
        if self.spec.pick == Pick::Farm {
            let slots = if crate::farm::crop_of_item(item).is_some() {
                &self.input.slots[..2]
            } else if crate::farm::is_fertiliser(item) {
                &self.input.slots[2..]
            } else {
                return 0;
            };
            return slots
                .iter()
                .map(|s| {
                    if s.is_empty() {
                        stack_size(item)
                    } else if s.item == item {
                        stack_size(item).saturating_sub(s.count)
                    } else {
                        0
                    }
                })
                .sum();
        }
        let wanted = match self.spec.pick {
            Pick::Chosen => self.chosen().is_some_and(|r| r.inputs.iter().any(|x| wood::like(item, x.0))),
            Pick::ByInput => self.spec.recipe_using(item, unlocked).is_some(),
            Pick::Pump => item == EMPTY_BARREL,
            Pick::Forest => item.places().is_some_and(is_sapling),
            Pick::Farm => unreachable!(),
            Pick::Pasture => {
                crate::stock::is_breeding_pair(item)
                    || crate::stock::is_livestock_crate(item)
                    || crate::stock::is_feed_item(item)
            }
            Pick::Grade
            | Pick::Bulk
            | Pick::Irrigate
            | Pick::GrowLight
            | Pick::Heat
            | Pick::Fish
            | Pick::Bench
            | Pick::Store
            | Pick::Hangar
            | Pick::Load
            | Pick::Unload
            | Pick::Research
            | Pick::Recycle
            | Pick::Pods
            | Pick::Land
            | Pick::Depot
            | Pick::Eject => false,
        };
        // One item fills at most one input slot (a stack), so a belt of one input can't crowd out the others.
        let cap = match self.spec.pick {
            Pick::Chosen | Pick::ByInput => {
                stack_size(item).saturating_sub(self.input.count_like(wood::standard(item)))
            }
            _ => u32::MAX,
        };
        if wanted {
            self.input.space_for(item).min(cap)
        } else {
            0
        }
    }

    /// Hands the stack in panel slot `i` (inputs, then fuel, then outputs and byproducts: `Processor::panel`) to
    /// `take(item, count)`, which returns how many it accepted; the rest stays. Lets a player clear a stuck input.
    pub fn take_slot(&mut self, i: usize, mut take: impl FnMut(ItemId, u32) -> u32) {
        if self.spec.pick == Pick::Bulk {
            if i == 0 {
                self.bulk_drain(take);
            }
            return;
        }
        let buffers = [&mut self.input, &mut self.fuel, &mut self.out, &mut self.side];
        let mut i = i;
        for buf in buffers {
            if i < buf.slots.len() {
                let s = buf.slots[i];
                if !s.is_empty() {
                    let n = take(s.item, s.count).min(s.count);
                    buf.take(i, n);
                }
                return;
            }
            i -= buf.slots.len();
        }
    }

    /// Puts up to `n` of `item` where it belongs; returns how many went in.
    pub fn insert(&mut self, item: ItemId, n: u32, unlocked: &[bool]) -> u32 {
        if self.spec.pick == Pick::Bulk {
            return self.bulk_insert(item, n);
        }
        let put = n.min(self.room_for(item, unlocked));
        if self.spec.pick == Pick::Farm {
            let slots =
                if crate::farm::is_fertiliser(item) { &mut self.input.slots[2..] } else { &mut self.input.slots[..2] };
            return put - crate::inventory::add_to_slots(slots, item, put);
        }
        let buf = match () {
            _ if self.is_fuel(item) => &mut self.fuel,
            _ if self.takes_pod(item) || self.for_perk(item) => &mut self.input,
            _ if self.spec.pick.stores() => &mut self.out,
            _ => &mut self.input,
        };
        buf.add(item, put);
        put
    }
}
