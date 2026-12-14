//! Farm scaling previews and district stock accounting (`FARM-SCALE`):
//! - Dry-tile channel preview using the live `WATER_SEEP_RADIUS = 3` seepage rule (`farm/env.rs`).
//! - Piped sprinkler coverage preview matching `Farms::irrigate_radius`.
//! - Site Grader level soil pad preview (up to a 16×16 Farm Depot field), computing dirt required and reporting why
//!   each non-workable tile is skipped (water channel, building, protected ground, or spared ore).
//! - District food summary: meals remaining per person, usable Grain Silo kcal after seed & local livestock feed
//!   reserves, winter days covered, and explicit surplus when demand is zero.

use crate::block::{self, BlockId, AIR, CLAY, DIRT, FARMLAND, KAOLIN, MACHINE_PART, SIGN};
use crate::daytime::DAYS_PER_SEASON;
use crate::factory::machine;
use crate::food::{kcal, satiety_ticks, MEAL_TICKS};
use crate::math::IVec3;
use crate::settlements::food_need;
use crate::sim::Sim;
use crate::world::World;

use super::crops::crop_of_item;
use super::env::{has_water_seepage, is_water_block, WATER_SEEP_RADIUS};
use super::field::Field;

/// Preview of the nearest soil-level irrigation channel for a dry farmland tile (`FARM-SCALE` item 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelPreview {
    /// Target channel cell at `y = dry_tile.y` within Manhattan distance `WATER_SEEP_RADIUS` (3).
    pub channel: IVec3,
    /// True if water already exists at `channel`; false if digging/filling `channel` with water is suggested.
    pub existing_water: bool,
    /// Farmland cells that do not currently have water seepage and would gain moisture once `channel` holds water.
    pub wetted_cells: Vec<IVec3>,
}

/// Reason a tile inside a Site Grader soil pad preview cannot be converted into workable farmland (`FARM-SCALE` item 2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum SkipReason {
    WaterChannel = 1,
    Building = 2,
    Protected = 3,
    Ore = 4,
}

/// Preview of a Site Grader level soil pad (up to 16×16, matching Farm Depot workable area).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoilPadPreview {
    pub workable_cells: u32,
    pub total_cells: u32,
    /// Dirt items required to grade/fill workable cells up to `origin.y`.
    pub dirt_needed: u32,
    /// Dirt/turf blocks excavated from high ground above `origin.y`.
    pub dirt_cut: u32,
    /// Net external dirt needed (`dirt_needed.saturating_sub(dirt_cut)`).
    pub net_dirt: u32,
    /// Non-workable cells and the exact reason each is skipped.
    pub skipped: Vec<(IVec3, SkipReason)>,
}

/// District-wide food & winter reserve summary (`FARM-SCALE` item 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DistrictFoodSummary {
    /// Active players counted in per-person meal coverage.
    pub players: u32,
    /// Whole day-equivalents (`MEAL_TICKS`) of ready-to-eat meals remaining per person (player reserves + meal boxes + stoves).
    pub meals_per_person: u32,
    /// Total usable food energy (kcal) held in Grain Silos AFTER deducting seed and local livestock feed reserves.
    pub silo_usable_kcal: u64,
    /// Seed items reserved ahead of export across active fields.
    pub seed_reserved_items: u32,
    /// Local livestock feed items reserved ahead of export for winter.
    pub feed_reserved_items: u32,
    /// Total daily town food energy demand across all awake built towns (kcal/day).
    pub daily_demand_kcal: u64,
    /// Winter days covered by usable silo stock (`None` means zero demand -> explicit surplus).
    pub winter_days_covered: Option<u32>,
    /// Surplus silo items available when demand is zero (or beyond one full winter season).
    pub surplus_items: u32,
}

/// Previews the nearest soil-level channel within Manhattan distance `WATER_SEEP_RADIUS` (3) of `dry_tile`, and
/// highlights every nearby dry farmland cell that would gain moisture from it using the live seepage query.
pub fn preview_water_channel(world: &mut World, dry_tile: IVec3) -> Option<ChannelPreview> {
    if world.block_anywhere_or_generate(dry_tile) != FARMLAND {
        return None;
    }
    let y = dry_tile.y;
    let mut best_water: Option<(i32, IVec3)> = None;
    let mut best_dig: Option<(i32, IVec3)> = None;
    for dz in -WATER_SEEP_RADIUS..=WATER_SEEP_RADIUS {
        let rem = WATER_SEEP_RADIUS - dz.abs();
        for dx in -rem..=rem {
            let man = dx.abs() + dz.abs();
            if man == 0 {
                continue;
            }
            let c = IVec3::new(dry_tile.x + dx, y, dry_tile.z + dz);
            let b = world.block_anywhere_or_generate(c);
            if is_water_block(b) {
                if best_water.is_none_or(|(d, p)| (man, c.x, c.z) < (d, p.x, p.z)) {
                    best_water = Some((man, c));
                }
            } else if b != FARMLAND
                && machine(b).is_none()
                && b != MACHINE_PART
                && block::def(b).break_time >= 0.0
                && best_dig.is_none_or(|(d, p)| (man, c.x, c.z) < (d, p.x, p.z))
            {
                best_dig = Some((man, c));
            }
        }
    }
    let (channel, existing_water) = match (best_water, best_dig) {
        (Some((_, p)), _) => (p, true),
        (None, Some((_, p))) => (p, false),
        (None, None) => return None,
    };

    // Collect every farmland cell within WATER_SEEP_RADIUS of `channel` that would gain moisture.
    let mut wetted_cells = Vec::new();
    for dz in -WATER_SEEP_RADIUS..=WATER_SEEP_RADIUS {
        let rem = WATER_SEEP_RADIUS - dz.abs();
        for dx in -rem..=rem {
            let p = IVec3::new(channel.x + dx, y, channel.z + dz);
            if world.block_anywhere_or_generate(p) == FARMLAND && (existing_water || !has_water_seepage(world, p)) {
                wetted_cells.push(p);
            }
        }
    }
    Some(ChannelPreview { channel, existing_water, wetted_cells })
}

/// Previews every dry farmland cell (`moisture < 850`) covered by a piped sprinkler at `origin` with `radius`,
/// using the exact bounding check of `Farms::irrigate_radius`.
pub fn preview_sprinkler_coverage(origin: IVec3, radius: i32, fields: &[Field]) -> Vec<IVec3> {
    let mut cells = Vec::new();
    for f in fields {
        if f.min.y > origin.y || f.min.y < origin.y - 2 || f.moisture >= 850 {
            continue;
        }
        let hit_x = f.max_x() >= origin.x - radius && f.min.x <= origin.x + radius;
        let hit_z = f.max_z() >= origin.z - radius && f.min.z <= origin.z + radius;
        if !hit_x || !hit_z {
            continue;
        }
        for dz in 0..i32::from(f.depth) {
            for dx in 0..i32::from(f.width) {
                let p = IVec3::new(f.min.x + dx, f.min.y, f.min.z + dz);
                if (p.x - origin.x).abs() <= radius && (p.z - origin.z).abs() <= radius && f.has_cell(p) {
                    cells.push(p);
                }
            }
        }
    }
    cells
}

/// Previews a Site Grader level soil pad (`width.min(16) × depth.min(16)` at `origin.y`) showing exact dirt required,
/// workable Farm Depot cells, and why each skipped tile is preserved (water channels, buildings, protected, ores).
pub fn preview_soil_pad(world: &mut World, origin: IVec3, width: u8, depth: u8, spare_ores: bool) -> SoilPadPreview {
    let w = i32::from(width.clamp(1, 16));
    let d = i32::from(depth.clamp(1, 16));
    let mut workable_cells = 0u32;
    let mut dirt_needed = 0u32;
    let mut dirt_cut = 0u32;
    let mut skipped = Vec::new();

    for dz in 0..d {
        for dx in 0..w {
            let p = IVec3::new(origin.x + dx, origin.y, origin.z + dz);
            let b = world.block_anywhere_or_generate(p);
            let above = world.block_anywhere_or_generate(p + IVec3::new(0, 1, 0));
            if let Some(reason) = skip_reason(b, spare_ores).or_else(|| skip_reason_above(above, spare_ores)) {
                skipped.push((p, reason));
                continue;
            }
            workable_cells += 1;
            if b != DIRT && b != FARMLAND && !block::is_turf(b) {
                dirt_needed += 1;
            }
            // Count dirt/turf blocks above grade that cutting down will yield.
            for dy in 1..=8 {
                let up = world.block_anywhere_or_generate(p + IVec3::new(0, dy, 0));
                if up == AIR {
                    break;
                }
                if up == DIRT || block::is_turf(up) {
                    dirt_cut += 1;
                }
            }
        }
    }
    SoilPadPreview {
        workable_cells,
        total_cells: (w * d) as u32,
        dirt_needed,
        dirt_cut,
        net_dirt: dirt_needed.saturating_sub(dirt_cut),
        skipped,
    }
}

fn skip_reason(b: BlockId, spare_ores: bool) -> Option<SkipReason> {
    if is_water_block(b) {
        Some(SkipReason::WaterChannel)
    } else if b == MACHINE_PART || b == SIGN || machine(b).is_some() {
        Some(SkipReason::Building)
    } else if b != AIR && block::def(b).break_time < 0.0 {
        Some(SkipReason::Protected)
    } else if spare_ores && (block::is_ore(b) || matches!(b, CLAY | KAOLIN)) {
        Some(SkipReason::Ore)
    } else {
        None
    }
}

fn skip_reason_above(b: BlockId, spare_ores: bool) -> Option<SkipReason> {
    if b == AIR {
        return None;
    }
    skip_reason(b, spare_ores)
}

/// Computes district food coverage: meals per person, Grain Silo usable kcal after seed and local livestock feed
/// reserves, winter days covered, and explicit surplus when demand is zero (`FARM-SCALE` item 3).
pub fn district_stock_summary(sim: &Sim) -> DistrictFoodSummary {
    let players = sim.players.iter().filter(|p| p.is_some()).count().max(1) as u32;

    // 1. Ready-to-eat meals remaining across player reserves, designated home meal boxes, and Camp Stove outputs.
    let mut total_meal_ticks: u64 = 0;
    let mut counted_boxes: Vec<IVec3> = Vec::new();
    for core in sim.players.iter().flatten() {
        total_meal_ticks += core.hunger.projected_ticks();
        if let Some(bx) = core.hunger.meal_box {
            if !counted_boxes.contains(&bx) {
                counted_boxes.push(bx);
                if let Some(slots) = sim.factory.box_slots(bx) {
                    for s in slots {
                        if !s.is_empty() {
                            total_meal_ticks += u64::from(s.count) * u64::from(satiety_ticks(s.item));
                        }
                    }
                }
            }
        }
    }
    for p in sim.factory.processors() {
        if p.spec.block == block::STOVE {
            for s in &p.out.slots {
                if !s.is_empty() {
                    total_meal_ticks += u64::from(s.count) * u64::from(satiety_ticks(s.item));
                }
            }
        }
    }
    let meals_per_person = (total_meal_ticks / (u64::from(MEAL_TICKS) * u64::from(players))) as u32;

    // 2. Seed reserves (one replanting per planted/fallow field) and local livestock winter feed reserves.
    let mut seed_reserved_items = 0u32;
    for f in &sim.farms.fields {
        if let Some(crop) = f.crop {
            seed_reserved_items = seed_reserved_items.saturating_add(crop.spec().seed_items(f.cells.max(1)));
        }
    }
    let mut feed_reserved_items = 0u32;
    for pen in &sim.stock.pens {
        if let Some(sp) = pen.species {
            if !pen.animals.is_empty() {
                // Reserve 9 winter days of dry-matter feed (at 10 kg/item) for non-grazing or wintered animals.
                let head = pen.animals.len() as u32;
                let dm_day_tenths = u32::from(sp.spec().feed_tenths_day) * head;
                let winter_items = (u64::from(dm_day_tenths) * DAYS_PER_SEASON).div_ceil(100) as u32;
                feed_reserved_items = feed_reserved_items.saturating_add(winter_items);
            }
        }
    }

    // 3. Grain Silo bulk stock after reserving seed and local feed ahead of export.
    let mut silo_total_items = 0u32;
    let mut silo_usable_kcal = 0u64;
    let mut seed_left = seed_reserved_items;
    let mut feed_left = feed_reserved_items;
    for (item, count) in sim.factory.bulk_stocks() {
        silo_total_items = silo_total_items.saturating_add(count);
        let mut usable = count;
        if crop_of_item(item).is_some() && seed_left > 0 {
            let take = usable.min(seed_left);
            usable -= take;
            seed_left -= take;
        }
        let is_feed = crop_of_item(item).is_some()
            || item == crate::item::STRAW
            || item == crate::item::BRAN
            || item == crate::item::WHEY;
        if is_feed && feed_left > 0 {
            let take = usable.min(feed_left);
            usable -= take;
            feed_left -= take;
        }
        // Convert usable items to edible kcal (direct food kcal, or raw crop grain kcal).
        let per_item_kcal: u64 = {
            let direct: u64 = kcal(item).iter().sum();
            if direct > 0 {
                direct
            } else if item == crate::item::WHEAT {
                33_900
            } else if item == crate::item::SOYBEANS {
                44_600
            } else {
                0
            }
        };
        silo_usable_kcal = silo_usable_kcal.saturating_add(u64::from(usable) * per_item_kcal);
    }

    // 4. Daily town demand across all awake built towns (`food_need` is per minute -> * 20 min/day).
    let mut daily_demand_kcal = 0u64;
    for t in &sim.settlements.towns {
        if !t.dormant && t.built > 0 {
            let per_min: u64 = food_need(t.kind, t.built, |_| true).iter().sum();
            daily_demand_kcal = daily_demand_kcal.saturating_add(per_min * 20);
        }
    }

    let (winter_days_covered, surplus_items) = match silo_usable_kcal.checked_div(daily_demand_kcal) {
        Some(days) => (Some(days.min(u64::from(u32::MAX)) as u32), 0),
        None => {
            let net_items = silo_total_items.saturating_sub(seed_reserved_items.saturating_add(feed_reserved_items));
            (None, net_items)
        }
    };

    DistrictFoodSummary {
        players,
        meals_per_person,
        silo_usable_kcal,
        seed_reserved_items,
        feed_reserved_items,
        daily_demand_kcal,
        winter_days_covered,
        surplus_items,
    }
}
