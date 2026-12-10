//! The Telescoping Bucket-Wheel Site Grader (`SITE_GRADER`): a 3×3×2 heavy earthmoving machine that flattens a
//! customizable rectangular site in front of it (`width × depth`, shifted laterally by `offset`, flush with the ground
//! it sits on at `grade_y = pos.y - 1`).
//!
//! - **Customizable site area (`width`, `depth`, `offset`):** choose from presets or dial in any exact width
//!   (`MIN_WIDTH..=MAX_WIDTH`), depth (`MIN_DEPTH..=MAX_DEPTH`) and left/right shift (`-MAX_OFFSET..=MAX_OFFSET`) in
//!   the machine panel. Perimeter beacons, guide rails and boom reach adapt live.
//! - **100% block conservation:** every excavated natural earth block (dirt, grass→dirt, sand, stone, granite,
//!   sandstone, basalt) is tracked with its exact `BlockId` in a compact cut-and-fill hopper (`FILL_CAP = 64`) for
//!   filling hollows; anything past the hopper cap exits immediately out the rear belt, and once no hollows remain on
//!   the site the hopper flushes completely onto the rear output belt (and returns all held blocks if broken).
//! - **Spare ore deposits (`spare_ores`):** toggleable in the machine's panel. When enabled, ore deposits (and clay /
//!   kaolin beds) above and at/below grade are skipped and preserved intact for miners; when disabled, they are mined
//!   straight to the rear output belt.
//! - **Layered flooring (`floors`):** keep ground natural (`FloorStack::NATURAL`), or stack up to `MAX_FLOOR_LAYERS`
//!   ordered strata (total depth `1..=MAX_FLOOR_DEPTH` downward from `grade_y`), e.g. 1 layer of Concrete on top or 5
//!   layers of Dirt capped with 1 layer of Stone, drawn from the left intake port or matching earth in the hopper.

use crate::block::{self, BlockId, AIR, DIRT, SITE_GRADER};
use crate::inventory::Stack;
use crate::item::{stack_size, ItemId};
use crate::math::IVec3;
use crate::sim::SimEvent;
use crate::world::World;

use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::super::power::NOT_WIRED;
use super::super::DIRS;
use super::{Energy, Extra, Pick, ProcessSpec, ProcessTier, Processor, Status};

mod floors;
mod state;
mod view;
mod work;

#[cfg(test)]
mod tests;

pub use floors::{FloorStack, FLOOR_CHOICES, MAX_FLOOR_DEPTH, MAX_FLOOR_LAYERS};
pub(super) use view::draw_grader;

use view::PARTS;

/// kW drawn while the bucket wheel is actively cutting, filling or paving.
pub const GRADER_KW: u32 = 45;
/// Default site dimensions (19 wide × 18 deep, centred on the 3×3 turntable).
pub const DEFAULT_WIDTH: u8 = 19;
pub const DEFAULT_DEPTH: u8 = 18;
/// Customizable site area bounds.
pub const MIN_WIDTH: u8 = 5;
pub const MAX_WIDTH: u8 = 41;
pub const MIN_DEPTH: u8 = 5;
pub const MAX_DEPTH: u8 = 36;
pub const MAX_OFFSET: i8 = 20;
/// How far above `grade_y` the boom reaches to cut ridges/trees, and how deep below `grade_y` it fills hollows.
pub const MAX_CUT_HEIGHT: i32 = 18;
pub const MAX_FILL_DEPTH: i32 = 10;
/// Working buffer capacity of the internal cut-and-fill hopper (1 stack; excess flows straight to the rear belt, and
/// any remainder flushes out once all hollows are filled).
pub const FILL_CAP: u16 = 64;
/// Seconds per block cut/fill/pave at full power, and seconds to fell a whole tree.
pub(super) const WORK_SECONDS: f64 = 0.20;
pub(super) const FELL_SECONDS: f64 = 0.55;
/// Ticks to wait after a clean pass before checking the site again (5 s at 20 TPS).
pub(super) const REST_TICKS: u16 = 100;

const GRADER_PORTS: &[Port] = &[
    Port { side: Side::Left, role: Role::In, cell: Which::Nth(1) },
    Port { side: Side::Front, role: Role::Out, cell: Which::Nth(1) },
];

pub const GRADER_SPEC: ProcessSpec = ProcessSpec {
    block: SITE_GRADER,
    categories: &[],
    pick: Pick::Grade,
    // Keep 8 output slots for compatibility with earlier demo saves; belts drain 1 item/tick.
    buffers: [4, 0, 8],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: GRADER_KW }],
    footprint: Footprint { size: [3, 3, 2], ports: GRADER_PORTS },
    verb: "Grading",
    products: "spoil",
    waiting: "Site graded and level",
    map_colour: 0xd9a426,
    compute: 0,
    parts: &PARTS,
};

/// Active operation of the bucket wheel (`Grader::active`). Saved as `u8`.
pub(super) const ACT_IDLE: u8 = 0;
pub(super) const ACT_CUT: u8 = 1;
pub(super) const ACT_FILL: u8 = 2;
pub(super) const ACT_PAVE: u8 = 3;
pub(super) const ACT_FELL: u8 = 4;

/// Full settings and live earthworks telemetry returned to the panel API.
pub struct GraderInfo {
    pub spare_ores: bool,
    pub floors: FloorStack,
    pub hopper: u16,
    pub cut_count: u32,
    pub fill_count: u32,
    pub paved_count: u32,
    pub trees_felled: u32,
    pub width: u8,
    pub depth: u8,
    pub offset: i8,
    pub dir: u8,
    pub anchor: IVec3,
    pub active: u8,
    pub cur: IVec3,
}

pub struct Grader {
    /// Current serpentine column index `0..(width * depth)`.
    pub col: u16,
    /// World cell currently targeted by the bucket wheel.
    pub cur: IVec3,
    /// Previous world cell targeted (for smooth boom slew & telescoping interpolation).
    pub prev: IVec3,
    /// Current action (`ACT_IDLE`, `ACT_CUT`, `ACT_FILL`, `ACT_PAVE`, `ACT_FELL`).
    pub active: u8,
    /// Customizable site width across (`MIN_WIDTH..=MAX_WIDTH`).
    pub width: u8,
    /// Customizable site depth ahead (`MIN_DEPTH..=MAX_DEPTH`).
    pub depth: u8,
    /// Customizable lateral shift left/right (`-MAX_OFFSET..=MAX_OFFSET`).
    pub offset: i8,
    /// Whether ore deposits (and clay/kaolin beds) are spared instead of excavated.
    pub spare_ores: bool,
    /// Ordered top-to-bottom floor strata starting at `grade_y` (empty = Natural ground).
    pub floors: FloorStack,
    /// Exact typed natural earth blocks temporarily held for cut-and-fill (sum <= `FILL_CAP`).
    pub hopper: Vec<(BlockId, u16)>,
    /// Live counters for the readout & panel.
    pub cut_count: u32,
    pub fill_count: u32,
    pub paved_count: u32,
    pub trees_felled: u32,
    /// Ticks remaining before re-scanning after a completed pass.
    pub rest: u16,
    /// Whether any work was performed during the current sweep pass.
    pub pass_worked: bool,
    /// Derived: whether the latest pass left cells waiting for a configured floor material.
    pub needs_floor: bool,
    /// Derived: first floor block that was missing during the latest pass (`AIR` if none).
    pub missing_floor: BlockId,
}

impl Default for Grader {
    fn default() -> Grader {
        Grader {
            col: 0,
            cur: IVec3::ZERO,
            prev: IVec3::ZERO,
            active: ACT_IDLE,
            width: DEFAULT_WIDTH,
            depth: DEFAULT_DEPTH,
            offset: 0,
            spare_ores: true,
            floors: FloorStack::NATURAL,
            hopper: Vec::new(),
            cut_count: 0,
            fill_count: 0,
            paved_count: 0,
            trees_felled: 0,
            rest: 0,
            pass_worked: false,
            needs_floor: false,
            missing_floor: AIR,
        }
    }
}

impl Grader {
    pub fn columns(&self) -> u16 {
        u16::from(self.width).saturating_mul(u16::from(self.depth)).max(1)
    }

    /// Lateral bounds `(left_col, right_col)` inclusive, relative to the footprint's centre column (`pos + right`).
    pub fn across_bounds(&self) -> (i32, i32) {
        let w = i32::from(self.width);
        let left = -(w / 2) + i32::from(self.offset);
        (left, left + w - 1)
    }

    /// Total blocks currently held in the internal cut-and-fill hopper.
    pub fn hopper_total(&self) -> u16 {
        self.hopper.iter().map(|&(_, n)| n).sum()
    }

    /// Adds one exact natural earth block to the typed cut-and-fill hopper.
    pub fn hopper_push(&mut self, block: BlockId) {
        if let Some((_, n)) = self.hopper.iter_mut().find(|(b, _)| *b == block) {
            *n = n.saturating_add(1);
        } else {
            self.hopper.push((block, 1));
        }
    }

    /// Removes one block from the typed cut-and-fill hopper (preferring `prefer` if present, else the top entry).
    pub fn hopper_pop(&mut self, prefer: Option<BlockId>) -> Option<BlockId> {
        let idx = prefer
            .and_then(|want| self.hopper.iter().position(|&(b, n)| b == want && n > 0))
            .or_else(|| self.hopper.iter().rposition(|&(_, n)| n > 0))?;
        let (b, n) = &mut self.hopper[idx];
        let block = *b;
        *n -= 1;
        if *n == 0 {
            self.hopper.remove(idx);
        }
        Some(block)
    }

    /// The block texture shown on top of the 3D hopper gauge.
    pub fn hopper_top_block(&self) -> BlockId {
        self.hopper.last().map_or(DIRT, |&(b, _)| b)
    }

    /// Updates user-configurable options and restarts the sweep immediately if anything changed.
    pub fn configure(&mut self, spare_ores: bool, floors: FloorStack, width: u8, depth: u8, offset: i8) {
        if !floors.is_valid() {
            return;
        }
        let floors = floors.normalized();
        let width = width.clamp(MIN_WIDTH, MAX_WIDTH);
        let depth = depth.clamp(MIN_DEPTH, MAX_DEPTH);
        let offset = offset.clamp(-MAX_OFFSET, MAX_OFFSET);
        if self.spare_ores != spare_ores
            || self.floors != floors
            || self.width != width
            || self.depth != depth
            || self.offset != offset
        {
            self.spare_ores = spare_ores;
            self.floors = floors;
            self.width = width;
            self.depth = depth;
            self.offset = offset;
            self.reset_scan();
        }
    }

    /// Updates only the floor strata (used when applying a blueprint `Setup::GraderFloors`).
    pub fn configure_floors(&mut self, floors: FloorStack) {
        if !floors.is_valid() {
            return;
        }
        let floors = floors.normalized();
        if self.floors != floors {
            self.floors = floors;
            self.reset_scan();
        }
    }

    /// World `(x, z)` column for serpentine index `col`, anchored on a machine at `pos` facing `dir`.
    pub fn column_pos(&self, pos: IVec3, dir: u8, col: u16) -> IVec3 {
        let right = DIRS[(dir as usize + 1) % 4];
        let fwd = DIRS[dir as usize % 4];
        let w = i32::from(self.width).max(1);
        let c = i32::from(col % self.columns());
        let row = c / w;
        let idx = c % w;
        let (left, right_edge) = self.across_bounds();
        let across = if row % 2 == 0 { left + idx } else { right_edge - idx };
        // Footprint centre column is `pos + right * 1`; site starts right past the 3-deep base (`ahead = 3`).
        let centre_col = pos + right;
        centre_col + fwd * (3 + row) + right * across
    }
}

impl Processor {
    /// One tick of a Site Grader at `share` of full power (nothing for other processors).
    pub(crate) fn grade(
        &mut self,
        world: &mut World,
        share: u32,
        changed: &mut Vec<(IVec3, BlockId)>,
        events: &mut Vec<SimEvent>,
    ) {
        let work_share = share * self.stats().speed / 1000 * self.boost / 1000;
        let Processor { pos, dir, extra, input, out, progress, made, used, status, .. } = self;
        let Extra::Grader(grader) = extra else { return };
        let mut ctx = work::Site {
            pos: *pos,
            dir: *dir,
            world,
            input,
            out,
            progress,
            made,
            used,
            changed,
            events,
            share: work_share,
        };
        *status = grader.tick(&mut ctx);
    }

    /// Whether the grader draws power this tick.
    pub(super) fn grader_wants_power(&self) -> bool {
        let Extra::Grader(g) = &self.extra else { return false };
        (g.rest == 0 || g.hopper_total() > 0) && self.status != Status::OutputFull
    }

    /// How many of `item` this Site Grader will accept at its left paving intake port.
    /// Splits the 4 input slots evenly across distinct floor materials so one belt cannot starve another.
    pub(super) fn grader_room(&self, item: ItemId) -> u32 {
        let Extra::Grader(g) = &self.extra else { return 0 };
        let Some(b) = item.places() else { return 0 };
        if !g.floors.uses(b) {
            return 0;
        }
        let distinct = usize::from(g.floors.distinct_blocks()).max(1);
        let slots_each = (self.input.slots.len() / distinct).max(1) as u32;
        let cap = stack_size(item).saturating_mul(slots_each).saturating_sub(self.input.count(item));
        self.input.space_for(item).min(cap)
    }

    /// Every earth block still sitting in the cut-and-fill hopper (returned on dismantle — zero loss!).
    pub(super) fn grader_contents(&self) -> Vec<Stack> {
        let Extra::Grader(g) = &self.extra else { return Vec::new() };
        g.hopper
            .iter()
            .filter_map(|&(b, n)| {
                let item = ItemId::block(b);
                (n > 0 && item.is_valid()).then_some(Stack { item, count: u32::from(n) })
            })
            .collect()
    }

    /// Live settings & counters for the Site Grader panel (`None` for other processors).
    pub fn grader_info(&self) -> Option<GraderInfo> {
        let Extra::Grader(g) = &self.extra else { return None };
        Some(GraderInfo {
            spare_ores: g.spare_ores,
            floors: g.floors,
            hopper: g.hopper_total(),
            cut_count: g.cut_count,
            fill_count: g.fill_count,
            paved_count: g.paved_count,
            trees_felled: g.trees_felled,
            width: g.width,
            depth: g.depth,
            offset: g.offset,
            dir: self.dir,
            anchor: self.pos,
            active: g.active,
            cur: g.cur,
        })
    }

    /// Applies panel settings (`spare_ores`, `floors`, `width`, `depth`, `offset`) to a Site Grader.
    pub fn set_grader(&mut self, spare_ores: bool, floors: FloorStack, width: u8, depth: u8, offset: i8) {
        if let Extra::Grader(g) = &mut self.extra {
            g.configure(spare_ores, floors, width, depth, offset);
            self.progress = 0;
        }
    }

    /// Applies only a layered floor profile (for blueprint `Setup::GraderFloors`).
    pub fn set_grader_floors(&mut self, floors: FloorStack) {
        if let Extra::Grader(g) = &mut self.extra {
            g.configure_floors(floors);
            self.progress = 0;
        }
    }

    /// Readout status line for a Site Grader (`None` for other processors).
    pub(super) fn grader_text(&self) -> Option<String> {
        let Extra::Grader(g) = &self.extra else { return None };
        let floor_summary = g.floors.summary();
        let active_pave = {
            let d = (self.pos.y - 1 - g.cur.y).clamp(0, i32::from(u8::MAX)) as u8;
            let b = g.floors.block_at_depth(d);
            let b = if b == AIR { g.floors.top_block() } else { b };
            if b == AIR {
                "Natural"
            } else {
                block::def(b).name
            }
        };
        let wait_name =
            if g.missing_floor != AIR { block::def(g.missing_floor).name.to_string() } else { floor_summary.clone() };
        let doing = match (self.status, g.active) {
            (Status::NoPower, _) => NOT_WIRED.to_string(),
            (Status::OutputFull, _) => "Output full: attach a belt to the rear port".to_string(),
            (_, ACT_CUT) => "Cutting hillside".to_string(),
            (_, ACT_FILL) => "Filling hollow from hopper".to_string(),
            (_, ACT_PAVE) => format!("Paving {active_pave}"),
            (_, ACT_FELL) => "Clearing timber".to_string(),
            _ if g.hopper_total() > 0 && g.rest > 0 => "Flushing earthworks hopper to output".to_string(),
            _ if g.needs_floor && !g.floors.is_natural() => format!("Waiting for {wait_name} (left port)"),
            _ if g.rest > 0 => format!("Site level ({}×{})", g.width, g.depth),
            _ => "Scanning site".to_string(),
        };
        let ore_mode = if g.spare_ores { "sparing ores" } else { "mining ores" };
        let shift = if g.offset == 0 { String::new() } else { format!(" ({:+})", g.offset) };
        let mut stats = format!(
            "{}×{}{shift} · floor: {floor_summary} · {ore_mode} · hopper {}/{FILL_CAP}",
            g.width,
            g.depth,
            g.hopper_total()
        );
        if g.cut_count > 0 || g.fill_count > 0 || g.paved_count > 0 {
            stats += &format!(" · cut {}, filled {}, paved {}", g.cut_count, g.fill_count, g.paved_count);
        }
        if g.trees_felled > 0 {
            stats += &format!(" · {} trees", g.trees_felled);
        }
        Some(format!("{doing} · {stats}"))
    }
}
