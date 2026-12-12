//! Multi-block machines (docs/TECH_TREE.md section 7): a processor's footprint, w × d × h cells turned
//! by the way its placer faced (`dir`), and the ports on its sides. The anchor cell (the machine's `pos`)
//! holds its block and the other cells hold `MACHINE_PART` (`action/multiblock.rs` places and clears
//! them). Every cell maps to the machine in `Factory.at`, so targeting, panels, breaking and power work
//! from any cell; belts link only through ports (`links.rs`).
//!
//! Geometry: from the anchor the footprint runs `w` cells to the placer's right, `d` cells away from the
//! placer (along `dir`) and `h` up; its front faces the placer. Sides are named as the placer sees
//! them. A port is every bottom-layer face on its side (or one cell's: `Which`), marked by a hatch
//! (`process/model.rs`; the boiler and turbine draw their own fittings).
//!
//! Invariants: a 1×1×1 footprint has no ports and takes and gives on every side like any machine;
//! `cells` lists the anchor first.
//!
//! To give a processor a footprint: its spec's `footprint` (size and ports).

use crate::block::{self, BlockId};
use crate::math::{IVec3, Vec3};

use super::links::Slot;
use super::{opposite, Factory, Machine, DIRS};

const UP: IVec3 = IVec3::new(0, 1, 0);

/// A side of a machine, as its placer sees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Front,
    Back,
    Left,
    Right,
}

/// What a port does: belts pointing into an inlet deliver; belts leading away from an outlet take the
/// main product, and from a side outlet the byproduct (`process/`). `Water` and `Steam` are for pipes
/// (`steam.rs`): a pipe piece touching one is joined to the machine there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    In,
    Out,
    Side,
    Water,
    Steam,
}

/// Which of the cells along a side a port is on, counted from the placer's left (front and back) or from the
/// front (left and right).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Which {
    All,
    Nth(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Port {
    pub side: Side,
    pub role: Role,
    pub cell: Which,
}

#[derive(Clone, Copy)]
pub struct Footprint {
    /// Cells across (to the placer's right), deep (away from the placer) and high.
    pub size: [i32; 3],
    pub ports: &'static [Port],
}

/// One cell, taking and giving on every side.
pub const SINGLE: Footprint = Footprint { size: [1, 1, 1], ports: &[] };

impl Side {
    /// The direction (a `DIRS` index) this side faces on a machine placed facing `dir`.
    pub fn facing(self, dir: u8) -> u8 {
        match self {
            Side::Front => opposite(dir),
            Side::Back => dir,
            Side::Left => (dir + 3) % 4,
            Side::Right => (dir + 1) % 4,
        }
    }
}

impl Footprint {
    pub fn is_single(&self) -> bool {
        self.size == [1, 1, 1]
    }

    /// Whether the machine declares explicit sided ports (including compact 1×1 ported machines like the Ore Washer).
    pub fn has_ports(&self) -> bool {
        !self.ports.is_empty()
    }

    /// Every cell of a machine anchored at `anchor` and placed facing `dir`, the anchor first.
    pub fn cells(&self, anchor: IVec3, dir: u8) -> Vec<IVec3> {
        let (right, back) = (DIRS[(dir as usize + 1) % 4], DIRS[dir as usize]);
        let [w, d, h] = self.size;
        let mut cells = Vec::with_capacity((w * d * h) as usize);
        for y in 0..h {
            for k in 0..d {
                for i in 0..w {
                    cells.push(anchor + right * i + back * k + UP * y);
                }
            }
        }
        cells
    }

    /// The footprint's centre relative to its anchor cell's centre.
    pub fn centre(&self, dir: u8) -> Vec3 {
        let (right, back) = (DIRS[(dir as usize + 1) % 4], DIRS[dir as usize]);
        let [w, d, h] = self.size.map(|s| (s - 1) as f64 * 0.5);
        right.as_vec3() * w + back.as_vec3() * d + Vec3::new(0.0, h, 0.0)
    }

    /// The faces (cell and the `DIRS` index it faces out of) where a machine anchored at `anchor`, facing
    /// `dir`, takes (`Role::In`) or gives (`Role::Out`, `Role::Side`) items: all four sides when portless, else its
    /// declared ports.
    pub fn faces(&self, anchor: IVec3, dir: u8, role: Role) -> Vec<(IVec3, u8)> {
        if !self.has_ports() {
            return (0..4).map(|s| (anchor, s)).collect();
        }
        let [w, d, _] = self.size;
        let (right, back) = (DIRS[(dir as usize + 1) % 4], DIRS[dir as usize]);
        let at = |i: i32, k: i32| anchor + right * i + back * k;
        let mut faces = Vec::new();
        for p in self.ports.iter().filter(|p| p.role == role) {
            let s = p.side.facing(dir);
            let along: Vec<IVec3> = match p.side {
                Side::Front => (0..w).map(|i| at(i, 0)).collect(),
                Side::Back => (0..w).map(|i| at(i, d - 1)).collect(),
                Side::Left => (0..d).map(|k| at(0, k)).collect(),
                Side::Right => (0..d).map(|k| at(w - 1, k)).collect(),
            };
            match p.cell {
                Which::All => faces.extend(along.into_iter().map(|c| (c, s))),
                Which::Nth(n) => faces.extend(along.get(n).map(|&c| (c, s))),
            }
        }
        faces
    }

    /// Whether a machine anchored at `anchor`, facing `dir`, takes items into `cell` from the cell `from`
    /// beside it (a portless single cell takes from anywhere).
    pub fn takes(&self, anchor: IVec3, dir: u8, cell: IVec3, from: IVec3) -> bool {
        !self.has_ports()
            || self.faces(anchor, dir, Role::In).iter().any(|&(c, s)| c == cell && c + DIRS[s as usize] == from)
    }
}

/// The footprint of the machine `block` places, if it takes more than one cell (a long-distance pole is one too).
pub fn of(block: BlockId) -> Option<&'static Footprint> {
    if block == block::LONG_POLE {
        return Some(&super::pole::LONG_FOOTPRINT);
    }
    super::process::spec(block).map(|s| &s.footprint).filter(|f| !f.is_single())
}

/// The footprint of a processor that declares explicit sided ports (multi-block or 1×1 ported, such as the Ore Washer).
pub fn ported(block: BlockId) -> Option<&'static Footprint> {
    super::process::spec(block).map(|s| &s.footprint).filter(|f| f.has_ports())
}

/// The facing `block`'s cells are laid out with when placed facing `dir`: a long-distance pole stores no facing,
/// so it stands the same way however it was placed.
pub fn layout_dir(block: BlockId, dir: u8) -> u8 {
    if block == block::LONG_POLE {
        0
    } else {
        dir % 4
    }
}

/// Which of `cells` are in the way of placing `placed` (non-replaceable blocks, or liquid for dry machines),
/// by the block `block_at` finds there (`None`: not loaded, so in the way).
pub fn blocked(placed: BlockId, cells: &[IVec3], mut block_at: impl FnMut(IVec3) -> Option<BlockId>) -> Vec<bool> {
    cells.iter().map(|&c| !block_at(c).is_some_and(|b| super::cell_free_for(placed, b))).collect()
}

impl Factory {
    /// The anchor, block and cells of the multi-block machine with a cell at `pos`.
    pub fn footprint_at(&self, pos: IVec3) -> Option<(IVec3, BlockId, Vec<IVec3>)> {
        match *self.at.get(&pos)? {
            Slot::Process(i) => {
                let p = &self.processors[i as usize];
                (!p.footprint().is_single()).then(|| (p.pos, p.spec.block, p.cells()))
            }
            Slot::Pole(i) => {
                let p = &self.poles[i as usize];
                p.is_long().then(|| (p.pos, block::LONG_POLE, p.cells()))
            }
            _ => None,
        }
    }

    /// Whether any machine, belt, pole or pipe has a cell at `pos`.
    pub fn occupied(&self, pos: IVec3) -> bool {
        self.at.contains_key(&pos)
    }

    /// The block of the multi-block machine with a cell at `pos` (what a `MACHINE_PART` belongs to).
    pub fn block_at(&self, pos: IVec3) -> Option<BlockId> {
        self.footprint_at(pos).map(|f| f.1)
    }
}

#[cfg(test)]
mod tests;
