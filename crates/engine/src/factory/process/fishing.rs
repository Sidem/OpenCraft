//! The Fishing Platform (`FISH-NET`, `docs/specs/fish.md` section 3): a 2×2×2 electric lift-net hut on pilings in the
//! sea, fishing the ground it stands over. It works as one timed haul after another (`fish/haul.rs`): the net goes down
//! behind it, waits and comes up with whole fish, which leave by the front like every food machine's goods. Four of
//! them take all a ground can give; at half of the unfished stock it lets the fish regrow.
//!
//! Invariants: it draws power only while a haul is under way ([`Net::hauling`]), never while the stock regrows or its
//! output is full. `Factory::step_farm_machines` steps it, as the stocks live outside the factory. It may stand only
//! on open sea over a ground ([`site_fault`], asked by the core and by the local preview, `net_preview.rs`). The net's
//! place is drawn from the haul's progress (`view.rs`). To tune: [`PLATFORM_KW`], `fish::haul::HAUL_TICKS`.

use crate::block::{BlockId, FISHING_PLATFORM, LIQUID, WATER};
use crate::bytes::{ByteReader, ByteWriter};
use crate::daytime::DAY_TICKS;
use crate::fish::haul::HAUL_TICKS;
use crate::fish::Fisheries;
use crate::math::IVec3;
use crate::sim::SimEvent;
use crate::world::World;

use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::super::links::Slot;
use super::super::power::{FULL_SPEED, NOT_WIRED};
use super::super::switch::SWITCHED_OFF;
use super::super::Factory;
use super::{Energy, Extra, Pick, ProcessSpec, ProcessTier, Processor, Status};

mod view;
pub(super) use view::draw_net;

#[cfg(test)]
mod tests;

/// kW while a haul is under way: a small net winch.
pub const PLATFORM_KW: u32 = 15;
/// Ticks it waits before looking again when it could not start a haul: for fish (a stock grows once a day), and for
/// room in its output.
const REST_TICKS: u16 = 15 * 60;
const FULL_TICKS: u16 = 60;
/// Deepest pilings it looks for a seabed for.
const MAX_DEPTH: u8 = 40;

/// 2×2×2 electric Fishing Platform: whole fish out the front, its net behind it.
pub(super) const FISHING_PLATFORM_SPEC: ProcessSpec = ProcessSpec {
    block: FISHING_PLATFORM,
    categories: &[],
    pick: Pick::Fish,
    buffers: [0, 0, 3],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: FULL_SPEED, fuel: 0, power: PLATFORM_KW }],
    footprint: Footprint { size: [2, 2, 2], ports: &[Port { side: Side::Front, role: Role::Out, cell: Which::All }] },
    verb: "Fishing",
    products: "fish",
    waiting: "Letting the fish regrow",
    map_colour: 0x3f8fb0,
    compute: 0,
    parts: &view::PARTS,
};

/// A platform's net (saved).
#[derive(Default)]
pub struct Net {
    /// Whether a haul is under way; how far is the processor's `progress`.
    pub hauling: bool,
    /// Ticks until it looks again whether it can start one.
    rest: u16,
    /// Grams short of a whole fish, kept for the next haul.
    carry_g: u32,
    /// Water under its deck, in blocks (0: not measured yet): how long its pilings are.
    pub depth: u8,
}

impl Net {
    pub(super) fn write_state(&self, w: &mut ByteWriter) {
        w.bool(self.hauling);
        w.u16(self.rest);
        w.u32(self.carry_g);
        w.u8(self.depth);
    }

    pub(super) fn read_state(r: &mut ByteReader) -> Option<Net> {
        Some(Net { hauling: r.bool()?, rest: r.u16()?, carry_g: r.u32()?, depth: r.u8()? })
    }
}

/// Why a platform can't stand where the cells under its deck are `under` and a fishing ground lies there or not
/// (`None`: it can).
pub fn site_fault(under: impl IntoIterator<Item = Option<BlockId>>, ground: bool) -> Option<&'static str> {
    if under.into_iter().any(|b| b != Some(WATER)) {
        Some("Needs open sea under all of it")
    } else if !ground {
        Some("No fish live here · follow the sea birds")
    } else {
        None
    }
}

impl Processor {
    /// One tick of a Fishing Platform (nothing for other processors).
    pub(crate) fn step_net(&mut self, world: &mut World, fish: &mut Fisheries, tick: u64, events: &mut Vec<SimEvent>) {
        let cells = if matches!(&self.extra, Extra::Net(n) if n.depth == 0) { self.cells() } else { Vec::new() };
        let Processor { pos, extra: Extra::Net(net), out, progress, speed, status, .. } = self else { return };
        if *status == Status::Off {
            return;
        }
        if net.depth == 0 {
            net.depth = cells.iter().map(|&c| water_under(world, c)).max().unwrap_or(0).max(1);
        }
        let today = (tick / DAY_TICKS) as u32;
        if net.hauling {
            if *speed == 0 {
                *status = Status::NoPower;
                return;
            }
            *status = Status::Working;
            *progress += *speed;
            if *progress < HAUL_TICKS as u32 * FULL_SPEED {
                return;
            }
            (net.hauling, *progress) = (false, 0);
            if let Some(ground) = fish.ground_at(world.generator(), pos.x, pos.z) {
                let room = out.space_for(crate::fish::rod::catch_of(&ground).0);
                let (item, count) = fish.haul(&ground, today, &mut net.carry_g, room);
                if count > 0 {
                    out.add(item, count);
                    events.push(SimEvent::Produced { item, count });
                }
            }
        } else if net.rest > 0 {
            net.rest -= 1;
            return;
        }
        // The net is up: lower it again if there is room, and fish to spare.
        let ground = fish.ground_at(world.generator(), pos.x, pos.z);
        *status = match ground {
            None => Status::NoDeposit,
            Some(g) if out.space_for(crate::fish::rod::catch_of(&g).0) == 0 => Status::OutputFull,
            Some(g) if !fish.can_haul(&g, today) => Status::NoInput,
            Some(_) => Status::Working,
        };
        net.hauling = *status == Status::Working;
        net.rest = match *status {
            Status::Working => 0,
            Status::OutputFull => FULL_TICKS,
            _ => REST_TICKS,
        };
    }

    /// Whether a haul is under way.
    pub(super) fn net_wants_power(&self) -> bool {
        matches!(&self.extra, Extra::Net(n) if n.hauling)
    }

    /// The status line of a platform (`None`: another processor).
    pub(super) fn net_text(&self) -> Option<String> {
        let Extra::Net(_) = &self.extra else { return None };
        Some(
            match self.status {
                Status::Working => "Fishing",
                Status::NoPower => NOT_WIRED,
                Status::OutputFull => "Output full: put a belt leading away, or take the fish",
                Status::NoDeposit => "No fish live here",
                _ => self.spec.waiting,
            }
            .to_string(),
        )
    }
}

impl Factory {
    /// The Fishing Platform with a cell at `pos`: its anchor, and its state in a few words with their tone, for the
    /// ground's card.
    pub fn platform_at(&self, pos: IVec3) -> Option<(IVec3, &'static str, &'static str)> {
        let &Slot::Process(i) = self.at.get(&pos)? else { return None };
        let p = &self.processors[i as usize];
        let Extra::Net(_) = &p.extra else { return None };
        let (state, tone) = match p.status {
            Status::Working if p.speed < FULL_SPEED => ("Fishing, low power", "warn"),
            Status::Working => ("Fishing", "ok"),
            Status::NoPower => ("No power", "err"),
            Status::OutputFull => ("Output full", "warn"),
            Status::NoDeposit => ("No fish live here", "err"),
            Status::Off => (SWITCHED_OFF, "off"),
            _ => (p.spec.waiting, "info"),
        };
        Some((p.pos, state, tone))
    }
}

/// Blocks of water straight under `cell`.
fn water_under(world: &mut World, cell: IVec3) -> u8 {
    let wet = |d: &u8| LIQUID[world.block_anywhere_or_generate(cell - IVec3::new(0, i32::from(*d), 0)) as usize];
    (1..=MAX_DEPTH).take_while(wet).count() as u8
}
