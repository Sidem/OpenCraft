//! The towns' tick (step 13.2): each depot takes in only its town's goods, a built town uses up its upkeep each minute
//! (or stalls until it is there), and while it is not stalled the rest goes toward its open order. A minute's food is
//! taken from the depot's foods toward the town's whole need (`food::cover`): never asked for, it only lowers the goods.
//!
//! Invariants: runs inside `Sim::step` only (`sync_depots` before the tick's actions, `step_towns` after the factory),
//! so it stays deterministic. The depot's store is the factory's; a town only takes from it, through `depot_store`.

use crate::factory::{Buffer, Want};
use crate::sim::{Sim, SimEvent};
use crate::TICK_RATE;

use super::{Line, Made, Town, ORDERS};

/// Ticks between two upkeeps.
pub(crate) const MINUTE: u64 = 60 * TICK_RATE as u64;
/// Most a town's food takes off its goods, when it meets the whole minute's need, and what wool takes off on top
/// (percent; D-068, D-063).
pub const FOOD_PCT: u32 = 33;
pub const WOOL_PCT: u32 = 10;
/// The food tip's bit in `Sim::taught`, set by the first minute a town eats.
const FED: u32 = 1 << (crate::lessons::SIDE_BIT as usize + crate::hints::FOOD_SIDE);

impl Sim {
    /// Tells each depot what its town and its perk take in now, and marks the drone ports a river town relays.
    pub(crate) fn sync_depots(&mut self) {
        let made = &self.settlements.made;
        for t in &self.settlements.towns {
            let mut wants: Vec<Want> = t
                .wants(made)
                .into_iter()
                .map(|(item, cap)| Want { item, cap, perk: false, bonus: is_bonus(item) })
                .collect();
            wants.extend(t.perk_wants());
            self.factory.set_depot_wants(t.pos, wants);
        }
        self.relay_ports();
    }

    /// Tells the codex of the towns for its achievements, each tick and on load (a dormant town still counts).
    pub(crate) fn note_towns(&mut self) {
        self.codex.founded = !self.settlements.towns.is_empty();
        self.codex.fed = self.taught & FED != 0;
    }

    /// Runs each town on what its depot holds, then its perk, plans the buildings of a stage just built, and flies its
    /// drones.
    pub(crate) fn step_towns(&mut self) {
        for i in 0..self.settlements.towns.len() {
            let (t, made) = (&mut self.settlements.towns[i], &self.settlements.made);
            if t.dormant {
                continue;
            }
            if let Some(store) = self.factory.depot_store(t.pos) {
                if t.step(store, made, self.tick, &mut self.events) {
                    self.taught |= FED;
                }
            }
            if let Some((input, out)) = self.factory.depot_perk(t.pos) {
                t.step_perk(input, out, self.tick, &mut self.events);
            }
            while self.settlements.towns[i].planned < self.settlements.towns[i].built {
                self.plan_stage(i);
            }
            self.step_builders(i);
        }
    }
}

/// Whether `item` is a good no town asks for but every town eats or wears for less upkeep (food, wool): its depot
/// gives it only the room its own goods leave.
fn is_bonus(item: crate::item::ItemId) -> bool {
    crate::food::food(item).is_some() || item == crate::item::WOOL
}

impl Town {
    /// Local deliveries discount only the next payment: the food it eats toward a minute of its whole need takes up to
    /// [`FOOD_PCT`] off its goods, by the share of the need it meets, and wool [`WOOL_PCT`] more (D-068). Shared by
    /// simulation, panel and HUD.
    pub(crate) fn next_payment(&self, made: &Made, store: Option<&Buffer>) -> (Vec<Line>, Vec<Line>) {
        let mut goods = super::upkeep(self.kind, self.built.max(1), |i| made.has(i));
        let Some(store) = store.filter(|_| self.built > 0) else { return (goods, vec![]) };
        let held = |item| store.count_like(item);
        let need = super::food_need(self.kind, self.built, |_| true);
        let (mut extras, fed) = crate::food::cover(held, need);
        let mut percent = (u64::from(FOOD_PCT) * fed / 1000) as u32;
        if held(crate::item::WOOL) > 0 {
            extras.push((crate::item::WOOL, 1));
            percent += WOOL_PCT;
        }
        for (_, n) in goods.iter_mut().take(usize::from(self.built) + 1) {
            *n = n.saturating_sub(*n * percent / 100).max(1);
        }
        (goods, extras)
    }

    /// One tick: the upkeep (goods and food) when due, then deliveries toward the open order unless stalled. True on a
    /// minute it ate food.
    pub fn step(&mut self, store: &mut Buffer, made: &Made, tick: u64, events: &mut Vec<SimEvent>) -> bool {
        let upkeep = self.upkeep(made);
        let mut ate = false;
        if !upkeep.is_empty() && tick >= self.due {
            let (mut bill, extras) = self.next_payment(made, Some(store));
            ate = extras.iter().any(|l| crate::food::food(l.0).is_some());
            bill.extend(extras);
            self.stalled = !take_upkeep(store, &bill, events);
            ate &= !self.stalled;
            if !self.stalled {
                self.due = tick + MINUTE;
            }
        }
        if self.stalled {
            return false;
        }
        if deliver(self.order(), &mut self.delivered, &upkeep, store, events) {
            self.built += 1;
            self.delivered = vec![0; ORDERS.get(self.built as usize).map_or(0, |o| o.len())];
            if self.built == 1 {
                self.due = tick + MINUTE;
            }
        }
        ate
    }
}

/// Uses up a minute of `upkeep` from `store`, all or nothing: false (and nothing taken) when any of it is short.
pub(crate) fn take_upkeep(store: &mut Buffer, upkeep: &[Line], events: &mut Vec<SimEvent>) -> bool {
    if upkeep.iter().any(|&(item, n)| store.count_like(item) < n) {
        return false;
    }
    for &(item, n) in upkeep {
        for s in store.remove_like(item, n) {
            events.push(SimEvent::Consumed { item: s.item, count: s.count });
        }
    }
    true
}

/// Moves from `store` toward an open `order` what it still misses, keeping back a minute of `upkeep`; `delivered` has
/// one count per line. True once every line is complete (never for an empty order).
pub(crate) fn deliver(
    order: &[Line],
    delivered: &mut [u32],
    upkeep: &[Line],
    store: &mut Buffer,
    events: &mut Vec<SimEvent>,
) -> bool {
    for (&(item, want), got) in order.iter().zip(delivered.iter_mut()) {
        let reserve = upkeep.iter().find(|u| u.0 == item).map_or(0, |u| u.1);
        let n = (want - *got).min(store.count_like(item).saturating_sub(reserve));
        if n > 0 {
            for s in store.remove_like(item, n) {
                events.push(SimEvent::Consumed { item: s.item, count: s.count });
            }
            *got += n;
        }
    }
    !order.is_empty() && order.iter().zip(delivered.iter()).all(|(l, &d)| d >= l.1)
}
