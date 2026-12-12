//! The ways to a town's doors: when a stage is planned (`plots.rs`), each new building gets a walk from its doorstep
//! along the streets to the depot. Where that way is dry ground with steps of at most one block nothing is built; over
//! water it is a plank jetty on stilts, and where the ground drops more than a step, decks and stairs on a footing.
//!
//! - A way keeps to the streets between the plots, its own plot and the depot's, so it never takes a later building's
//!   place. Among those it is the cheapest ([`WALK`], [`LAY`]...): land before planks, the middle of a street before its
//!   edge, and what another way has laid counts as land, so neighbours share one jetty.
//! - All of a town's ways lead to the same spot by the depot (`Sim::walk_root`), so its houses form one connected place;
//!   behind the player's walls, a way ends at the nearest dry ground instead.
//! - Only what must be laid is kept ([`Step`]), saved with the plot (since save version 118; older plots have none and
//!   stay as they are) and built by the town's drones with the building (`Plot::cells`).
//!
//! Invariants: like `plots.rs`, reads the world only through `block_anywhere_or_generate` and the factory inside
//! `Sim::step`; hash maps are only looked up, never walked. Nothing is dug and no player's block is replaced.

use rustc_hash::FxHashMap;

use crate::block::{is_door, is_tree, AIR, FARMLAND, LIQUID, SOLID, WOOD_FENCE};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::DIRS;
use crate::math::IVec3;
use crate::shape::{self, Kind};
use crate::sim::Sim;

use super::palettes::Palette;
use super::plans::{inset, PlanCell, Role, PITCH, RINGS};
use super::plots::Plot;

/// Cost of a step on land, what growth to clear there adds, and a step on a deck still to lay.
const WALK: usize = 2;
const CLEAR: usize = 2;
const LAY: usize = 7;
/// What each block of height over the ground or water, leaving the middle of the street, and a step up or down add, and
/// a step onto or off what another way has laid.
const HIGH: usize = 2;
const ASIDE: usize = 4;
const CLIMB: usize = 1;
const JOIN: usize = 5;
/// Highest a deck lies over the ground or water under it.
const MAX_HIGH: i32 = 6;
/// Buckets of the search: more than the dearest single step.
const BUCKETS: usize = 32;
/// Half of the biggest plot: what lies further from a plot's middle is street.
const HALF_PLOT: i32 = 4;
/// How deep below a belt, pipe or wire the ground may lie to be walked on.
const UNDER: i32 = 3;
/// Columns from the depot's anchor to the last street's far edge.
const REACH: i32 = RINGS * PITCH + PITCH / 2 + 1;
/// How far from the depot's anchor its ways end, just outside its 3×3 cells whichever way it faces.
const ROOT: i32 = 3;
/// Every third deck stands on a stilt.
const STILTS: i32 = 3;

/// A place to stand that a town lays on the way to a door.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Step {
    /// The cell people's feet are in.
    pub pos: IVec3,
    /// The way up (`DIRS`) of the stair in that cell.
    pub rise: Option<u8>,
    /// Cells from the deck under it down to the ground; 0 where the ground itself is the floor.
    pub depth: u8,
}

impl Step {
    /// Whether `pos` is its stair, its deck or under its deck.
    pub fn holds(&self, pos: IVec3) -> bool {
        (pos.x, pos.z) == (self.pos.x, self.pos.z)
            && (self.pos.y - i32::from(self.depth)..self.pos.y + i32::from(self.rise.is_some())).contains(&pos.y)
    }

    /// Adds what to build for it, bottom first, in a town anchored at `anchor`.
    pub fn cells(&self, anchor: IVec3, p: &Palette, out: &mut Vec<PlanCell>) {
        let mut put = |dy: i32, block, shape, role| {
            out.push(PlanCell { pos: self.pos + IVec3::new(0, dy, 0), block, shape, role });
        };
        let stilt = (self.pos.x - anchor.x + self.pos.z - anchor.z).rem_euclid(STILTS) == 0;
        for dy in -i32::from(self.depth)..-1 {
            if stilt {
                put(dy, p.stilt, shape::FULL, Role::Foundation);
            } else {
                put(dy, p.foundation, shape::FULL, Role::Fill);
            }
        }
        if self.depth > 0 {
            put(-1, p.trim, shape::FULL, Role::Floor);
        }
        if let Some(dir) = self.rise {
            put(0, p.trim, shape::encode(Kind::Stair { dir, inverted: false }), Role::Trim);
        }
        for dy in i32::from(self.rise.is_some())..3 {
            put(dy, AIR, shape::FULL, Role::Clear);
        }
    }

    pub fn write(&self, w: &mut ByteWriter) {
        w.ivec3(self.pos);
        w.u8(self.rise.unwrap_or(4));
        w.u8(self.depth);
    }

    /// Reads what `write` wrote; `None` on a way up that doesn't exist.
    pub fn read(r: &mut ByteReader) -> Option<Step> {
        let (pos, rise, depth) = (r.ivec3()?, r.u8()?, r.u8()?);
        (rise <= 4).then_some(Step { pos, rise: (rise < 4).then_some(rise), depth })
    }
}

/// What there is to walk on in a column.
#[derive(Clone, Copy)]
struct Floor {
    /// Its ground, and the top of the water on it (the ground again when dry).
    top: i32,
    surface: i32,
    /// Whether a tree's wood or leaves stand where a person would.
    grown: bool,
    /// Whether a belt, pipe or wire runs here: people step over it, but nothing can be laid on it.
    run: bool,
    /// Whether another way has laid it, and with a stair on it.
    laid: bool,
    stair: bool,
}

impl Floor {
    /// Whether someone with their feet at `y` stands on the bare ground here.
    fn natural(&self, y: i32) -> bool {
        self.top == self.surface && self.top + 1 == y && !self.laid
    }
}

/// Each column's floor, read once a plan; `None` where nobody can walk.
type Floors = FxHashMap<(i32, i32), Option<Floor>>;

/// Where a way may go for one building.
struct Streets {
    anchor: IVec3,
    /// The building's plot (in plots from the depot) and its lowest and highest column.
    plot: (i32, i32),
    lo: IVec3,
    hi: IVec3,
}

impl Streets {
    /// Whether a way may cross column (x, z), and whether that is the middle of the street.
    fn at(&self, x: i32, z: i32) -> Option<bool> {
        let d = (x - self.anchor.x, z - self.anchor.z);
        if d.0.abs().max(d.1.abs()) > REACH {
            return None;
        }
        let half = PITCH / 2;
        let off = |v: i32| (v + half).rem_euclid(PITCH) - half;
        let (ox, oz) = (off(d.0), off(d.1));
        if ox.abs() > HALF_PLOT || oz.abs() > HALF_PLOT {
            return Some(ox == -half || oz == -half);
        }
        let plot = ((d.0 + half).div_euclid(PITCH), (d.1 + half).div_euclid(PITCH));
        let house = (self.lo.x..=self.hi.x).contains(&x) && (self.lo.z..=self.hi.z).contains(&z);
        (plot == (0, 0) || plot == self.plot && !house).then_some(ox == 0 || oz == 0)
    }
}

/// A column and the height people's feet are at.
type Node = IVec3;

impl Sim {
    /// Gives each of town `i`'s plots from `first` on its way to the depot.
    pub(super) fn plan_walks(&mut self, i: usize, first: usize) {
        let anchor = self.settlements.towns[i].pos;
        let mut floors = Floors::default();
        let Some(root) = self.walk_root(anchor, &mut floors) else { return };
        for s in self.settlements.towns[i].plots.iter().flat_map(|p| &p.walk) {
            note(&mut floors, s);
        }
        for k in first..self.settlements.towns[i].plots.len() {
            let walk = self.walk(anchor, &self.settlements.towns[i].plots[k].clone(), root, &mut floors);
            walk.iter().for_each(|s| note(&mut floors, s));
            self.settlements.towns[i].plots[k].walk = walk;
        }
    }

    /// Where the ways of the town at `anchor` end: the first dry place beside its depot about level with it, or a deck
    /// there; `None` for a depot high in the air.
    fn walk_root(&mut self, anchor: IVec3, floors: &mut Floors) -> Option<Node> {
        let sides = DIRS.iter().map(|&d| d * ROOT);
        let ring = (-ROOT..=ROOT).flat_map(|z| (-ROOT..=ROOT).map(move |x| IVec3::new(x, 0, z)));
        let spots: Vec<IVec3> = sides.chain(ring.filter(|d| d.x.abs().max(d.z.abs()) == ROOT)).collect();
        let level = |f: &Floor| f.top == f.surface && (f.top + 1 - anchor.y).abs() <= 1;
        let mut deck = None;
        for &d in &spots {
            let at = anchor + d;
            let Some(f) = self.floor(at.x, at.z, floors) else { continue };
            if level(&f) {
                return Some(IVec3::new(at.x, f.top + 1, at.z));
            }
            if (1..=1 + MAX_HIGH).contains(&(anchor.y - f.surface)) {
                deck.get_or_insert(at);
            }
        }
        deck
    }

    /// What has to be laid on the cheapest way from the door of `plot` to `root`.
    fn walk(&mut self, anchor: IVec3, plot: &Plot, root: Node, floors: &mut Floors) -> Vec<Step> {
        let (shape, lo) = (plot.shape(), plot.corner(anchor));
        let (i, j) = super::plans::slots()[plot.slot as usize];
        let streets = Streets { anchor, plot: (i, j), lo, hi: lo + IVec3::new(shape.w - 1, 0, shape.d - 1) };
        let (door, out) = plot.doorstep(anchor);
        // The porch of all but the watchtowers has its own stair, a step below the floor.
        let porch = (inset(shape) == 1).then_some(door - IVec3::new(0, 1, 0));
        let mut seen: FxHashMap<Node, (usize, Node)> = FxHashMap::default();
        let mut buckets: [Vec<Node>; BUCKETS] = std::array::from_fn(|_| Vec::new());
        let mut left = 0;
        for at in [door - IVec3::new(0, 1, 0), door] {
            let price = if porch == Some(at) {
                self.floor(at.x, at.z, floors).filter(|f| f.surface < at.y).map(|_| WALK)
            } else {
                self.price(at, true, floors)
            };
            if let Some(price) = price {
                seen.insert(at, (price, at));
                buckets[price].push(at);
                left += 1;
            }
        }
        let (mut cost, mut end, mut land) = (0, None, None);
        while left > 0 && end.is_none() {
            while let Some(at) = buckets[cost % BUCKETS].pop() {
                left -= 1;
                if seen.get(&at).is_none_or(|s| s.0 != cost) {
                    continue;
                }
                if at == root {
                    end = Some(at);
                    break;
                }
                if land.is_none() && self.floor(at.x, at.z, floors).is_some_and(|f| f.natural(at.y)) {
                    land = Some(at);
                }
                for d in DIRS {
                    let Some(middle) = streets.at(at.x + d.x, at.z + d.z) else { continue };
                    let laid = self.floor(at.x, at.z, floors).is_some_and(|f| f.laid);
                    for dy in [0, -1, 1] {
                        let to = at + d + IVec3::new(0, dy, 0);
                        let Some(price) = self.price(to, middle, floors) else { continue };
                        let joins = laid || self.floor(to.x, to.z, floors).is_some_and(|f| f.laid);
                        let sum = cost + price + [[0, 0], [CLIMB, JOIN]][usize::from(dy != 0)][usize::from(joins)];
                        if seen.get(&to).is_none_or(|s| sum < s.0) && !crosses(&seen, at, to) {
                            seen.insert(to, (sum, at));
                            buckets[sum % BUCKETS].push(to);
                            left += 1;
                        }
                    }
                }
            }
            cost += 1;
        }
        let Some(end) = end.or(land) else { return Vec::new() };
        // From the depot to the door, the floor inside last.
        let mut way = vec![end];
        while let Some(&(_, next)) = seen.get(&way[way.len() - 1]).filter(|s| s.1 != way[way.len() - 1]) {
            way.push(next);
        }
        way.push(door - out);
        lay(&way, porch, floors)
    }

    /// What it costs to walk through `at`, laying what is missing; `None` where that can't be.
    fn price(&mut self, at: Node, middle: bool, floors: &mut Floors) -> Option<usize> {
        let f = self.floor(at.x, at.z, floors)?;
        let high = at.y - 1 - f.surface;
        if high == 0 && f.top == f.surface {
            return Some(WALK + if f.grown { CLEAR } else { 0 });
        }
        let aside = if middle { 0 } else { ASIDE };
        (!f.laid && !f.run && (0..=MAX_HIGH).contains(&high)).then(|| LAY + HIGH * high as usize + aside)
    }

    /// What there is to walk on in column (x, z): solid ground, the player's floors too, but no solid machine or field.
    fn floor(&mut self, x: i32, z: i32, floors: &mut Floors) -> Option<Floor> {
        if let Some(&f) = floors.get(&(x, z)) {
            return f;
        }
        let f = self.surface(x, z).and_then(|(first, surface)| {
            let at = |y: i32| IVec3::new(x, y, z);
            let mut block = |y: i32| self.world.block_anywhere_or_generate(at(y));
            let top = (first - UNDER..=first).rev().find(|&y| SOLID[block(y) as usize] || LIQUID[block(y) as usize])?;
            let (b, run) = (block(top), top < first);
            let firm = SOLID[b as usize] && !is_door(b) && b != WOOD_FENCE && b != FARMLAND;
            let grown = (1..3).any(|k| is_tree(block(top + k)));
            let surface = if run { top } else { surface };
            let free = firm && !self.factory.occupied(at(top));
            free.then_some(Floor { top, surface, grown, run, laid: false, stair: false })
        });
        floors.insert((x, z), f);
        f
    }
}

/// Whether the way found to `at` already passes over or under `to`.
fn crosses(seen: &FxHashMap<Node, (usize, Node)>, mut at: Node, to: Node) -> bool {
    loop {
        if (at.x, at.z) == (to.x, to.z) {
            return true;
        }
        match seen.get(&at) {
            Some(&(_, last)) if last != at => at = last,
            _ => return false,
        }
    }
}

/// Counts `s` as land for the ways planned after it.
fn note(floors: &mut Floors, s: &Step) {
    let (at, top) = ((s.pos.x, s.pos.z), s.pos.y - 1);
    let stair = s.rise.is_some() || floors.get(&at).is_some_and(|f| f.is_some_and(|f| f.stair));
    floors.insert(at, Some(Floor { top, surface: top, grown: false, run: false, laid: true, stair }));
}

/// What has to be laid on `way`, from the depot to the floor inside: decks where there is no ground, and a stair at the
/// foot of every step up but one between two places on bare ground, which people just take. A step up to a stair (the
/// porch's too) always gets one, so stairs run on without a tall riser.
fn lay(way: &[Node], porch: Option<Node>, floors: &Floors) -> Vec<Step> {
    let inside = way.len() - 1;
    let floor = |k: usize| floors.get(&(way[k].x, way[k].z)).copied().flatten();
    let natural = |k: usize| k != inside && floor(k).is_some_and(|f| f.natural(way[k].y));
    let mut stairs: Vec<bool> = (0..way.len()).map(|k| Some(way[k]) == porch).collect();
    let mut rises = vec![None; way.len()];
    // Again until nothing changes: a stair asks for one below it, whichever way it climbs.
    let mut more = true;
    while more {
        more = false;
        for k in (0..inside).rev() {
            if stairs[k] || floor(k).is_some_and(|f| f.stair) {
                continue;
            }
            let up = |&n: &usize| n <= inside && way[n].y > way[k].y && (stairs[n] || !natural(n) || !natural(k));
            if let Some(n) = [k + 1, k.wrapping_sub(1)].iter().find(|n| up(n)) {
                let dir = DIRS.iter().position(|&d| way[k] + d == IVec3::new(way[*n].x, way[k].y, way[*n].z));
                (rises[k], stairs[k], more) = (dir.map(|d| d as u8), true, true);
            }
        }
    }
    let step = |k: usize| {
        let (pos, rise, f) = (way[k], rises[k], floor(k)?);
        let depth = if f.laid || natural(k) { 0 } else { (pos.y - 1 - f.top).clamp(0, 255) as u8 };
        (depth > 0 || rise.is_some() || f.grown).then_some(Step { pos, rise, depth })
    };
    (0..inside).filter(|&k| Some(way[k]) != porch).filter_map(step).collect()
}

#[cfg(test)]
mod tests;
