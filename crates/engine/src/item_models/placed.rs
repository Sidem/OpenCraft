//! Icons and loose models of machines drawn from their placed model: each machine in `PLACED` is put in a scratch
//! factory and what it draws there becomes its parts (`factory::shape_of`), so its icon is the machine as the player
//! sees it standing in the world and can never drift from it. A row picks the facing that turns the machine's face to
//! the icon's viewer (who looks from +x and +z, above) and the neighbours a joining piece is shown with (a pipe between
//! two pipes is a straight length), keeping only what stands in its own cell then. A model bigger than a
//! block is scaled down to fit the item cube; every model stands on the cube's floor, centred on its bounds.
//! Built once, on first use. Add a row to give another machine its placed look; a machine whose placed model does not
//! read at hotbar size gets a hand-built icon in `machines.rs` instead.

use std::cell::Cell;
use std::sync::OnceLock;

use super::icon_frame::outline_points;
use super::Part;
use crate::block::{self, BlockId};
use crate::factory::{shape_of, Factory, FACES, INSTANCE_FLOATS};
use crate::item::ItemId;
use crate::math::{IVec3, Vec3};
use crate::world::World;
use crate::worldgen::WorldGen;

/// A machine whose icon is its placed model: the block, the placing facing (a `DIRS` index), and the faces (`FACES`
/// bits) a piece of the same block stands on while it is drawn.
struct Placed {
    block: BlockId,
    facing: u8,
    joined: u8,
}

/// Faces of `FACES` along x (a straight run east to west).
const ALONG_X: u8 = 0b11;

const PLACED: &[Placed] = &[
    Placed { block: block::CRUSHER, facing: 0, joined: 0 },
    Placed { block: block::TOWN_DEPOT, facing: 0, joined: 0 },
    Placed { block: block::CHIP_FAB, facing: 0, joined: 0 },
    Placed { block: block::DATACENTER, facing: 0, joined: 0 },
    Placed { block: block::AI_LAB, facing: 0, joined: 0 },
    Placed { block: block::WEATHER_STATION, facing: 0, joined: 0 },
    Placed { block: block::ACCUMULATOR, facing: 0, joined: 0 },
    Placed { block: block::CRACKER, facing: 0, joined: 0 },
    Placed { block: block::RESEARCH_CENTER, facing: 0, joined: 0 },
    Placed { block: block::ASSEMBLER, facing: 0, joined: 0 },
    Placed { block: block::STORAGE, facing: 0, joined: 0 },
    Placed { block: block::SMELTER, facing: 2, joined: 0 },
    Placed { block: block::PIPE, facing: 1, joined: ALONG_X },
    Placed { block: block::SENSOR, facing: 0, joined: 0 },
    Placed { block: block::RAIL, facing: 0, joined: 0 },
    Placed { block: block::FIBRE_NODE, facing: 0, joined: 0 },
    Placed { block: block::ELEVATOR_ANCHOR, facing: 0, joined: 0 },
    Placed { block: block::MILL, facing: 0, joined: 0 },
    Placed { block: block::GRAIN_SILO, facing: 0, joined: 0 },
    Placed { block: block::DAIRY, facing: 0, joined: 0 },
    Placed { block: block::ABATTOIR, facing: 0, joined: 0 },
    Placed { block: block::FISH_HOUSE, facing: 0, joined: 0 },
    Placed { block: block::POWER_BREAKER, facing: 0, joined: 0 },
    Placed { block: block::FISHING_PLATFORM, facing: 0, joined: 0 },
    Placed { block: block::STOVE, facing: 0, joined: 0 },
];

thread_local! {
    /// Set while the models are built, so a machine drawing an item's model then (a product display) finds none
    /// instead of waiting on itself.
    static BUILDING: Cell<bool> = const { Cell::new(false) };
}

/// True while `PLACED` models are being built on first use (so `item_models::parts` avoids re-entering its cache).
pub(super) fn is_building() -> bool {
    BUILDING.get()
}

/// The parts of a machine in `PLACED`, else none.
pub(super) fn parts(item: ItemId) -> &'static [Part] {
    static BUILT: OnceLock<Vec<(ItemId, Vec<Part>)>> = OnceLock::new();
    let Some(block) = item.places() else { return &[] };
    if BUILDING.get() || !PLACED.iter().any(|p| p.block == block) {
        return &[];
    }
    let built = BUILT.get_or_init(|| {
        BUILDING.set(true);
        let world = &mut World::with_generator(WorldGen::new(0), 2);
        let all = PLACED.iter().map(|p| (ItemId::block(p.block), model(world, p))).collect();
        BUILDING.set(false);
        all
    });
    built.iter().find(|(i, _)| *i == ItemId::block(block)).map_or(&[], |(_, parts)| parts.as_slice())
}

/// One machine's parts: placed, drawn from its centre, fitted to the item cube.
fn model(world: &mut World, p: &Placed) -> Vec<Part> {
    let mut f = Factory::default();
    let pos = IVec3::new(0, 64, 0);
    let below = |q: IVec3| q - IVec3::new(0, 1, 0);
    f.place(world, p.block, pos, p.facing, below(pos), 0);
    let around: Vec<IVec3> = (0..6).filter(|&k| p.joined & 1 << k != 0).map(|k| pos + FACES[k]).collect();
    for &q in &around {
        f.place(world, p.block, q, p.facing, below(q), 0);
    }
    f.relink();
    let mut out = Vec::new();
    f.write_instances(&mut out, pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5), 0.0, 64.0);
    // With neighbours, only what stands in the piece's own cell (a joint's flange on its faces included).
    let own = |r: &&[f32]| around.is_empty() || r[..3].iter().all(|c| c.abs() <= 0.501);
    let mut parts: Vec<Part> = out
        .chunks_exact(INSTANCE_FLOATS)
        .filter(own)
        .map(|r| {
            let (form, center, yaw, size, tex) = shape_of(r);
            Part { center, size, yaw, tex, form }
        })
        .collect();
    fit(&mut parts);
    back_to_front(parts)
}

/// The parts in the order the icon paints them (it has no depth test): one that lies wholly behind, left of or under
/// another comes before it, seen from +x, +z and above; parts neither way keep the order the machine drew them in.
fn back_to_front(parts: Vec<Part>) -> Vec<Part> {
    const TOUCH: f32 = 1e-3;
    let boxes: Vec<[[f32; 2]; 3]> = parts
        .iter()
        .map(|p| {
            let mut b = [[f32::MAX, f32::MIN]; 3];
            for q in outline_points(p) {
                for k in 0..3 {
                    b[k] = [b[k][0].min(q[k]), b[k][1].max(q[k])];
                }
            }
            b
        })
        .collect();
    let behind = |a: usize, b: usize| (0..3).any(|k| boxes[a][k][1] <= boxes[b][k][0] + TOUCH);
    let before = |a: usize, b: usize| behind(a, b) && !behind(b, a);
    // How many of the parts not yet out each one waits for.
    let n = parts.len();
    let mut waits: Vec<usize> = (0..n).map(|i| (0..n).filter(|&j| before(j, i)).count()).collect();
    let mut left: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n);
    while !left.is_empty() {
        // The first that waits for none; in a ring of parts, simply the first.
        let i = left.remove(left.iter().position(|&i| waits[i] == 0).unwrap_or(0));
        left.iter().filter(|&&j| before(i, j)).for_each(|&j| waits[j] = waits[j].saturating_sub(1));
        out.push(parts[i]);
    }
    out
}

/// Scales a model bigger than a block to fit the cube and stands it on the cube's floor, centred across.
fn fit(parts: &mut [Part]) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in parts.iter() {
        for q in outline_points(p) {
            for k in 0..3 {
                lo[k] = lo[k].min(q[k]);
                hi[k] = hi[k].max(q[k]);
            }
        }
    }
    let span = (0..3).map(|k| hi[k] - lo[k]).fold(1.0f32, f32::max);
    let shift = [-(lo[0] + hi[0]) / 2.0, -0.5 * span - lo[1], -(lo[2] + hi[2]) / 2.0];
    for p in parts.iter_mut() {
        p.center = [0, 1, 2].map(|k| (p.center[k] + shift[k]) / span);
        p.size = p.size.map(|s| s / span);
    }
}
