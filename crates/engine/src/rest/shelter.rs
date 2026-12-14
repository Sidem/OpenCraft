//! Sheltered bed recognition, home service, designated adjacent box refill, and wake-target preview (`HOME-REST`).
//!
//! Uses ONE bounded deterministic block query (`check_shelter`) for both HUD/highlight previews and actual bed use:
//! - Inside a finished town house room (`in_town_house`) -> sheltered immediately.
//! - Otherwise: usable headroom (`+1` and `+2` non-solid), a solid roof block within `+2..=+6` directly above the bed,
//!   and solid windbreaks on at least 2 of the 4 cardinal sides (each within horizontal distance `1..=3`, solid at bed
//!   level `y` and `y+1`). Missing roof or open side is returned as a world cell so the UI can highlight it.
//! - Outdoor beds keep existing rest behavior with the same hunger safety stop.

use crate::block::{self, BED, SOLID};
use crate::daytime::{sunlight, DAY_TICKS, START};
use crate::factory::DIRS;
use crate::farm::FieldStatus;
use crate::food::player::{is_edible, satiety_ticks};
use crate::item::{stack_size, ItemId, CHEESE, CHERRIES, COCONUT, MIXED_MEAL, PACKED_MEAL};
use crate::math::IVec3;
use crate::sim::{PlayerId, Sim};

use super::in_town_house;

/// Maximum horizontal Manhattan distance from a sheltered bed to a designated adjacent meal box.
pub const MEAL_BOX_RADIUS: i32 = 3;
/// Preferred refill priority when a player's reserve slot is currently empty (highest density first).
const REFILL_PRIORITY: [ItemId; 5] = [MIXED_MEAL, PACKED_MEAL, CHEESE, COCONUT, CHERRIES];

/// Optional wake targets for resting (`HOME-REST`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum WakeTarget {
    #[default]
    None = 0,
    Dawn = 1,
    Noon = 2,
    NextHarvest = 3,
}

impl WakeTarget {
    pub const fn from_u8(v: u8) -> Option<WakeTarget> {
        match v {
            0 => Some(WakeTarget::None),
            1 => Some(WakeTarget::Dawn),
            2 => Some(WakeTarget::Noon),
            3 => Some(WakeTarget::NextHarvest),
            _ => None,
        }
    }
}

/// Result of the bounded shelter query for a bed cell (`check_shelter`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ShelterStatus {
    pub sheltered: bool,
    pub in_town: bool,
    pub headroom_ok: bool,
    pub has_roof: bool,
    pub missing_roof: Option<IVec3>,
    pub windbreaks: u8,
    pub open_side_cell: Option<IVec3>,
}

/// Preview of resting from the current tick to a wake target or hunger boundary.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WakePreview {
    pub ticks_to_wake: u64,
    pub reserve_after: u32,
    pub satiety_after: u32,
    pub capped_by_hunger: bool,
}

/// Bounded deterministic shelter check for a bed at `at`, shared by core use (`block_anywhere_or_generate`) and
/// read-only HUD preview (`check_shelter_loaded`).
pub fn check_shelter(sim: &mut Sim, at: IVec3) -> ShelterStatus {
    if in_town_house(sim, at) {
        return town_shelter();
    }
    check_shelter_with(at, |p| sim.world.block_anywhere_or_generate(p))
}

/// Read-only shelter check using edits and loaded chunks (identical geometry rule to `check_shelter`, for HUD preview).
pub fn check_shelter_loaded(sim: &Sim, at: IVec3) -> ShelterStatus {
    if in_town_house(sim, at) {
        return town_shelter();
    }
    check_shelter_with(at, |p| sim.world.block_anywhere(p).unwrap_or(block::AIR))
}

fn town_shelter() -> ShelterStatus {
    ShelterStatus {
        sheltered: true,
        in_town: true,
        headroom_ok: true,
        has_roof: true,
        missing_roof: None,
        windbreaks: 4,
        open_side_cell: None,
    }
}

fn check_shelter_with(at: IVec3, mut get: impl FnMut(IVec3) -> block::BlockId) -> ShelterStatus {
    let mut is_solid = |p: IVec3| SOLID[get(p) as usize];
    let h1 = !is_solid(at + IVec3::new(0, 1, 0));
    let h2 = !is_solid(at + IVec3::new(0, 2, 0));
    let headroom_ok = h1 && h2;

    // Look for a solid roof block 3..=6 cells above the bed (leaving 2 blocks of usable headroom).
    let mut has_roof = false;
    for dy in 3..=6 {
        if is_solid(at + IVec3::new(0, dy, 0)) {
            has_roof = true;
            break;
        }
    }
    let missing_roof = if !has_roof { Some(at + IVec3::new(0, 3, 0)) } else { None };

    // Count cardinal sides with a solid 2-high windbreak within 1..=3 blocks.
    let mut windbreaks = 0u8;
    let mut open_side_cell = None;
    for &d in &DIRS {
        let mut sheltered_side = false;
        for dist in 1..=3 {
            let base = at + d * dist;
            if is_solid(base) && is_solid(base + IVec3::new(0, 1, 0)) {
                sheltered_side = true;
                break;
            }
        }
        if sheltered_side {
            windbreaks += 1;
        } else if open_side_cell.is_none() {
            open_side_cell = Some(at + d + IVec3::new(0, 1, 0));
        }
    }

    let sheltered = headroom_ok && has_roof && windbreaks >= 2;
    ShelterStatus {
        sheltered,
        in_town: false,
        headroom_ok,
        has_roof,
        missing_roof,
        windbreaks,
        open_side_cell: if windbreaks < 2 { open_side_cell } else { None },
    }
}

/// Storage boxes eligible as a designated meal box beside `bed` (within Manhattan distance 3 horizontally, `|dy| <= 1`),
/// sorted canonically by `(dist, x, y, z)`.
pub fn adjacent_meal_boxes(sim: &Sim, bed: IVec3) -> Vec<IVec3> {
    let mut out = Vec::new();
    for dy in -1..=1 {
        for dx in -MEAL_BOX_RADIUS..=MEAL_BOX_RADIUS {
            for dz in -MEAL_BOX_RADIUS..=MEAL_BOX_RADIUS {
                let man = dx.abs() + dz.abs();
                if man == 0 || man > MEAL_BOX_RADIUS {
                    continue;
                }
                let p = bed + IVec3::new(dx, dy, dz);
                if sim.factory.box_slots(p).is_some() {
                    out.push((man + dy.abs(), p));
                }
            }
        }
    }
    out.sort_by_key(|&(d, p)| (d, p.x, p.y, p.z));
    out.into_iter().map(|(_, p)| p).collect()
}

/// Previews how many items of which edible food `refill_from_box` would transfer from `box_pos` into `reserve`.
pub fn preview_box_refill(sim: &Sim, box_pos: IVec3, reserve: crate::inventory::Stack) -> Option<(ItemId, u32)> {
    let slots = sim.factory.box_slots(box_pos)?;
    let (want_item, room) = if !reserve.is_empty() && is_edible(reserve.item) {
        (reserve.item, stack_size(reserve.item).saturating_sub(reserve.count))
    } else {
        let best = REFILL_PRIORITY.into_iter().find(|&it| slots.iter().any(|s| !s.is_empty() && s.item == it))?;
        (best, stack_size(best))
    };
    if room == 0 {
        return None;
    }
    let avail: u32 = slots.iter().filter(|s| s.item == want_item).map(|s| s.count).sum();
    let take = avail.min(room);
    (take > 0).then_some((want_item, take))
}

/// Transfers ready-to-eat meals from designated `box_pos` into `player`'s `hunger.reserve` up to its stack limit.
/// Never touches any other box. Returns `Some((item, moved))`.
pub fn refill_reserve_from_box(sim: &mut Sim, player: PlayerId, bed: IVec3, box_pos: IVec3) -> Option<(ItemId, u32)> {
    if !sim.bed_at(bed) || !check_shelter(sim, bed).sheltered {
        return None;
    }
    if !adjacent_meal_boxes(sim, bed).contains(&box_pos) {
        return None;
    }
    let reserve = sim.player(player)?.hunger.reserve;
    let (item, want) = preview_box_refill(sim, box_pos, reserve)?;
    let mut taken = 0u32;
    if let Some(slots) = sim.factory.box_slots_mut(box_pos) {
        for s in slots.iter_mut() {
            if s.item == item && s.count > 0 && taken < want {
                let d = s.count.min(want - taken);
                s.count -= d;
                taken += d;
                if s.count == 0 {
                    *s = crate::inventory::Stack::default();
                }
            }
        }
    }
    if taken == 0 {
        return None;
    }
    if let Some(Some(core)) = sim.players.get_mut(player.0 as usize) {
        core.hunger.reserve.item = item;
        core.hunger.reserve.count += taken;
    }
    Some((item, taken))
}

/// Ticks from `now` until `target` occurs (capped at one full game day for Dawn/Noon, or earliest active field
/// `ripe_tick` for `NextHarvest`). Returns `None` if `WakeTarget::None` or no ripening field exists.
pub fn ticks_until_wake(sim: &Sim, target: WakeTarget) -> Option<u64> {
    let now = sim.tick;
    match target {
        WakeTarget::None => None,
        WakeTarget::Dawn => {
            // Next tick where sunlight transitions from 0 to > 0 (or next morning 6:00 if currently daytime).
            let phase = (now + START) % DAY_TICKS;
            let dawn = DAY_TICKS / 4;
            let delta = if phase < dawn { dawn - phase } else { DAY_TICKS - phase + dawn };
            Some(delta.max(1))
        }
        WakeTarget::Noon => {
            let phase = (now + START) % DAY_TICKS;
            let noon = DAY_TICKS / 2;
            let delta = if phase < noon { noon - phase } else { DAY_TICKS - phase + noon };
            Some(delta.max(1))
        }
        WakeTarget::NextHarvest => sim
            .farms
            .fields
            .iter()
            .filter(|f| matches!(f.status, FieldStatus::Waiting | FieldStatus::Growing) && f.ripe_tick > now)
            .map(|f| f.ripe_tick - now)
            .min(),
    }
}

/// True if `target` is reached at `at_tick` (checked per tick during fast rest).
pub fn wake_target_reached(sim: &Sim, target: WakeTarget, at_tick: u64) -> bool {
    match target {
        WakeTarget::None => false,
        WakeTarget::Dawn => {
            let phase = (at_tick + START) % DAY_TICKS;
            phase == DAY_TICKS / 4 || (at_tick > 0 && sunlight(at_tick) > 0 && sunlight(at_tick - 1) == 0)
        }
        WakeTarget::Noon => (at_tick + START) % DAY_TICKS == DAY_TICKS / 2,
        WakeTarget::NextHarvest => {
            sim.farms.fields.iter().any(|f| f.status == FieldStatus::Ripe && f.ripe_tick <= at_tick && f.ripe_tick > 0)
        }
    }
}

/// Computes the expected wake time and reserve left for `player` under `target` (taking all present players' hunger
/// safety boundaries into account when `sim.hunger_draining()`).
pub fn wake_preview(sim: &Sim, player: PlayerId, target: WakeTarget) -> WakePreview {
    let max_ticks = ticks_until_wake(sim, target).unwrap_or(DAY_TICKS);
    let Some(core) = sim.player(player) else {
        return WakePreview { ticks_to_wake: 0, reserve_after: 0, satiety_after: 0, capped_by_hunger: false };
    };
    if !sim.hunger_draining() {
        return WakePreview {
            ticks_to_wake: max_ticks,
            reserve_after: core.hunger.reserve.count,
            satiety_after: core.hunger.satiety,
            capped_by_hunger: false,
        };
    }
    // Cap at the earliest unsafe meal boundary across all present players.
    let mut cap = max_ticks;
    let mut capped = false;
    for p in sim.players.iter().flatten() {
        let (safe, _, _, hit) = p.hunger.simulate_window(max_ticks);
        if hit && safe < cap {
            cap = safe;
            capped = true;
        }
    }
    let (elapsed, res, sat, hit_self) = core.hunger.simulate_window(cap);
    WakePreview { ticks_to_wake: elapsed, reserve_after: res, satiety_after: sat, capped_by_hunger: capped || hit_self }
}

/// Clears any player's home binding whose bed or shelter was destroyed.
pub fn validate_homes(sim: &mut Sim) {
    let homes: Vec<(usize, Option<IVec3>)> =
        sim.players.iter().enumerate().map(|(i, p)| (i, p.as_ref().and_then(|c| c.hunger.home))).collect();
    for (i, home) in homes {
        let Some(pos) = home else { continue };
        let valid = sim.bed_at(pos) && check_shelter(sim, pos).sheltered;
        if !valid {
            if let Some(Some(core)) = sim.players.get_mut(i) {
                core.hunger.home = None;
                core.hunger.meal_box = None;
            }
        } else if let Some(meal_box) = sim.players[i].as_ref().and_then(|c| c.hunger.meal_box) {
            if !adjacent_meal_boxes(sim, pos).contains(&meal_box) {
                if let Some(Some(core)) = sim.players.get_mut(i) {
                    core.hunger.meal_box = None;
                }
            }
        }
    }
}

/// Returns the nearest available food source hint for a hungry player (`HUNGER` quiet warning).
pub fn nearest_food_hint(sim: &Sim, player: PlayerId, from: IVec3) -> String {
    let dist = |p: IVec3| ((p.x - from.x).abs() + (p.z - from.z).abs()) as u32;
    if let Some(core) = sim.player(player) {
        if let Some(box_pos) = core.hunger.meal_box {
            if preview_box_refill(sim, box_pos, crate::inventory::Stack::default()).is_some() {
                return format!("Meals in home box ({}m)", dist(box_pos));
            }
        }
    }
    // Check any Camp Stove holding cooked meals.
    let mut best: Option<(u32, String)> = None;
    for p in sim.factory.processors() {
        if p.spec.block == block::STOVE && p.out.slots.iter().any(|s| !s.is_empty() && satiety_ticks(s.item) > 0) {
            let d = dist(p.pos);
            if best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, format!("Camp Stove ({d}m)")));
            }
        }
    }
    // Check the starter workers' hut's cherry tree or ripe garden.
    if let Some(hut) = sim.opening.and_then(|o| o.hut) {
        let get = |p| sim.world.block_anywhere(p).unwrap_or(block::AIR);
        let seed = sim.world.generator().seed();
        let tree = crate::food::fruit::tree_crop(&sim.fruit, get, hut.tree, sim.tick, seed, Some(hut.tree));
        if tree.is_some_and(|t| t.crop.hanging + t.crop.ground > 0) {
            let d = dist(hut.tree);
            if best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, format!("Cherry Tree ({d}m)")));
            }
        }
        if sim.farms.field_at(hut.garden).is_some_and(|f| f.status == FieldStatus::Ripe) {
            let d = dist(hut.garden);
            if best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, format!("Starter Garden ({d}m)")));
            }
        }
    }
    // Check any placed bed with a stocked adjacent box.
    if let Some((_, msg)) = best {
        return msg;
    }
    let _ = BED;
    "Cook at a Camp Stove, or find fruit trees in autumn".to_string()
}
