//! Ruins of the last factory (generator version 9, step R5a): rare sites of rusted machines, a broken belt run, girder
//! poles and a collapsed shaft down to spent rock, on a cracked concrete slab. Blocks are in `block/ruins.rs`.
//!
//! Where: the world is cut into 512×512 regions centred on the spawn, each with at most one ruin, a pure function of the
//! seed (`candidate`: a few hashed tries, the first on flat dry land wins; `WorldGen::ruin_at` caches the result). The
//! first ruin, the one in the spawn's region, lies 150 to 297 blocks from the spawn. A ruin is a list of blocks
//! (`build`), so a chunk stamps the ones that fall in it, like a tree, and generation stays order-independent. Trees
//! keep out of the slab (`WorldGen::ruin_covers`).
//! From version 10 about one ruin in five (never the first) has a vault east of the shaft's chamber: a sealed room behind a
//! two-block door that only the right dials open (`sim/vault.rs`).
//! To add a part to a ruin: lay its blocks in `build`; keep every block within `RADIUS` of the centre.

use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::{Biome, WorldGen, SEA_LEVEL};
use crate::block::{
    BlockId, AIR, CONCRETE, DIRT, FARMLAND, LOGBOOK, RUSTED_GIRDER, RUSTED_MACHINE, RUSTED_PLATING, SPENT_ROCK,
    VAULT_DOOR,
};
use crate::chunk::{index, CHUNK_SIZE};
use crate::farm::CropId;
use crate::math::{hash3, IVec3};

/// A region's side. Region (0, 0) is centred on the spawn.
pub(super) const REGION: i32 = 512;
/// Candidates keep this far from their region's edge, so ruins of neighbouring regions never touch.
const MARGIN: i32 = 64;
/// How far from its centre a ruin's blocks reach (the slab and the shaft's wall).
pub(super) const RADIUS: i32 = 7;
/// The slab is a disc of this radius squared.
const SLAB_R2: i32 = 36;
/// Tries per region before it gets no ruin.
const ATTEMPTS: u32 = 8;
/// The most the ground may rise or fall across a site (blocks).
const MAX_RELIEF: i32 = 3;
/// The logbook's offset from the centre (x, z).
const LOGBOOK_AT: (i32, i32) = (2, -2);
/// One ruin in this many (outside the first) has a vault.
const VAULT_ONE_IN: u32 = 5;
/// Side length (blocks) of a v16 wild volunteer crop plot beside a ruin.
const WILD_SPAN: i32 = 4;
/// Offset from ruin centre to the near edge of a wild volunteer crop plot (outside the slab).
const WILD_OFFSET: i32 = 8;
/// Horizontal reach from ruin centre when a v16 wild crop plot is present.
const WILD_REACH: i32 = WILD_OFFSET + WILD_SPAN;

/// A wild volunteer crop plot beside a ruin (generator version 16, `FARM-WILD`):
/// pure function of `(seed, ruin)` with zero saved state until the player harvests or sows a cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WildField {
    pub min: IVec3,
    pub width: u8,
    pub depth: u8,
    pub crop: CropId,
}

impl WildField {
    pub fn max_x(&self) -> i32 {
        self.min.x + i32::from(self.width) - 1
    }

    pub fn max_z(&self) -> i32 {
        self.min.z + i32::from(self.depth) - 1
    }

    pub fn contains(&self, p: IVec3) -> bool {
        p.y == self.min.y && p.x >= self.min.x && p.x <= self.max_x() && p.z >= self.min.z && p.z <= self.max_z()
    }
}

/// The ruin of each region asked about, `None` for a region with none (`WorldGen::ruins`).
pub(super) type Cache = RefCell<FxHashMap<(i32, i32), Option<Rc<Ruin>>>>;

pub(super) struct Ruin {
    pub x: i32,
    pub z: i32,
    /// Where the ruin's logbook stands (`logbook.rs` reads it).
    pub logbook: IVec3,
    /// The lower cell of the vault's door (version 10, a ruin in about one region in `VAULT_ONE_IN` outside the first).
    #[cfg(test)]
    pub vault: Option<IVec3>,
    /// Wild volunteer crop plot beside the ruin (version 16, `FARM-WILD`).
    pub wild: Option<WildField>,
    /// The lowest and highest block the ruin sets (`stamp` skips chunks outside).
    bottom: i32,
    top: i32,
    blocks: Vec<(IVec3, BlockId)>,
}

impl Ruin {
    /// Whether any of the ruin can fall in the column of chunks starting at (x0, z0).
    pub fn near_column(&self, x0: i32, z0: i32) -> bool {
        let reach = if self.wild.is_some() { WILD_REACH } else { RADIUS };
        (x0 - reach..x0 + CHUNK_SIZE + reach).contains(&self.x)
            && (z0 - reach..z0 + CHUNK_SIZE + reach).contains(&self.z)
    }

    /// Whether the highest block set is above `y` (a column's `max_y` must reach it).
    pub fn top(&self) -> i32 {
        self.top
    }

    /// Sets the ruin's blocks that lie in the chunk at `base`.
    pub fn stamp(&self, base: IVec3, b: &mut [BlockId]) {
        if base.y > self.top || base.y + CHUNK_SIZE <= self.bottom {
            return;
        }
        for &(p, id) in &self.blocks {
            let l = p - base;
            if (0..CHUNK_SIZE).contains(&l.x) && (0..CHUNK_SIZE).contains(&l.y) && (0..CHUNK_SIZE).contains(&l.z) {
                b[index(l.x as usize, l.y as usize, l.z as usize)] = id;
            }
        }
    }

    /// Whether (x, z) is under the slab, its surroundings, or its v16 wild volunteer plot.
    pub fn covers(&self, x: i32, z: i32) -> bool {
        let (dx, dz) = (x - self.x, z - self.z);
        if dx * dx + dz * dz <= (RADIUS + 1) * (RADIUS + 1) {
            return true;
        }
        self.wild.is_some_and(|w| x >= w.min.x - 1 && x <= w.max_x() + 1 && z >= w.min.z - 1 && z <= w.max_z() + 1)
    }
}

/// The region a world coordinate lies in.
pub(super) fn region_of(v: i32) -> i32 {
    (v + REGION / 2).div_euclid(REGION)
}

/// Try number `attempt` for the ruin of region (`rx`, `rz`): the spawn's region rings the spawn at 150 to 297 blocks,
/// every other region takes any spot at least `MARGIN` inside its edges.
fn candidate(seed: u32, rx: i32, rz: i32, attempt: u32) -> (i32, i32) {
    let h = hash3(seed ^ 0x2D1E, rx, attempt as i32, rz);
    if (rx, rz) == (0, 0) {
        let d = 150 + (h % 61) as i32;
        let t = ((h >> 8) % (2 * d as u32 + 1)) as i32 - d;
        return match h >> 30 {
            0 => (d, t),
            1 => (-d, t),
            2 => (t, d),
            _ => (t, -d),
        };
    }
    let g = hash3(seed ^ 0x2D1F, rx, attempt as i32, rz);
    let span = (REGION - 2 * MARGIN) as u32;
    (rx * REGION - REGION / 2 + MARGIN + (h % span) as i32, rz * REGION - REGION / 2 + MARGIN + (g % span) as i32)
}

impl WorldGen {
    /// The ruin of region (`rx`, `rz`), if it has one (cached).
    pub(super) fn ruin_at(&self, rx: i32, rz: i32) -> Option<Rc<Ruin>> {
        if let Some(r) = self.ruins.borrow().get(&(rx, rz)) {
            return r.clone();
        }
        let ruin = (0..ATTEMPTS).find_map(|a| self.try_site(rx, rz, a)).map(Rc::new);
        self.ruins.borrow_mut().insert((rx, rz), ruin.clone());
        ruin
    }

    /// The ruins whose blocks can fall in the column of chunks starting at (x0, z0) (none before version 9).
    pub(super) fn ruins_near(&self, x0: i32, z0: i32) -> Vec<Rc<Ruin>> {
        self.ruins_around(x0, z0).filter(|r| r.near_column(x0, z0)).collect()
    }

    /// The centre of a ruin within `within` blocks of (x, z), if one lies there (the telescope logs it: `telescope.rs`).
    pub(crate) fn ruin_near(&self, x: i32, z: i32, within: i32) -> Option<(i32, i32)> {
        let near = |r: &Rc<Ruin>| (r.x - x) * (r.x - x) + (r.z - z) * (r.z - z) <= within * within;
        self.ruins_around(x, z).find(near).map(|r| (r.x, r.z))
    }

    /// Whether a ruin's slab or its surroundings cover (x, z): no tree grows there.
    pub(super) fn ruin_covers(&self, x: i32, z: i32) -> bool {
        self.ruins_around(x, z).any(|r| r.covers(x, z))
    }

    /// The wild volunteer crop growing on `pos`, if `pos` lies inside a v16 ruin's wild field (none on `< v16` worlds).
    pub fn wild_crop_at(&self, pos: IVec3) -> Option<CropId> {
        if self.layers.cover < 16 {
            return None;
        }
        self.ruins_around(pos.x, pos.z).filter_map(|r| r.wild).find(|w| w.contains(pos)).map(|w| w.crop)
    }

    /// Wild volunteer crop plots near `(x, z)` (empty on `< v16` worlds).
    pub fn wild_fields_around(&self, x: i32, z: i32) -> Vec<WildField> {
        if self.layers.cover < 16 {
            return Vec::new();
        }
        self.ruins_around(x, z).filter_map(|r| r.wild).collect()
    }

    /// The ruins of the regions next to (x, z)'s: a ruin only ever reaches into the next region.
    pub(super) fn ruins_around(&self, x: i32, z: i32) -> impl Iterator<Item = Rc<Ruin>> + '_ {
        let (rx, rz) = (region_of(x), region_of(z));
        let near = self.layers.cover >= 9;
        (rz - 1..=rz + 1)
            .flat_map(move |j| (rx - 1..=rx + 1).map(move |i| (i, j)))
            .filter(move |_| near)
            .filter_map(|(i, j)| self.ruin_at(i, j))
    }

    /// A ruin for attempt `attempt` of the region if the land there is flat and dry.
    fn try_site(&self, rx: i32, rz: i32, attempt: u32) -> Option<Ruin> {
        let (x, z) = candidate(self.seed, rx, rz, attempt);
        let y = self.height_at(x, z);
        let (mut lo, mut hi) = (y, y);
        for dz in [-6, 0, 6] {
            for dx in [-6, 0, 6] {
                let (sx, sz) = (x + dx, z + dz);
                let h = self.height_at(sx, sz);
                if self.water_top(sx, sz, h) > h {
                    return None;
                }
                (lo, hi) = (lo.min(h), hi.max(h));
            }
        }
        if hi - lo > MAX_RELIEF || lo <= SEA_LEVEL + 1 {
            return None;
        }
        let biome = self.biome_at(x, z, y);
        let surface = Self::surface_v2(biome, y, self.slope_at(x, z)).0 .0;
        let vault = self.layers.cover >= 10
            && (rx, rz) != (0, 0)
            && hash3(self.seed ^ 0x2D30, rx, 1, rz).is_multiple_of(VAULT_ONE_IN);
        let wild = (self.layers.cover >= 16).then(|| self.try_wild_field(rx, rz, x, z, y, biome)).flatten();
        Some(build(self.seed, x, z, y, surface, vault, wild, |wx, wz| self.height_at(wx, wz)))
    }

    /// Places a dry 4×4 wild volunteer crop terrace beside a v16 ruin, matching local biome & guaranteeing starter
    /// cereal grain (`Wheat` or `Barley`) at the spawn region `(0, 0)`.
    fn try_wild_field(&self, rx: i32, rz: i32, x: i32, z: i32, y: i32, biome: Biome) -> Option<WildField> {
        const SIDES: [(i32, i32); 4] = [
            (WILD_OFFSET, -WILD_SPAN / 2),
            (-WILD_OFFSET - WILD_SPAN + 1, -WILD_SPAN / 2),
            (-WILD_SPAN / 2, WILD_OFFSET),
            (-WILD_SPAN / 2, -WILD_OFFSET - WILD_SPAN + 1),
        ];
        let h = hash3(self.seed ^ 0x2D40, rx, 0, rz);
        let start = (h % 4) as usize;
        let crop = wild_crop_for(rx, rz, biome, h >> 2);
        for k in 0..4 {
            let (ox, oz) = SIDES[(start + k) % 4];
            let (mx, mz) = (x + ox, z + oz);
            let mut ok = true;
            let (mut lo, mut hi) = (y, y);
            for dz in 0..WILD_SPAN {
                for dx in 0..WILD_SPAN {
                    let (wx, wz) = (mx + dx, mz + dz);
                    let gh = self.height_at(wx, wz);
                    if gh <= SEA_LEVEL + 1 || self.water_top(wx, wz, gh) > gh {
                        ok = false;
                        break;
                    }
                    lo = lo.min(gh);
                    hi = hi.max(gh);
                }
                if !ok {
                    break;
                }
            }
            if ok && hi - lo <= MAX_RELIEF + 4 {
                let wy = self.height_at(mx + WILD_SPAN / 2, mz + WILD_SPAN / 2).clamp(y - 2, y + 2);
                return Some(WildField {
                    min: IVec3::new(mx, wy, mz),
                    width: WILD_SPAN as u8,
                    depth: WILD_SPAN as u8,
                    crop,
                });
            }
        }
        None
    }
}

/// Picks the deterministic volunteer crop for a ruin's wild field.
fn wild_crop_for(rx: i32, rz: i32, biome: Biome, hash: u32) -> CropId {
    if (rx, rz) == (0, 0) {
        return if hash & 1 == 0 { CropId::Wheat } else { CropId::Barley };
    }
    let pool: &[CropId] = match biome {
        Biome::Highlands | Biome::Boreal | Biome::Redwoods => {
            &[CropId::Barley, CropId::Potatoes, CropId::Clover, CropId::CoverCrop]
        }
        Biome::Desert | Biome::BasaltFields | Biome::Savanna | Biome::BambooForest | Biome::Woodland => {
            &[CropId::Maize, CropId::Soybeans, CropId::Rice, CropId::Wheat]
        }
        Biome::Plains | Biome::Lowlands => &[
            CropId::Wheat,
            CropId::Barley,
            CropId::Maize,
            CropId::Rice,
            CropId::Soybeans,
            CropId::Potatoes,
            CropId::Clover,
            CropId::CoverCrop,
        ],
    };
    pool[(hash as usize) % pool.len()]
}

/// The ruin centred on (`x`, `z`) with its slab at `y`: `ground` is the terrain height, `surface` the block on top of
/// it (shows through the slab's cracks).
#[allow(clippy::too_many_arguments)]
fn build(
    seed: u32,
    x: i32,
    z: i32,
    y: i32,
    surface: BlockId,
    vault: bool,
    wild: Option<WildField>,
    ground: impl Fn(i32, i32) -> i32,
) -> Ruin {
    let mut out = Vec::new();
    let mut put = |dx: i32, wy: i32, dz: i32, id: BlockId| out.push((IVec3::new(x + dx, wy, z + dz), id));
    let roll = |salt: i32, i: i32| hash3(seed ^ 0x2D20, x + salt, i, z - salt);

    // The slab: the ground cut or filled to the centre's height, then concrete with cracks (more at the rim).
    for dz in -RADIUS..=RADIUS {
        for dx in -RADIUS..=RADIUS {
            let d2 = dx * dx + dz * dz;
            if d2 > SLAB_R2 {
                continue;
            }
            let h = ground(x + dx, z + dz);
            (y + 1..=h).for_each(|wy| put(dx, wy, dz, AIR));
            (h + 1..y).for_each(|wy| put(dx, wy, dz, DIRT));
            let cracked = roll(1, dx * 64 + dz) % 100 < if d2 > 25 { 55 } else { 30 };
            put(dx, y, dz, if cracked { surface } else { CONCRETE });
        }
    }

    // Eight places for what stood on the slab: three machines, two girder poles, the others empty.
    const SLOTS: [(i32, i32); 8] = [(-4, -3), (3, -4), (-3, 3), (4, 2), (0, -5), (-5, 0), (5, -1), (1, 4)];
    let first = (roll(2, 0) % 8) as usize;
    let slot = |k: usize| SLOTS[(first + k) % 8];
    for (n, k) in [0usize, 3, 5].into_iter().enumerate() {
        let (dx, dz) = slot(k);
        put(dx, y + 1, dz, RUSTED_MACHINE);
        match roll(3, n as i32) % 6 {
            0 | 1 => put(dx, y + 2, dz, RUSTED_MACHINE),
            2 | 3 => put(dx, y + 2, dz, RUSTED_PLATING),
            _ => {}
        }
    }
    for (n, k) in [1usize, 6].into_iter().enumerate() {
        let (dx, dz) = slot(k);
        let height = 2 + (roll(4, n as i32) % 4) as i32;
        (1..=height).for_each(|up| put(dx, y + up, dz, RUSTED_GIRDER));
    }

    // A belt run: plating laid from the first machine towards the centre, with gaps where it rotted away.
    let (sx, sz) = slot(0);
    let along_x = sx.abs() >= sz.abs();
    for step in 1..=4 {
        let (dx, dz) = if along_x { (sx - sx.signum() * step, sz) } else { (sx, sz - sz.signum() * step) };
        let in_shaft = (0..=1).contains(&dx) && (0..=1).contains(&dz);
        if !in_shaft && dx * dx + dz * dz <= SLAB_R2 && roll(5, step) % 100 < 65 {
            put(dx, y + 1, dz, RUSTED_PLATING);
        }
    }

    // The shaft: a 2x2 hole at the centre, rubble in it, ending in a chamber of spent rock with one more husk.
    let depth = 9 + (roll(6, 0) % 5) as i32;
    for dz in -1..=2 {
        for dx in -1..=2 {
            let inner = (0..=1).contains(&dx) && (0..=1).contains(&dz);
            for wy in y - depth - 1..=y - depth + 2 {
                if !inner || wy == y - depth - 1 {
                    put(dx, wy, dz, SPENT_ROCK);
                }
            }
            if inner {
                (y - depth..=y).for_each(|wy| put(dx, wy, dz, AIR));
            } else if roll(7, dx * 8 + dz) % 2 == 0 {
                put(dx, y + 1, dz, RUSTED_PLATING);
            }
        }
    }
    for wy in y - depth + 1..y {
        let k = roll(8, wy);
        if k % 3 == 0 {
            put(((k >> 4) & 1) as i32, wy, ((k >> 5) & 1) as i32, RUSTED_PLATING);
        }
    }
    let k = roll(9, 0);
    put(((k >> 4) & 1) as i32, y - depth, ((k >> 5) & 1) as i32, RUSTED_MACHINE);

    // A vault, if this ruin has one: a sealed 3x3 room east of the chamber behind a two-block door (version 10).
    let door_z = ((roll(10, 0) >> 6) & 1) as i32;
    if vault {
        let floor = y - depth;
        for dz in door_z - 2..=door_z + 2 {
            for dx in 2..=6 {
                (floor - 1..=floor + 2).for_each(|wy| put(dx, wy, dz, SPENT_ROCK));
            }
        }
        for dz in door_z - 1..=door_z + 1 {
            for dx in 3..=5 {
                (floor..=floor + 1).for_each(|wy| put(dx, wy, dz, AIR));
            }
        }
        (floor..=floor + 1).for_each(|wy| put(2, wy, door_z, VAULT_DOOR));
    }

    // The logbook on the slab, in the one corner no part uses.
    put(LOGBOOK_AT.0, y + 1, LOGBOOK_AT.1, LOGBOOK);
    let logbook = IVec3::new(x + LOGBOOK_AT.0, y + 1, z + LOGBOOK_AT.1);

    // Wild volunteer crop terrace beside the slab (version 16, FARM-WILD).
    if let Some(w) = wild {
        let wy = w.min.y;
        for dz in 0..i32::from(w.depth) {
            for dx in 0..i32::from(w.width) {
                let (wx, wz) = (w.min.x + dx, w.min.z + dz);
                let h = ground(wx, wz);
                for py in wy + 1..=h.max(wy + 3) {
                    out.push((IVec3::new(wx, py, wz), AIR));
                }
                for py in h + 1..wy {
                    out.push((IVec3::new(wx, py, wz), DIRT));
                }
                out.push((IVec3::new(wx, wy, wz), FARMLAND));
            }
        }
    }

    let bottom = out.iter().map(|(p, _)| p.y).min().unwrap_or(y);
    let top = out.iter().filter(|(_, id)| *id != AIR).map(|(p, _)| p.y).max().unwrap_or(y);
    #[cfg(test)]
    let vault = vault.then(|| IVec3::new(x + 2, y - depth, z + door_z));
    Ruin {
        x,
        z,
        logbook,
        #[cfg(test)]
        vault,
        wild,
        bottom,
        top,
        blocks: out,
    }
}

#[cfg(test)]
mod tests;
