//! Where a town's buildings go (step 13.3a): when a stage is built, each of its buildings takes the nearest free plot
//! slot round the depot that fits it. A plot fits when its ground varies at most [`MAX_SLOPE`] blocks, any water on it
//! is at most [`MAX_WATER`] deep, and from the ground up to the building's top it holds nothing but air, water, leaves,
//! logs and plants (so the player's blocks are never touched and nothing is dug). The building's floor is one above
//! the plot's highest ground or water; the foundation fills down to the ground, on stilts over water. Each building also
//! gets the way to its door (`walks.rs`).
//!
//! Invariants: reads the world only through `block_anywhere_or_generate` and the generator, inside `Sim::step`, so the
//! choice is the same on every machine and whether chunks are loaded. A slot is used at most once per town.

use rustc_hash::FxHashMap;

use crate::block::{self, is_tree, BlockId, LIQUID, PLANT};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::DIRS;
use crate::math::IVec3;
use crate::sim::Sim;
use crate::worldgen::SEA_LEVEL;

use super::palettes::PALETTES;
use super::plans::{cells, doorway, height, inset, slot_offset, slots, PlanCell, Shape, BUILDINGS, FOUNDATION_DEPTH};
use super::walks::Step;
use super::STAGES;

/// Most a plot's ground may rise across it.
pub const MAX_SLOPE: i32 = 3;
/// Deepest water a plot may stand in (on stilts).
pub const MAX_WATER: i32 = 3;

/// Save format version that added `Plot::walk`.
const WALK_SAVED: u32 = 118;

/// A building's place: its slot round the depot, which building (stage and index in `BUILDINGS`), its floor, and what
/// is laid on the way to its door.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plot {
    pub slot: u8,
    pub stage: u8,
    pub building: u8,
    pub base: i32,
    pub walk: Vec<Step>,
}

impl Plot {
    pub fn shape(&self) -> &'static Shape {
        &BUILDINGS[self.stage as usize - 1][self.building as usize]
    }

    /// Whether `pos` lies in the building's box, foundation to chimney top, or on its way, for a town anchored at
    /// `anchor`.
    pub fn holds(&self, anchor: IVec3, pos: IVec3) -> bool {
        self.boxed(anchor, pos) || self.on_walk(pos)
    }

    /// Whether `id` at `pos` is the block it builds there, from its floor up (a foundation cell may be the natural
    /// ground) or on its way.
    pub fn owns(&self, anchor: IVec3, kind: u8, pos: IVec3, id: BlockId) -> bool {
        (pos.y >= self.base - 1 || self.on_walk(pos))
            && (self.cells(anchor, kind).iter())
                .any(|c| c.pos == pos && (c.block == id || block::toggled(c.block) == Some(id)))
    }

    fn on_walk(&self, pos: IVec3) -> bool {
        self.walk.iter().any(|s| s.holds(pos))
    }

    fn boxed(&self, anchor: IVec3, pos: IVec3) -> bool {
        let (lo, s) = (self.corner(anchor), self.shape());
        let inside = |v: i32, from: i32, n: i32| (from..from + n).contains(&v);
        inside(pos.x, lo.x, s.w)
            && inside(pos.z, lo.z, s.d)
            && (lo.y - FOUNDATION_DEPTH..lo.y + height(s)).contains(&pos.y)
    }

    /// Whether the building has a chimney in a town of `kind`.
    pub fn chimney(&self, kind: u8) -> bool {
        self.shape().chimney || PALETTES[kind as usize].chimneys
    }

    /// The building's lowest corner at floor level, for a town anchored at `anchor`.
    pub fn corner(&self, anchor: IVec3) -> IVec3 {
        let (s, mid) = (self.shape(), anchor + slot_offset(self.slot));
        IVec3::new(mid.x - s.w / 2, self.base, mid.z - s.d / 2)
    }

    /// The side its door is on, facing the depot (`plans::cells`).
    fn door(&self) -> u8 {
        let (i, j) = slots()[self.slot as usize];
        if i.abs() >= j.abs() {
            u8::from(i < 0)
        } else {
            2 + u8::from(j < 0)
        }
    }

    /// The cell in front of its door at floor level, and the way out from it (`DIRS`).
    pub fn doorstep(&self, anchor: IVec3) -> (IVec3, IVec3) {
        let (door, dir) = doorway(self.shape(), self.door());
        let out = DIRS[dir as usize];
        (self.corner(anchor) + door + out, out)
    }

    /// The lowest and highest corner cells of its ground floor, inside the walls.
    pub fn room(&self, anchor: IVec3) -> (IVec3, IVec3) {
        let (s, m) = (self.shape(), inset(self.shape()) + 1);
        let lo = self.corner(anchor);
        (lo + IVec3::new(m, 0, m), lo + IVec3::new(s.w - 1 - m, 0, s.d - 1 - m))
    }

    /// Its cells in the world, the way to its door and then the building, bottom first, with their block, shape and
    /// role, for a town of `kind` anchored at `anchor`.
    pub fn cells(&self, anchor: IVec3, kind: u8) -> Vec<PlanCell> {
        let palette = &PALETTES[kind as usize];
        let corner = self.corner(anchor);
        let mut out = Vec::new();
        self.walk.iter().for_each(|s| s.cells(anchor, palette, &mut out));
        // A deck level with the door takes the place of the porch's stair.
        let house = cells(self.shape(), palette, self.door()).into_iter();
        out.extend(house.map(|c| PlanCell { pos: corner + c.pos, ..c }).filter(|c| !self.on_walk(c.pos)));
        out
    }

    pub fn write(&self, w: &mut ByteWriter) {
        w.u8(self.slot);
        w.u8(self.stage);
        w.u8(self.building);
        w.i32(self.base);
        w.count(self.walk.len());
        self.walk.iter().for_each(|s| s.write(w));
    }

    /// Reads what `write` wrote (no way before save version 118); `None` on a slot, stage or building that doesn't exist.
    pub fn read(r: &mut ByteReader) -> Option<Plot> {
        let mut p = Plot { slot: r.u8()?, stage: r.u8()?, building: r.u8()?, base: r.i32()?, walk: Vec::new() };
        if r.version >= WALK_SAVED {
            p.walk = (0..r.count()?).map(|_| Step::read(r)).collect::<Option<_>>()?;
        }
        let fits = (p.slot as usize) < slots().len()
            && (1..=STAGES).contains(&(p.stage as usize))
            && (p.building as usize) < BUILDINGS[p.stage as usize - 1].len();
        fits.then_some(p)
    }
}

/// Whether a town may build over this block: air, water, leaves, logs and plants (a sapling too).
pub fn takeable(b: BlockId) -> bool {
    block::replaceable(b) || is_tree(b) || PLANT[b as usize]
}

/// Each column's ground (`Sim::ground`), worked out during one plan.
type Grounds = FxHashMap<(i32, i32), Option<(i32, i32)>>;

impl Sim {
    /// Plans town `i`'s next stage not yet planned: gives each of its buildings the nearest free slot that fits it (a
    /// building that fits nowhere is left out) and then the way to its door.
    pub(crate) fn plan_stage(&mut self, i: usize) {
        self.settlements.towns[i].planned += 1;
        let (anchor, built) = (self.settlements.towns[i].pos, self.settlements.towns[i].planned);
        let Some(shapes) = BUILDINGS.get(built as usize - 1) else { return };
        let mut used: Vec<u8> = self.settlements.towns[i].plots.iter().map(|p| p.slot).collect();
        // Each column's ground, read once a plan: the slots are tried again for every building, and the world keeps
        // only a few generated chunks.
        let mut grounds = FxHashMap::default();
        let first = used.len();
        for (b, s) in shapes.iter().enumerate() {
            let free = (0..slots().len() as u8).filter(|slot| !used.contains(slot)).collect::<Vec<_>>();
            for slot in free {
                if let Some(base) = self.plot_base(anchor + slot_offset(slot), s, &mut grounds) {
                    self.settlements.towns[i].plots.push(Plot {
                        slot,
                        stage: built,
                        building: b as u8,
                        base,
                        walk: Vec::new(),
                    });
                    used.push(slot);
                    break;
                }
            }
        }
        self.plan_walks(i, first);
    }

    /// The floor height of shape `s` centred on `mid`, or `None` when the plot doesn't fit it.
    fn plot_base(&mut self, mid: IVec3, s: &Shape, grounds: &mut Grounds) -> Option<i32> {
        let corner = IVec3::new(mid.x - s.w / 2, 0, mid.z - s.d / 2);
        let mut columns = Vec::with_capacity((s.w * s.d) as usize);
        for z in 0..s.d {
            for x in 0..s.w {
                let (x, z) = (corner.x + x, corner.z + z);
                let ground = match grounds.get(&(x, z)) {
                    Some(&g) => g,
                    None => *grounds.entry((x, z)).or_insert(self.ground(x, z)),
                };
                columns.push((x, z, ground?));
            }
        }
        let top = |c: &(i32, i32, (i32, i32))| c.2 .1;
        let (lo, hi) = (columns.iter().map(top).min()?, columns.iter().map(top).max()?);
        if hi - lo > MAX_SLOPE || columns.iter().any(|c| c.2 .1 - c.2 .0 > MAX_WATER) {
            return None;
        }
        let base = hi + 1;
        for &(x, z, (ground, _)) in &columns {
            for y in ground + 1..base + height(s) {
                if !takeable(self.world.block_anywhere_or_generate(IVec3::new(x, y, z))) {
                    return None;
                }
            }
        }
        Some(base)
    }

    /// The ground in column (x, z) and the top of the water on it (the ground again when dry), looking down past air,
    /// water, leaves, logs and plants; `None` when it isn't natural ground near the generator's height (a bridge,
    /// a pit).
    fn ground(&mut self, x: i32, z: i32) -> Option<(i32, i32)> {
        let h = self.world.generator().height_at(x, z);
        self.surface(x, z).filter(|g| g.0 <= h + 2)
    }

    /// The same, for any floor within reach of the generator's height, built or natural.
    pub(super) fn surface(&mut self, x: i32, z: i32) -> Option<(i32, i32)> {
        let h = self.world.generator().height_at(x, z);
        let mut water = None;
        for y in (h - 12..=h.max(SEA_LEVEL) + 16).rev() {
            let b = self.world.block_anywhere_or_generate(IVec3::new(x, y, z));
            if LIQUID[b as usize] {
                water.get_or_insert(y);
            } else if !takeable(b) {
                return Some((y, water.unwrap_or(y)));
            }
        }
        None
    }
}
