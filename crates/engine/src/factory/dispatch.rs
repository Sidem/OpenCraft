//! Generator dispatch: which fuel-burning sources a grid draws on first once the sun, wind, water, accumulators and
//! orbital power have given what they can (`Power::balance`).
//!
//! - The world keeps one order of the fuelled kinds ([`Dispatch::order`], default [`KINDS`]: reactors, fuel generators,
//!   steam turbines, gas, diesel, the order before it could be set). Each machine may override it with a priority
//!   ([`FIRST`], [`NORMAL`] or [`LAST`]): a grid draws on every `FIRST` machine before any `NORMAL` one, and within a
//!   priority by the kind order, then list order. A machine draws only what demand still leaves, so the order decides
//!   which fuel burns.
//! - Core state, saved from version 127 (`sim/state.rs`): the order as indices into `KINDS`, and the overridden
//!   anchors sorted by `(x, y, z)` (pruned when a machine is removed, moved when it turns). Changed only by
//!   `Action::Dispatch`.
//!
//! To dispatch a new fuelled kind: a `KINDS` entry (saved by index: append) and its arm in `Dispatch::run`.

use std::borrow::Cow;

use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::Stack;
use crate::math::IVec3;
use crate::recipes::fuel_energy;
use crate::TICK_RATE;

use super::generator::Generator;
use super::links::Slot;
use super::power::Power;
use super::power_mix::Source;
use super::process::{run_diesel, run_gas, run_reactor, run_turbine, Energy, Kinds, Processor};
use super::Factory;

/// The fuelled kinds, in the order a world starts with.
pub const KINDS: [Source; 5] = [Source::Reactor, Source::Generator, Source::Turbine, Source::Gas, Source::Diesel];
/// A machine's priority within its grid.
pub const FIRST: u8 = 0;
pub const NORMAL: u8 = 1;
pub const LAST: u8 = 2;

/// A change to the dispatch (`Action::Dispatch`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DispatchChange {
    /// The world's order of the fuelled kinds, as indices into `KINDS` (a permutation).
    Order([u8; 5]),
    /// The priority of the generator at `pos` (any of its cells).
    Priority { pos: IVec3, level: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispatch {
    /// The fuelled kinds, first drawn on first.
    pub order: [Source; 5],
    /// Anchors with a priority other than `NORMAL`, sorted.
    levels: Vec<(IVec3, u8)>,
}

impl Default for Dispatch {
    fn default() -> Self {
        Dispatch { order: KINDS, levels: Vec::new() }
    }
}

fn key(p: IVec3) -> (i32, i32, i32) {
    (p.x, p.y, p.z)
}

/// `order` as `KINDS` indices, if it is a permutation of them.
fn order_of(ix: [u8; 5]) -> Option<[Source; 5]> {
    let mut seen = [false; 5];
    for &i in &ix {
        *seen.get_mut(i as usize)? = true;
    }
    seen.iter().all(|&s| s).then(|| ix.map(|i| KINDS[i as usize]))
}

impl Dispatch {
    /// The priority of the machine anchored at `anchor`.
    pub fn level(&self, anchor: IVec3) -> u8 {
        match self.levels.binary_search_by_key(&key(anchor), |&(p, _)| key(p)) {
            Ok(i) => self.levels[i].1,
            Err(_) => NORMAL,
        }
    }

    /// The order as `KINDS` indices.
    pub fn order_indices(&self) -> [u8; 5] {
        self.order.map(|s| KINDS.iter().position(|&k| k == s).unwrap_or(0) as u8)
    }

    fn set_level(&mut self, anchor: IVec3, level: u8) {
        let at = self.levels.binary_search_by_key(&key(anchor), |&(p, _)| key(p));
        match (at, level) {
            (Ok(i), NORMAL) => {
                self.levels.remove(i);
            }
            (Ok(i), _) => self.levels[i].1 = level,
            (Err(i), FIRST | LAST) => self.levels.insert(i, (anchor, level)),
            _ => {}
        }
    }

    /// Forgets a removed machine's priority, or moves it with a machine that turned in place.
    pub(super) fn moved(&mut self, old: IVec3, new: Option<IVec3>) {
        let level = self.level(old);
        self.set_level(old, NORMAL);
        if let Some(new) = new {
            self.set_level(new, level);
        }
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        self.order_indices().iter().for_each(|&i| w.u8(i));
        w.count(self.levels.len());
        for &(p, level) in &self.levels {
            w.ivec3(p);
            w.u8(level);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Dispatch> {
        let ix = [r.u8()?, r.u8()?, r.u8()?, r.u8()?, r.u8()?];
        let mut d = Dispatch { order: order_of(ix)?, levels: Vec::new() };
        for _ in 0..r.count()? {
            let (p, level) = (r.ivec3()?, r.u8()?);
            if level > LAST {
                return None;
            }
            d.set_level(p, level);
        }
        Some(d)
    }

    /// Runs every fuelled source for one tick, by priority, then the kind order, then list order. Each machine runs
    /// exactly once (a switched-off one too, so it reports being off).
    pub(super) fn run(
        &self,
        power: &mut Power,
        gens: &mut [Generator],
        processors: &mut [Processor],
        kinds: &Kinds,
        manual_off: &[IVec3],
    ) {
        for level in [FIRST, NORMAL, LAST] {
            if level != NORMAL && self.levels.is_empty() {
                continue;
            }
            for &kind in &self.order {
                let pick = |list| self.pick(list, |i| processors[i as usize].pos, level);
                match kind {
                    Source::Reactor => {
                        let picked = pick(&kinds.reactor);
                        run_reactor(power, processors, &picked, manual_off);
                    }
                    Source::Gas => {
                        let picked = pick(&kinds.gas);
                        run_gas(power, processors, &picked, manual_off);
                    }
                    Source::Diesel => {
                        let picked = pick(&kinds.diesel);
                        run_diesel(power, processors, &picked, manual_off);
                    }
                    Source::Turbine => {
                        for &t in pick(&kinds.turbine).iter() {
                            let t = t as usize;
                            let Some(p) = power.process_pole[t] else { continue };
                            let grid = power.pole_grid[p as usize] as usize;
                            let want = power.demand[grid] - power.supply[grid].min(power.demand[grid]);
                            let (given, could) = run_turbine(processors, t, want);
                            power.give(Source::Turbine, grid, given, could);
                        }
                    }
                    _ => {
                        for (i, g) in gens.iter_mut().enumerate().filter(|(_, g)| self.level(g.pos) == level) {
                            let pole = power.gen_pole[i];
                            run_generator(power, g, pole, manual_off);
                        }
                    }
                }
            }
        }
    }

    /// The machines of `list` at `level` (all of it when no machine has a priority of its own).
    fn pick<'a>(&self, list: &'a [u32], pos: impl Fn(u32) -> IVec3, level: u8) -> Cow<'a, [u32]> {
        if self.levels.is_empty() {
            return Cow::Borrowed(list);
        }
        Cow::Owned(list.iter().copied().filter(|&i| self.level(pos(i)) == level).collect())
    }
}

/// One fuel generator's tick: it lights its next fuel when what it holds can't cover what its grid still wants.
fn run_generator(power: &mut Power, g: &mut Generator, pole: Option<u32>, manual_off: &[IVec3]) {
    g.output = 0;
    let Some(p) = pole.filter(|_| !super::switch::is_listed(manual_off, g.pos)) else { return };
    let grid = power.pole_grid[p as usize] as usize;
    let tier = g.stats();
    let want = (power.demand[grid] - power.supply[grid].min(power.demand[grid])).min(tier.power);
    if want > g.energy {
        let s = g.fuel.slots[0];
        if let Some(kj) = fuel_energy(s.item).filter(|_| !s.is_empty()) {
            g.fuel.take(0, 1);
            g.used.push(Stack { item: s.item, count: 1 });
            g.energy += kj * tier.yield_percent / 100 * TICK_RATE;
        }
    }
    let could = if g.energy > 0 || g.fuel.total() > 0 { tier.power } else { 0 };
    g.output = want.min(g.energy);
    g.energy -= g.output;
    power.give(Source::Generator, grid, g.output, could);
}

impl Factory {
    /// The dispatch priority of the fuelled source at `pos` (any cell), or `None` when no such machine is there.
    pub fn power_priority(&self, pos: IVec3) -> Option<u8> {
        let anchor = self.anchor_of(pos)?;
        let fuelled = match self.at.get(&anchor)? {
            Slot::Generator(_) => true,
            &Slot::Process(i) => matches!(
                self.processors[i as usize].energy(),
                Energy::Reactor | Energy::Turbine | Energy::Gas | Energy::Diesel
            ),
            _ => false,
        };
        fuelled.then(|| self.dispatch.level(anchor))
    }

    /// Applies a dispatch change; does nothing when it does not fit (no fuelled source there, not a permutation).
    pub fn change_dispatch(&mut self, change: DispatchChange) {
        match change {
            DispatchChange::Order(ix) => {
                if let Some(order) = order_of(ix) {
                    self.dispatch.order = order;
                }
            }
            DispatchChange::Priority { pos, level } => {
                if level <= LAST && self.power_priority(pos).is_some() {
                    let anchor = self.anchor_of(pos).unwrap_or(pos);
                    self.dispatch.set_level(anchor, level);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
