//! The path of a dragged belt line (part of `belt_line.rs`): [`plan`] lays the columns from the start towards
//! the pointer and follows the ground; where something is in the way it asks `pass.rs` for an underpass pair, and
//! a cliff more than a block high is climbed on lifts or gone down on drops (`belt_shape.rs` turns a column fed
//! over its top into drops by itself).
//! [`plan_upgrade`] is the same path over existing belts, for upgrade kits. Both read blocks or tiers through a
//! closure, never the core, so they are plain functions of their arguments (tests: `tests.rs`).

use crate::block::{self, BlockId, SOLID};
use crate::factory::{self, Shape};
use crate::math::IVec3;

use super::{pass, LineCell, Piece, MAX_LINE};

/// The columns (x, z) of a path from `start` towards the column of `end`, each with the way it runs:
/// along the longer axis first, turning once (the turning cell runs the new way); one column runs `facing`.
fn columns(start: IVec3, end: IVec3, facing: u8) -> Vec<((i32, i32), u8)> {
    let (dx, dz) = (end.x - start.x, end.z - start.z);
    let legs = if dx.abs() >= dz.abs() { [(dx, 0), (0, dz)] } else { [(0, dz), (dx, 0)] };
    let mut cols = vec![((start.x, start.z), facing)];
    for (lx, lz) in legs {
        let dir = match (lx.signum(), lz.signum()) {
            (0, 0) => continue,
            (0, -1) => 0,
            (1, 0) => 1,
            (0, 1) => 2,
            _ => 3,
        };
        cols.last_mut().expect("starts with one").1 = dir;
        let mut c = cols.last().expect("starts with one").0;
        for _ in 0..lx.abs().max(lz.abs()) {
            c = (c.0 + lx.signum(), c.1 + lz.signum());
            cols.push((c, dir));
        }
    }
    cols.truncate(MAX_LINE);
    cols
}

/// The tallest lift column a dragged line builds, in lifts.
pub const MAX_LIFT: i32 = 16;

/// Context from the existing factory when planning a belt line (`belt_line.rs`): the horizontal wall face clicked to
/// start the drag (if any), any flat-out belt heading at a cell, and any existing lift's `(dir, shape)` at a cell.
pub(super) struct Context<'a> {
    pub start_wall: Option<u8>,
    pub belt_dir: &'a dyn Fn(IVec3) -> Option<u8>,
    pub lift_at: &'a dyn Fn(IVec3) -> Option<(u8, Shape)>,
}

/// The cells of a line from `start` towards the column of `end`, reading blocks through `block`
/// (`None`: not loaded), and where it was stopped by something too wide to go under (`pass.rs`: an
/// obstacle in the way becomes an underpass entry and exit). A line of one cell runs `facing`. Empty
/// when `start` isn't free. With `lifts` in hand the line climbs a cliff more than a block high on a lift column
/// (when it can't go under it), and goes down one on a column of drops when `end` lies below it (otherwise it
/// stays level over the gap); it never plans more lifts than `lifts`.
#[cfg(test)]
pub fn plan(
    block: impl Fn(IVec3) -> Option<BlockId>,
    start: IVec3,
    end: IVec3,
    facing: u8,
    lifts: usize,
) -> (Vec<LineCell>, Option<IVec3>) {
    let ctx = Context { start_wall: None, belt_dir: &|_| None, lift_at: &|_| None };
    plan_with(block, &ctx, start, end, facing, lifts)
}

/// Like [`plan`], using factory context (clicked wall face and adjacent belts/lifts) to align vertical lift columns.
pub(super) fn plan_with(
    block: impl Fn(IVec3) -> Option<BlockId>,
    ctx: &Context<'_>,
    start: IVec3,
    end: IVec3,
    facing: u8,
    mut lifts: usize,
) -> (Vec<LineCell>, Option<IVec3>) {
    let free = |p: IVec3| block(p).is_some_and(block::replaceable);
    let solid = |p: IVec3| block(p).is_some_and(|b| SOLID[b as usize] && factory::machine(b).is_none());
    if let Some(wall_lifts) = wall_lift_column(&block, ctx, &free, start, end, facing, lifts) {
        return (wall_lifts, None);
    }
    // The level the belt takes in column (x, z) coming from level `y`; none if something is in the way.
    let level = |(x, z): (i32, i32), y: i32| {
        let at = |y: i32| IVec3::new(x, y, z);
        if free(at(y)) && solid(at(y - 1)) {
            Some(y)
        } else if solid(at(y)) && free(at(y + 1)) {
            Some(y + 1) // a step up: the belt before it becomes an up ramp
        } else if free(at(y)) && free(at(y - 1)) && solid(at(y - 2)) {
            Some(y - 1) // a step down: this belt becomes a down ramp
        } else if free(at(y)) {
            Some(y) // over a gap, level
        } else {
            None
        }
    };
    let cols = columns(start, end, facing);
    let mut cells: Vec<LineCell> = Vec::with_capacity(cols.len());
    let (mut y, mut blocked, mut i, mut after_exit) = (start.y, None, 0, false);
    while i < cols.len() {
        let (col, dir) = cols[i];
        let fed_start = i == 0 && (ctx.belt_dir)(start - factory::DIRS[dir as usize]) == Some(dir);
        let straight = (i > 0 && cols[i - 1].1 == dir) || fed_start;
        if i == 0 && !free(IVec3::new(col.0, y, col.1)) {
            break;
        }
        if let Some(k) = drop_depth(&free, &solid, col, y, end.y).filter(|&k| straight && !after_exit && k <= lifts) {
            // Down a cliff towards a lower end: a column of drops in this column, from just below the line to the
            // ground (or the end's level); the line goes on from its bottom.
            for j in 1..=k {
                cells.push(lift_cell(IVec3::new(col.0, y - j as i32, col.1), dir, Shape::Drop));
            }
            (y, lifts, i) = (y - k as i32, lifts - k, i + 1);
            continue;
        } else if i == 0 {
            // `start` is already checked free above.
        } else if let Some(next) = level(col, y) {
            if after_exit && next != y {
                break; // an underpass exit hands items on level
            }
            y = next;
        } else if let Some(k) = pass::bridge(&cols, i, y, &cells, &free) {
            pass::dive(&mut cells, &cols, i, k, y);
            (i, after_exit) = (i + k + 1, true);
            continue;
        } else if let Some(h) = climb_height(&free, &solid, &cells, col, y).filter(|&h| h <= lifts) {
            // Up a cliff: the belt before it becomes the foot of a lift column, whose top hands on onto the cliff.
            let foot = cells.last_mut().expect("climb_height needs a belt before the cliff");
            (foot.piece, foot.shape) = (Piece::Lift, Shape::Lift);
            let foot = *foot;
            for j in 1..h {
                cells.push(LineCell { pos: foot.pos + IVec3::new(0, j as i32, 0), ..foot });
            }
            (y, lifts) = (y + h as i32, lifts - h);
        } else {
            blocked = Some(IVec3::new(col.0, y, col.1));
            break;
        }
        after_exit = false;
        cells.push(LineCell::belt(IVec3::new(col.0, y, col.1), dir, Shape::Flat));
        i += 1;
    }
    bridge_holes(&mut cells, &free);
    if blocked.is_none() {
        climb_end_wall(&block, &free, &mut cells, end, lifts);
    }
    slopes(&mut cells);
    (cells, blocked)
}

/// The widest dip in the ground, in columns, a line stays level over instead of following it down and back up.
pub const MAX_HOLE: usize = 4;

/// Levels out every short dip: where the line steps down and comes back up to its level within `MAX_HOLE` columns,
/// the belts in between stay at that level over the hole (playtest 2026-11-29), as long as the cells there are free and
/// nothing but plain belts is in the dip. A line that ends in a hole still goes down into it.
fn bridge_holes(cells: &mut [LineCell], free: &impl Fn(IVec3) -> bool) {
    let plain = |c: &LineCell| c.piece == Piece::Belt;
    let mut i = 0;
    while i + 1 < cells.len() {
        let y = cells[i].pos.y;
        if !(plain(&cells[i]) && plain(&cells[i + 1]) && cells[i + 1].pos.y < y) {
            i += 1;
            continue;
        }
        let back = (i + 2..cells.len().min(i + 2 + MAX_HOLE)).find(|&j| cells[j].pos.y >= y);
        let dip = back.map_or(0..0, |j| i + 1..j);
        let level = |c: &LineCell| IVec3::new(c.pos.x, y, c.pos.z);
        if !dip.is_empty() && cells[dip.clone()].iter().all(|c| plain(c) && free(level(c))) {
            for c in &mut cells[dip.clone()] {
                c.pos.y = y;
            }
            i = dip.end;
        } else {
            i += 1;
        }
    }
}

/// A lift (`Shape::Lift`) or drop (`Shape::Drop`) of a planned line.
fn lift_cell(pos: IVec3, dir: u8, shape: Shape) -> LineCell {
    LineCell { piece: Piece::Lift, ..LineCell::belt(pos, dir, shape) }
}

/// Dragging vertically up or down a wall face or shaft: builds a column of lifts (up, facing into the wall) or drops
/// (down, facing away from it) in `start`'s column. Aligns with any existing feeder belt or lift column when present,
/// else mounts against the clicked wall (`ctx.start_wall`) or `facing`. Returns `None` when the drag is not vertical
/// along a wall (including dragging horizontally from solid ground into a hole, where `start - UP` is solid).
fn wall_lift_column(
    block: &impl Fn(IVec3) -> Option<BlockId>,
    ctx: &Context<'_>,
    free: &impl Fn(IVec3) -> bool,
    start: IVec3,
    end: IVec3,
    facing: u8,
    lifts: usize,
) -> Option<Vec<LineCell>> {
    let dy = end.y - start.y;
    let horiz = (end.x - start.x).abs() + (end.z - start.z).abs();
    let step = dy.signum();
    let next = start + IVec3::new(0, step, 0);
    if dy == 0 || horiz > 1 || dy.abs() <= horiz || !free(start) || !free(next) {
        return None;
    }
    let wall = |p: IVec3| {
        block(p)
            .is_some_and(|b| SOLID[b as usize] && !factory::machine(b).is_some_and(|m| m.kind == factory::Kind::Belt))
    };
    let delta = end - start;
    // Moving 1 cell horizontally into an end wall and climbing it belongs to `plan` + `climb_end_wall`.
    if horiz == 1 && dy > 0 && wall(end + IVec3::new(delta.x, 0, delta.z)) {
        return None;
    }
    let order =
        |first: Option<u8>| first.into_iter().chain([facing, (facing + 2) % 4, (facing + 1) % 4, (facing + 3) % 4]);
    let drift_ok = |d: u8| delta.x * factory::DIRS[d as usize].x + delta.z * factory::DIRS[d as usize].z == 0;
    let find_belt = |first: Option<u8>, y_off: i32| {
        order(first).find(|&d| {
            drift_ok(d) && (ctx.belt_dir)(start - factory::DIRS[d as usize] + IVec3::new(0, y_off, 0)) == Some(d)
        })
    };
    let full_h = (dy.abs() + 1).min(MAX_LIFT) as usize;
    let (fed_dir, col_start, height) = if dy < 0 {
        let pref = ctx.start_wall.map(|w| (w + 2) % 4);
        let above = (ctx.lift_at)(start + IVec3::new(0, 1, 0)).filter(|&(d, s)| s == Shape::Drop && drift_ok(d));
        if let Some(d) = find_belt(pref, 1).or(above.map(|a| a.0)) {
            (Some(d), start, full_h)
        } else if let Some(d) = find_belt(pref, 0) {
            // Clicked ahead of a belt at a hole's lip: keep `start` empty so the belt feeds over `start - UP`.
            (Some(d), next, dy.abs().min(MAX_LIFT) as usize)
        } else {
            (None, start, full_h)
        }
    } else {
        let below = (ctx.lift_at)(start - IVec3::new(0, 1, 0)).filter(|&(d, s)| s == Shape::Lift && drift_ok(d));
        (find_belt(ctx.start_wall, 0).or(below.map(|b| b.0)), start, full_h)
    };
    let (dir, shape) = match fed_dir {
        Some(d) => (d, if dy > 0 { Shape::Lift } else { Shape::Drop }),
        None => {
            let wall_dir = order(ctx.start_wall).find(|&d| {
                let v = factory::DIRS[d as usize];
                drift_ok(d)
                    && if horiz == 0 {
                        wall(start + v) || wall(IVec3::new(start.x, end.y, start.z) + v)
                    } else {
                        wall(start + v) && wall(end + v)
                    }
            })?;
            if dy > 0 {
                (wall_dir, Shape::Lift)
            } else {
                ((wall_dir + 2) % 4, Shape::Drop)
            }
        }
    };
    let mut cells = Vec::with_capacity(height);
    for k in 0..height {
        let pos = col_start + IVec3::new(0, k as i32 * step, 0);
        if !free(pos) {
            break;
        }
        let mut cell = lift_cell(pos, dir, shape);
        cell.short = k >= lifts;
        cells.push(cell);
    }
    (!cells.is_empty()).then_some(cells)
}

/// When a horizontal line reaches a wall at `end`'s column and `end.y` lies higher up that wall face, turns the
/// final belt into the foot of a lift column climbing up to `end.y` (capped at `MAX_LIFT`; lifts past `lifts` are
/// marked `short`).
fn climb_end_wall(
    block: &impl Fn(IVec3) -> Option<BlockId>,
    free: &impl Fn(IVec3) -> bool,
    cells: &mut Vec<LineCell>,
    end: IVec3,
    lifts: usize,
) {
    let Some(&foot) = cells.last().filter(|c| c.piece == Piece::Belt) else { return };
    if foot.pos.x != end.x || foot.pos.z != end.z || end.y <= foot.pos.y {
        return;
    }
    let behind = cells.len().checked_sub(2).map(|i| cells[i]);
    if behind.is_some_and(|b| b.pos.y > foot.pos.y || b.dir != foot.dir) {
        return;
    }
    let wall = |p: IVec3| {
        block(p)
            .is_some_and(|b| SOLID[b as usize] && !factory::machine(b).is_some_and(|m| m.kind == factory::Kind::Belt))
    };
    let ahead = factory::DIRS[foot.dir as usize];
    if !wall(foot.pos + ahead) && !wall(end + ahead) {
        return;
    }
    let height = (end.y - foot.pos.y + 1).min(MAX_LIFT) as usize;
    let last = cells.last_mut().expect("checked above");
    (last.piece, last.shape, last.short) = (Piece::Lift, Shape::Lift, lifts == 0);
    for j in 1..height {
        let pos = foot.pos + IVec3::new(0, j as i32, 0);
        if !free(pos) {
            break;
        }
        let mut cell = lift_cell(pos, foot.dir, Shape::Lift);
        cell.short = j >= lifts;
        cells.push(cell);
    }
}

/// How many drops take a line at level `y` down into column `col`: from the cell below the line down to the ground,
/// or to `end_y` if that comes first (at least two deep, so a one-block step stays a ramp). Aiming just one block
/// below the lip into a deeper hole (`end_y == y - 1`) still drops to the hole's floor.
fn drop_depth(
    free: &impl Fn(IVec3) -> bool,
    solid: &impl Fn(IVec3) -> bool,
    (x, z): (i32, i32),
    y: i32,
    end_y: i32,
) -> Option<usize> {
    let at = |y: i32| IVec3::new(x, y, z);
    if end_y >= y || !free(at(y)) {
        return None;
    }
    let k = (1..=MAX_LIFT)
        .take_while(|&j| free(at(y - j)))
        .find(|&j| j >= 2 && (y - j == end_y || solid(at(y - j - 1))))?;
    Some(k as usize)
}

/// How many lifts take a line at level `y` up the cliff in column `col`: a column standing on the last cell, as tall
/// as the cliff is above it (the top hands on onto the ground there). None when the last cell can't be a lift's
/// foot (not a plain belt, or fed from above), when the column has no room, or the cliff is taller than `MAX_LIFT`.
fn climb_height(
    free: &impl Fn(IVec3) -> bool,
    solid: &impl Fn(IVec3) -> bool,
    cells: &[LineCell],
    (x, z): (i32, i32),
    y: i32,
) -> Option<usize> {
    let foot = cells.last().filter(|c| c.piece == Piece::Belt && c.pos.y == y)?;
    let behind = cells.len().checked_sub(2).map(|i| cells[i]);
    if behind.is_some_and(|b| b.pos.y > y || b.dir != foot.dir) {
        return None; // fed from above or from the side (a corner): a lift takes items only from straight behind
    }
    let at = |y: i32| IVec3::new(x, y, z);
    let h = (2..=MAX_LIFT).find(|&h| solid(at(y + h - 1)) && free(at(y + h)))?;
    (1..h).all(|j| free(foot.pos + IVec3::new(0, j, 0))).then_some(h as usize)
}

/// Marks the belts the factory will turn into ramps (it derives them from the heights), for the preview.
pub(super) fn slopes(cells: &mut [LineCell]) {
    for i in 0..cells.len() {
        let y = cells[i].pos.y;
        if cells[i].piece != Piece::Belt {
            continue;
        }
        if cells.get(i + 1).is_some_and(|n| n.pos.y == y + 1) {
            cells[i].shape = Shape::Up;
        } else if i > 0 && cells[i - 1].pos.y == y + 1 {
            cells[i].shape = Shape::Down;
        }
    }
}

/// The belts to upgrade from the belt at `start` towards the column of `end`: the path follows belts
/// (`tier_at`: the tier of the belt at a cell) one block up or down at a time and stops where none is;
/// the cells are those at tier `from`.
pub fn plan_upgrade(tier_at: impl Fn(IVec3) -> Option<u8>, start: IVec3, end: IVec3, from: u8) -> Vec<LineCell> {
    let mut cells = Vec::new();
    let mut y = start.y;
    for ((x, z), dir) in columns(start, end, 0) {
        let Some(pos) = [y, y + 1, y - 1].map(|y| IVec3::new(x, y, z)).into_iter().find(|&p| tier_at(p).is_some())
        else {
            break;
        };
        y = pos.y;
        if tier_at(pos) == Some(from) {
            cells.push(LineCell::belt(pos, dir, Shape::Flat));
        }
    }
    cells
}
