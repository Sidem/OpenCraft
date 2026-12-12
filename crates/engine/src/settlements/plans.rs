//! What a town builds, as data (`settlements/`): architectural buildings per stage with pitched 45°
//! sloped roofs (gable, hip, clerestory monitor, crenellated watchtower), 1×2 flat doors, front porch
//! steps, windowsills, interior floors, climbable flat wall ladders on multi-storey buildings, wall
//! sconces, and brick chimneys.
//!
//! Only a plot's slot, stage, building and base height are saved (`Town::plots`), so changing a shape
//! upgrades buildings still to be built while keeping already-built blocks. To add a building: append
//! a `Shape` row within its stage in `BUILDINGS`.

use crate::block::{wall_torch_for_normal, BlockId, AIR, LADDER};
use crate::factory::DIRS;
use crate::math::IVec3;
use crate::shape::{self, Kind};

use super::palettes::Palette;
use super::roofs::{build_crenel, build_gable, build_hip, build_monitor};
use super::STAGES;

/// Blocks between plot centres; the biggest building is 9×9 (leaving 3-block streets between plots).
pub const PITCH: i32 = 12;
/// Rings of plots round the depot (8, 16 and 24 slots).
pub const RINGS: i32 = 3;
/// How far below its floor a building's foundation can reach (a plot's slope plus shallow water).
pub const FOUNDATION_DEPTH: i32 = 7;

/// What a cell of a building is (stable order for `TownDrone` save serialization).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// Floor perimeter under walls and corner stilts.
    Foundation,
    /// Below the floor, between the stilts: filled on land, left open over water.
    Fill,
    Wall,
    Corner,
    Window,
    Roof,
    Lamp,
    Chimney,
    /// Inside a building or doorway approach: cleared of leaves, logs and plants.
    Clear,
    /// Interior floor decking.
    Floor,
    /// 1×2 flat door half.
    Door,
    /// Flat wall-mounted interior ladder.
    Ladder,
    /// Slabs, stairs, sills, awnings, and cornice trim.
    Trim,
    /// Exterior wall-mounted entrance torch sconce.
    Torch,
}

/// Roof silhouette of a town building.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoofKind {
    /// 45° pitched A-frame gable roof with overhanging eaves, gable walls, and ridge cap.
    Gable,
    /// 45° pitched 4-sided hip roof with auto-connecting hip corners and ridge/peak cap.
    Hip,
    /// Sloped eaves skirt with a raised glazed clerestory monitor roof (storehouses, workshops, halls).
    Monitor,
    /// Walkable rooftop lookout deck with corbelled eaves, crenellated slab parapet, and beacon lamp.
    Crenel,
}

/// One building archetype: total plot footprint (`w × d`, including 1-block eaves when `>= 7`),
/// number of storeys, roof style, and architectural flags.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shape {
    pub w: i32,
    pub d: i32,
    pub storeys: i32,
    pub roof: RoofKind,
    pub chimney: bool,
    pub heavy_door: bool,
    pub camp_roof: bool,
}

/// One resolved cell in a building plan: local position (floor at `y = 0`), block id, shape byte, role.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PlanCell {
    pub pos: IVec3,
    pub block: BlockId,
    pub shape: u8,
    pub role: Role,
}

const fn shape(
    w: i32,
    d: i32,
    storeys: i32,
    roof: RoofKind,
    chimney: bool,
    heavy_door: bool,
    camp_roof: bool,
) -> Shape {
    Shape { w, d, storeys, roof, chimney, heavy_door, camp_roof }
}

/// The buildings each stage adds (index: the stage just built minus 1).
pub const BUILDINGS: [&[Shape]; STAGES] = [
    // Stage 1 — Camp: two rustic gable cottages and a clerestory storehouse.
    &[
        shape(7, 7, 1, RoofKind::Gable, false, false, true),
        shape(7, 7, 1, RoofKind::Gable, false, false, true),
        shape(9, 7, 1, RoofKind::Monitor, false, false, true),
    ],
    // Stage 2 — Hamlet: two tiled gable houses with chimneys and a heavy workshop.
    &[
        shape(7, 9, 1, RoofKind::Gable, true, false, false),
        shape(9, 7, 1, RoofKind::Gable, true, false, false),
        shape(9, 9, 1, RoofKind::Monitor, true, true, false),
    ],
    // Stage 3 — Village: a hip-roofed hall, two 2-storey townhouses (with ladders), and a climbable watchtower.
    &[
        shape(9, 9, 1, RoofKind::Hip, true, false, false),
        shape(7, 9, 2, RoofKind::Gable, false, false, false),
        shape(9, 7, 2, RoofKind::Gable, false, false, false),
        shape(5, 5, 3, RoofKind::Crenel, false, true, false),
    ],
    // Stage 4 — Town: two 2-storey grand houses, a 2-storey guild hall, and a 3-storey bell tower.
    &[
        shape(9, 9, 2, RoofKind::Hip, true, false, false),
        shape(9, 9, 2, RoofKind::Gable, false, false, false),
        shape(9, 9, 2, RoofKind::Monitor, true, true, false),
        shape(7, 7, 3, RoofKind::Hip, false, true, false),
    ],
    // Stage 5 — City: two 4-storey towers, a 3-storey great hall, and a 3-storey manor house.
    &[
        shape(7, 7, 4, RoofKind::Hip, false, true, false),
        shape(7, 7, 4, RoofKind::Crenel, false, true, false),
        shape(9, 9, 3, RoofKind::Hip, true, true, false),
        shape(9, 9, 3, RoofKind::Gable, true, false, false),
    ],
];

/// Eaves margin inset on each side (`1` for buildings `>= 7×7`, `0` for compact `5×5` watchtowers).
pub(super) const fn inset(s: &Shape) -> i32 {
    if s.w >= 7 && s.d >= 7 {
        1
    } else {
        0
    }
}

/// Height of the roof peak above floor level (`y = 0`), exclusive of chimney crown.
const fn roof_peak(s: &Shape) -> i32 {
    let ceiling = s.storeys * 4 - 1;
    let minor = if s.w < s.d { s.w } else { s.d };
    match s.roof {
        RoofKind::Gable | RoofKind::Hip => ceiling + minor / 2,
        RoofKind::Monitor => ceiling + 2,
        RoofKind::Crenel => ceiling + 1,
    }
}

/// Topmost chimney block `y` above floor level.
const fn chimney_top(s: &Shape) -> i32 {
    roof_peak(s) + 1
}

/// Cells above a building's floor (walls, roof and chimney cap).
pub fn height(s: &Shape) -> i32 {
    chimney_top(s) + 1
}

/// Where a building with a chimney puffs smoke, from its lowest corner at floor level.
pub fn chimney_mouth(s: &Shape) -> IVec3 {
    let m = inset(s);
    IVec3::new(s.w - 1 - m - 1, chimney_top(s) + 1, m + 1)
}

/// The plot slots round the depot, nearest first: offsets in plots (multiply by [`PITCH`]).
pub fn slots() -> Vec<(i32, i32)> {
    let mut out: Vec<(i32, i32)> = (-RINGS..=RINGS)
        .flat_map(|i| (-RINGS..=RINGS).map(move |j| (i, j)))
        .filter(|&(i, j)| (i, j) != (0, 0))
        .collect();
    crate::math::sort_small_by_key(&mut out, |&(i, j)| (i * i + j * j) * 100 + (i + RINGS) * 10 + (j + RINGS));
    out
}

/// A slot's centre, from the depot's anchor.
pub fn slot_offset(slot: u8) -> IVec3 {
    let (i, j) = slots()[slot as usize];
    IVec3::new(i * PITCH, 0, j * PITCH)
}

/// The door's lower cell on side `door` (as in [`cells`]) and its outward `DIRS` index.
pub fn doorway(s: &Shape, door: u8) -> (IVec3, u8) {
    let (m, w, d) = (inset(s), s.w, s.d);
    let (x, z, dir) = [(m, d / 2, 3), (w - 1 - m, d / 2, 1), (w / 2, m, 0), (w / 2, d - 1 - m, 2)][door as usize];
    (IVec3::new(x, 0, z), dir)
}

/// Builds a building's cells from its lowest corner at floor level (`y = 0`), bottom-first with
/// structural blocks before doors, ladders, and wall torches. `door` is the side facing the depot:
/// `0 = -x`, `1 = +x`, `2 = -z`, `3 = +z`.
pub fn cells(s: &Shape, p: &Palette, door: u8) -> Vec<PlanCell> {
    let (w, d, top) = (s.w, s.d, height(s));
    let low = -FOUNDATION_DEPTH;
    let at = |x: i32, y: i32, z: i32| (((y - low) * d + z) * w + x) as usize;
    let mut grid: Vec<Option<(BlockId, u8, Role)>> = vec![None; (w * d * (top - low)) as usize];
    let mut put = |x: i32, y: i32, z: i32, block: BlockId, shape: u8, role: Role| {
        if (0..w).contains(&x) && (low..top).contains(&y) && (0..d).contains(&z) {
            grid[at(x, y, z)] = Some((block, shape, role));
        }
    };

    let m = inset(s);
    let (wx0, wx1, wz0, wz1) = (m, w - 1 - m, m, d - 1 - m);
    let on_wall = |x: i32, z: i32| {
        (wx0..=wx1).contains(&x) && (wz0..=wz1).contains(&z) && (x == wx0 || x == wx1 || z == wz0 || z == wz1)
    };
    let inside_wall = |x: i32, z: i32| x > wx0 && x < wx1 && z > wz0 && z < wz1;
    let wall_corner = |x: i32, z: i32| (x == wx0 || x == wx1) && (z == wz0 || z == wz1);

    // Door cell on the wall facing the depot, its outward `DIRS` index, and the step cell outside it.
    let (IVec3 { x: door_x, z: door_z, .. }, out_dir) = doorway(s, door);
    let torch_off = [(0, 1), (0, -1), (1, 0), (-1, 0)][door as usize];
    let in_dir = (out_dir + 2) & 3;
    let step_x = door_x + DIRS[out_dir as usize].x;
    let step_z = door_z + DIRS[out_dir as usize].z;
    let has_ladder = s.storeys >= 2;
    let (lad_x, lad_z) = (wx0 + 1, wz1 - 1);
    let lad_wall = (wx0, wz1 - 1);

    // 1. Foundation, stilts over water, interior ground floor, and front porch step column.
    for z in wz0..=wz1 {
        for x in wx0..=wx1 {
            for y in low..-1 {
                if wall_corner(x, z) {
                    put(x, y, z, p.stilt, shape::FULL, Role::Foundation);
                } else {
                    put(x, y, z, p.foundation, shape::FULL, Role::Fill);
                }
            }
            if on_wall(x, z) {
                put(x, -1, z, p.foundation, shape::FULL, Role::Foundation);
            } else {
                put(x, -1, z, p.floor, shape::FULL, Role::Floor);
            }
        }
    }
    if m == 1 {
        for y in low..-1 {
            put(step_x, y, step_z, p.foundation, shape::FULL, Role::Fill);
        }
        let step_shape = shape::encode(Kind::Stair { dir: in_dir, inverted: false });
        put(step_x, -1, step_z, p.step, step_shape, Role::Trim);
        put(step_x, 0, step_z, AIR, shape::FULL, Role::Clear);
        put(step_x, 1, step_z, AIR, shape::FULL, Role::Clear);
        let hood = shape::encode(Kind::Stair { dir: in_dir, inverted: true });
        put(step_x, 2, step_z, p.trim, hood, Role::Trim);
        // Corner plinth buttresses on taller 7×7 towers (3+ storeys).
        if s.storeys >= 3 && s.w == 7 && s.d == 7 {
            for (cx, cz, dir) in [
                (0, 1, 1),
                (0, d - 2, 1),
                (w - 1, 1, 3),
                (w - 1, d - 2, 3),
                (1, 0, 2),
                (w - 2, 0, 2),
                (1, d - 1, 0),
                (w - 2, d - 1, 0),
            ] {
                if (cx, cz) != (step_x, step_z) {
                    put(cx, -1, cz, p.foundation, shape::FULL, Role::Foundation);
                    put(cx, 0, cz, p.foundation, shape::encode(Kind::Stair { dir, inverted: false }), Role::Trim);
                }
            }
        }
    }

    // 2. Storeys: ground & upper walls, corners, windows + sills, 1×2 door, floors, and ceiling lamps.
    let ceiling = s.storeys * 4 - 1;
    let door_block = if s.heavy_door { p.heavy_door } else { p.door };
    for st in 0..s.storeys {
        let y0 = st * 4;
        let wall_block = if st == 0 { p.ground_wall } else { p.upper_wall };
        for z in wz0..=wz1 {
            for x in wx0..=wx1 {
                for y in y0..y0 + 3 {
                    if inside_wall(x, z) {
                        put(x, y, z, AIR, shape::FULL, Role::Clear);
                    } else if wall_corner(x, z) {
                        put(x, y, z, p.corner, shape::FULL, Role::Corner);
                    } else if st == 0 && x == door_x && z == door_z && y < y0 + 2 {
                        let ds = if y == y0 { shape::door_lower(out_dir) } else { shape::door_upper(out_dir) };
                        put(x, y, z, door_block, ds, Role::Door);
                    } else if y == y0 + 1
                        && is_window(x, z, wx0, wx1, wz0, wz1, st, door_x, door_z, has_ladder, lad_wall)
                    {
                        put(x, y, z, p.window, shape::FULL, Role::Window);
                    } else {
                        put(x, y, z, wall_block, shape::FULL, Role::Wall);
                    }
                }
                let lid_block = if on_wall(x, z) { p.trim } else { p.floor };
                let lid_role = if on_wall(x, z) { Role::Trim } else { Role::Floor };
                put(x, y0 + 3, z, lid_block, shape::FULL, lid_role);
            }
        }
        put(w / 2, y0 + 3, d / 2, p.lamp, shape::FULL, Role::Lamp);
    }

    // Entrance wall-mounted torch sconce beside the front door.
    if m == 1 {
        let (tx, tz) = (step_x + torch_off.0, step_z + torch_off.1);
        if let Some(wt) = wall_torch_for_normal(DIRS[out_dir as usize]) {
            put(tx, 1, tz, wt, shape::FULL, Role::Torch);
        }
    }

    // 3. Roof (pitched 45° slopes, gable walls, clerestory monitor, or crenellated lookout).
    let roof_block = if s.camp_roof { p.camp_roof } else { p.roof };
    let gable_wall = if s.storeys >= 2 { p.upper_wall } else { p.ground_wall };
    match s.roof {
        RoofKind::Gable => build_gable(s, ceiling, roof_block, gable_wall, p.trim, &mut put),
        RoofKind::Hip => build_hip(s, ceiling, roof_block, &mut put),
        RoofKind::Monitor => build_monitor(s, ceiling, roof_block, p.window, p.trim, &mut put),
        RoofKind::Crenel => build_crenel(s, ceiling, p.foundation, p.trim, p.lamp, &mut put),
    }

    // 4. Multi-storey interior flat wall ladder climbing the back-west wall through floor openings.
    if has_ladder {
        let lad_top = if s.roof == RoofKind::Crenel { ceiling } else { (s.storeys - 1) * 4 + 1 };
        for y in 0..=lad_top {
            put(lad_x, y, lad_z, LADDER, shape::ladder_shape(3), Role::Ladder);
        }
    }

    // 5. Chimney flue rising cleanly through the roof to its brick crown.
    if s.chimney || p.chimneys {
        let (cx, cz, ctop) = (wx1 - 1, wz0 + 1, chimney_top(s));
        for y in 0..ctop {
            put(cx, y, cz, p.chimney, shape::FULL, Role::Chimney);
        }
        put(cx, ctop, cz, p.chimney, shape::SLAB_B2, Role::Chimney);
    }

    // Collect bottom-first, placing solid structure before clearings and wall-attached fixtures.
    let mut out = Vec::new();
    for y in low..top {
        for pass in 0..3u8 {
            for z in 0..d {
                for x in 0..w {
                    if let Some((block, shape, role)) = grid[at(x, y, z)] {
                        if order_pass(role) == pass {
                            out.push(PlanCell { pos: IVec3::new(x, y, z), block, shape, role });
                        }
                    }
                }
            }
        }
    }
    out
}

fn order_pass(r: Role) -> u8 {
    match r {
        Role::Clear => 1,
        Role::Door | Role::Ladder | Role::Torch => 2,
        _ => 0,
    }
}

/// Whether `(x, z)` on a wall should hold a window (never adjacent to the ground-floor door or behind the ladder).
#[allow(clippy::too_many_arguments)]
fn is_window(
    x: i32,
    z: i32,
    wx0: i32,
    wx1: i32,
    wz0: i32,
    wz1: i32,
    st: i32,
    door_x: i32,
    door_z: i32,
    has_ladder: bool,
    lad_wall: (i32, i32),
) -> bool {
    if has_ladder && (x, z) == lad_wall {
        return false;
    }
    if st == 0 && (x - door_x).abs() + (z - door_z).abs() <= 1 {
        return false;
    }
    let span_x = wx1 - wx0;
    let span_z = wz1 - wz0;
    let on_x_wall = x == wx0 || x == wx1;
    let (pos, span) = if on_x_wall { (z - wz0, span_z) } else { (x - wx0, span_x) };
    if span <= 4 {
        pos == span / 2
    } else {
        pos % 2 == 0 && pos > 0 && pos < span
    }
}
