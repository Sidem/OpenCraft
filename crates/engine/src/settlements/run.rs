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
/// Fixed-point credit units per saved upkeep good (`100,000` = 1 whole saved item).
pub const CREDIT_SCALE: u64 = 100_000;
/// Credit earned per unit of eligible upkeep per thousandth of food coverage (`33 * 1000 / 100_000 = 33%`).
const FOOD_CREDIT_PER_MILLI: u64 = FOOD_PCT as u64;
/// Credit earned per unit of eligible upkeep when wool is present (`10_000 / 100_000 = 10%`).
const WOOL_CREDIT: u64 = WOOL_PCT as u64 * 1_000;
/// The food tip's bit in `Sim::taught`, set by the first minute a town eats.
const FED: u32 = 1 << (crate::lessons::SIDE_BIT as usize + crate::hints::FOOD_SIDE);

/// One prospective minute's upkeep payment, shared by simulation, panel and HUD (`TOWN-CREDIT`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Payment {
    pub base: Vec<Line>,
    pub food: Vec<Line>,
    pub wool: u32,
    pub net: Vec<Line>,
    pub saved: u32,
    /// Food coverage in per mille (`0..=1000`).
    pub coverage: u32,
    /// Credit carried forward after this payment (`0..CREDIT_SCALE`).
    pub next_credit: u32,
    /// Next rotating tie-breaker cursor after this payment.
    pub next_tie: u8,
}

impl Payment {
    /// Optional local deliveries consumed by this payment (food items, then wool if present).
    pub fn extras(&self) -> Vec<Line> {
        let mut out = self.food.clone();
        if self.wool > 0 {
            out.push((crate::item::WOOL, self.wool));
        }
        out
    }
}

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

    /// True if `item` currently exists in any player's inventory (online or away) or anywhere in the factory.
    pub(crate) fn has_item_anywhere(&self, item: crate::item::ItemId) -> bool {
        let in_players = self.players.iter().flatten().any(|p| p.inventory.count(item) > 0);
        let in_away = self.away.iter().any(|a| a.inventory.count(item) > 0);
        in_players || in_away || self.factory.has_item(item)
    }

    /// Whether a Harbour may order or deliver a one-shot starter breeding pair for `sp` (`STOCK-TRADE`):
    /// requires no living herd of `sp`, no undelivered starter pair of `sp` anywhere in the simulation, no other awake
    /// harbour already holding an open contract for `sp`, and at least one matching empty enclosed Pasture Gate.
    pub(crate) fn starter_pair_eligible(&self, sp: crate::stock::Species, harbour: Option<crate::math::IVec3>) -> bool {
        let pair = sp.spec().pair_item;
        let has_herd = self.stock.pens.iter().any(|p| p.species == Some(sp) && !p.animals.is_empty());
        let other_contract =
            self.settlements.towns.iter().any(|t| !t.dormant && t.product == pair && harbour != Some(t.pos));
        let empty_pen =
            self.stock.pens.iter().any(|p| p.enclosed && p.animals.is_empty() && p.species.is_none_or(|s| s == sp));
        !has_herd && !other_contract && !self.has_item_anywhere(pair) && empty_pen
    }

    /// Runs each town on what its depot holds, then its perk, plans the buildings of a stage just built, and flies its
    /// drones.
    pub(crate) fn step_towns(&mut self) {
        for i in 0..self.settlements.towns.len() {
            if self.settlements.towns[i].dormant {
                continue;
            }
            let pos = self.settlements.towns[i].pos;
            let product = self.settlements.towns[i].product;
            let can_deliver = match crate::stock::species_of_pair(product) {
                Some(sp) => self.starter_pair_eligible(sp, Some(pos)),
                None => true,
            };
            let (t, made) = (&mut self.settlements.towns[i], &self.settlements.made);
            if let Some(store) = self.factory.depot_store(t.pos) {
                if t.step(store, made, self.tick, &mut self.events) {
                    self.taught |= FED;
                }
            }
            if let Some((input, out)) = self.factory.depot_perk(t.pos) {
                t.step_perk(input, out, self.tick, can_deliver, &mut self.events);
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
    /// Computes the next prospective upkeep payment using integer fixed-point savings (`CREDIT_SCALE = 100,000` per
    /// saved item), proportional + largest-remainder allocation with rotating tie-breaking, and bounded carry.
    /// Excludes wares and late goods (lines past `built + 1`) and never takes the last required unit off a line.
    /// Pure read: commits nothing until [`Town::step`] succeeds.
    pub(crate) fn prospective_payment(&self, made: &Made, store: Option<&Buffer>) -> Payment {
        let base = super::upkeep(self.kind, self.built.max(1), |i| made.has(i));
        let Some(store) = store.filter(|_| self.built > 0) else {
            return Payment {
                net: base.clone(),
                base,
                food: Vec::new(),
                wool: 0,
                saved: 0,
                coverage: 0,
                next_credit: self.food_credit,
                next_tie: self.credit_tie,
            };
        };
        let held = |item| store.count_like(item);
        let need = super::food_need(self.kind, self.built, |_| true);
        let (food, coverage) = crate::food::cover(held, need);
        let wool = u32::from(held(crate::item::WOOL) > 0);

        let eligible_len = (usize::from(self.built) + 1).min(base.len());
        let eligible_qty: u64 = base[..eligible_len].iter().map(|&(_, n)| u64::from(n)).sum();
        let max_save: u32 = base[..eligible_len].iter().map(|&(_, n)| n.saturating_sub(1)).sum();

        let rate = FOOD_CREDIT_PER_MILLI * coverage + if wool > 0 { WOOL_CREDIT } else { 0 };
        let earned = eligible_qty * rate;
        let pool = u64::from(self.food_credit) + earned;
        let (saved, next_credit) = if max_save == 0 {
            (0, 0)
        } else if pool / CREDIT_SCALE >= u64::from(max_save) {
            // At the floor cap across every eligible line: never accumulate impossible savings.
            (max_save, 0)
        } else {
            ((pool / CREDIT_SCALE) as u32, (pool % CREDIT_SCALE) as u32)
        };

        let mut net = base.clone();
        let mut next_tie = self.credit_tie;
        if saved > 0 && eligible_qty > 0 {
            let mut cuts = vec![0u32; eligible_len];
            let mut rems = vec![0u64; eligible_len];
            let mut allocated = 0u32;
            for i in 0..eligible_len {
                let cap = base[i].1.saturating_sub(1);
                let num = u64::from(saved) * u64::from(base[i].1);
                let floor = ((num / eligible_qty) as u32).min(cap);
                cuts[i] = floor;
                rems[i] = if floor < cap { num % eligible_qty } else { 0 };
                allocated += floor;
            }
            let mut left = saved - allocated;
            while left > 0 {
                let start = usize::from(next_tie) % eligible_len;
                let mut best: Option<usize> = None;
                for offset in 0..eligible_len {
                    let idx = (start + offset) % eligible_len;
                    let cap = base[idx].1.saturating_sub(1);
                    if cuts[idx] >= cap {
                        continue;
                    }
                    if best.is_none_or(|b| rems[idx] > rems[b]) {
                        best = Some(idx);
                    }
                }
                let Some(idx) = best else { break };
                cuts[idx] += 1;
                rems[idx] = 0;
                left -= 1;
                next_tie = ((idx + 1) % eligible_len) as u8;
            }
            for i in 0..eligible_len {
                net[i].1 = base[i].1 - cuts[i];
            }
        }

        Payment { base, food, wool, net, saved, coverage: coverage as u32, next_credit, next_tie }
    }

    /// Local deliveries discount only the next payment (`prospective_payment`): returns `(net_goods, extras)`.
    pub(crate) fn next_payment(&self, made: &Made, store: Option<&Buffer>) -> (Vec<Line>, Vec<Line>) {
        let p = self.prospective_payment(made, store);
        let extras = p.extras();
        (p.net, extras)
    }

    /// One tick: the upkeep (goods and food) when due, then deliveries toward the open order unless stalled. True on a
    /// minute it ate food. Commits food, goods, credit and tie cursor together only on successful payment.
    pub fn step(&mut self, store: &mut Buffer, made: &Made, tick: u64, events: &mut Vec<SimEvent>) -> bool {
        let upkeep = self.upkeep(made);
        let mut ate = false;
        if !upkeep.is_empty() && tick >= self.due {
            let pay = self.prospective_payment(made, Some(store));
            let mut bill = pay.net.clone();
            bill.extend(pay.extras());
            self.stalled = !take_upkeep(store, &bill, events);
            if !self.stalled {
                self.food_credit = pay.next_credit;
                self.credit_tie = pay.next_tie;
                self.due = tick + MINUTE;
                if !pay.food.is_empty() {
                    ate = true;
                    self.last_fed = tick.max(1);
                }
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
