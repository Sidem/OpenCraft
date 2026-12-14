//! Tree fruit as the player sees it (`FRUIT`, presentation only): the fruit hanging under a fruit tree's crown and
//! the windfall lying round its trunk, drawn as small item models near the camera, and the tree's target card. What a
//! tree holds comes from the core (`food/fruit.rs`); this only finds the trees and places the fruit.
//!
//! Cost contract: no work in a season no tree bears in. Otherwise the trees within [`SCAN_RADIUS`] of the camera are
//! found a row of columns a frame (a whole sweep takes under a second), and each found tree's fruit spots are worked
//! out once, when it is found. A frame draws at most [`MAX_PER_TREE`] fruit hanging and as many lying per tree.
//! To change how fruit looks: the spot rules in `spots` and the item models (`item_models/larder.rs`).

use crate::block::{self, BlockId, AIR};
use crate::daytime::{self, Season, DAY_TICKS, SEASON_TICKS};
use crate::entities::push_item_model;
use crate::food::card::SourceCard;
use crate::food::fruit::{fruit_tree, tree_crop, FruitTree, TreeCrop, FRUIT_TREES};
use crate::math::{hash3, IVec3, Vec3};
use crate::sim::Trunk;
use crate::world::World;
use crate::Game;

/// How far round the camera fruit trees are looked for, across and up or down (blocks).
pub const SCAN_RADIUS: i32 = 24;
const SCAN_HEIGHT: i32 = 14;
/// The most fruit a tree bears in a year, so the most spots it needs.
pub const MAX_PER_TREE: usize = 4;
/// How big fruit is drawn: blocks across a whole item model.
const FRUIT_UNIT: f64 = 0.55;

/// A fruit tree found near the camera and where its fruit goes.
struct SeenTree {
    foot: IVec3,
    tree: &'static FruitTree,
    hang: [Vec3; MAX_PER_TREE],
    lie: [Vec3; MAX_PER_TREE],
}

/// The fruit trees round the camera, found a row at a time.
#[derive(Default)]
pub(crate) struct FruitView {
    trees: Vec<SeenTree>,
    next: Vec<SeenTree>,
    /// The sweep under way: its middle and the row it is on.
    centre: IVec3,
    row: i32,
}

impl Game {
    /// The fruit tree the log at `pos` belongs to and what it holds, read from the loaded world.
    pub(crate) fn fruit_crop(&self, pos: IVec3) -> Option<TreeCrop> {
        let world = &self.sim.world;
        let seed = world.generator().seed();
        let hut = crate::opening::hut_tree(self.sim.opening);
        tree_crop(&self.sim.fruit, |p| world.block_anywhere(p).unwrap_or(AIR), pos, self.sim.tick, seed, hut)
    }

    /// Appends this frame's fruit to the box instances.
    pub(crate) fn write_fruit_instances(&mut self, eye: Vec3) {
        let tick = self.sim.tick;
        let early = daytime::year(tick) == 0 && self.sim.opening.is_some_and(|o| o.hut.is_some());
        if daytime::season(tick) != Season::Autumn && !(early && daytime::season(tick) != Season::Winter) {
            self.fruit_view.trees.clear();
            self.fruit_view.next.clear();
            return;
        }
        self.scan_row(eye);
        let seed = self.sim.world.generator().seed();
        let hut = crate::opening::hut_tree(self.sim.opening);
        for t in &self.fruit_view.trees {
            let crop = self.sim.fruit.crop(t.tree, t.foot, tick, seed, hut == Some(t.foot));
            let yaw = (hash3(seed, t.foot.x, t.foot.y, t.foot.z) % 628) as f32 / 100.0;
            let spots = t.hang.iter().take(crop.hanging as usize).chain(t.lie.iter().take(crop.ground as usize));
            for (k, &at) in spots.enumerate() {
                push_item_model(&mut self.instances, t.tree.fruit, at - eye, yaw + k as f32, FRUIT_UNIT);
            }
        }
    }

    /// Looks for fruit trees in one row of columns round the camera; a finished sweep replaces the trees drawn.
    fn scan_row(&mut self, eye: Vec3) {
        let v = &mut self.fruit_view;
        if v.row == 0 {
            v.centre = IVec3::new(eye.x.floor() as i32, eye.y.floor() as i32, eye.z.floor() as i32);
        }
        let x = v.centre.x - SCAN_RADIUS + v.row;
        let world = &self.sim.world;
        for z in v.centre.z - SCAN_RADIUS..=v.centre.z + SCAN_RADIUS {
            let mut below = AIR;
            for y in v.centre.y - SCAN_HEIGHT..=v.centre.y + SCAN_HEIGHT {
                let p = IVec3::new(x, y, z);
                let b = world.block_anywhere(p).unwrap_or(AIR);
                // A fruit tree's lowest log in this column: its trunk's foot may be another cell of its bottom layer.
                if b != below && fruit_tree(b).is_some() {
                    let get = |q| world.block_anywhere(q).unwrap_or(AIR);
                    if let Some(trunk) = crate::sim::trunk(get, p) {
                        if !v.next.iter().any(|t| t.foot == trunk.foot) && fruit_tree(get(trunk.foot)).is_some() {
                            v.next.push(spots(world, &trunk, get(trunk.foot)));
                        }
                    }
                }
                below = b;
            }
        }
        v.row += 1;
        if v.row > 2 * SCAN_RADIUS {
            v.row = 0;
            v.trees = std::mem::take(&mut v.next);
        }
    }
}

/// Where the fruit of the tree on `trunk` hangs (under the lowest leaves round the trunk) and lies (on the ground
/// round its foot).
fn spots(world: &World, trunk: &Trunk, log: BlockId) -> SeenTree {
    let tree = fruit_tree(log).unwrap_or(&FRUIT_TREES[0]);
    let get = |p: IVec3| world.block_anywhere(p).unwrap_or(AIR);
    let foot = trunk.foot;
    let (cx, cz) = (trunk.centre[0] as f64, trunk.centre[1] as f64);
    let turn = (hash3(0xF2_0175, foot.x, foot.y, foot.z) % 360) as f64 * std::f64::consts::PI / 180.0;
    let reach = trunk.radius as f64 + if log == block::PALM_LOG { 0.5 } else { 1.2 };
    // The trunk's top, for fruit with no leaves over it.
    let top = (1..40).find(|&h| get(foot + IVec3::new(0, h, 0)) != log).map_or(foot.y + 2, |h| foot.y + h);
    let mut hang = [Vec3::new(0.0, 0.0, 0.0); MAX_PER_TREE];
    let mut lie = hang;
    for k in 0..MAX_PER_TREE {
        let a = turn + k as f64 * 1.9;
        let r = reach + (k % 2) as f64 * 0.6;
        let (x, z) = (cx + a.cos() * r, cz + a.sin() * r);
        let col = |y: i32| IVec3::new(x.floor() as i32, y, z.floor() as i32);
        let leaf = (foot.y + 1..top + 4).find(|&y| block::is_leaves(get(col(y))));
        hang[k] = Vec3::new(x, leaf.unwrap_or(top) as f64 - 0.12, z);
        let a = a + 0.9;
        let r = trunk.radius as f64 + 0.7 + k as f64 * 0.35;
        let (x, z) = (cx + a.cos() * r, cz + a.sin() * r);
        let col = |y: i32| IVec3::new(x.floor() as i32, y, z.floor() as i32);
        let ground = (foot.y - 4..=foot.y + 1).rev().find(|&y| {
            let b = get(col(y));
            block::def(b).solid && !block::is_leaves(b)
        });
        lie[k] = Vec3::new(x, ground.map_or(foot.y, |y| y + 1) as f64 + 0.19 * FRUIT_UNIT, z);
    }
    SeenTree { foot, tree, hang, lie }
}

/// The target card of a fruit tree: what hangs on it and lies under it, or when it bears next.
pub(crate) fn card(t: &TreeCrop, tick: u64) -> SourceCard {
    let (c, per_year) = (t.crop, t.tree.per_year);
    let left = c.hanging + c.ground;
    let until = match daytime::season(tick) {
        Season::Spring => 2 * SEASON_TICKS,
        Season::Summer => SEASON_TICKS,
        Season::Autumn => 0,
        Season::Winter => 3 * SEASON_TICKS,
    }
    .saturating_sub(daytime::into_season(tick));
    let (state, tone) = if left > 0 {
        (format!("{} · Ripe", t.tree.name), "ok")
    } else if until > 0 {
        (format!("{} · Fruit in {} days", t.tree.name, until.div_ceil(DAY_TICKS)), "off")
    } else {
        (format!("{} · Bare", t.tree.name), "off")
    };
    SourceCard {
        state,
        tone,
        health: "Fruit",
        pct: Some(left * 100 / per_year.max(1)),
        yields: if left > 0 { vec![(t.tree.fruit, left)] } else { Vec::new() },
        detail: vec![
            format!("{} hanging", c.hanging),
            format!("{} on the ground", c.ground),
            format!("{per_year} a year"),
        ],
        action: (c.ground > 0).then_some("Gather"),
    }
}

#[cfg(test)]
mod tests;
