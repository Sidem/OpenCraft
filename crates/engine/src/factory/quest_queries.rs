//! Read-only factory queries for the early-game quest tracker (`crates/engine/src/quests/`).
//!
//! Owns: deterministic inspection of item stock in machines, power grid hookups for miners/generators/constructors/
//! labs/quarries, belt connectivity from coal/ore miners to smelters, deep-deposit discoveries, and Mk2 upgrades.
//! Invariants: pure read-only queries; never mutates `Factory` or depends on `HashMap` iteration order.
//! To extend: add a small query method here when a new quest needs a factory fact.

use std::collections::VecDeque;

use rustc_hash::FxHashSet;

use crate::block::{BlockId, COAL_ORE, CONSTRUCTOR, COPPER_ORE, IRON_ORE, LOG, PLANKS, SMELTER};
use crate::deposits::Tier;
use crate::item::{ItemId, RED_PACK, STICK};
use crate::math::IVec3;
use crate::recipes::fuel_energy;
use crate::research::{is_deed, TECHS};
use crate::wood;

use super::{tier_stats, Factory, Machine, Slot, FACES};

/// Why the currently selected research tech is not advancing yet (`api/research.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LabBlocker {
    Running,
    NoLab,
    NoPower,
    MissingPack(ItemId),
}

impl Factory {
    /// Total count of `item` currently held in factory storage, machine outputs, inputs, belts, routers, and labs,
    /// **excluding committed fuel slots** (camp stove logs, smelter coal, burner miner fuel, generator fuel).
    pub fn available_item_count(&self, item: ItemId) -> u32 {
        let mut n = 0u32;
        let add = |n: &mut u32, stacks: Vec<crate::inventory::Stack>| {
            for s in stacks {
                if s.item == item {
                    *n = n.saturating_add(s.count);
                }
            }
        };
        for s in &self.storages {
            add(&mut n, s.contents());
        }
        for p in &self.processors {
            add(&mut n, p.non_fuel_contents());
        }
        for m in &self.miners {
            n = n.saturating_add(m.out.count(item));
        }
        for b in &self.belts {
            add(&mut n, b.contents());
        }
        for r in &self.routers {
            add(&mut n, r.contents());
        }
        for l in &self.labs {
            n = n.saturating_add(l.packs.count(item));
        }
        n
    }

    /// Nearest placed storage box, machine output, or miner output currently holding `item` (or wood equivalents when
    /// `item == STICK`), excluding committed fuel slots. Returns `(pos, human_label)`.
    pub fn remote_source_for(
        &self,
        item: ItemId,
        near: IVec3,
        out_box: Option<IVec3>,
    ) -> Option<(IVec3, &'static str)> {
        let matches = |it: ItemId| -> bool {
            if item == STICK {
                it == STICK
                    || wood::kinds(ItemId::block(PLANKS)).any(|k| k == it)
                    || wood::kinds(ItemId::block(LOG)).any(|k| k == it)
            } else {
                it == item
            }
        };
        let dist2 = |p: IVec3| {
            let d = p - near;
            d.x * d.x + d.y * d.y + d.z * d.z
        };
        let mut best: Option<(i32, IVec3, &'static str)> = None;
        let mut consider = |pos: IVec3, label: &'static str| {
            let d = dist2(pos);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, pos, label));
            }
        };
        for s in &self.storages {
            if s.contents().iter().any(|st| st.count > 0 && matches(st.item)) {
                let label = if Some(s.pos) == out_box { "output box" } else { "storage box" };
                consider(s.pos, label);
            }
        }
        for p in &self.processors {
            if p.out.contents().iter().any(|st| st.count > 0 && matches(st.item)) {
                let label = if p.spec.block == SMELTER { "smelter" } else { "machine" };
                consider(p.pos, label);
            }
        }
        for m in &self.miners {
            if m.out.contents().iter().any(|st| st.count > 0 && matches(st.item)) {
                consider(m.pos, "miner");
            }
        }
        best.map(|(_, pos, label)| (pos, label))
    }

    /// True if any electric (non-coal) miner is wired to a powered grid or currently running.
    pub fn any_electric_miner_powered(&self) -> bool {
        self.miners.iter().enumerate().any(|(i, m)| {
            !m.is_coal()
                && (m.speed > 0
                    || self.power.miner_pole.get(i).copied().flatten().is_some_and(|p| self.pole_has_power(p)))
        })
    }

    /// Position of a smelter that currently has ore waiting to smelt but no fuel or fire.
    pub fn smelter_needing_fuel(&self) -> Option<IVec3> {
        self.processors
            .iter()
            .find(|p| p.spec.block == SMELTER && p.input.total() > 0 && p.fuel.total() == 0 && p.burn == 0)
            .map(|p| p.pos)
    }

    /// Position of a coal box or coal miner output holding coal ore (to point the player when refueling a smelter).
    pub fn coal_stock_pos(&self) -> Option<IVec3> {
        let coal = ItemId::block(COAL_ORE);
        if let Some(s) = self.storages.iter().find(|s| s.contents().iter().any(|st| st.item == coal && st.count > 0)) {
            return Some(s.pos);
        }
        self.miners.iter().find(|m| m.out.count(coal) > 0).map(|m| m.pos)
    }

    /// Position of a miner on iron ore that currently holds iron ore in its output buffer.
    pub fn iron_miner_with_ore(&self) -> Option<IVec3> {
        let iron = ItemId::block(IRON_ORE);
        self.miners.iter().find(|m| m.ore == iron && m.out.count(iron) > 0).map(|m| m.pos)
    }

    /// Position of a placed electric miner whose output buffer is full and has no belt or box taking ore away.
    pub fn backed_up_electric_miner(&self) -> Option<IVec3> {
        self.miners.iter().find(|m| !m.is_coal() && m.outs.is_empty() && m.out.total() >= 32).map(|m| m.pos)
    }

    /// True if any placed miner (burner or electric) is already drilling deposit `key`.
    pub fn has_miner_on_deposit(&self, key: &crate::deposits::DepositKey) -> bool {
        self.miners.iter().any(|m| m.deposit.as_ref() == Some(key))
    }

    /// True if the machine at `pos` is a burner/coal miner sitting on a fuel ore deposit (self-fueling).
    pub fn machine_self_fuels(&self, pos: IVec3) -> bool {
        let Some(&Slot::Miner(i)) = self.at.get(&pos) else { return false };
        let m = &self.miners[i as usize];
        m.is_coal() && m.deposit.is_some() && fuel_energy(m.ore).is_some()
    }

    /// Nearest unwired generator or electric miner within `pole`'s reach (generator prioritized first),
    /// returning `(anchor_pos, human_name)`.
    pub fn unwired_power_machine_near(&self, pole: IVec3) -> Option<(IVec3, &'static str)> {
        let tier = self.pole_tier(pole)?;
        let reach = tier_stats(tier).reach;
        let reach2 = reach * reach;
        let in_reach = |p: IVec3| {
            let d = p - pole;
            d.x * d.x + d.y * d.y + d.z * d.z <= reach2
        };
        if let Some(g) = self
            .generators
            .iter()
            .enumerate()
            .find(|(i, g)| self.power.gen_pole.get(*i).copied().flatten().is_none() && in_reach(g.pos))
        {
            return Some((g.1.pos, "Coal Generator"));
        }
        if let Some(m) = self.miners.iter().enumerate().find(|(i, m)| {
            !m.is_coal() && self.power.miner_pole.get(*i).copied().flatten().is_none() && in_reach(m.pos)
        }) {
            return Some((m.1.pos, "Miner Mk1"));
        }
        None
    }

    /// Explains why lab research for `tech` is not advancing right now (or `LabBlocker::Running` if labs are working).
    pub fn lab_blocker(&self, tech: u8) -> LabBlocker {
        if self.labs.is_empty() {
            return LabBlocker::NoLab;
        }
        let any_powered = self.labs.iter().enumerate().any(|(i, l)| {
            l.speed > 0 || self.power.lab_pole.get(i).copied().flatten().is_some_and(|p| self.pole_has_power(p))
        });
        if !any_powered {
            return LabBlocker::NoPower;
        }
        if let Some(t) = TECHS.get(tech as usize) {
            for &pack in t.packs {
                let any_has = self.labs.iter().any(|l| l.packs.count(pack) > 0 || l.unit == Some(tech));
                if !any_has {
                    return LabBlocker::MissingPack(pack);
                }
            }
        }
        LabBlocker::Running
    }

    /// True if any placed coal generator holds fuel or active combustion energy.
    pub fn any_generator_fueled(&self) -> bool {
        self.generators.iter().any(|g| g.fuel.total() > 0 || g.energy > 0)
    }

    /// True if any placed coal generator is wired to a power pole or cable.
    pub fn any_generator_wired(&self) -> bool {
        self.power.gen_pole.iter().any(Option::is_some)
    }

    /// True if pole `pole` belongs to a grid that has a power generator or active supply capacity.
    fn pole_has_power(&self, pole: u32) -> bool {
        let Some(&grid) = self.power.pole_grid.get(pole as usize) else { return false };
        if self.power.capacity.get(grid as usize).copied().unwrap_or(0) > 0 {
            return true;
        }
        self.power
            .gen_pole
            .iter()
            .any(|gp| gp.and_then(|p| self.power.pole_grid.get(p as usize)).copied() == Some(grid))
    }

    /// True if an electric (non-coal) miner stands on a deposit of `ore`.
    pub fn has_electric_miner_on(&self, ore: BlockId) -> bool {
        self.miners.iter().any(|m| !m.is_coal() && m.deposit.is_some_and(|d| d.ore == ore))
    }

    /// True if an electric miner on `ore` is wired to a power grid with a power source.
    pub fn has_powered_electric_miner_on(&self, ore: BlockId) -> bool {
        self.miners.iter().enumerate().any(|(i, m)| {
            !m.is_coal()
                && m.deposit.is_some_and(|d| d.ore == ore)
                && (m.speed > 0
                    || self.power.miner_pole.get(i).copied().flatten().is_some_and(|p| self.pole_has_power(p)))
        })
    }

    /// True if a coal-bearing line (starting at a coal miner or a belt/box carrying coal) reaches any smelter, or if
    /// a non-ignored smelter already has coal fuel and an adjacent belt.
    pub fn coal_line_reaches_smelter(&self, ignore_smelter: Option<IVec3>) -> bool {
        let mut seeds = Vec::new();
        for m in &self.miners {
            if m.deposit.is_some_and(|d| d.ore == COAL_ORE) {
                for (i, &d) in FACES.iter().enumerate() {
                    if i as u8 != m.drill {
                        seeds.push(m.pos + d);
                    }
                }
            }
        }
        for b in &self.belts {
            if b.contents().iter().any(|s| s.item == ItemId::block(COAL_ORE) && s.count > 0) {
                seeds.push(b.pos);
            }
        }
        if self.bfs_reaches_smelter(seeds, None) {
            return true;
        }
        self.processors.iter().any(|p| {
            p.spec.block == SMELTER
                && Some(p.pos) != ignore_smelter
                && (p.fuel.count(ItemId::block(COAL_ORE)) > 0 || p.burn > 0)
                && FACES.iter().any(|&d| matches!(self.at.get(&(p.pos + d)), Some(Slot::Belt(_))))
        })
    }

    /// True if an iron or copper ore belt line reaches a smelter (ignoring an untouched opening furnace unless reached
    /// from an electric miner or an ore-carrying belt outside the opening).
    pub fn ore_line_reaches_smelter(&self, ignore_smelter: Option<IVec3>) -> bool {
        if self.electric_miner_reaches_smelter() {
            return true;
        }
        let mut seeds = Vec::new();
        for m in &self.miners {
            if m.deposit.is_some_and(|d| d.ore == IRON_ORE || d.ore == COPPER_ORE) {
                for (i, &d) in FACES.iter().enumerate() {
                    if i as u8 != m.drill {
                        seeds.push(m.pos + d);
                    }
                }
            }
        }
        self.bfs_reaches_smelter(seeds, None) || self.smelter_with_belt(ignore_smelter)
    }

    /// True if a smelter (other than an ignored opening furnace unless fed by an electric miner) has an output belt
    /// or adjacent storage box.
    pub fn smelter_has_output(&self, ignore_smelter: Option<IVec3>) -> bool {
        let reused_opening = self.electric_miner_reaches_smelter();
        self.processors.iter().any(|p| {
            p.spec.block == SMELTER
                && (reused_opening || Some(p.pos) != ignore_smelter)
                && (!p.outs.is_empty()
                    || FACES.iter().any(|&d| matches!(self.at.get(&(p.pos + d)), Some(Slot::Storage(_)))))
        })
    }

    fn bfs_reaches_smelter(&self, seeds: Vec<IVec3>, ignore: Option<IVec3>) -> bool {
        let mut seen = FxHashSet::default();
        let mut queue = VecDeque::new();
        for p in seeds {
            match self.at.get(&p) {
                Some(&Slot::Process(idx))
                    if self.processors[idx as usize].spec.block == SMELTER && Some(p) != ignore =>
                {
                    return true;
                }
                Some(Slot::Belt(_) | Slot::Router(_) | Slot::Storage(_)) if seen.insert(p) => queue.push_back(p),
                _ => {}
            }
        }
        while let Some(pos) = queue.pop_front() {
            for &d in &FACES {
                let n = pos + d;
                match self.at.get(&n) {
                    Some(&Slot::Process(idx))
                        if self.processors[idx as usize].spec.block == SMELTER && Some(n) != ignore =>
                    {
                        return true;
                    }
                    Some(Slot::Belt(_) | Slot::Router(_) | Slot::Storage(_)) if seen.insert(n) => queue.push_back(n),
                    _ => {}
                }
            }
        }
        false
    }

    /// True if any placed constructor is wired to a power pole or cable.
    pub fn any_constructor_wired(&self) -> bool {
        self.processors.iter().enumerate().any(|(i, p)| {
            p.spec.block == CONSTRUCTOR && (p.speed > 0 || self.power.process_pole.get(i).copied().flatten().is_some())
        })
    }

    /// True if any placed constructor has a recipe chosen.
    pub fn any_constructor_with_recipe(&self) -> bool {
        self.processors.iter().any(|p| p.spec.block == CONSTRUCTOR && p.recipe.is_some())
    }

    /// True if any placed research lab is wired to a power pole or cable.
    pub fn any_lab_wired(&self) -> bool {
        self.labs
            .iter()
            .enumerate()
            .any(|(i, l)| l.speed > 0 || self.power.lab_pole.get(i).copied().flatten().is_some())
    }

    /// True if any placed research lab holds science packs or has an active research unit.
    pub fn any_lab_has_packs(&self) -> bool {
        self.labs.iter().any(|l| l.packs.total() > 0 || l.unit.is_some())
    }

    /// Total White Science Packs (`RED_PACK`) already consumed in completed or in-progress lab research units.
    pub fn white_packs_spent(&self) -> u32 {
        let mut spent = 0u32;
        for (i, t) in TECHS.iter().enumerate() {
            if !is_deed(i as u8) && t.packs.contains(&RED_PACK) {
                spent = spent.saturating_add(self.research.progress(i as u8));
            }
        }
        for l in &self.labs {
            if let Some(t) = l.unit {
                if TECHS.get(t as usize).is_some_and(|tech| tech.packs.contains(&RED_PACK)) {
                    spent = spent.saturating_add(1);
                }
            }
        }
        spent
    }

    /// True if any placed quarry is wired to a power pole or cable.
    pub fn any_quarry_wired(&self) -> bool {
        self.quarries
            .iter()
            .enumerate()
            .any(|(i, q)| q.speed > 0 || self.power.quarry_pole.get(i).copied().flatten().is_some())
    }

    /// Maximum blocks dug by any single quarry (or total dug across all quarries).
    pub fn total_quarry_dug(&self) -> u32 {
        self.quarries.iter().fold(0u32, |acc, q| acc.saturating_add(q.dug))
    }

    /// True if any quarry has uncovered an underground Vein or Lode deposit.
    pub fn any_quarry_found_deep(&self) -> bool {
        self.quarries.iter().any(|q| q.found.iter().any(|(d, _)| matches!(d.tier, Tier::Vein | Tier::Lode)))
    }

    /// True if an electric miner stands on an underground Vein or Lode deposit.
    pub fn has_miner_on_deep_deposit(&self) -> bool {
        self.miners.iter().any(|m| !m.is_coal() && m.deposit.is_some_and(|d| matches!(d.tier, Tier::Vein | Tier::Lode)))
    }

    /// True if an electric miner on a Vein or Lode is wired to power and connected to a belt, box or processor.
    pub fn has_powered_feeding_deep_miner(&self) -> bool {
        self.miners.iter().enumerate().any(|(i, m)| {
            !m.is_coal()
                && m.deposit.is_some_and(|d| matches!(d.tier, Tier::Vein | Tier::Lode))
                && (m.speed > 0
                    || self.power.miner_pole.get(i).copied().flatten().is_some_and(|p| self.pole_has_power(p)))
                && (!m.outs.is_empty()
                    || FACES.iter().enumerate().any(|(fi, &d)| {
                        fi as u8 != m.drill
                            && matches!(
                                self.at.get(&(m.pos + d)),
                                Some(Slot::Belt(_) | Slot::Storage(_) | Slot::Process(_))
                            )
                    }))
        })
    }

    /// True if any tiered machine or belt has been upgraded to Mk2 or higher (`tier >= 1`).
    pub fn any_mk2_machine(&self) -> bool {
        self.miners.iter().any(|m| !m.is_coal() && m.tier >= 1)
            || self.belts.iter().any(|b| b.tier >= 1)
            || self.processors.iter().any(|p| p.tier >= 1)
            || self.storages.iter().any(|s| s.tier >= 1)
            || self.generators.iter().any(|g| g.tier >= 1)
            || self.poles.iter().any(|p| p.tier >= 1 && p.tier < 10)
            || self.labs.iter().any(|l| l.tier >= 1)
            || self.quarries.iter().any(|q| q.tier >= 1)
    }
}
