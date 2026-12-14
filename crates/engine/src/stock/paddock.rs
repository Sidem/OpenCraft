//! Fenced paddock detection for pasture pens (`FARM-STOCK`): a bounded 2D flood fill from beside a `PASTURE_GATE`
//! over walkable ground, stopped by fences, walls and gates. Runs only when a pen is placed or a nearby block changes
//! (`Stock::block_changed`), never per tick.
//!
//! Invariants: a paddock fits a [`MAX_PEN_SPAN`]² box and its cells are bits `(z - min_z) * 32 + (x - min_x)`; it
//! never leaks to the box edge, a cliff or open water. Grass cells are open-sky turf (`Pen::cover` grows there).

use std::collections::VecDeque;

use crate::block::{self, BlockId, AIR, PASTURE_GATE, RAILING, WOOD_FENCE};
use crate::math::IVec3;
use crate::world::World;

use super::pen::{CellMask, MAX_PEN_SPAN};

/// An enclosed paddock found by [`flood_paddock`].
pub(super) struct Paddock {
    pub min_x: i32,
    pub min_z: i32,
    pub width: u8,
    pub depth: u8,
    /// Walkable cells, and the open-sky turf among them.
    pub mask: CellMask,
    pub grass: CellMask,
    pub total: u16,
    pub grass_count: u16,
}

/// True if `b` blocks animals at fence height (wood fence, railing, gate, door, or any solid wall).
#[inline]
pub fn is_fence_or_wall(b: BlockId) -> bool {
    matches!(b, WOOD_FENCE | RAILING | PASTURE_GATE) || block::is_door(b) || block::SOLID[b as usize]
}

/// True if a column `(x, y, z)` is walkable ground inside a pen (solid ground below, non-solid air/plant at `y`).
pub(super) fn is_walkable_cell(world: &mut World, x: i32, y: i32, z: i32) -> bool {
    let floor = world.block_anywhere_or_generate(IVec3::new(x, y - 1, z));
    if !block::SOLID[floor as usize] || block::LIQUID[floor as usize] {
        return false;
    }
    let at = world.block_anywhere_or_generate(IVec3::new(x, y, z));
    let above = world.block_anywhere_or_generate(IVec3::new(x, y + 1, z));
    !is_fence_or_wall(at) && !block::LIQUID[at as usize] && !block::SOLID[above as usize]
}

/// Bounded 2D BFS from `start` inside `±MAX_PEN_SPAN` of `gate`; returns `None` if it leaks to the box edge.
pub(super) fn flood_paddock(world: &mut World, gate: IVec3, start: (i32, i32)) -> Option<Paddock> {
    let bx0 = gate.x - MAX_PEN_SPAN + 1;
    let bx1 = gate.x + MAX_PEN_SPAN - 1;
    let bz0 = gate.z - MAX_PEN_SPAN + 1;
    let bz1 = gate.z + MAX_PEN_SPAN - 1;
    let gy = gate.y;

    let mut visited = rustc_hash::FxHashSet::default();
    let mut queue = VecDeque::new();
    visited.insert(start);
    queue.push_back(start);

    let (mut min_x, mut max_x) = (start.0, start.0);
    let (mut min_z, mut max_z) = (start.1, start.1);
    const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

    while let Some((x, z)) = queue.pop_front() {
        for (dx, dz) in DIRS {
            let (nx, nz) = (x + dx, z + dz);
            if nx < bx0 || nx > bx1 || nz < bz0 || nz > bz1 {
                return None; // Open to world — not enclosed!
            }
            if visited.contains(&(nx, nz)) || (nx, nz) == (gate.x, gate.z) {
                continue;
            }
            let b = world.block_anywhere_or_generate(IVec3::new(nx, gy, nz));
            if is_fence_or_wall(b) {
                continue; // Bounded by fence/wall/gate!
            }
            if !is_walkable_cell(world, nx, gy, nz) {
                return None; // Open cliff drop or un-fenced water edge does not count as enclosed!
            }
            min_x = min_x.min(nx);
            max_x = max_x.max(nx);
            min_z = min_z.min(nz);
            max_z = max_z.max(nz);
            if max_x - min_x + 1 > MAX_PEN_SPAN || max_z - min_z + 1 > MAX_PEN_SPAN {
                return None;
            }
            visited.insert((nx, nz));
            if visited.len() > (MAX_PEN_SPAN * MAX_PEN_SPAN) as usize {
                return None;
            }
            queue.push_back((nx, nz));
        }
    }

    if visited.len() < 4 {
        return None;
    }

    let mut mask = [0u64; 16];
    let mut grass = [0u64; 16];
    let mut grass_count = 0u16;
    for &(x, z) in &visited {
        let bit = ((z - min_z) as usize) * (MAX_PEN_SPAN as usize) + ((x - min_x) as usize);
        mask[bit >> 6] |= 1u64 << (bit & 63);
        let floor = world.block_anywhere_or_generate(IVec3::new(x, gy - 1, z));
        let above = world.block_anywhere_or_generate(IVec3::new(x, gy, z));
        if block::is_turf(floor) && above == AIR {
            grass[bit >> 6] |= 1u64 << (bit & 63);
            grass_count = grass_count.saturating_add(1);
        }
    }
    Some(Paddock {
        min_x,
        min_z,
        width: (max_x - min_x + 1) as u8,
        depth: (max_z - min_z + 1) as u8,
        mask,
        grass,
        total: visited.len() as u16,
        grass_count,
    })
}

/// Diagnoses the nearest likely fence gap around an unenclosed `gate` so the HUD can guide closing the paddock.
/// Looks for the closest open walkable cell adjacent to at least two fence/wall blocks (a literal gap in a fence line),
/// or else the nearest cliff/open boundary cell within a small bounded BFS.
pub(super) fn find_gap(world: &mut World, gate: IVec3) -> Option<IVec3> {
    const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    const MAX_DIST: i32 = 16;
    let gy = gate.y;
    let mut visited = rustc_hash::FxHashSet::default();
    let mut queue = VecDeque::new();
    for (dx, dz) in DIRS {
        let s = (gate.x + dx, gate.z + dz);
        if is_walkable_cell(world, s.0, gy, s.1) && visited.insert(s) {
            queue.push_back(s);
        }
    }
    let mut fallback: Option<IVec3> = None;
    while let Some((x, z)) = queue.pop_front() {
        let fences = DIRS
            .iter()
            .filter(|&&(dx, dz)| is_fence_or_wall(world.block_anywhere_or_generate(IVec3::new(x + dx, gy, z + dz))))
            .count();
        // A 1-wide gap between two fence posts/walls (and not the gate's immediate doorway unless framed).
        let at_gate = (x - gate.x).abs() + (z - gate.z).abs() == 1;
        if fences >= 2 && !at_gate {
            return Some(IVec3::new(x, gy, z));
        }
        for (dx, dz) in DIRS {
            let (nx, nz) = (x + dx, z + dz);
            if (nx - gate.x).abs().max((nz - gate.z).abs()) > MAX_DIST {
                fallback.get_or_insert(IVec3::new(x, gy, z));
                continue;
            }
            if visited.contains(&(nx, nz)) || (nx, nz) == (gate.x, gate.z) {
                continue;
            }
            let b = world.block_anywhere_or_generate(IVec3::new(nx, gy, nz));
            if is_fence_or_wall(b) {
                continue;
            }
            if !is_walkable_cell(world, nx, gy, nz) {
                fallback.get_or_insert(IVec3::new(x, gy, z));
                continue;
            }
            visited.insert((nx, nz));
            queue.push_back((nx, nz));
        }
    }
    fallback
}
