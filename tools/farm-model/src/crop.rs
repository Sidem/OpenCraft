//! Crops: when they can be sown, how long they take by thermal time (growing degree days on the game's climate), and
//! what a tonne of their harvest takes out of the soil. Per hectare, real units.

use crate::climate::{day_mean_c, R, YEAR_DAYS};

pub struct Crop {
    pub name: &'static str,
    /// Base temperature (°C) and thermal time from sowing to harvest (°C·days, real days).
    pub base: f64,
    pub gdd: f64,
    /// Sown on the first day whose mean reaches this; killed by a day below `frost` before harvest.
    pub sow_above: f64,
    pub frost: f64,
    /// Yield with nothing short (t/ha of the main product).
    pub ymax: f64,
    /// Whole-crop uptake per tonne of main product (kg N, kg P2O5, kg K2O), and the share of N in the main product.
    pub n_per_t: f64,
    pub p_per_t: f64,
    pub k_per_t: f64,
    pub n_in_product: f64,
    /// Seed sown (kg/ha) and byproduct (straw) per tonne of product.
    pub seed: f64,
    pub straw_per_t: f64,
    /// N fixed from the air (kg/ha/yr) by a legume.
    pub fixes: f64,
}

/// Wheat: N 25 kg/t grain (SDSU) + straw 1.3 t/t (SDSU) at 5.5 kg N/t (OSU) = 32; P2O5 7.0, K2O 10.5 grain+straw (PDA);
/// seed 175 kg/ha = 350 seeds/m² × 50 mg (Teagasc, AHDB). Thermal time 1,700 °C·d base 0: assumed.
pub const WHEAT: Crop = Crop {
    name: "wheat",
    base: 0.0,
    gdd: 1700.0,
    sow_above: 6.0,
    frost: -4.0,
    ymax: 8.0,
    n_per_t: 32.0,
    p_per_t: 7.0,
    k_per_t: 10.5,
    n_in_product: 25.0 / 32.0,
    seed: 175.0,
    straw_per_t: 1.3,
    fixes: 0.0,
};
/// Maize: base 10 °C, 1,500 °C·d (2,700 °F·d) assumed; nutrient rows assumed.
pub const MAIZE: Crop = Crop {
    name: "maize",
    base: 10.0,
    gdd: 1500.0,
    sow_above: 12.0,
    frost: 0.0,
    ymax: 10.0,
    n_per_t: 22.0,
    p_per_t: 8.0,
    k_per_t: 18.0,
    n_in_product: 0.65,
    seed: 25.0,
    straw_per_t: 1.0,
    fixes: 0.0,
};
/// Red clover ley: fixes N (NZ mean 185 for white clover; 150 taken under cutting, which cuts fixation).
pub const CLOVER: Crop = Crop {
    name: "clover",
    base: 5.0,
    gdd: 900.0,
    sow_above: 7.0,
    frost: -6.0,
    ymax: 8.0,
    n_per_t: 0.0,
    p_per_t: 6.0,
    k_per_t: 25.0,
    n_in_product: 0.0,
    seed: 12.0,
    straw_per_t: 0.0,
    fixes: 150.0,
};

/// Winter wheat (what Broadbalk grows): sown in autumn once the day mean falls to 12 °C, hardy to -15 °C, thermal
/// time 2,400 °C·d base 0 (assumed). Same uptake rows as spring wheat.
pub const WINTER_WHEAT: Crop = Crop { name: "winter wheat", gdd: 2400.0, sow_above: 12.0, frost: -15.0, ..WHEAT };
/// Spring barley: 1,400 °C·d base 0, 6.5 t/ha best (assumed).
pub const BARLEY: Crop = Crop { name: "barley", gdd: 1400.0, sow_above: 5.0, ymax: 6.5, ..WHEAT };

pub struct Season {
    pub sow: u64,
    pub harvest: u64,
}

/// Harvests a year and the longest wait between two (game days), with growth `speed` times the calendar's, crops
/// sown again the day after harvest whenever it is warm enough; a frost before ripening loses the crop. Second year.
pub fn cycles(crop: &Crop, warmth: i32, speed: f64) -> (u32, u64) {
    let (mut growing, mut sum, mut harvests, mut last, mut gap) = (false, 0.0, 0u32, 0u64, 0u64);
    for d in 0..YEAR_DAYS * 3 {
        let t = day_mean_c(warmth, d);
        if !growing && t >= crop.sow_above {
            // Sown today; today's warmth counts, as in `season`.
            growing = true;
            sum = 0.0;
        }
        if growing {
            if t < crop.frost {
                growing = false;
                continue;
            }
            sum += (t - crop.base).max(0.0) * R * speed;
            if sum >= crop.gdd {
                growing = false;
                if d >= YEAR_DAYS {
                    if d < 2 * YEAR_DAYS {
                        harvests += 1;
                    }
                    gap = gap.max(d - last);
                }
                last = d;
            }
        }
    }
    (harvests, gap)
}

/// The first season `crop` completes at climate `warmth`, or None if it can't ripen. A crop sown in autumn (winter
/// wheat: `frost` below -10) waits for the year's second half and sows once the day mean has fallen to `sow_above`.
pub fn season(crop: &Crop, warmth: i32) -> Option<Season> {
    let autumn = crop.frost < -10.0;
    let sow = if autumn {
        (YEAR_DAYS / 2..YEAR_DAYS).find(|&d| day_mean_c(warmth, d) <= crop.sow_above)?
    } else {
        (0..YEAR_DAYS).find(|&d| day_mean_c(warmth, d) >= crop.sow_above)?
    };
    let mut sum = 0.0;
    for d in sow..sow + YEAR_DAYS {
        let t = day_mean_c(warmth, d);
        if t < crop.frost {
            return None;
        }
        sum += (t - crop.base).max(0.0) * R;
        if sum >= crop.gdd {
            return Some(Season { sow, harvest: d + 1 });
        }
    }
    None
}
