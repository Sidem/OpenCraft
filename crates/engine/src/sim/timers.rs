//! Block timers (core state): single-block changes due at a later tick. Leaves decay once no log
//! holds them up; grass spreads onto dirt beside it that has any face open (a hillside's bare step, a trench wall,
//! not only a top) and turns back to dirt once every face is covered; saplings grow into trees (`sim/saplings.rs`).
//! Turf faces an edit uncovers start bare and grow over one by one (`sim/sod.rs`, timer `SodGrow`); which grown faces
//! draw green is the mesher's (lit ones: `mesher/face_layer.rs`).
//!
//! Invariants: timers start only from block changes (`Sim::block_changed`, called by the actions that
//! break and place blocks and by the timers themselves) and from `Action::GrowGrass` (the authority's sweep for
//! dirt no edit ever touched: `grass_sweep.rs`), never from scanning chunks, and they read and
//! edit through the `*_anywhere` accessors, so they run the same in unloaded chunks and on every peer.
//! `BlockTimers` keeps its entries sorted by (due tick, position, kind), at most one per position and
//! kind and at most `MAX_TIMERS` (new ones beyond that are dropped). `Sim::step` runs the due ones after
//! the tick's actions; a timer checks its condition again when it fires. Delays are exponential draws
//! from `Sim.rng` with a half-life per kind; growth runs fast in spring and waits out the winter (`daytime.rs`).
//! Grass takes natural soil quickly but disturbed soil (dirt with bare faces, `sod.rs`) only after game days, and
//! growth timers stop at `GROWTH_TIMER_CAP` so they leave room for the rest.
//!
//! To add a timed rule: a `TimerKind` (append: saves store it as a byte), its check in `block_changed`
//! and its effect in `fire`.

use crate::block::{
    is_leaves, is_log, is_sapling, is_turf, sapling_of, BlockId, AIR, DIRT, FLOW_1, FLOW_7, GRASS, ICE, SOLID, SPRING,
    WATER,
};
use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::Stack;
use crate::item::ICE_ITEM;
use crate::math::{IVec3, Vec3};
use crate::sim::water::SIDES;
use crate::sim::{PlayerId, Sim, SimEvent};
use crate::weather::ice::{
    can_evaporate_puddle, can_melt, melt_inventory_count, should_freeze_at, INVENTORY_MELT_HALF_LIFE,
    INVENTORY_MELT_STEP_SECS, PUDDLE_EVAP_HALF_LIFE, PUDDLE_EVAP_MIN_SECS, WORLD_MELT_HALF_LIFE,
};
use crate::weather::{growth_due, Reading};
use crate::TICK_RATE;

use super::sod::SOD_HALF_LIFE;

/// Most timers pending at once.
pub const MAX_TIMERS: usize = 4096;
/// Half-lives in seconds.
const LEAF_HALF_LIFE: f64 = 5.0;
/// Grass onto natural soil no edit has touched (a hillside's step): the world catching up, so it is quick.
const GRASS_GROW_HALF_LIFE: f64 = 30.0;
/// Grass onto disturbed soil (dirt an edit dug open or placed: bare faces, `sim/sod.rs`) waits this long at least, at
/// the year-round growth rate (half that in spring), so a quarry floor or a fresh trench never greens while you look.
const DISTURBED_GRASS_MIN: f64 = 2400.0;
/// Half-life past that minimum: grass creeps back over dug soil over game days, not seconds.
const DISTURBED_GRASS_HALF_LIFE: f64 = 2400.0;
const GRASS_DIE_HALF_LIFE: f64 = 15.0;
/// Growth timers (grass, sod) wait while this many timers are pending: slow ones sit for days, and must never crowd
/// out leaf, sapling or ice timers. The grass sweep and later block changes start them again.
pub(crate) const GROWTH_TIMER_CAP: usize = MAX_TIMERS * 3 / 4;
/// Removing a log checks the leaves this far away (in each axis).
const LEAF_CHECK_RADIUS: i32 = 6;
/// A leaf stays while a log is at most this many face steps away through leaves.
pub(crate) const LEAF_SUPPORT_STEPS: i32 = 4;

/// Whether the leaf at `pos` belongs to a grown tree: its wood (`block::is_tree_wood`) lies within
/// `LEAF_SUPPORT_STEPS` face steps through leaves. Such a leaf is never broken by itself; felling takes it with the
/// tree (`sim/felling.rs`). Leaves a player placed by their own logs (the oak's `LOG`) still break. `get` reads.
pub fn leaf_held_by_tree(get: impl FnMut(IVec3) -> BlockId, pos: IVec3) -> bool {
    reaches_wood(get, pos, crate::block::is_tree_wood)
}

/// Whether wood that `wood` accepts is within `LEAF_SUPPORT_STEPS` face steps of `leaf` through leaves.
fn reaches_wood(mut get: impl FnMut(IVec3) -> BlockId, leaf: IVec3, wood: fn(BlockId) -> bool) -> bool {
    const SPAN: i32 = 2 * LEAF_SUPPORT_STEPS + 1;
    let mut seen = [false; (SPAN * SPAN * SPAN) as usize];
    let index = |p: IVec3| {
        let d = p - leaf + IVec3::new(LEAF_SUPPORT_STEPS, LEAF_SUPPORT_STEPS, LEAF_SUPPORT_STEPS);
        ((d.y * SPAN + d.z) * SPAN + d.x) as usize
    };
    seen[index(leaf)] = true;
    let mut frontier = vec![leaf];
    for _ in 0..LEAF_SUPPORT_STEPS {
        let mut next = Vec::new();
        for p in frontier {
            for n in FACES.map(|f| p + f) {
                if std::mem::replace(&mut seen[index(n)], true) {
                    continue;
                }
                let b = get(n);
                if wood(b) {
                    return true;
                }
                if is_leaves(b) {
                    next.push(n);
                }
            }
        }
        frontier = next;
    }
    false
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TimerKind {
    LeafDecay = 0,
    GrassGrow = 1,
    GrassDie = 2,
    SaplingGrow = 3,
    SodGrow = 4,
    IceMelt = 5,
    PuddleEvap = 6,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Timer {
    pub due: u64,
    pub pos: IVec3,
    pub kind: TimerKind,
}

#[derive(Default)]
pub struct BlockTimers {
    list: Vec<Timer>,
}

impl BlockTimers {
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Whether a timer of `kind` is pending at `pos`.
    pub fn pending(&self, pos: IVec3, kind: TimerKind) -> bool {
        self.list.iter().any(|t| t.pos == pos && t.kind == kind)
    }

    /// Drops the pending timer of `kind` at `pos`, if any.
    pub(crate) fn cancel(&mut self, pos: IVec3, kind: TimerKind) {
        self.list.retain(|t| t.pos != pos || t.kind != kind);
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.count(self.list.len());
        for t in &self.list {
            w.u64(t.due);
            w.ivec3(t.pos);
            w.u8(t.kind as u8);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<BlockTimers> {
        let mut timers = BlockTimers::default();
        for _ in 0..r.count()? {
            let (due, pos) = (r.u64()?, r.ivec3()?);
            let kind = match r.u8()? {
                0 => TimerKind::LeafDecay,
                1 => TimerKind::GrassGrow,
                2 => TimerKind::GrassDie,
                3 => TimerKind::SaplingGrow,
                4 => TimerKind::SodGrow,
                5 => TimerKind::IceMelt,
                6 => TimerKind::PuddleEvap,
                _ => return None,
            };
            timers.schedule(Timer { due, pos, kind });
        }
        Some(timers)
    }
}

impl Sim {
    /// Starts the timers a block change at `pos` (from `old` to what is there now) calls for: leaves
    /// near a removed log, dirt that can grow grass and grass that is now covered, around `pos`, and a
    /// sapling planted at `pos`; a torch on `pos` losing its support (torches.rs), a sign losing a cell (`signs/`); then the water checks
    /// (water.rs).
    pub(crate) fn block_changed(&mut self, pos: IVec3, old: BlockId) {
        if is_log(old) {
            self.logs_removed(pos, pos);
        }
        self.block_changed_but_leaves(pos, old);
    }

    /// Logs went from the box `lo`..=`hi`: leaves near it that no log holds now start to decay. One call for a
    /// whole felled tree, rather than one a log (each looks `LEAF_CHECK_RADIUS` round, so most cells again).
    pub(crate) fn logs_removed(&mut self, lo: IVec3, hi: IVec3) {
        let r = IVec3::new(LEAF_CHECK_RADIUS, LEAF_CHECK_RADIUS, LEAF_CHECK_RADIUS);
        let (lo, hi) = (lo - r, hi + r);
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                for x in lo.x..=hi.x {
                    let p = IVec3::new(x, y, z);
                    if is_leaves(self.block(p)) && !self.leaf_supported(p) {
                        self.schedule(p, TimerKind::LeafDecay, LEAF_HALF_LIFE);
                    }
                }
            }
        }
    }

    /// `block_changed` without the leaf check of a removed log: for callers that then call `logs_removed` once.
    pub(crate) fn block_changed_but_leaves(&mut self, pos: IVec3, old: BlockId) {
        let now = self.block(pos);
        if is_sapling(now) {
            self.schedule_growth(pos);
        }
        // Any non-replaceable block placed directly on top of farmland reverts that farmland to dirt (water stays for paddies).
        if pos.y > 0 && !crate::block::replaceable(now) {
            let below = pos - IVec3::new(0, 1, 0);
            if self.block(below) == crate::block::FARMLAND {
                self.world.set_block_anywhere(below, DIRT);
                self.block_changed_but_leaves(below, crate::block::FARMLAND);
            }
        }
        self.sod_changed(pos, old);
        for p in cube(pos, 1) {
            self.check_grass(p);
        }
        self.factory.beam_cut_check(pos);
        self.torch_support_changed(pos);
        self.sign_cell_changed(pos, old);
        self.led_cell_changed(pos);
        self.street_cell_changed(pos, old);
        self.check_ice(pos);
        self.water_changed(pos, old);
        self.farms.block_changed(&mut self.world, pos, self.tick);
        self.stock.block_changed(&mut self.world, pos);
        crate::rest::validate_homes(self);
    }

    /// Starts an ice-melt timer for `ICE` or a puddle-evaporation timer for exposed warm `FLOW_1` at `pos`
    /// (and neighbouring `FLOW_1` cells that may have just become isolated when `pos` thinned to `<= 1/8`).
    pub(crate) fn check_ice(&mut self, pos: IVec3) {
        let up = IVec3::new(0, 1, 0);
        let b = self.block(pos);
        let w = self.water_at(pos);
        if b == ICE {
            let temp = Reading::at(&self.atmosphere, self.world.generator(), pos.x, pos.y, pos.z).temp;
            if can_melt(temp) {
                self.schedule(pos, TimerKind::IceMelt, WORLD_MELT_HALF_LIFE);
            }
        } else if w == FLOW_1 || b == AIR {
            if w == FLOW_1 {
                self.check_puddle_cell(pos);
            } else if pos.y > 0 {
                self.check_puddle_cell(pos - up);
            }
            for s in SIDES {
                self.check_puddle_cell(pos + s);
            }
        }
    }

    fn check_puddle_cell(&mut self, pos: IVec3) {
        let w = self.water_at(pos);
        if w != FLOW_1 {
            return;
        }
        let above = self.block(pos + IVec3::new(0, 1, 0));
        let temp = Reading::at(&self.atmosphere, self.world.generator(), pos.x, pos.y, pos.z).temp;
        if can_evaporate_puddle(w, above, pos.y, temp) && self.isolated_puddle(pos) {
            self.schedule_after(pos, TimerKind::PuddleEvap, PUDDLE_EVAP_MIN_SECS, PUDDLE_EVAP_HALF_LIFE);
        }
    }

    /// Whether a `FLOW_1` cell is a standalone thin puddle (not fed by a `SPRING` or adjacent to deeper `>= 2/8` water).
    fn isolated_puddle(&mut self, pos: IVec3) -> bool {
        !SIDES.iter().any(|&s| {
            let n = pos + s;
            self.block(n) == SPRING || self.water_mass(n) >= 2
        })
    }

    /// Freezes top-layer water at `pos` into `ICE` if it is exposed to `AIR` and cold enough.
    /// `WATER` (8/8) freezes directly; a slightly lowered `FLOW_7` (7/8) pond surface freezes by borrowing 1/8 from an
    /// adjacent water cell (`7 + dm -> 8 (ICE) + (dm - 1)`) so total water+ice mass is strictly conserved.
    pub(crate) fn freeze_water(&mut self, pos: IVec3) {
        let old = self.block(pos);
        let above = self.block(pos + IVec3::new(0, 1, 0));
        if !should_freeze_at(&self.atmosphere, self.world.generator(), old, above, pos.x, pos.y, pos.z) {
            return;
        }
        if old == FLOW_7 {
            let mut donor: Option<(IVec3, u8)> = None;
            let candidates =
                [pos + SIDES[0], pos + SIDES[1], pos + SIDES[2], pos + SIDES[3], pos - IVec3::new(0, 1, 0)];
            for c in candidates {
                let m = self.water_mass(c);
                if m >= 2 && donor.is_none_or(|(_, best)| m > best) {
                    donor = Some((c, m));
                }
            }
            let Some((d, dm)) = donor else { return };
            if !self.set_water_mass(d, dm - 1) {
                return;
            }
        }
        if self.world.set_block_anywhere_later(pos, ICE) {
            self.block_changed(pos, old);
        }
    }

    /// Applies one interval of inventory ice melting for `player` standing at `pos` when above freezing temperature.
    pub(crate) fn melt_inventory_ice(&mut self, player: PlayerId, pos: IVec3) {
        let temp = Reading::at(&self.atmosphere, self.world.generator(), pos.x, pos.y, pos.z).temp;
        if !can_melt(temp) {
            return;
        }
        let Some(Some(core)) = self.players.get_mut(player.0 as usize) else { return };
        let cap = core.inventory.capacity();
        let mut changed = false;
        let dt = INVENTORY_MELT_STEP_SECS;
        for s in core.inventory.slots[..cap].iter_mut().chain([&mut core.inventory.cursor, &mut core.inventory.offhand])
        {
            if s.item == ICE_ITEM && !s.is_empty() {
                let melted = melt_inventory_count(s.count, INVENTORY_MELT_HALF_LIFE, dt, &mut self.rng);
                if melted > 0 {
                    s.count -= melted;
                    if s.count == 0 {
                        *s = Stack::default();
                    }
                    changed = true;
                }
            }
        }
        if changed {
            core.inventory.version += 1;
        }
    }

    /// Starts the grass timers `p` calls for, if any: dirt that can green grows (slowly if an edit disturbed it),
    /// grass with every face covered dies, turf with bare faces grows over them.
    pub(crate) fn check_grass(&mut self, p: IVec3) {
        let b = self.block(p);
        match b {
            DIRT if self.grass_can_grow(p) => {
                if self.world.bare_anywhere(p) == 0 {
                    self.schedule(p, TimerKind::GrassGrow, GRASS_GROW_HALF_LIFE);
                } else {
                    self.schedule_after(p, TimerKind::GrassGrow, DISTURBED_GRASS_MIN, DISTURBED_GRASS_HALF_LIFE);
                }
            }
            GRASS if self.buried(p) => self.schedule(p, TimerKind::GrassDie, GRASS_DIE_HALF_LIFE),
            _ => {}
        }
        if is_turf(b) && self.world.bare_anywhere(p) != 0 {
            self.schedule(p, TimerKind::SodGrow, SOD_HALF_LIFE);
        }
    }

    /// Runs the timers due by this tick, in order. Called by `step` after the tick's actions.
    pub(crate) fn run_timers(&mut self) {
        let due = self.timers.list.iter().take_while(|t| t.due <= self.tick).count();
        let fired: Vec<Timer> = self.timers.list.drain(..due).collect();
        for t in fired {
            self.fire(t);
        }
    }
}

impl BlockTimers {
    /// Adds a timer in order, unless one of its kind is already pending there or the list is full.
    fn schedule(&mut self, t: Timer) {
        if self.list.len() >= MAX_TIMERS || self.pending(t.pos, t.kind) {
            return;
        }
        let key = |t: &Timer| (t.due, t.pos.x, t.pos.y, t.pos.z, t.kind as u8);
        let at = self.list.iter().position(|o| key(o) > key(&t)).unwrap_or(self.list.len());
        self.list.insert(at, t);
    }
}

impl Sim {
    /// Makes a timer's change if its block and condition still hold.
    fn fire(&mut self, t: Timer) {
        let (block, new) = match t.kind {
            TimerKind::LeafDecay => (self.block(t.pos), AIR),
            TimerKind::GrassGrow => (DIRT, GRASS),
            TimerKind::GrassDie => (GRASS, DIRT),
            TimerKind::SaplingGrow => return self.grow_sapling(t.pos),
            TimerKind::SodGrow => return self.grow_sod(t.pos),
            TimerKind::IceMelt => (ICE, WATER),
            TimerKind::PuddleEvap => {
                if self.water_at(t.pos) == FLOW_1 {
                    let above = self.block(t.pos + IVec3::new(0, 1, 0));
                    let temp = Reading::at(&self.atmosphere, self.world.generator(), t.pos.x, t.pos.y, t.pos.z).temp;
                    if can_evaporate_puddle(FLOW_1, above, t.pos.y, temp) && self.isolated_puddle(t.pos) {
                        self.set_water_mass(t.pos, 0);
                    }
                }
                return;
            }
        };
        if self.block(t.pos) != block {
            return;
        }
        let holds = match t.kind {
            TimerKind::LeafDecay => is_leaves(block) && !self.leaf_supported(t.pos),
            TimerKind::GrassGrow => self.grass_can_grow(t.pos),
            TimerKind::GrassDie => self.buried(t.pos),
            TimerKind::IceMelt => {
                can_melt(Reading::at(&self.atmosphere, self.world.generator(), t.pos.x, t.pos.y, t.pos.z).temp)
            }
            TimerKind::SaplingGrow | TimerKind::SodGrow | TimerKind::PuddleEvap => false, // returned above
        };
        // The remesh waits for the streaming budget: many timers fire in a burst (a felled tree's leaves); grass waits
        // longer, so a spreading lawn's chunks remesh once for many cells (`world/settle.rs`).
        if !holds {
            return;
        }
        let changed = if matches!(t.kind, TimerKind::LeafDecay | TimerKind::IceMelt | TimerKind::PuddleEvap) {
            self.world.set_block_anywhere_later(t.pos, new)
        } else {
            self.world.grow_block_anywhere(t.pos, new)
        };
        if !changed {
            return;
        }
        if t.kind == TimerKind::GrassGrow {
            self.sod_sprouted(t.pos);
        }
        if t.kind == TimerKind::LeafDecay {
            self.events.push(SimEvent::LeafDecayed { pos: t.pos });
            if self.leaf_drops_sapling() {
                let (pos, vel) = (t.pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5), Vec3::new(0.0, 1.0, 0.0));
                self.events.push(SimEvent::Dropped { pos, vel, item: sapling_of(block).into(), count: 1 });
            }
        }
        self.block_changed(t.pos, block);
    }

    /// Schedules `kind` at `pos` after an exponential delay with the given half-life (at least a tick).
    pub(super) fn schedule(&mut self, pos: IVec3, kind: TimerKind, half_life: f64) {
        self.schedule_after(pos, kind, 0.0, half_life);
    }

    /// Schedules `kind` at `pos` after `min` seconds plus an exponential delay with the given half-life; growth (grass,
    /// sod, saplings) takes that long at summer's rate, follows the season and is quicker in rain (`weather::growth_due`).
    pub(super) fn schedule_after(&mut self, pos: IVec3, kind: TimerKind, min: f64, half_life: f64) {
        if matches!(kind, TimerKind::GrassGrow | TimerKind::SodGrow) && self.timers.len() >= GROWTH_TIMER_CAP {
            return;
        }
        let u = 1.0 - self.rng.next_f64(); // (0, 1]
        let ticks = ((min - u.ln() * half_life / std::f64::consts::LN_2) * TICK_RATE as f64) as u64;
        let due = match kind {
            TimerKind::GrassGrow | TimerKind::SodGrow | TimerKind::SaplingGrow => {
                growth_due(self.world.generator(), &self.atmosphere, pos, self.tick, ticks)
            }
            TimerKind::LeafDecay | TimerKind::GrassDie | TimerKind::IceMelt | TimerKind::PuddleEvap => {
                self.tick + ticks
            }
        };
        self.timers.schedule(Timer { due: due.max(self.tick + 1), pos, kind });
    }

    pub(crate) fn block(&mut self, p: IVec3) -> BlockId {
        self.world.block_anywhere_or_generate(p)
    }

    /// Whether a log is within `LEAF_SUPPORT_STEPS` face steps of `leaf` through leaves.
    fn leaf_supported(&mut self, leaf: IVec3) -> bool {
        reaches_wood(|p| self.block(p), leaf, is_log)
    }

    /// Whether the dirt at `p` can green (`can_green` on the core's blocks).
    fn grass_can_grow(&mut self, p: IVec3) -> bool {
        can_green(&mut |q| self.world.block_anywhere_or_generate(q), p)
    }

    /// Whether every face of `p` is covered by a solid block.
    fn buried(&mut self, p: IVec3) -> bool {
        !open_face(&mut |q| self.world.block_anywhere_or_generate(q), p)
    }
}

/// Whether dirt at `p` can green: a face open (no solid block on it) and grass among the 26 cells round it. Shared
/// with the authority's sweep, which asks it of the loaded world (`grass_sweep.rs`).
pub(crate) fn can_green(block: &mut impl FnMut(IVec3) -> BlockId, p: IVec3) -> bool {
    open_face(block, p) && cube(p, 1).any(|q| q != p && block(q) == GRASS)
}

/// Whether any of `p`'s six faces has no solid block on it.
fn open_face(block: &mut impl FnMut(IVec3) -> BlockId, p: IVec3) -> bool {
    FACES.iter().any(|&f| !SOLID[block(p + f) as usize])
}

/// The six face neighbours' offsets.
pub(super) const FACES: [IVec3; 6] = [
    IVec3::new(1, 0, 0),
    IVec3::new(-1, 0, 0),
    IVec3::new(0, 1, 0),
    IVec3::new(0, -1, 0),
    IVec3::new(0, 0, 1),
    IVec3::new(0, 0, -1),
];

#[cfg(test)]
const RING: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

/// The cube of positions within `r` of `c` in each axis, in (y, z, x) order.
fn cube(c: IVec3, r: i32) -> impl Iterator<Item = IVec3> {
    (-r..=r).flat_map(move |y| (-r..=r).flat_map(move |z| (-r..=r).map(move |x| c + IVec3::new(x, y, z))))
}

#[cfg(test)]
mod tests;
