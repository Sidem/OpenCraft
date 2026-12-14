//! The coal miner's fire: a miner at tier [`COAL_TIER`] drills on fuel, not on a grid. It holds one stack of fuel
//! (anything `recipes::fuel_energy` knows) and the energy of the item it lit, in kW·ticks like a generator
//! (1 kJ = `TICK_RATE`). It burns only on ticks it can drill, so fuel lasts exactly as long as the work does.
//!
//! Fuel comes in by hand (the panel), from a belt (`links.rs`: a coal miner is a sink for fuel; miners and quarries
//! beside it do not feed it) or from its own digging: a coal miner on coal keeps [`SELF_FUEL_RESERVE`] coal back before
//! anything goes out. It takes no wire (`wiring.rs`).
//! Its numbers are [`COAL_STATS`], one row beside `MINER_TIERS`; it has no kit and no upgrade. To tune it: that row.

use crate::block::{tex, BlockId, COAL_MINER, MINER, SMELTER};
use crate::bytes::{ByteReader, ByteWriter};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::recipes::fuel_energy;
use crate::TICK_RATE;

use super::buffer::Buffer;
use super::links::Slot;
use super::miner::{Miner, MinerStatus, MinerTier, MINER_TIERS};
use super::panel::{Panel, ROLE_FUEL, ROLE_OUTPUT};
use super::FACES;

/// The tier index a coal miner saves: one past the electric tiers.
pub const COAL_TIER: u8 = MINER_TIERS.len() as u8;

/// Slower and less efficient than electric miners, but needs no wire: it draws 0.7 units a second and keeps 50% of
/// them (0.35 ore/s, a little over half a Mk1's 0.60 ore/s), for 10 kW of fire. One coal lasts 27 s: ~9.5 ore dug.
pub const COAL_STATS: MinerTier = MinerTier { rate: 0.7, recovery: 0.5, power: 10, side: tex::SMELTER_SIDE };

/// Fuel a coal miner on fuel keeps back from its own digging, in items.
const SELF_FUEL_RESERVE: u32 = 3;

pub struct Burner {
    /// One slot for a coal miner, none for an electric miner.
    pub fuel: Buffer,
    /// Energy left from the fuel it lit, in kW·ticks.
    pub energy: u32,
}

impl Burner {
    pub fn new(coal: bool) -> Burner {
        Burner { fuel: Buffer::new(coal as usize), energy: 0 }
    }

    /// How many of `item` it would take now: fuel only, up to the stack's room.
    pub fn room_for(&self, item: ItemId) -> u32 {
        if fuel_energy(item).is_some() {
            self.fuel.space_for(item)
        } else {
            0
        }
    }

    /// Whole kJ it holds.
    pub fn stored_kj(&self) -> u32 {
        self.energy / TICK_RATE
    }

    /// Burns `kw` for one tick if `wanted`, lighting the next item when what is left cannot cover it.
    /// False when it should have burned and had no fuel.
    pub fn fire(&mut self, wanted: bool, kw: u32) -> bool {
        if !wanted {
            return false;
        }
        if self.energy < kw {
            let Some(slot) = self.fuel.slots.iter().position(|s| !s.is_empty()) else { return false };
            self.energy += fuel_energy(self.fuel.slots[slot].item).unwrap_or(0) * TICK_RATE;
            self.fuel.take(slot, 1);
        }
        let burned = self.energy >= kw;
        if burned {
            self.energy -= kw;
        }
        burned
    }

    /// Of `whole` freshly dug `ore`, how many it keeps as fuel (and takes), topping up to [`SELF_FUEL_RESERVE`].
    pub fn keep_own(&mut self, ore: ItemId, whole: u32) -> u32 {
        let put = whole.min(SELF_FUEL_RESERVE.saturating_sub(self.fuel.total())).min(self.room_for(ore));
        self.fuel.add(ore, put);
        put
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        self.fuel.write_state(w);
        w.u32(self.energy);
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Burner> {
        let fuel = Buffer::read_state(r, 1)?;
        Some(Burner { fuel, energy: r.u32()? })
    }
}

/// A coal miner set against a deposit, as the opening's guide sees it (`opening/miners.rs`).
pub struct CoalMinerView {
    pub pos: IVec3,
    pub ore: ItemId,
    /// It has been given fuel: some is held or burning, or it has dug something.
    pub lit: bool,
    /// It has somewhere to put what it digs: a box or smelter beside it, or a belt leading away.
    pub feeds: bool,
}

impl super::Factory {
    /// Every coal miner on a deposit.
    pub fn coal_miners(&self) -> impl Iterator<Item = CoalMinerView> + '_ {
        self.miners.iter().filter(|m| m.is_coal() && m.deposit.is_some()).map(|m| CoalMinerView {
            pos: m.pos,
            ore: m.ore,
            lit: m.burner.fuel.total() > 0 || m.burner.energy > 0 || m.out.total() > 0,
            feeds: !m.outs.is_empty(),
        })
    }

    /// How many electric miners there are.
    pub fn electric_miners(&self) -> usize {
        self.miners.iter().filter(|m| !m.is_coal()).count()
    }

    /// Whether any electric miner touches a belt, storage box or processor on a non-drill face (so its ore goes out).
    pub fn electric_miner_feeds(&self) -> bool {
        self.miners.iter().filter(|m| !m.is_coal()).any(|m| {
            !m.outs.is_empty()
                || FACES.iter().enumerate().any(|(i, &d)| {
                    i as u8 != m.drill
                        && matches!(
                            self.at.get(&(m.pos + d)),
                            Some(Slot::Belt(_) | Slot::Storage(_) | Slot::Process(_))
                        )
                })
        })
    }

    /// Whether any smelter (other than an ignored opening furnace cell) stands beside a belt.
    pub fn smelter_with_belt(&self, ignore: Option<IVec3>) -> bool {
        self.processors.iter().any(|p| {
            p.spec.block == SMELTER
                && Some(p.pos) != ignore
                && FACES.iter().any(|&d| matches!(self.at.get(&(p.pos + d)), Some(Slot::Belt(_))))
        })
    }

    /// Whether any belt line starting beside an electric miner reaches a smelter (including a reused opening furnace).
    pub fn electric_miner_reaches_smelter(&self) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut queue = std::collections::VecDeque::new();
        for m in self.miners.iter().filter(|m| !m.is_coal()) {
            for (i, &d) in FACES.iter().enumerate() {
                if i as u8 == m.drill {
                    continue;
                }
                let p = m.pos + d;
                match self.at.get(&p) {
                    Some(&Slot::Process(idx)) if self.processors[idx as usize].spec.block == SMELTER => return true,
                    Some(Slot::Belt(_) | Slot::Router(_) | Slot::Storage(_)) if seen.insert(p) => queue.push_back(p),
                    _ => {}
                }
            }
        }
        while let Some(pos) = queue.pop_front() {
            for &d in &FACES {
                let n = pos + d;
                match self.at.get(&n) {
                    Some(&Slot::Process(idx)) if self.processors[idx as usize].spec.block == SMELTER => return true,
                    Some(Slot::Belt(_) | Slot::Router(_) | Slot::Storage(_)) if seen.insert(n) => queue.push_back(n),
                    _ => {}
                }
            }
        }
        false
    }
}

impl Miner {
    /// Whether it burns fuel instead of drawing power.
    pub fn is_coal(&self) -> bool {
        self.tier == COAL_TIER
    }

    /// The block it stands as (a coal miner has its own; the electric tiers share `MINER`).
    pub fn block(&self) -> BlockId {
        if self.is_coal() {
            COAL_MINER
        } else {
            MINER
        }
    }

    /// The panel of a miner: a coal miner's fuel and its output (slot 0 fuel, 1 output), an electric one's output
    /// alone (slot 0), so right-clicking opens it instead of emptying it.
    pub fn panel(&self, status: String) -> Panel {
        let coal = self.is_coal();
        let burning = coal && self.status == MinerStatus::Running;
        let mut slots = Vec::new();
        if coal {
            slots.push((ROLE_FUEL, self.burner.fuel.slots[0]));
        }
        slots.push((ROLE_OUTPUT, self.out.slots[0]));
        Panel {
            block: self.block(),
            recipe: None,
            choosable: false,
            progress: 0,
            fire: if burning { self.burner.energy.div_ceil(self.stats().power * TICK_RATE) } else { 0 },
            slots,
            status,
            filter: None,
        }
    }
}

#[cfg(test)]
mod tests;
