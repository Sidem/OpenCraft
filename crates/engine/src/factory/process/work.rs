//! A processor's work loop: picking the next recipe, starting a batch when its inputs and room allow,
//! counting work, lighting a burner's fire and delivering outputs (`mod.rs` has the invariants).

use crate::inventory::Stack;
use crate::item::ItemId;
use crate::recipes::{burn_time, water_use, MachineRecipe, MACHINE_RECIPES};
use crate::sim::SimEvent;
use crate::wood;

use super::super::power::FULL_SPEED;
use super::super::ticks;
use super::{Energy, Extra, Pick, Processor, Status, SIDE_ROOM};

impl Processor {
    pub(super) fn work(&mut self, power: u32, unlocked: &[bool]) {
        if self.batch.is_none() {
            let i = match self.next(unlocked) {
                Ok(i) => i,
                Err(why) => {
                    self.status = why;
                    return;
                }
            };
            if let Some(why) = self.blocked(i).or((power == 0).then_some(Status::NoPower)) {
                self.status = why;
                return;
            }
            self.taken.clear();
            for &(item, n) in MACHINE_RECIPES[i as usize].inputs {
                self.taken.extend(self.input.remove_like(item, n));
            }
            self.used.extend(self.taken.iter().copied());
            self.steam.water -= water_use(i);
            (self.batch, self.shown, self.progress) = (Some(i), Some(i), 0);
        }
        let Some(r) = self.batch_recipe() else { return };
        let work = self.stats().speed * power / FULL_SPEED * self.boost / FULL_SPEED;
        if self.energy() == Energy::Burner {
            if self.burn == 0 {
                self.light();
            }
            if self.burn == 0 {
                self.status = Status::NoFuel;
                return;
            }
            self.burn = self.burn.saturating_sub(work * self.stats().fuel / 1000);
        } else if self.energy() == Energy::Electric && power == 0 {
            self.status = Status::NoPower;
            return;
        }
        self.status = Status::Working;
        self.progress += work;
        if self.progress >= ticks(r.seconds) * FULL_SPEED {
            for (k, &(item, n)) in r.outputs.iter().enumerate() {
                let item = wood::made_from(item, self.taken.iter().map(|s| s.item));
                self.made.push(Stack { item, count: n });
                if self.to_side(k, r) {
                    self.side.add(item, n);
                } else {
                    self.out.add(item, n);
                }
            }
            if let Extra::Launch { launches, lifted } = &mut self.extra {
                *launches += 1;
                *lifted = r.inputs.last().map(|&(payload, _)| payload);
            }
            (self.batch, self.progress) = (None, 0);
            self.taken.clear();
        }
    }

    /// Reports what this tick made (a finished batch, a filled barrel) and used up as `Produced` and `Consumed` events.
    pub fn report_made(&mut self, events: &mut Vec<SimEvent>) {
        events.extend(self.made.drain(..).map(|s| SimEvent::Produced { item: s.item, count: s.count }));
        events.extend(self.used.drain(..).map(|s| SimEvent::Consumed { item: s.item, count: s.count }));
        self.report_drops(events);
    }

    /// The recipe the next batch would be (a `MACHINE_RECIPES` index), or why there is none.
    pub(super) fn next(&self, unlocked: &[bool]) -> Result<u16, Status> {
        match self.spec.pick {
            Pick::Chosen => self.recipe.filter(|&i| self.spec.recipe(i).is_some()).ok_or(Status::NoRecipe),
            Pick::ByInput => {
                let held = self.input.slots.iter().find(|s| !s.is_empty()).ok_or(Status::NoInput)?;
                // A recipe whose inputs are all here wins, so a furnace holding coal and lime but crushed
                // (not raw) iron still starts; else the first recipe using what it holds (and says what is missing).
                let ready = |r: &MachineRecipe| r.inputs.iter().all(|&(item, n)| self.input.count_like(item) >= n);
                let startable = (self.input.slots.iter())
                    .filter(|s| !s.is_empty())
                    .find_map(|s| self.spec.recipe_using_if(s.item, unlocked, ready));
                startable.or_else(|| self.spec.recipe_using(held.item, unlocked)).ok_or(Status::NoInput)
            }
            Pick::Store
            | Pick::Hangar
            | Pick::Pump
            | Pick::Load
            | Pick::Unload
            | Pick::Research
            | Pick::Recycle
            | Pick::Pods
            | Pick::Land
            | Pick::Depot
            | Pick::Eject
            | Pick::Forest
            | Pick::Grade
            | Pick::Bulk
            | Pick::Farm
            | Pick::Irrigate
            | Pick::GrowLight
            | Pick::Heat
            | Pick::Pasture
            | Pick::Fish
            | Pick::Bench => Err(Status::NoInput),
        }
    }

    /// Why a new batch of recipe `i` can't start, if it can't.
    pub(super) fn blocked(&self, i: u16) -> Option<Status> {
        let r = &MACHINE_RECIPES[i as usize];
        if r.inputs.iter().any(|&(item, n)| self.input.count_like(item) < n) {
            Some(Status::NoInput)
        } else if self.short_of_water(i) {
            Some(Status::NoWater)
        } else if self.full_output(r).is_some() {
            Some(Status::OutputFull)
        } else {
            None
        }
    }

    /// Whether output `k` of recipe `r` goes to the byproduct buffer: every output but the main one (0), except in a
    /// food processor, where only the last (what goes back to the farm) does (`food::SORTING`).
    fn to_side(&self, k: usize, r: &MachineRecipe) -> bool {
        let aside = if crate::food::SORTING.contains(&r.category) { k + 1 == r.outputs.len() } else { k > 0 };
        aside && !self.side.slots.is_empty()
    }

    /// The first output of `r` with no room left in its buffer, and whether it is a byproduct.
    pub(super) fn full_output(&self, r: &MachineRecipe) -> Option<(ItemId, bool)> {
        let full = |&(k, &(item, n)): &(usize, &(ItemId, u32))| {
            let item = wood::made_from(item, self.would_take(r));
            if self.to_side(k, r) {
                self.side.total() + n > SIDE_ROOM || self.side.space_for(item) < n
            } else {
                self.out.space_for(item) < n
            }
        };
        let (k, &(item, _)) = r.outputs.iter().enumerate().find(full)?;
        Some((wood::made_from(item, self.would_take(r)), self.to_side(k, r)))
    }

    /// What a batch of `r` would take first of each input held now: the stock that decides the wood of its output.
    fn would_take<'a>(&'a self, r: &'a MachineRecipe) -> impl Iterator<Item = ItemId> + 'a {
        r.inputs.iter().filter_map(move |&(want, _)| wood::kinds(want).find(|&i| self.input.count(i) > 0))
    }

    /// Lights the first fuel item it holds.
    fn light(&mut self) {
        let Some(i) = self.fuel.slots.iter().position(|s| !s.is_empty()) else { return };
        if let Some(secs) = burn_time(self.fuel.slots[i].item) {
            self.used.push(Stack { item: self.fuel.slots[i].item, count: 1 });
            self.fuel.take(i, 1);
            self.burn = ticks(secs) * FULL_SPEED;
        }
    }
}
