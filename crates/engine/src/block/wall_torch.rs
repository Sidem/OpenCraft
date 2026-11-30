//! Wall-mounted torches (ids 285–288): four facings of `TORCH` attached to a solid vertical wall face, keeping
//! their wall direction in the block id with zero extra state or save-format changes (like `street.rs`).
//! All four emit `light::TORCH_LIGHT`, drop the single `TORCH` item, and are drawn as angled 3D sconce torches
//! (`fire_view/placed_torch.rs`, `render: Render::None`).
//! To add a block after this one: a set file of its own like this, joined in `defs.rs` and counted in `BLOCK_COUNT`.

use crate::math::IVec3;

use super::make::all;
use super::{sound, tex, BlockDef, BlockId, Render, TORCH};

pub const WALL_TORCH_FIRST: BlockId = 285;
/// Mounted on the North (`-Z`) wall, leaning South (`+Z`).
pub const WALL_TORCH_N: BlockId = 285;
/// Mounted on the East (`+X`) wall, leaning West (`-X`).
pub const WALL_TORCH_E: BlockId = 286;
/// Mounted on the South (`+Z`) wall, leaning North (`-Z`).
pub const WALL_TORCH_S: BlockId = 287;
/// Mounted on the West (`-X`) wall, leaning East (`+X`).
pub const WALL_TORCH_W: BlockId = 288;

pub const WALL_TORCH_COUNT: usize = 4;

/// Whether `b` is a wall-mounted torch on any of the four horizontal walls.
#[inline]
pub const fn is_wall_torch(b: BlockId) -> bool {
    b >= WALL_TORCH_FIRST && b < WALL_TORCH_FIRST + WALL_TORCH_COUNT as BlockId
}

/// Whether `b` is a placed floor or wall-mounted torch.
#[inline]
pub const fn is_torch(b: BlockId) -> bool {
    b == TORCH || is_wall_torch(b)
}

/// Wall index of `b` (`0` = North `-Z`, `1` = East `+X`, `2` = South `+Z`, `3` = West `-X`), if `b` is a wall torch.
#[inline]
pub const fn wall_torch_dir(b: BlockId) -> Option<u8> {
    if is_wall_torch(b) {
        Some((b - WALL_TORCH_FIRST) as u8)
    } else {
        None
    }
}

/// The wall torch matching outward face normal `normal = pos - against`, if `normal` is one of the 4 horizontal faces.
pub const fn wall_torch_for_normal(normal: IVec3) -> Option<BlockId> {
    match (normal.x, normal.y, normal.z) {
        (0, 0, 1) => Some(WALL_TORCH_N),
        (-1, 0, 0) => Some(WALL_TORCH_E),
        (0, 0, -1) => Some(WALL_TORCH_S),
        (1, 0, 0) => Some(WALL_TORCH_W),
        _ => None,
    }
}

const fn wall_def() -> BlockDef {
    BlockDef {
        name: "Torch",
        render: Render::None,
        solid: false,
        break_time: 0.05,
        faces: all(tex::TORCH),
        drop: TORCH,
        sound: sound::WOOD,
        placeable: false,
        light: crate::light::TORCH_LIGHT,
    }
}

pub(super) const WALL_TORCH_DEFS: [BlockDef; WALL_TORCH_COUNT] = [wall_def(); WALL_TORCH_COUNT];
