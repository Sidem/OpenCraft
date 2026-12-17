//! Power poles: a position and a tier (`POLE_TIERS`). A pole has a few `slots`; the player fills them by
//! hand (`wiring.rs`) with poles within the longer `link` of the two and machines within its `reach` of
//! any of their cells. Nothing hangs on a pole by itself. Higher tiers are pylons: more slots, longer
//! spans and a wider reach.
//!
//! A cable (block `CABLE`, stored as a pole of tier [`CABLE_TIER`]) is a short node for shafts and
//! tunnels that needs no wiring: cables touching each other (even diagonally) are one wire, a cable
//! within a pole's reach joins that pole's grid, and a machine within [`CABLE_STATS`]`.reach` of a cable
//! hangs on it, unless it is wired to a pole by hand (poles win). Hang a cable from a pole at the rim
//! and lower it.

use crate::block::{AIR, MACHINE_PART};
use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::Stack;
use crate::math::{IVec3, Vec3};
use crate::world::World;

use super::footprint::Footprint;
use super::links::Slot;
use super::pole_mount::SIDES;
use super::{pole_tower, Factory, Machine};

/// What a pole tier reaches, in blocks between cell centres.
pub struct PoleTier {
    /// Poles this close can be wired together.
    pub link: i32,
    /// Machines this close can be wired to it.
    pub reach: i32,
    /// How many things (poles and machines) it can be wired to.
    pub slots: u8,
}

/// Mk1 to Mk4 (the substation: as far as the pylon, but reaching 16).
pub const POLE_TIERS: [PoleTier; 4] = [
    PoleTier { link: 10, reach: 5, slots: 4 },
    PoleTier { link: 16, reach: 7, slots: 8 },
    PoleTier { link: 32, reach: 9, slots: 12 },
    PoleTier { link: 32, reach: 16, slots: 16 },
];

/// How far a pole's post stands above its own cell's old height: it is two blocks tall, the upper half drawn (and
/// aimed at: `Factory::tall_pole_boxes`) in the air cell above. Nothing is stored for it, so old saves are unchanged.
pub const POLE_RISE: f64 = 1.0;
/// Where an ordinary pole's wires hang, above the bottom of its cell (a pole's middle: its wires themselves leave the
/// insulators, `pole_hang.rs`; this is what props, previews of the pole itself and its side tests use).
pub const POLE_WIRE_Y: f64 = 0.92 + POLE_RISE;
/// The crossarm's insulators: how far out from the post each stands, and the height of its cap's middle above the
/// pole's cell middle before `POLE_RISE`. The model and the wires' hang points (`pole_hang.rs`) share them.
pub(super) const INSULATOR_X: f64 = 0.28;
pub(super) const INSULATOR_Y: f64 = 0.55;

/// The saved byte holds the tier in its low bits and the wall above them.
const TIER_BITS: u32 = 4;
const TIER_MASK: u8 = (1 << TIER_BITS) - 1;
/// High bit on `Action::PlaceBlock::facing` for a pole: place it standalone without auto-wiring to any grid.
pub const POLE_UNLINKED: u8 = 0x80;

/// The tier a cable is stored as: not an upgrade of poles (`tiers.rs` never reaches it). It was 3 in the few saves of
/// version 21 that hold cables, before the Mk4 pole took that number.
pub const CABLE_TIER: u8 = 15;
/// A cable's numbers: `link` and `slots` are unused (cables join by touching and by a pole's reach), `reach`
/// is how far machines hang on it.
pub const CABLE_STATS: PoleTier = PoleTier { link: 1, reach: 2, slots: 0 };
/// Cables this close (squared: touching, diagonals too) are one wire.
const CABLE_TOUCH2: i32 = 2;

/// The tier a long-distance pole (block `LONG_POLE`, 2×2×4) is stored as: its own block, so no upgrade reaches it.
pub const LONG_TIER: u8 = 14;
/// A long-distance pole's numbers: `link` is the span to other long-distance poles only.
pub const LONG_STATS: PoleTier = PoleTier { link: 160, reach: 10, slots: 6 };
/// How far a long-distance pole links to an ordinary pole (it is no further than a Mk2 pole there).
pub const LONG_LOCAL_LINK: i32 = 16;
/// A long-distance pole stands on these cells, from its anchor, whichever way it was placed (it stores no facing).
pub const LONG_FOOTPRINT: Footprint = Footprint { size: [2, 2, 4], ports: &[] };

/// The tier a Power Breaker switchgear (`block::POWER_BREAKER`, 1×1×1) is stored as (`LOGIC-CTRL`).
pub const BREAKER_TIER: u8 = 13;
/// A Power Breaker's reach and connection slots (links main grid to a controllable sub-grid).
pub const BREAKER_STATS: PoleTier = PoleTier { link: 12, reach: 6, slots: 6 };

/// The numbers of pole tier `tier` (a cable, long-distance pole and power breaker have their own).
pub fn tier_stats(tier: u8) -> &'static PoleTier {
    match tier {
        CABLE_TIER => &CABLE_STATS,
        LONG_TIER => &LONG_STATS,
        BREAKER_TIER => &BREAKER_STATS,
        t => &POLE_TIERS[t as usize],
    }
}

/// How far apart poles of tiers `a` and `b` can be wired: two long-distance poles span `LONG_STATS.link`, but a
/// long-distance pole reaches an ordinary pole only as far as `LONG_LOCAL_LINK` (the longer link of the two wins).
pub fn span(a: u8, b: u8) -> i32 {
    let local = |t: u8| if t == LONG_TIER { LONG_LOCAL_LINK } else { tier_stats(t).link };
    if a == LONG_TIER && b == LONG_TIER {
        LONG_STATS.link
    } else {
        local(a).max(local(b))
    }
}

pub struct Pole {
    pub pos: IVec3,
    pub tier: u8,
    /// The side it is mounted on (`pole_mount::SIDES` index plus one), 0 for a pole standing on the ground.
    pub wall: u8,
    /// For `BREAKER_TIER` only: signal channel (`0` = manual/local sensor, `1..=8` = signal channel).
    pub breaker_ch: u8,
    /// For `BREAKER_TIER` only: whether the knife-switch is closed (conducting power).
    pub breaker_closed: bool,
}

impl Pole {
    pub fn new(pos: IVec3, tier: u8, wall: u8) -> Pole {
        Pole { pos, tier, wall, breaker_ch: 0, breaker_closed: true }
    }

    pub fn stats(&self) -> &'static PoleTier {
        tier_stats(self.tier)
    }

    pub fn is_cable(&self) -> bool {
        self.tier == CABLE_TIER
    }

    pub fn is_long(&self) -> bool {
        self.tier == LONG_TIER
    }

    pub fn is_breaker(&self) -> bool {
        self.tier == BREAKER_TIER
    }

    /// True if power can conduct through this pole (always true for ordinary poles; follows switch state for breakers).
    pub fn is_conducting(&self) -> bool {
        !self.is_breaker() || self.breaker_closed
    }

    /// Where its wires hang, in the world: a crossarm, a cable's middle, breaker insulators, or a tower's peak.
    pub fn wire_point(&self) -> Vec3 {
        let base = self.pos.as_vec3();
        match self.tier {
            CABLE_TIER => base + Vec3::new(0.5, 0.5, 0.5),
            BREAKER_TIER => base + Vec3::new(0.5, 0.88, 0.5),
            LONG_TIER => {
                let c = LONG_FOOTPRINT.centre(0);
                base + Vec3::new(0.5, 0.5, 0.5) + c + Vec3::new(0.0, pole_tower::TOP, 0.0)
            }
            _ => base + Vec3::new(0.5, POLE_WIRE_Y, 0.5),
        }
    }
}

/// Whether poles `a` and `b` are within range of each other: cables touching, a cable in a pole's reach, or
/// two real poles within their `span`. Cables join by range alone; real poles only by hand (`wiring.rs`),
/// and saves before version 24 are converted with this rule (`Factory::hook_by_reach`).
pub(super) fn linked(a: &Pole, b: &Pole) -> bool {
    let d = dist2(a.pos, b.pos);
    match (a.is_cable(), b.is_cable()) {
        (true, true) => d <= CABLE_TOUCH2,
        (true, false) => d <= b.stats().reach * b.stats().reach,
        (false, true) => d <= a.stats().reach * a.stats().reach,
        (false, false) => d <= span(a.tier, b.tier).pow(2),
    }
}

/// Squared distance between two cell centres.
pub(super) fn dist2(a: IVec3, b: IVec3) -> i32 {
    let d = a - b;
    d.x * d.x + d.y * d.y + d.z * d.z
}

/// The nearest cable (with `cable` off: real pole) with `pos` in its reach; the lower index on ties.
pub(super) fn nearest_of(poles: &[Pole], pos: IVec3, cable: bool) -> Option<u32> {
    let mut best: Option<(i32, u32)> = None;
    for (i, p) in poles.iter().enumerate().filter(|(_, p)| p.is_cable() == cable) {
        let d = dist2(p.pos, pos);
        if d <= p.stats().reach * p.stats().reach && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, i as u32));
        }
    }
    best.map(|b| b.1)
}

/// The cable nearest any of `cells` within its reach (a machine several cells big hangs on it).
pub(super) fn hang_cable(poles: &[Pole], cells: &[IVec3]) -> Option<u32> {
    let near = |&c: &IVec3| nearest_of(poles, c, true).map(|i| (dist2(poles[i as usize].pos, c), i));
    cells.iter().filter_map(near).min().map(|best| best.1)
}

impl Machine for Pole {
    fn pos(&self) -> IVec3 {
        self.pos
    }

    fn cells(&self) -> Vec<IVec3> {
        if self.is_long() {
            LONG_FOOTPRINT.cells(self.pos, 0)
        } else {
            vec![self.pos]
        }
    }

    fn write_state(&self, w: &mut ByteWriter) {
        w.ivec3(self.pos);
        // The wall rides in the bits above the tier (a tier fits in four), so saves that predate it read as no wall.
        w.u8(self.tier | self.wall << TIER_BITS);
        if self.is_breaker() {
            w.u8(self.breaker_ch);
            w.bool(self.breaker_closed);
        }
    }

    fn read_state(r: &mut ByteReader) -> Option<Pole> {
        let pos = r.ivec3()?;
        let packed = if r.version >= 21 { r.u8()? } else { 0 };
        let (tier, wall) = (packed & TIER_MASK, packed >> TIER_BITS);
        let tier = if r.version == 21 && tier == 3 { CABLE_TIER } else { tier };
        let known =
            ((tier as usize) < POLE_TIERS.len()) || tier == CABLE_TIER || tier == LONG_TIER || tier == BREAKER_TIER;
        if !known || wall as usize > SIDES.len() {
            return None;
        }
        let (breaker_ch, breaker_closed) = if tier == BREAKER_TIER { (r.u8()?, r.bool()?) } else { (0, true) };
        Some(Pole { pos, tier, wall, breaker_ch, breaker_closed })
    }

    fn contents(&self) -> Vec<Stack> {
        Vec::new()
    }

    fn describe(&self, f: &Factory) -> String {
        use super::describe::{hud_pips, hud_stats};
        if f.dirty {
            return "Power pole".to_string();
        }
        let me = f.poles.iter().position(|p| p.pos == self.pos).map(|i| i as u32);
        let badge = me.map_or_else(String::new, |i| format!("{}\n", f.power.grid_badge(i)));
        if self.is_cable() {
            return format!("{badge}{}\nJoins the grid of a pole in reach", f.power.grid_bar(me));
        }
        if self.is_breaker() {
            let state = if self.breaker_closed { "CLOSED (Conducting)" } else { "OPEN (Sub-grid cut)" };
            let tone = if self.breaker_closed { "ok" } else { "err" };
            let ch = if self.breaker_ch == 0 {
                "Manual / Adjacent Sensor".to_string()
            } else {
                format!("Channel {} ({})", self.breaker_ch, super::sensor::channel_name(self.breaker_ch))
            };
            let pips = hud_pips("Connections", f.slots_used(self.pos), self.stats().slots as usize);
            return format!("{badge}@status|{tone}|{state}\nControl: {ch}\n{pips}\n\tRMB=Configure");
        }
        let grid = me.map(|i| f.power.pole_grid[i as usize]);
        let on = |p: &Option<u32>| p.is_some_and(|p| Some(f.power.pole_grid[p as usize]) == grid);
        let poles = f.power.pole_grid.iter().filter(|&&g| Some(g) == grid).count();
        let proc_sources = f
            .processors
            .iter()
            .zip(&f.power.process_pole)
            .filter(|(p, pole)| {
                on(pole)
                    && matches!(
                        p.energy(),
                        super::process::Energy::Turbine
                            | super::process::Energy::Solar
                            | super::process::Energy::Diesel
                            | super::process::Energy::Gas
                            | super::process::Energy::Hydro
                            | super::process::Energy::Reactor
                            | super::process::Energy::Rectenna
                    )
            })
            .count();
        let sources = f.power.gen_pole.iter().filter(|p| on(p)).count() + proc_sources;
        let machines = f.power.miner_pole.iter().chain(&f.power.process_pole).chain(&f.power.lab_pole);
        let machines = machines
            .chain(&f.power.pipe_pole)
            .chain(&f.power.quarry_pole)
            .filter(|p| on(p))
            .count()
            .saturating_sub(proc_sources);
        let PoleTier { link, reach, slots } = *self.stats();
        let pips = hud_pips("Connections", f.slots_used(self.pos), slots as usize);
        let reach_chip = if self.is_long() {
            format!("Reach {link} long · {LONG_LOCAL_LINK} pole · {reach} machine")
        } else {
            format!("Reach {link} pole · {reach} machine")
        };
        let mut chips = vec![format!("{poles} poles")];
        if sources > 0 {
            chips.push(format!("{sources} power"));
        }
        chips.push(format!("{machines} machines"));
        chips.push(reach_chip);
        let stats = hud_stats(&chips).unwrap_or_default();
        format!("{badge}{}\n{pips}\n{stats}", f.power.grid_bar(me))
    }

    /// A steel post two blocks tall (`POLE_RISE` above its cell's top) with a crossarm and two copper insulators; a
    /// tier wears its stripe on the post. A cable is drawn by `cable.rs`, which knows what it touches.
    fn model(&self, out: &mut Vec<f32>, rel: Vec3, _: f64) {
        self.write_static(out, rel);
        self.write_dynamic(out, rel);
    }
}

impl Factory {
    /// Every ordinary pole (cables and long-distance poles left out) as its cell and tier: what the pole tool
    /// chains from (`power_tools.rs`).
    pub fn poles(&self) -> impl Iterator<Item = (IVec3, u8)> + '_ {
        self.poles.iter().filter(|p| !p.is_cable() && !p.is_long() && !p.is_breaker()).map(|p| (p.pos, p.tier))
    }

    /// Every pole a hover pack can charge from (everything but cables) as its anchor, the middle of its body and
    /// how far it charges: as far as it wires to a pole of its own kind (`span`), so a Mk3 pole charges from 32
    /// blocks and a long-distance pole from 160 (`helpers/`).
    pub fn charge_poles(&self) -> impl Iterator<Item = (IVec3, Vec3, i32)> + '_ {
        self.poles.iter().filter(|p| !p.is_cable()).map(|p| {
            let mid = p.pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
            (p.pos, if p.is_long() { mid + LONG_FOOTPRINT.centre(0) } else { mid }, span(p.tier, p.tier))
        })
    }

    /// Saves before version 61 stood long-distance poles three high: each one's new fourth layer becomes machine parts
    /// where it is air, as placing it would have made it (`action/multiblock.rs`); ground already there stays.
    pub(super) fn raise_old_towers(&self, world: &mut World) {
        for p in self.poles.iter().filter(|p| p.is_long()) {
            for c in LONG_FOOTPRINT.cells(p.pos, 0).into_iter().filter(|c| c.y == p.pos.y + 3) {
                if world.block_anywhere_or_generate(c) == AIR {
                    world.set_block_anywhere(c, MACHINE_PART);
                }
            }
        }
    }

    /// Returns `(closed, channel)` if a Power Breaker stands at `pos`.
    pub fn breaker_state(&self, pos: IVec3) -> Option<(bool, u8)> {
        let &Slot::Pole(i) = self.at.get(&pos)? else { return None };
        let p = &self.poles[i as usize];
        p.is_breaker().then_some((p.breaker_closed, p.breaker_ch))
    }

    /// Where the wires of the pole anchored at `pos` hang, in the world (`None` when no pole is anchored there).
    pub fn pole_top(&self, pos: IVec3) -> Option<Vec3> {
        match self.at.get(&pos) {
            Some(&Slot::Pole(i)) => Some(self.poles[i as usize].wire_point()),
            _ => None,
        }
    }

    /// Whether a cable put at `pos` would join a grid: a pole reaches it or a cable touches it.
    pub fn cable_joins(&self, pos: IVec3) -> bool {
        let probe = Pole::new(pos, CABLE_TIER, 0);
        self.poles.iter().any(|p| p.pos != pos && linked(&probe, p))
    }

    /// What a long-distance pole put at `anchor` would be wired to (the placing preview, `power_tools/long_pole.rs`):
    /// `auto_hook`'s pole, else the nearest long-distance pole and why not. `None` while the grids are stale.
    pub fn long_link(&self, anchor: IVec3) -> Option<LongLink> {
        if self.dirty {
            return None;
        }
        if let Some(to) = self.auto_hook(anchor, LONG_TIER) {
            let Some(&Slot::Pole(i)) = self.at.get(&to) else { return None };
            let span = span(LONG_TIER, self.poles[i as usize].tier);
            return Some(LongLink::Links { to, span, layer: self.power.pole_layer(i) });
        }
        let nearest = self.poles.iter().filter(|p| p.is_long() && p.pos != anchor).min_by_key(|p| dist2(p.pos, anchor));
        Some(match nearest {
            None => LongLink::Alone,
            Some(p) if dist2(p.pos, anchor) > LONG_STATS.link.pow(2) => LongLink::TooFar(p.pos),
            Some(p) if self.slots_used(p.pos) >= LONG_STATS.slots as usize => LongLink::Full(p.pos),
            Some(p) => LongLink::Unpowered(p.pos),
        })
    }
}

/// What a new long-distance pole would be wired to (`Factory::long_link`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LongLink {
    /// To the pole at `to`, at most `span` blocks off, on the grid whose colour is texture layer `layer`.
    Links { to: IVec3, span: i32, layer: u16 },
    /// Nothing: the nearest long-distance pole is out of reach,
    TooFar(IVec3),
    /// in reach with every connection used,
    Full(IVec3),
    /// or in reach with no power source on its grid;
    Unpowered(IVec3),
    /// or no long-distance pole stands, and no powered pole is near.
    Alone,
}

/// Where the wires of a long-distance pole anchored at `anchor` would hang, in the world (the placing preview).
pub fn long_top(anchor: IVec3) -> Vec3 {
    Pole::new(anchor, LONG_TIER, 0).wire_point()
}

/// A pole's model where none stands yet (the pole tool's preview, `power_tools.rs`) on wall `wall` (0: none);
/// `rel` is its cell centre relative to the camera.
pub fn preview_pole(out: &mut Vec<f32>, tier: u8, wall: u8, rel: Vec3) {
    Pole::new(IVec3::ZERO, tier, wall).model(out, rel, 0.0);
}

/// A power line between two camera-relative points, drawn like the placed ones on the grid whose accent is layer
/// `layer` (the pole tool's preview: `tex::GRID_FIRST` for the main grid's).
pub fn preview_wire(out: &mut Vec<f32>, a: Vec3, b: Vec3, layer: u16) {
    super::lines::power_line(out, a, b, layer);
}

#[cfg(test)]
mod tests;
