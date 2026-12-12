//! Automated Farm Depot (`FARM-HARVEST`): a 2×2×2 electric machine (30 kW while working, 0 kW while idle/growing)
//! that owns a 16×16 (`5.76 ha`, 256-cell) field directly behind it (`Side::Back`) and dispatches an animated mobile
//! tractor / combine harvester across the rows.
//!
//! - **Ports:** `Side::Left` takes crop seed (`crop_of_item`), `Side::Front` outputs harvested crop at 100% recovery,
//!   and `Side::Right` outputs straw byproduct. `Side::Back` is the open equipment bay facing the field.
//! - **Deterministic work cycle (`work.rs`):** `Idle` (0 kW) → `Till` (converts flat dirt/turf to `FARMLAND`, skipping
//!   dug water channels, sprinklers and paths) → `Sow` (consumes exact ledger seed rate and starts thermal growth in
//!   `Sim::farms`) → `Idle` while growing (0 kW) → `Harvest` (100% recovery crop + straw dripped row-by-row with
//!   back-pressure on full buffers) → `Return` back to bay.
//! - **Presentation (`view.rs`):** articulated tractor/combine rig built with `push_framed`, swapping its front
//!   implement between a disc harrow (`Till`), seed drill (`Sow`), and spinning golden combine reel (`Harvest`).

use crate::block::FARM_DEPOT;
use crate::bytes::{ByteReader, ByteWriter};
use crate::farm::CropId;
use crate::item;
use crate::math::IVec3;

use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::super::power::NOT_WIRED;
use super::super::DIRS;
use super::{Energy, Extra, Pick, ProcessSpec, ProcessTier, Processor, Status};

mod view;
mod work;

pub(super) use view::draw_farm_rig;
use view::PARTS;

/// Managed field span in cells along each axis (16 × 16 = 256 cells = 5.76 ha).
pub const FIELD_SPAN: i32 = 16;
/// Total cells in one Farm Depot patch (`16 × 16 = 256`).
pub const FIELD_CELLS: u16 = (FIELD_SPAN * FIELD_SPAN) as u16;
/// Electric draw (kW) while the tractor/combine is actively working (0 kW while idle/growing).
pub const FARM_DEPOT_KW: u32 = 30;
/// Ticks spent working each active farmland cell at full power (9 ticks = 0.15 s → 256 cells in 38.4 s).
pub(super) const CELL_TICKS: u16 = 9;
/// Ticks spent driving smoothly back into the depot bay after finishing a pass.
pub(super) const RETURN_TICKS: u16 = 45;

const IN_LEFT: Port = Port { side: Side::Left, role: Role::In, cell: Which::All };
const OUT_FRONT: Port = Port { side: Side::Front, role: Role::Out, cell: Which::All };
const SIDE_RIGHT: Port = Port { side: Side::Right, role: Role::Side, cell: Which::All };

/// 2×2×2 electric Farm Depot (`block::FARM_DEPOT`).
pub(super) const FARM_DEPOT_SPEC: ProcessSpec = ProcessSpec {
    block: FARM_DEPOT,
    categories: &[],
    pick: Pick::Farm,
    buffers: [3, 0, 4],
    side: 2,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: FARM_DEPOT_KW }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_LEFT, OUT_FRONT, SIDE_RIGHT] },
    verb: "Farming",
    products: "crops and straw",
    waiting: "Waiting for seeds or ripe crops",
    map_colour: 0x4f9a44,
    compute: 0,
    parts: &PARTS,
};

/// Active pass of the mobile tractor / combine rig. Saved as `u8`: append only.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum FarmJob {
    #[default]
    Idle = 0,
    Till = 1,
    Sow = 2,
    Harvest = 3,
    Return = 4,
}

impl FarmJob {
    fn from_u8(v: u8) -> Option<FarmJob> {
        match v {
            0 => Some(FarmJob::Idle),
            1 => Some(FarmJob::Till),
            2 => Some(FarmJob::Sow),
            3 => Some(FarmJob::Harvest),
            4 => Some(FarmJob::Return),
            _ => None,
        }
    }

    /// True when the tractor/combine is out in the field (drawing electric power).
    #[inline]
    pub const fn working(self) -> bool {
        !matches!(self, FarmJob::Idle)
    }
}

/// Core saved state of one Farm Depot (`Extra::Farm`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FarmState {
    pub job: FarmJob,
    /// Current serpentine cell index (`0..FIELD_CELLS`).
    pub col: u16,
    /// Crop being sown or harvested (`u8::MAX` when none).
    pub crop: u8,
    /// Work ticks accumulated on the current cell (or idle poll countdown).
    pub step_ticks: u16,
    /// Exact harvest accounting across the current pass for 100%-recovery integer dripping.
    pub cells_total: u16,
    pub cells_done: u16,
    pub main_total: u32,
    pub main_done: u32,
    pub straw_total: u32,
    pub straw_done: u32,
    /// Total completed harvests for HUD readout.
    pub harvests: u32,
}

impl FarmState {
    pub fn crop_id(&self) -> Option<CropId> {
        CropId::from_u8(self.crop)
    }

    pub(in crate::factory::process) fn write_state(&self, w: &mut ByteWriter) {
        w.u8(self.job as u8);
        w.u16(self.col);
        w.u8(self.crop);
        w.u16(self.step_ticks);
        w.u16(self.cells_total);
        w.u16(self.cells_done);
        w.u32(self.main_total);
        w.u32(self.main_done);
        w.u32(self.straw_total);
        w.u32(self.straw_done);
        w.u32(self.harvests);
    }

    pub(in crate::factory::process) fn read_state(r: &mut ByteReader) -> Option<FarmState> {
        let job = FarmJob::from_u8(r.u8()?)?;
        let col = r.u16()?.min(FIELD_CELLS);
        let crop = r.u8()?;
        let step_ticks = r.u16()?;
        let (cells_total, cells_done) = (r.u16()?, r.u16()?);
        let (main_total, main_done) = (r.u32()?, r.u32()?);
        let (straw_total, straw_done) = (r.u32()?, r.u32()?);
        let harvests = r.u32()?;
        Some(FarmState {
            job,
            col,
            crop,
            step_ticks,
            cells_total,
            cells_done,
            main_total,
            main_done,
            straw_total,
            straw_done,
            harvests,
        })
    }
}

/// World-space minimum corner `(min_x, pos.y - 1, min_z)` of the 16×16 field owned by a Farm Depot at `(pos, dir)`.
pub fn patch_min(pos: IVec3, dir: u8) -> IVec3 {
    let (right, back) = (DIRS[(dir as usize + 1) % 4], DIRS[dir as usize % 4]);
    let a = pos + back * 2 + right * -7;
    let b = pos + back * (2 + FIELD_SPAN - 1) + right * (FIELD_SPAN - 8);
    IVec3::new(a.x.min(b.x), pos.y - 1, a.z.min(b.z))
}

/// Serpentine `(ahead, side)` coordinates for cell index `col` (`0..FIELD_CELLS`): rows march away from the depot
/// (`ahead = 2..18`), sweeping back and forth across `side = -7..=8`.
#[inline]
pub fn serpentine_place(col: u16) -> (i32, i32) {
    let c = i32::from(col.min(FIELD_CELLS - 1));
    let row = c / FIELD_SPAN;
    let k = c % FIELD_SPAN;
    let side = if row % 2 == 0 { -7 + k } else { 8 - k };
    (2 + row, side)
}

/// World ground cell (`y = pos.y - 1`) for serpentine index `col`.
#[inline]
pub fn patch_cell(pos: IVec3, dir: u8, col: u16) -> IVec3 {
    let (right, back) = (DIRS[(dir as usize + 1) % 4], DIRS[dir as usize % 4]);
    let (ahead, side) = serpentine_place(col);
    let p = pos + back * ahead + right * side;
    IVec3::new(p.x, pos.y - 1, p.z)
}

impl Processor {
    /// Farm Depot core state reference, if this processor is a Farm Depot.
    pub fn farm_state(&self) -> Option<&FarmState> {
        match &self.extra {
            Extra::Farm(f) => Some(f),
            _ => None,
        }
    }

    /// World minimum corner of this Farm Depot's 16×16 field (for cleanup on dismantle).
    pub fn farm_patch_min(&self) -> Option<IVec3> {
        (self.spec.pick == Pick::Farm).then(|| patch_min(self.pos, self.dir))
    }

    /// True only while the tractor/combine is actively working (0 kW while idle/growing or output-blocked).
    pub(in crate::factory::process) fn farm_wants_power(&self) -> bool {
        let Some(f) = self.farm_state() else { return false };
        f.job.working() && !(f.job == FarmJob::Harvest && self.status == Status::OutputFull)
    }

    /// Concise status line for HUD and panel (`None` for other processors).
    pub(in crate::factory::process) fn farm_text(&self) -> Option<String> {
        let f = self.farm_state()?;
        let crop_name = f.crop_id().map_or("crops", |c| c.spec().name);
        let pct = (u32::from(f.col) * 100 / u32::from(FIELD_CELLS)).min(100);
        let doing = match (self.status, f.job) {
            (Status::NoPower, _) => NOT_WIRED.to_string(),
            (Status::OutputFull, _) => "Output full: attach belts to front crop / right straw ports".to_string(),
            (_, FarmJob::Till) => format!("Tractor tilling field · {pct}%"),
            (_, FarmJob::Sow) => format!("Tractor sowing {crop_name} · {pct}%"),
            (_, FarmJob::Harvest) => format!("Combine harvesting {crop_name} · {pct}%"),
            (_, FarmJob::Return) => "Returning tractor to bay".to_string(),
            (_, FarmJob::Idle) => {
                if f.cells_total > 0 && f.cells_done == 0 && f.crop_id().is_some() {
                    format!("{crop_name} planted · {} cells · waiting for harvest", f.cells_total)
                } else if let Some(seed) =
                    self.input.slots.iter().find(|s| !s.is_empty() && crate::farm::crop_of_item(s.item).is_some())
                {
                    let crop = crate::farm::crop_of_item(seed.item).unwrap();
                    let n = self.input.count(seed.item);
                    let need = crop.spec().seed_items(f.cells_total);
                    if n < need {
                        format!("{n} / {need} {} · add {} to resow", item::name(seed.item), need - n)
                    } else {
                        format!("{} {n} · checking field behind depot", item::name(seed.item))
                    }
                } else {
                    "Load one crop at left · two seed slots, then fertiliser".to_string()
                }
            }
        };
        if f.harvests > 0 {
            let h = if f.harvests == 1 { "harvest" } else { "harvests" };
            Some(format!("{doing} · {} {h}", f.harvests))
        } else {
            Some(doing)
        }
    }
}
