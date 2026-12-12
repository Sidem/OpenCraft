//! Where townsfolk can walk (`townsfolk/mod.rs`): one standing height per column round a depot, found by a flood
//! from the depot and the doorsteps over the world as it is now, and routes across it.
//!
//! - [`Flood`] fills a [`Ground`] a few columns a frame; the caller starts a new one now and then, so a wall, a belt
//!   or a new house the player or the town builds is walked round within seconds.
//! - People step up or down at most [`CLIMB`] between neighbouring columns, need two free cells above, pass doors,
//!   and keep off water, crops, leaves, fences and machines.
//! - [`Ground::route`] is a cheapest path over the eight neighbours (no cutting corners), then pulled straight.
//!
//! Invariants: presentation only; reads loaded or edited chunks and never generates one. The same world gives the
//! same ground, parts and routes on every machine (no hash maps, no frame time).

use crate::block::{
    is_door, is_leaves, is_torch, BlockId, AIR, FARMLAND, LADDER, LIQUID, PLANT, SOLID, TABLE_LEN, WOOD_FENCE,
};
use crate::factory::Factory;
use crate::math::IVec3;
use crate::settlements::{PITCH, RINGS};
use crate::shape;
use crate::world::World;

/// Columns covered each way from the depot: every plot and the street round the outermost ones.
pub const REACH: i32 = RINGS * PITCH + 7;
const SIDE: usize = (2 * REACH + 1) as usize;
/// Highest step (blocks) between neighbouring columns: a doorstep on a slope is often half a block over a full one.
const CLIMB: f32 = 1.55;
/// Cost of a straight and a diagonal step, and what a full block up or down adds.
const STRAIGHT: usize = 10;
const DIAGONAL: usize = 14;
const STEEP: f32 = 12.0;
/// Buckets of the route search: more than the dearest single step.
const BUCKETS: usize = 40;
/// Half a person's width, kept free on both sides of a straightened route.
const ELBOW: f32 = 0.32;

const NEIGHBOURS: [(i32, i32); 8] = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];

/// A column, relative to the depot's anchor.
pub type Col = (i32, i32);

/// Standing heights round the depot at `centre`; `NAN` where nobody gets to.
pub struct Ground {
    pub centre: IVec3,
    y: Vec<f32>,
    /// Which connected part each column belongs to, from 1 (0: nobody gets there).
    part: Vec<u16>,
}

impl Ground {
    fn new(centre: IVec3) -> Ground {
        Ground { centre, y: vec![f32::NAN; SIDE * SIDE], part: vec![0; SIDE * SIDE] }
    }

    fn index(c: Col) -> Option<usize> {
        let inside = c.0.abs() <= REACH && c.1.abs() <= REACH;
        inside.then(|| ((c.1 + REACH) as usize) * SIDE + (c.0 + REACH) as usize)
    }

    fn col(i: usize) -> Col {
        ((i % SIDE) as i32 - REACH, (i / SIDE) as i32 - REACH)
    }

    /// The height people stand at in column `c`, if they can get there.
    pub fn height(&self, c: Col) -> Option<f32> {
        Self::index(c).map(|i| self.y[i]).filter(|y| !y.is_nan())
    }

    /// The connected part column `c` belongs to, if people get there.
    pub fn part(&self, c: Col) -> Option<u16> {
        Self::index(c).map(|i| self.part[i]).filter(|&p| p != 0)
    }

    /// The height under a point (blocks from the anchor's corner), if it can be stood on.
    pub fn height_at(&self, x: f32, z: f32) -> Option<f32> {
        self.height((x.floor() as i32, z.floor() as i32))
    }

    /// Whether `c` and all eight columns round it lie level enough to gather on.
    fn open(&self, c: Col) -> bool {
        let Some(y) = self.height(c) else { return false };
        NEIGHBOURS.iter().all(|d| self.height((c.0 + d.0, c.1 + d.1)).is_some_and(|n| (n - y).abs() < 0.6))
    }

    /// The nearest column of `part` to `c` (within `reach` rings); with `open`, one with room for a group.
    pub fn near(&self, c: Col, part: u16, reach: i32, open: bool) -> Option<Col> {
        let fits = |c: Col| self.part(c) == Some(part) && (!open || self.open(c));
        (0..=reach).find_map(|r| {
            (-r..=r)
                .flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)))
                .filter(|d| d.0.abs().max(d.1.abs()) == r)
                .map(|d| (c.0 + d.0, c.1 + d.1))
                .find(|&c| fits(c))
        })
    }

    /// The points (blocks from the anchor's corner) of the way from `from` to `to`, both ends included.
    pub fn route(&self, from: Col, to: Col) -> Option<Vec<(f32, f32)>> {
        let (start, goal) = (Self::index(from)?, Self::index(to)?);
        if self.y[start].is_nan() || self.y[goal].is_nan() {
            return None;
        }
        // Searched from the goal, so following `next` from the start gives the way in order.
        let mut cost = vec![u32::MAX; SIDE * SIDE];
        let mut next = vec![u32::MAX; SIDE * SIDE];
        let mut buckets: [Vec<u32>; BUCKETS] = std::array::from_fn(|_| Vec::new());
        cost[goal] = 0;
        buckets[0].push(goal as u32);
        let (mut at, mut left) = (0usize, 1usize);
        while left > 0 && cost[start] == u32::MAX {
            while let Some(i) = buckets[at % BUCKETS].pop() {
                left -= 1;
                let i = i as usize;
                if cost[i] as usize != at {
                    continue;
                }
                let c = Self::col(i);
                for (k, d) in NEIGHBOURS.iter().enumerate() {
                    let Some(climb) = self.step(c, *d) else { continue };
                    let n = Self::index((c.0 + d.0, c.1 + d.1)).unwrap_or(goal);
                    let price = at + if k < 4 { STRAIGHT } else { DIAGONAL } + (climb * STEEP) as usize;
                    if (price as u32) < cost[n] {
                        cost[n] = price as u32;
                        next[n] = i as u32;
                        buckets[price % BUCKETS].push(n as u32);
                        left += 1;
                    }
                }
            }
            at += 1;
        }
        if cost[start] == u32::MAX {
            return None;
        }
        let mut cols = vec![from];
        let mut i = start;
        while i != goal {
            i = next[i] as usize;
            cols.push(Self::col(i));
        }
        Some(self.straighten(&cols))
    }

    /// How far a step from `c` by `d` climbs, or `None` when it can't be taken.
    fn step(&self, c: Col, d: Col) -> Option<f32> {
        let (y, n) = (self.height(c)?, self.height((c.0 + d.0, c.1 + d.1))?);
        let climb = (n - y).abs();
        let level = |c: Col| self.height(c).is_some_and(|s| (s - y).abs() <= CLIMB && (s - n).abs() <= CLIMB);
        let corner = d.0 != 0 && d.1 != 0 && !(level((c.0 + d.0, c.1)) && level((c.0, c.1 + d.1)));
        (climb <= CLIMB && !corner).then_some(climb)
    }

    /// Drops every column of a way that a straight walk can skip.
    fn straighten(&self, cols: &[Col]) -> Vec<(f32, f32)> {
        let mid = |c: Col| (c.0 as f32 + 0.5, c.1 as f32 + 0.5);
        let mut out = vec![mid(cols[0])];
        let mut i = 0;
        while i + 1 < cols.len() {
            let mut j = i + 1;
            while j + 1 < cols.len() && self.clear_walk(mid(cols[i]), mid(cols[j + 1])) {
                j += 1;
            }
            out.push(mid(cols[j]));
            i = j;
        }
        out
    }

    /// Whether a person walks straight from `a` to `b` with no wall within an elbow's width.
    fn clear_walk(&self, a: (f32, f32), b: (f32, f32)) -> bool {
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dz * dz).sqrt().max(0.01);
        let (ox, oz) = (-dz / len * ELBOW, dx / len * ELBOW);
        let n = (len / 0.1).ceil() as i32;
        let mut last = self.height_at(a.0, a.1);
        (0..=n).all(|k| {
            let t = k as f32 / n as f32;
            let (x, z) = (a.0 + dx * t, a.1 + dz * t);
            let (here, before) = (self.height_at(x, z), last);
            last = here;
            let Some(y) = here else { return false };
            before.is_some_and(|b| (b - y).abs() <= CLIMB)
                && [1.0, -1.0]
                    .iter()
                    .all(|s| self.height_at(x + ox * s, z + oz * s).is_some_and(|side| (side - y).abs() <= CLIMB))
        })
    }
}

/// A [`Ground`] being filled.
pub struct Flood {
    ground: Ground,
    queue: Vec<u32>,
    done: usize,
}

impl Flood {
    /// Starts round the depot at `centre` (its footprint and the ring outside it) and at each of `seeds`, cells people
    /// can stand in.
    pub fn new(world: &World, factory: &Factory, centre: IVec3, seeds: &[IVec3]) -> Flood {
        let mut f = Flood { ground: Ground::new(centre), queue: Vec::new(), done: 0 };
        for (dx, dz) in (-3..=3).flat_map(|z| (-3..=3).map(move |x| (x, z))) {
            f.seed(world, factory, centre + IVec3::new(dx, 0, dz));
        }
        for &s in seeds {
            f.seed(world, factory, s);
        }
        f
    }

    fn seed(&mut self, world: &World, factory: &Factory, cell: IVec3) {
        let c = (cell.x - self.ground.centre.x, cell.z - self.ground.centre.z);
        if self.ground.height(c).is_none() {
            let y = [0, 1, -1, 2, -2].iter().find_map(|dy| stand(world, factory, cell + IVec3::new(0, *dy, 0)));
            self.reach(c, y);
        }
    }

    fn reach(&mut self, c: Col, y: Option<f32>) {
        if let (Some(i), Some(y)) = (Ground::index(c), y) {
            self.ground.y[i] = y;
            self.queue.push(i as u32);
        }
    }

    /// Spreads over up to `budget` more columns; the filled ground once nothing is left to reach.
    pub fn run(&mut self, world: &World, factory: &Factory, budget: usize) -> bool {
        for _ in 0..budget {
            let Some(&i) = self.queue.get(self.done) else { return true };
            self.done += 1;
            let i = i as usize;
            let (c, y) = (Ground::col(i), self.ground.y[i]);
            for d in &NEIGHBOURS[..4] {
                let n = (c.0 + d.0, c.1 + d.1);
                if Ground::index(n).is_none() || self.ground.height(n).is_some() {
                    continue;
                }
                let centre = self.ground.centre;
                let cell = IVec3::new(centre.x + n.0, y.floor() as i32, centre.z + n.1);
                let found = [0, 1, -1, 2, -2]
                    .iter()
                    .filter_map(|dy| stand(world, factory, cell + IVec3::new(0, *dy, 0)))
                    .find(|h| (h - y).abs() <= CLIMB);
                self.reach(n, found);
            }
        }
        self.done >= self.queue.len()
    }

    /// The filled ground, its connected parts told apart: houses on stilts over water are parts of their own.
    pub fn finish(self) -> Ground {
        let mut ground = self.ground;
        let mut parts = 0;
        let mut stack = Vec::new();
        for &seed in &self.queue {
            if ground.part[seed as usize] != 0 {
                continue;
            }
            parts += 1;
            ground.part[seed as usize] = parts;
            stack.push(seed as usize);
            while let Some(c) = stack.pop().map(Ground::col) {
                for d in &NEIGHBOURS[..4] {
                    let n = Ground::index((c.0 + d.0, c.1 + d.1)).filter(|&n| ground.part[n] == 0);
                    if let (Some(n), Some(_)) = (n, ground.step(c, *d)) {
                        ground.part[n] = parts;
                        stack.push(n);
                    }
                }
            }
        }
        ground
    }
}
/// Whether a person's body passes through `b`: air, small plants, doors, torches and ladders.
fn passes(b: BlockId) -> bool {
    b == AIR || PASSES[b as usize]
}

const PASSES: [bool; TABLE_LEN] = {
    let mut t = [false; TABLE_LEN];
    let mut i = 0;
    while i < TABLE_LEN {
        let b = i as BlockId;
        t[i] = !LIQUID[i] && ((PLANT[i] && !is_leaves(b)) || is_door(b) || is_torch(b) || b == LADDER);
        i += 1;
    }
    t
};

/// The height of someone standing with their feet in `cell`, if they can: on the block below, or on a slab or stair
/// in the cell itself.
fn stand(world: &World, factory: &Factory, cell: IVec3) -> Option<f32> {
    let up = |n: i32| IVec3::new(cell.x, cell.y + n, cell.z);
    let free = |p: IVec3| world.block_anywhere(p).is_some_and(passes) && !factory.occupied(p);
    if !free(up(1)) || factory.occupied(cell) {
        return None;
    }
    let here = world.block_anywhere(cell)?;
    let shape = world.shape_anywhere(cell);
    if shape != shape::FULL && SOLID[here as usize] && !is_door(here) && here != WOOD_FENCE {
        // A slab or a step: half up it, with room for the head above.
        let top = match shape::kind(shape) {
            shape::Kind::Slab { quarters, top: false } => f32::from(quarters) * 0.25,
            shape::Kind::Stair { inverted: false, .. } | shape::Kind::Slope { inverted: false, .. } => 0.5,
            _ => return None,
        };
        return free(up(2)).then_some(cell.y as f32 + top);
    }
    let below = world.block_anywhere(up(-1))?;
    let floor = SOLID[below as usize]
        && world.shape_anywhere(up(-1)) == shape::FULL
        && !is_leaves(below)
        && !is_door(below)
        && below != WOOD_FENCE
        && below != FARMLAND
        && !factory.occupied(up(-1));
    (passes(here) && floor).then_some(cell.y as f32)
}
