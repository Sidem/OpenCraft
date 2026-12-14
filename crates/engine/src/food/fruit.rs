//! Tree fruit (`FRUIT`, D-076, `docs/specs/meals.md` section 2): cherries on cherry trees and coconuts on palms, wild
//! or planted. A tree bears its [`FruitTree::per_year`] fruit ripe at the start of autumn; through autumn they fall one
//! by one under it (the windfall), and what nobody takes is gone by winter. A swing at a tree with fruit hanging shakes
//! one loose (`Sim::chop_tree`) instead of chopping, a right click on its trunk gathers the windfall
//! (`Action::Gather`), and a felled tree drops half its hanging fruit and all its windfall (`sim/felling.rs`).
//!
//! What a tree holds follows from its trunk's foot (`sim::Trunk`), the calendar and one small record of what was taken
//! this year ([`Fruit`]), so fruit costs no blocks, no loose items and no network traffic, and every player sees the
//! same. The host draws it near the camera (`fruit_view.rs`).
//!
//! Invariants: `records` stays sorted by foot, holds this year's records only (older ones are dropped on the next
//! change) and at most [`MAX_FRUIT_RECORDS`]: a full list refuses a new tree until next year rather than forget what
//! was taken. A tree never gives more than it bears in a year. The starter hut's cherry tree (`early`) holds its fruit
//! from the world's first morning until its first autumn. To add a fruit tree: a row in [`FRUIT_TREES`] and its fruit
//! in `food::FOODS` and `food::player::PLAYER_FOODS`.

use crate::block::{BlockId, CHERRY_LOG, PALM_LOG};
use crate::bytes::{ByteReader, ByteWriter};
use crate::daytime::{self, Season, SEASON_TICKS};
use crate::inventory::Inventory;
use crate::item::{ItemId, CHERRIES, COCONUT};
use crate::math::{hash3, IVec3};
use crate::sim::{trunk, Trunk};
use crate::world::World;

/// A tree that bears fruit: its log, its fruit and how many it bears a year.
pub struct FruitTree {
    pub log: BlockId,
    pub fruit: ItemId,
    pub per_year: u32,
    pub name: &'static str,
}

/// Every fruit tree. Few fruit a tree (an item is 10 kg), so a tree is a find, not a larder (user, D-076).
pub const FRUIT_TREES: [FruitTree; 2] = [
    FruitTree { log: CHERRY_LOG, fruit: CHERRIES, per_year: 3, name: "Cherry Tree" },
    FruitTree { log: PALM_LOG, fruit: COCONUT, per_year: 4, name: "Palm" },
];

/// The most trees one year's record keeps (bounded memory and save size).
pub const MAX_FRUIT_RECORDS: usize = 512;

/// Its row, if `log` is a fruit tree's.
pub fn fruit_tree(log: BlockId) -> Option<&'static FruitTree> {
    FRUIT_TREES.iter().find(|t| t.log == log)
}

/// What a tree holds now: fruit still hanging, and fallen fruit lying under it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Crop {
    pub hanging: u32,
    pub ground: u32,
}

/// A fruit tree found from one of its logs: its trunk, its row and its crop.
pub struct TreeCrop {
    pub trunk: Trunk,
    pub tree: &'static FruitTree,
    pub crop: Crop,
}

/// What was taken this year from one tree: shaken off it, and picked up from under it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Taken {
    foot: IVec3,
    year: u32,
    shaken: u8,
    picked: u8,
}

/// This year's record of fruit taken from trees (`Sim::fruit`, save 122).
#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub struct Fruit {
    records: Vec<Taken>,
}

impl Fruit {
    /// What the tree `tree` standing on `foot` holds at `tick` in the world of `seed`.
    pub fn crop(&self, tree: &FruitTree, foot: IVec3, tick: u64, seed: u32, early: bool) -> Crop {
        let year = daytime::year(tick) as u32;
        let (shaken, picked) = self.taken(foot, year);
        let left = tree.per_year.saturating_sub(shaken);
        let fallen = match daytime::season(tick) {
            // Each tree drops its fruit evenly through autumn, starting at its own hour.
            Season::Autumn => {
                let start = u64::from(hash3(seed ^ 0xF2_0175, foot.x, foot.y, foot.z)) % SEASON_TICKS;
                ((u64::from(tree.per_year) * daytime::into_season(tick) + start) / SEASON_TICKS) as u32
            }
            Season::Spring | Season::Summer if early && year == 0 => 0,
            _ => return Crop::default(),
        };
        let fallen = fallen.min(left);
        Crop { hanging: left - fallen, ground: fallen.saturating_sub(picked) }
    }

    /// Shakes one hanging fruit off the tree; false when none hangs (or the record is full).
    pub fn shake(&mut self, tree: &FruitTree, foot: IVec3, tick: u64, seed: u32, early: bool) -> bool {
        self.crop(tree, foot, tick, seed, early).hanging > 0 && self.change(foot, tick, |t| t.shaken += 1)
    }

    /// Records `n` fallen fruit picked up from under the tree on `foot` (the caller checked they lie there).
    fn pick(&mut self, foot: IVec3, tick: u64, n: u32) -> bool {
        self.change(foot, tick, |t| t.picked = t.picked.saturating_add(n as u8))
    }

    /// A felled tree's fruit: half what hangs and all its windfall. The stump bears no more this year.
    pub fn fell(&mut self, tree: &FruitTree, foot: IVec3, tick: u64, seed: u32, early: bool) -> u32 {
        let c = self.crop(tree, foot, tick, seed, early);
        self.change(foot, tick, |t| t.shaken = tree.per_year as u8);
        c.hanging / 2 + c.ground
    }

    /// Shaken and picked from the tree on `foot` in `year`.
    fn taken(&self, foot: IVec3, year: u32) -> (u32, u32) {
        let i = self.records.binary_search_by_key(&key(foot), |r| key(r.foot)).ok();
        i.map(|i| self.records[i]).filter(|r| r.year == year).map_or((0, 0), |r| (r.shaken.into(), r.picked.into()))
    }

    /// Changes this year's record of the tree on `foot`, dropping older years' records first.
    fn change(&mut self, foot: IVec3, tick: u64, f: impl FnOnce(&mut Taken)) -> bool {
        let year = daytime::year(tick) as u32;
        self.records.retain(|r| r.year == year);
        let i = match self.records.binary_search_by_key(&key(foot), |r| key(r.foot)) {
            Ok(i) => i,
            Err(_) if self.records.len() >= MAX_FRUIT_RECORDS => return false,
            Err(i) => {
                self.records.insert(i, Taken { foot, year, shaken: 0, picked: 0 });
                i
            }
        };
        f(&mut self.records[i]);
        true
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.count(self.records.len());
        for r in &self.records {
            w.ivec3(r.foot);
            w.u32(r.year);
            w.u8(r.shaken);
            w.u8(r.picked);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Fruit> {
        let mut f = Fruit::default();
        if r.version < 120 {
            return Some(f);
        }
        let count = r.count()?;
        if r.version < 122 {
            // Saves 120 and 121 kept wild berry bushes' regrowth (`food/forage.rs`, gone): read past it.
            for _ in 0..count {
                r.ivec3()?;
                r.u64()?;
                r.u64()?;
            }
            return Some(f);
        }
        if count > MAX_FRUIT_RECORDS {
            return None;
        }
        for _ in 0..count {
            let t = Taken { foot: r.ivec3()?, year: r.u32()?, shaken: r.u8()?, picked: r.u8()? };
            if f.records.last().is_some_and(|l| key(l.foot) >= key(t.foot)) {
                return None;
            }
            f.records.push(t);
        }
        Some(f)
    }
}

/// The fruit tree `pos` (one of its logs) belongs to and what it holds, reading blocks through `get`; `hut` is the
/// starter hut's tree's foot.
pub fn tree_crop(
    fruit: &Fruit,
    mut get: impl FnMut(IVec3) -> BlockId,
    pos: IVec3,
    tick: u64,
    seed: u32,
    hut: Option<IVec3>,
) -> Option<TreeCrop> {
    let tree = fruit_tree(get(pos))?;
    let trunk = trunk(&mut get, pos)?;
    if get(trunk.foot) != tree.log {
        return None;
    }
    let crop = fruit.crop(tree, trunk.foot, tick, seed, hut == Some(trunk.foot));
    Some(TreeCrop { trunk, tree, crop })
}

/// Picks up the windfall under the tree of the log at `pos` into `inv`, as much as fits: what was gained.
pub fn gather(
    fruit: &mut Fruit,
    world: &mut World,
    inv: &mut Inventory,
    pos: IVec3,
    tick: u64,
    hut: Option<IVec3>,
) -> Option<(ItemId, u32)> {
    let seed = world.generator().seed();
    let t = tree_crop(fruit, |p| world.block_anywhere_or_generate(p), pos, tick, seed, hut)?;
    let item = t.tree.fruit;
    let got = t.crop.ground - inv.add(item, t.crop.ground);
    if got == 0 {
        return None;
    }
    if !fruit.pick(t.trunk.foot, tick, got) {
        inv.remove(item, got);
        return None;
    }
    Some((item, got))
}

/// Ordering key of a foot: x, then y, then z.
fn key(p: IVec3) -> (i32, i32, i32) {
    (p.x, p.y, p.z)
}

#[cfg(test)]
mod tests;
