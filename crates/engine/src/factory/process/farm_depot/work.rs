//! Deterministic tick logic for the Farm Depot (`FARM-HARVEST`): runs the tractor/combine across its 16×16 field,
//! tilling flat ground, sowing crops in `Sim::farms`, and harvesting 100%-recovery crop + straw into `out` / `side`.

use crate::block::{BlockId, FARMLAND};
use crate::farm::{crop_of_item, is_fertiliser, CropId, Farms, FieldStatus, STRAW_ITEM};
use crate::math::IVec3;
use crate::sim::SimEvent;
use crate::world::World;

use super::super::super::power::FULL_SPEED;
use super::super::{Extra, Processor, Status};
use super::{patch_cell, patch_min, FarmJob, FarmState, CELL_TICKS, FIELD_CELLS, FIELD_SPAN, RETURN_TICKS};

/// Ticks between idle status polls so idle Farm Depots cost near-zero CPU.
const IDLE_POLL_TICKS: u16 = 30;

impl Processor {
    /// Steps a Farm Depot by one deterministic 60 Hz tick (no-op for other processors).
    pub(crate) fn step_farm_depot(
        &mut self,
        world: &mut World,
        farms: &mut Farms,
        tick: u64,
        changed: &mut Vec<(IVec3, BlockId)>,
        events: &mut Vec<SimEvent>,
    ) {
        if self.status == Status::Off {
            return;
        }
        let share = self.speed;
        let (pos, dir) = (self.pos, self.dir);
        let Processor { extra, input, out, side, status, .. } = self;
        let Extra::Farm(f) = extra else { return };
        let min = patch_min(pos, dir);

        if f.job.working() && share == 0 && !(f.job == FarmJob::Harvest && *status == Status::OutputFull) {
            *status = Status::NoPower;
            return;
        }

        match f.job {
            FarmJob::Idle => {
                if f.step_ticks > 0 {
                    f.step_ticks -= 1;
                    *status = Status::NoInput;
                    return;
                }
                f.step_ticks = IDLE_POLL_TICKS;
                *status = poll_idle(f, pos, dir, min, world, farms, input, tick, events);
            }
            FarmJob::Till => {
                *status = step_till(f, pos, dir, min, share, world, farms, tick, changed);
            }
            FarmJob::Sow => {
                *status = step_sow(f, pos, dir, min, share, world, farms, tick);
            }
            FarmJob::Harvest => {
                *status = step_harvest(f, pos, dir, min, share, world, farms, input, out, side, events);
            }
            FarmJob::Return => {
                f.step_ticks = f.step_ticks.saturating_add(work_ticks(share));
                if f.step_ticks >= RETURN_TICKS {
                    f.job = FarmJob::Idle;
                    f.col = 0;
                    f.step_ticks = 0;
                    *status = Status::NoInput;
                } else {
                    *status = Status::Working;
                }
            }
        }
    }
}

/// Converts grid power share (`0..=1000`) into deterministic whole work ticks (at least 1 when powered > 0).
#[inline]
fn work_ticks(share: u32) -> u16 {
    if share == 0 {
        0
    } else if share >= FULL_SPEED {
        1
    } else {
        // Fractional power still advances smoothly at reduced cadence.
        1
    }
}

/// Finds the first crop seed held in the depot's input buffer.
fn first_seed(input: &crate::factory::Buffer) -> Option<CropId> {
    input.slots.iter().filter(|s| !s.is_empty()).find_map(|s| crop_of_item(s.item))
}

/// Counts flat tillable dirt/turf cells in the depot's 16×16 patch.
fn has_tillable_cell(world: &mut World, pos: IVec3, dir: u8) -> bool {
    for c in 0..FIELD_CELLS {
        let cell = patch_cell(pos, dir, c);
        if Farms::tillable_ground(world.block_anywhere_or_generate(cell)) {
            let above = world.block_anywhere_or_generate(IVec3::new(cell.x, cell.y + 1, cell.z));
            if crate::block::replaceable(above) {
                return true;
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn poll_idle(
    f: &mut FarmState,
    pos: IVec3,
    dir: u8,
    min: IVec3,
    world: &mut World,
    farms: &mut Farms,
    input: &mut crate::factory::Buffer,
    tick: u64,
    events: &mut Vec<SimEvent>,
) -> Status {
    let field = farms.ensure_machine_field(world, min, FIELD_SPAN as u8, FIELD_SPAN as u8, tick);
    match field.status {
        FieldStatus::Ripe | FieldStatus::Frosted => {
            if let Some((crop, main_total, straw_total)) = field.machine_yield() {
                f.job = FarmJob::Harvest;
                f.col = 0;
                f.crop = crop as u8;
                f.step_ticks = 0;
                f.cells_total = field.cells.max(1);
                f.cells_done = 0;
                f.main_total = main_total;
                f.main_done = 0;
                f.straw_total = straw_total;
                f.straw_done = 0;
                return Status::Working;
            }
            field.clear_to_fallow();
            Status::NoInput
        }
        FieldStatus::Fallow => {
            let Some(crop) = first_seed(input) else {
                return Status::NoInput;
            };
            f.cells_total = field.cells;
            f.cells_done = field.cells;
            let available = input.count(crop.spec().item);
            if field.cells < FIELD_CELLS
                && crop.spec().seed_items(field.cells + 1) <= available
                && has_tillable_cell(world, pos, dir)
            {
                // Commit only ground the loaded seed can cover. The next harvest grows the footprint.
                f.cells_total = FIELD_CELLS;
                while f.cells_total > 0 && crop.spec().seed_items(f.cells_total) > available {
                    f.cells_total -= 1;
                }
                f.job = FarmJob::Till;
                f.col = 0;
                f.crop = crop as u8;
                f.step_ticks = 0;
                return Status::Working;
            }
            let cells = field.cells;
            if cells == 0 {
                return Status::NoInput;
            }
            let spec = crop.spec();
            let cost = spec.seed_items(cells);
            if input.count(spec.item) < cost {
                return Status::NoInput;
            }
            // Automatically spread any held fertiliser (Wood Ash, Straw, Manure, Bone Meal) across the field before sowing!
            for s in input.slots.iter_mut() {
                if !s.is_empty() && is_fertiliser(s.item) {
                    let take = s.count.min(32);
                    if field.apply_fertiliser(s.item, take) {
                        let it = s.item;
                        s.count -= take;
                        if s.count == 0 {
                            s.item = crate::item::ItemId::NONE;
                        }
                        events.push(SimEvent::Consumed { item: it, count: take });
                    }
                }
            }
            input.remove(spec.item, cost);
            events.push(SimEvent::Consumed { item: spec.item, count: cost });
            f.cells_total = cells;
            f.cells_done = 0;
            f.job = FarmJob::Sow;
            f.col = 0;
            f.crop = crop as u8;
            f.step_ticks = 0;
            Status::Working
        }
        FieldStatus::Waiting | FieldStatus::Growing => {
            f.cells_total = field.cells;
            f.cells_done = 0;
            Status::NoInput
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_till(
    f: &mut FarmState,
    pos: IVec3,
    dir: u8,
    min: IVec3,
    share: u32,
    world: &mut World,
    farms: &mut Farms,
    tick: u64,
    changed: &mut Vec<(IVec3, BlockId)>,
) -> Status {
    if f.cells_total > 0 && f.cells_done >= f.cells_total {
        f.col = FIELD_CELLS;
    }
    // Advance past non-tillable cells (existing farmland, water channels, sprinklers, paths).
    while f.col < FIELD_CELLS {
        let cell = patch_cell(pos, dir, f.col);
        let b = world.block_anywhere_or_generate(cell);
        let above = world.block_anywhere_or_generate(IVec3::new(cell.x, cell.y + 1, cell.z));
        if Farms::tillable_ground(b) && crate::block::replaceable(above) {
            break;
        }
        f.col += 1;
    }
    if f.col >= FIELD_CELLS {
        farms.ensure_machine_field(world, min, FIELD_SPAN as u8, FIELD_SPAN as u8, tick);
        f.job = FarmJob::Return;
        f.step_ticks = 0;
        return Status::Working;
    }
    f.step_ticks = f.step_ticks.saturating_add(work_ticks(share));
    if f.step_ticks >= CELL_TICKS {
        f.step_ticks = 0;
        let cell = patch_cell(pos, dir, f.col);
        if let Some(old) = farms.till(world, cell) {
            f.cells_done = f.cells_done.saturating_add(1);
            changed.push((cell, old));
        }
        f.col += 1;
    }
    Status::Working
}

#[allow(clippy::too_many_arguments)]
fn step_sow(
    f: &mut FarmState,
    pos: IVec3,
    dir: u8,
    min: IVec3,
    share: u32,
    world: &mut World,
    farms: &mut Farms,
    tick: u64,
) -> Status {
    while f.col < FIELD_CELLS && world.block_anywhere_or_generate(patch_cell(pos, dir, f.col)) != FARMLAND {
        f.col += 1;
    }
    if f.col >= FIELD_CELLS {
        if let Some(crop) = f.crop_id() {
            let field = farms.ensure_machine_field(world, min, FIELD_SPAN as u8, FIELD_SPAN as u8, tick);
            if field.cells > 0 {
                field.sow(world, crop, tick);
            }
        }
        f.job = FarmJob::Return;
        f.step_ticks = 0;
        return Status::Working;
    }
    f.step_ticks = f.step_ticks.saturating_add(work_ticks(share));
    if f.step_ticks >= CELL_TICKS {
        f.step_ticks = 0;
        f.col += 1;
    }
    Status::Working
}

#[allow(clippy::too_many_arguments)]
fn step_harvest(
    f: &mut FarmState,
    pos: IVec3,
    dir: u8,
    min: IVec3,
    share: u32,
    world: &mut World,
    farms: &mut Farms,
    input: &mut crate::factory::Buffer,
    out: &mut crate::factory::Buffer,
    side: &mut crate::factory::Buffer,
    events: &mut Vec<SimEvent>,
) -> Status {
    let Some(crop) = f.crop_id() else {
        f.job = FarmJob::Return;
        f.step_ticks = 0;
        return Status::Working;
    };
    let main_item = crop.spec().item;

    while f.col < FIELD_CELLS && world.block_anywhere_or_generate(patch_cell(pos, dir, f.col)) != FARMLAND {
        f.col += 1;
    }
    if f.col >= FIELD_CELLS || f.cells_done >= f.cells_total {
        let rem_main = f.main_total.saturating_sub(f.main_done);
        let rem_straw = f.straw_total.saturating_sub(f.straw_done);
        if (rem_main > 0 && out.space_for(main_item) < rem_main)
            || (rem_straw > 0 && side.space_for(STRAW_ITEM) < rem_straw)
        {
            return Status::OutputFull;
        }
        emit_harvest(input, out, side, crop, rem_main, rem_straw, events);
        f.main_done = f.main_total;
        f.straw_done = f.straw_total;
        if let Some(field) = farms.find_machine_field_mut(min) {
            field.clear_to_fallow();
        }
        f.harvests = f.harvests.saturating_add(1);
        f.job = FarmJob::Return;
        f.step_ticks = 0;
        return Status::Working;
    }

    let next_done = (f.cells_done + 1).min(f.cells_total);
    let target_main = (u64::from(f.main_total) * u64::from(next_done) / u64::from(f.cells_total.max(1))) as u32;
    let target_straw = (u64::from(f.straw_total) * u64::from(next_done) / u64::from(f.cells_total.max(1))) as u32;
    let add_main = target_main.saturating_sub(f.main_done);
    let add_straw = target_straw.saturating_sub(f.straw_done);

    if (add_main > 0 && out.space_for(main_item) < add_main)
        || (add_straw > 0 && side.space_for(STRAW_ITEM) < add_straw)
    {
        return Status::OutputFull;
    }

    f.step_ticks = f.step_ticks.saturating_add(work_ticks(share));
    if f.step_ticks >= CELL_TICKS {
        f.step_ticks = 0;
        emit_harvest(input, out, side, crop, add_main, add_straw, events);
        f.main_done += add_main;
        f.straw_done += add_straw;
        f.cells_done = next_done;
        f.col += 1;
    }
    Status::Working
}

fn emit_harvest(
    input: &mut crate::factory::Buffer,
    out: &mut crate::factory::Buffer,
    side: &mut crate::factory::Buffer,
    crop: CropId,
    add_main: u32,
    add_straw: u32,
    events: &mut Vec<SimEvent>,
) {
    if add_main > 0 {
        let main_item = crop.spec().item;
        let wanted = crop.spec().seed_items(FIELD_CELLS).saturating_sub(input.count(main_item));
        let reserve = if first_seed(input).is_none_or(|s| s == crop) { add_main.min(wanted) } else { 0 };
        let overflow = crate::inventory::add_to_slots(&mut input.slots[..2], main_item, reserve);
        out.add(main_item, add_main - reserve + overflow);
        events.push(SimEvent::Produced { item: main_item, count: add_main });
    }
    if add_straw > 0 {
        side.add(STRAW_ITEM, add_straw);
        events.push(SimEvent::Produced { item: STRAW_ITEM, count: add_straw });
    }
}
