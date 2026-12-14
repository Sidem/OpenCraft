//! Deterministic integer thermal-time scheduling (`FARM-FIELD`): computes when a sown crop emerges, ripens, or
//! freezes from [`Climate::day_mean`] at `k = 6`× biology speed, matching `tools/farm-model/src/crop.rs` without
//! per-tick work between sowing and harvest.
//!
//! Invariants: pure integer arithmetic (zero float drift across platforms); out-of-season seed waits safely in soil
//! until the first warm day (`day_mean >= sow_above_t`); heavy shade (`sky_exposure < MIN_SKY_EXPOSURE`) prevents
//! ripening; partial shade scales daily thermal progress proportionally.

use crate::daytime::{DAY_TICKS, YEAR_DAYS};
use crate::weather::Climate;

use super::crops::{CropId, BIOLOGY_SPEED, CELL_M2, ITEM_KG};

/// Real days represented by one game year (matching `tools/farm-model/src/climate.rs`).
const REAL_DAYS: u64 = 365;
/// Minimum sky/light exposure (thousandths) needed for a crop to accumulate growth.
pub const MIN_SKY_EXPOSURE: u16 = 150;
/// One-time warm starter bed growth duration (`HOME-START`): 10.0 normal minutes at 60 Hz (target band 8–12 min).
pub const STARTER_WARM_TICKS: u64 = 36_000;

/// Computes the one-time warm-bed schedule (`HOME-START`) for the first replanting on the marked starter bed:
/// 10 normal minutes (`36,000` ticks) in open sun, frost-protected, scaled cleanly by partial shade.
pub fn schedule_starter_warm(sow_tick: u64, sky_exposure: u16) -> CropSchedule {
    if sky_exposure < MIN_SKY_EXPOSURE {
        return CropSchedule::NEVER;
    }
    let sky = u64::from(sky_exposure.clamp(500, 1000));
    let dur = STARTER_WARM_TICKS * 1000 / sky;
    CropSchedule { active_start_tick: sow_tick, ripe_tick: sow_tick.saturating_add(dur), frost_tick: 0 }
}

/// Predicted outcome computed immediately at sowing (or when shade changes significantly).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CropSchedule {
    /// Tick when thermal accumulation starts (`0` if climate never gets warm enough, e.g. tundra).
    pub active_start_tick: u64,
    /// Tick when the crop becomes ripe (`0` if it never ripens or freezes first).
    pub ripe_tick: u64,
    /// Tick when frost kills the active crop (`0` if it does not freeze before ripening).
    pub frost_tick: u64,
}

impl CropSchedule {
    pub const NEVER: CropSchedule = CropSchedule { active_start_tick: 0, ripe_tick: 0, frost_tick: 0 };

    /// True if the crop can eventually ripen under current climate and light.
    #[cfg(test)]
    #[inline]
    pub const fn can_ripen(self) -> bool {
        self.ripe_tick > 0
    }
}

/// Computes the emergence, ripening, or frost tick for `crop` sown at `sow_tick` at elevation `y` in `climate`,
/// with cached overhead light/sky exposure `sky_exposure` (`0..=1000`) and greenhouse/heater warmth `temp_boost_tenths`.
pub fn schedule_crop(
    climate: Climate,
    y: i32,
    sow_tick: u64,
    crop: CropId,
    sky_exposure: u16,
    temp_boost_tenths: i32,
) -> CropSchedule {
    if sky_exposure < MIN_SKY_EXPOSURE {
        return CropSchedule::NEVER;
    }
    let spec = crop.spec();
    let sow_day = sow_tick / DAY_TICKS;
    // Step 1: find the first day warm enough for germination within one full game year.
    let mut start_day = None;
    for d in sow_day..sow_day + YEAR_DAYS {
        let mean = climate.day_mean(y, d * DAY_TICKS + DAY_TICKS / 2) + temp_boost_tenths;
        if mean >= spec.sow_above_t {
            start_day = Some(d);
            break;
        }
    }
    let Some(start) = start_day else {
        return CropSchedule::NEVER;
    };
    let active_start_tick = if start == sow_day { sow_tick } else { start * DAY_TICKS };

    // Step 2: accumulate thermal time (GDD * sky_exposure) day by day until ripe or frost-killed.
    let target = u64::from(spec.gdd_tenths) * YEAR_DAYS * 1000;
    let sky = u64::from(sky_exposure.min(1000));
    let mut sum: u64 = 0;
    for d in start..start + YEAR_DAYS {
        let mean = climate.day_mean(y, d * DAY_TICKS + DAY_TICKS / 2) + temp_boost_tenths;
        if mean < spec.frost_t {
            return CropSchedule { active_start_tick, ripe_tick: 0, frost_tick: d * DAY_TICKS };
        }
        let excess = (mean - spec.base_t).max(0) as u64;
        sum += excess * REAL_DAYS * BIOLOGY_SPEED * sky;
        if sum >= target {
            return CropSchedule { active_start_tick, ripe_tick: (d + 1) * DAY_TICKS, frost_tick: 0 };
        }
    }
    CropSchedule { active_start_tick, ripe_tick: 0, frost_tick: 0 }
}

/// Computes harvest output `(main_items, straw_items)` for a field of `cells` cells, given average moisture factor
/// (`0..=1000`), soil factor (`0..=1000`), and recovery percentage (`HAND_RECOVERY_PCT` vs `100`).
pub fn harvest_yield(
    crop: CropId,
    cells: u16,
    moisture_factor: u32,
    soil_factor: u32,
    recovery_pct: u64,
) -> (u32, u32) {
    if cells == 0 {
        return (0, 0);
    }
    let spec = crop.spec();
    // Total kg of main harvest: cells * 225 m² / 10_000 m²/ha * ymax_kg_ha * factors.
    let raw_kg = u64::from(cells) * CELL_M2 * u64::from(spec.ymax_kg_ha);
    let scaled_kg = raw_kg * u64::from(moisture_factor.min(1000)) / 1000 * u64::from(soil_factor.min(1000)) / 1000;
    let recovered_kg = scaled_kg * recovery_pct / 100 / 10_000;
    let main_items = (recovered_kg / ITEM_KG).max(1) as u32;
    let straw_items = if spec.straw_tenths > 0 {
        let straw_kg = recovered_kg * u64::from(spec.straw_tenths) / 10;
        (straw_kg / ITEM_KG) as u32
    } else {
        0
    };
    (main_items, straw_items)
}
