//! 7-pool Broadbalk soil nutrient model (`FARM-SOIL`), ported directly from `tools/farm-model/src/soil.rs`:
//!
//! - **Nitrogen (3 pools, kg N/ha):** slow organic `humus_n` (2%/crop mineralises), fast organic `fresh_n`
//!   (residues/legume roots/straw, 50%/crop mineralises), and plant-available `mineral_n` (up to 70% uptake by
//!   cereals, 50% of leftover washes out over winter — halved to 25% under a Cover Crop).
//! - **Phosphate & Potash (4 pools, kg P₂O₅ and K₂O/ha):** available `p` and `k` (up to 40% reachable per crop)
//!   refilled slowly (0.2%/crop) from large mineral reserves `reserve_p` and `reserve_k`; neither leaches.
//! - **Liebig's law of the minimum:** yield is the minimum of climate (`ymax`), N, P, and K.
//!
//! Invariants: pure deterministic IEEE-754 `f64` stepped once per harvested crop (never per tick). N mass budget
//! conserves to `< 1e-9 kg/ha` over 170 crop years.

use crate::item::{self, ItemId};

use super::crops::{CropId, CropSpec, CELL_M2, ITEM_KG};

/// Atmospheric N deposition (rain, dust, free-living fixers) in kg N/ha/yr: the single parameter fitted to
/// Broadbalk's unfertilised continuous wheat floor (`~1.00 t/ha` at year 170; Rothamsted measured 35–45 kg/ha/yr).
pub const DEPOSIT_N: f64 = 37.039_46;

/// Which factor currently limits a field's yield under Liebig's law of the minimum.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Limiting {
    #[default]
    Climate = 0,
    Nitrogen = 1,
    Phosphorus = 2,
    Potassium = 3,
    Legume = 4,
}

impl Limiting {
    pub const fn from_u8(v: u8) -> Option<Limiting> {
        match v {
            0 => Some(Limiting::Climate),
            1 => Some(Limiting::Nitrogen),
            2 => Some(Limiting::Phosphorus),
            3 => Some(Limiting::Potassium),
            4 => Some(Limiting::Legume),
            _ => None,
        }
    }
}

/// Seven nutrient pools per field (all in kg/ha).
#[derive(Clone, Copy, Debug)]
pub struct Soil {
    pub humus_n: f64,
    pub fresh_n: f64,
    pub mineral_n: f64,
    pub p: f64,
    pub k: f64,
    pub reserve_p: f64,
    pub reserve_k: f64,
}

impl PartialEq for Soil {
    fn eq(&self, other: &Self) -> bool {
        self.humus_n.to_bits() == other.humus_n.to_bits()
            && self.fresh_n.to_bits() == other.fresh_n.to_bits()
            && self.mineral_n.to_bits() == other.mineral_n.to_bits()
            && self.p.to_bits() == other.p.to_bits()
            && self.k.to_bits() == other.k.to_bits()
            && self.reserve_p.to_bits() == other.reserve_p.to_bits()
            && self.reserve_k.to_bits() == other.reserve_k.to_bits()
    }
}

impl Eq for Soil {}

impl Default for Soil {
    fn default() -> Self {
        Self::virgin_grassland()
    }
}

/// Fertiliser and residue inputs applied to a field before a crop cycle (kg/ha and fresh tonnes FYM/ha).
#[derive(Clone, Copy, Default, Debug)]
pub struct SoilInputs {
    /// Mineral or fast-acting nitrogen (kg N/ha).
    pub n: f64,
    /// Available phosphate (kg P₂O₅/ha).
    pub p: f64,
    /// Available potash (kg K₂O/ha).
    pub k: f64,
    /// Organic fresh-residue N (e.g. ploughed straw or organic meal, kg N/ha).
    pub fresh_n: f64,
    /// Cattle farmyard manure, tonnes fresh/ha (RB209: 6.0 N, 3.2 P₂O₅, 9.4 K₂O per tonne).
    pub fym_t: f64,
    /// True if straw is carted off (bedding/export) rather than ploughed back into `fresh_n`.
    pub straw_off: bool,
}

/// Summary of one stepped crop cycle on [`Soil`].
#[derive(Clone, Copy, Default, Debug)]
#[allow(dead_code)]
pub struct SoilYear {
    pub yield_t: f64,
    pub uptake_n: f64,
    pub leached_n: f64,
    /// N carried off the field (grain, and straw if carted) and N entering (air, fertiliser, manure, fixation).
    pub removed_n: f64,
    pub added_n: f64,
    pub limit: Limiting,
}

/// Rate constants matching `tools/farm-model/src/soil.rs` (`REAL`).
#[derive(Clone, Copy, Debug)]
pub struct SoilParams {
    pub deposit_n: f64,
    pub humus_rate: f64,
    pub fresh_rate: f64,
    pub recovery: f64,
    pub leach: f64,
    pub release: f64,
    pub reach_p: f64,
    pub reach_k: f64,
}

pub const REAL_PARAMS: SoilParams = SoilParams {
    deposit_n: DEPOSIT_N,
    humus_rate: 0.02,
    fresh_rate: 0.5,
    recovery: 0.7,
    leach: 0.5,
    release: 0.002,
    reach_p: 0.4,
    reach_k: 0.4,
};

impl Soil {
    /// Worn arable baseline (`2,500 kg/ha` humus N) used as the Broadbalk steady-state starting point.
    #[cfg(test)]
    pub const fn arable() -> Soil {
        Self::virgin(2500.0)
    }

    /// Rich newly-broken virgin grassland (`6,000 kg/ha` humus N → ~3.5 t/ha first harvest, sliding toward ~1 t/ha).
    pub const fn virgin_grassland() -> Soil {
        Self::virgin(6000.0)
    }

    /// Ground with `humus_n` kg/ha of organic N: old grassland holds richer available P and K than worn arable land.
    pub const fn virgin(humus_n: f64) -> Soil {
        let rich = humus_n > 2500.0;
        let (p, k) = if rich { (300.0, 500.0) } else { (150.0, 300.0) };
        Soil { humus_n, fresh_n: 0.0, mineral_n: 0.0, p, k, reserve_p: 6000.0, reserve_k: 20000.0 }
    }

    /// Total nitrogen across all three N pools (kg/ha), for mass-balance conservation checks.
    #[cfg(test)]
    #[inline]
    pub fn total_n(&self) -> f64 {
        self.humus_n + self.fresh_n + self.mineral_n
    }

    /// Preview of `(n_pct, p_pct, k_pct, limiting)` (`0..=100` each) against `crop` (or Wheat when fallow) including
    /// `inp` pending fertiliser, without mutating pools. Drives the 3-bar soil HUD and `LOGIC-CTRL` N/P/K sensors.
    pub fn preview_bars(&self, crop: Option<CropId>, inp: SoilInputs, pr: &SoilParams) -> (u8, u8, u8, Limiting) {
        let spec = crop.unwrap_or(CropId::Wheat).spec();
        let ymax_t = f64::from(spec.ymax_kg_ha) / 1000.0;
        let fym_n = inp.fym_t * 6.0;
        let est_humus = self.humus_n + fym_n * 0.9;
        let est_fresh = self.fresh_n + inp.fresh_n;
        let avail_n =
            self.mineral_n + est_humus * pr.humus_rate + est_fresh * pr.fresh_rate + pr.deposit_n + inp.n + fym_n * 0.1;
        let avail_p = self.p + inp.p + inp.fym_t * 3.2 + self.reserve_p * pr.release;
        let avail_k = self.k + inp.k + inp.fym_t * 9.4 + self.reserve_k * pr.release;

        let need_n = (ymax_t * spec.n_per_t).max(1.0);
        let need_p = (ymax_t * spec.p_per_t).max(1.0);
        let need_k = (ymax_t * spec.k_per_t).max(1.0);

        let n_ratio = if spec.fixes_n_kg > 0.0 { 1.0 } else { (avail_n * pr.recovery / need_n).clamp(0.0, 1.0) };
        let p_ratio = (avail_p * pr.reach_p / need_p).clamp(0.0, 1.0);
        let k_ratio = (avail_k * pr.reach_k / need_k).clamp(0.0, 1.0);

        let min_r = n_ratio.min(p_ratio).min(k_ratio);
        let limit = if min_r >= 0.999 {
            if spec.fixes_n_kg > 0.0 {
                Limiting::Legume
            } else {
                Limiting::Climate
            }
        } else if (n_ratio - min_r).abs() < 1e-9 && spec.fixes_n_kg == 0.0 {
            Limiting::Nitrogen
        } else if (p_ratio - min_r).abs() < 1e-9 {
            Limiting::Phosphorus
        } else {
            Limiting::Potassium
        };
        (
            (n_ratio * 100.0).round().clamp(0.0, 100.0) as u8,
            (p_ratio * 100.0).round().clamp(0.0, 100.0) as u8,
            (k_ratio * 100.0).round().clamp(0.0, 100.0) as u8,
            limit,
        )
    }

    /// Predicted soil yield factor in thousandths (`0..=1000`) for `crop` given current pools and pending inputs.
    pub fn preview_yield_factor(&self, crop: CropId, inp: SoilInputs, pr: &SoilParams) -> u32 {
        let mut copy = *self;
        let yr = copy.step_crop(crop.spec(), inp, pr);
        let ymax_t = (f64::from(crop.spec().ymax_kg_ha) / 1000.0).max(0.001);
        ((yr.yield_t / ymax_t) * 1000.0).round().clamp(0.0, 1000.0) as u32
    }

    /// Advances all 7 soil pools by one crop cycle (`tools/farm-model/src/soil.rs::Soil::year`).
    pub fn step_crop(&mut self, crop: &CropSpec, inp: SoilInputs, pr: &SoilParams) -> SoilYear {
        let ymax_t = f64::from(crop.ymax_kg_ha) / 1000.0;
        let fym_n = inp.fym_t * 6.0;
        self.humus_n += fym_n * 0.9;
        self.fresh_n += inp.fresh_n;
        self.p += inp.p + inp.fym_t * 3.2;
        self.k += inp.k + inp.fym_t * 9.4;

        let from_humus = self.humus_n * pr.humus_rate;
        let from_fresh = self.fresh_n * pr.fresh_rate;
        self.humus_n -= from_humus;
        self.fresh_n -= from_fresh;
        self.mineral_n += from_humus + from_fresh + pr.deposit_n + inp.n + fym_n * 0.1;

        let (rp, rk) = (self.reserve_p * pr.release, self.reserve_k * pr.release);
        self.reserve_p -= rp;
        self.reserve_k -= rk;
        self.p += rp;
        self.k += rk;

        let mut out =
            SoilYear { added_n: pr.deposit_n + inp.n + inp.fresh_n + fym_n + crop.fixes_n_kg, ..SoilYear::default() };

        if crop.fixes_n_kg > 0.0 {
            // Legumes (clover, soybeans) and N-fixing cover crops feed themselves from the air;
            // roots & stubble return 40% of fixed N to `fresh_n` while 60% leaves in harvested herbage/beans.
            self.fresh_n += crop.fixes_n_kg * 0.4;
            out.removed_n = crop.fixes_n_kg * 0.6;
            let take_p = (ymax_t * crop.p_per_t).min(self.p * pr.reach_p);
            let take_k = (ymax_t * crop.k_per_t).min(self.k * pr.reach_k);
            self.p -= take_p;
            self.k -= take_k;
            // Yield scales if P or K is severely short even on a legume.
            let p_frac = if crop.p_per_t > 0.0 { (take_p / (ymax_t * crop.p_per_t)).clamp(0.0, 1.0) } else { 1.0 };
            let k_frac = if crop.k_per_t > 0.0 { (take_k / (ymax_t * crop.k_per_t)).clamp(0.0, 1.0) } else { 1.0 };
            out.yield_t = ymax_t * p_frac.min(k_frac);
            out.limit = if p_frac < 0.999 && p_frac <= k_frac {
                Limiting::Phosphorus
            } else if k_frac < 0.999 {
                Limiting::Potassium
            } else {
                Limiting::Legume
            };
        } else {
            let by_n = if crop.n_per_t > 0.0 { self.mineral_n * pr.recovery / crop.n_per_t } else { ymax_t };
            let by_p = if crop.p_per_t > 0.0 { self.p * pr.reach_p / crop.p_per_t } else { ymax_t };
            let by_k = if crop.k_per_t > 0.0 { self.k * pr.reach_k / crop.k_per_t } else { ymax_t };
            let y = ymax_t.min(by_n).min(by_p).min(by_k).max(0.0);
            out.limit = if y == ymax_t {
                Limiting::Climate
            } else if y == by_n {
                Limiting::Nitrogen
            } else if y == by_p {
                Limiting::Phosphorus
            } else {
                Limiting::Potassium
            };
            let n = y * crop.n_per_t;
            self.mineral_n = (self.mineral_n - n).max(0.0);
            self.p = (self.p - y * crop.p_per_t).max(0.0);
            self.k = (self.k - y * crop.k_per_t).max(0.0);
            // Straw (and its N) returns to `fresh_n` unless carted off.
            let straw_n = n * (1.0 - crop.n_in_product);
            if !inp.straw_off {
                self.fresh_n += straw_n;
            }
            out.removed_n = if inp.straw_off { n } else { n - straw_n };
            out.yield_t = y;
            out.uptake_n = n;
        }

        // Winter leaching: 50% of remaining mineral N washes out (halved to 25% under a Cover Crop!).
        let leach = pr.leach * crop.leach_scale;
        out.leached_n = self.mineral_n * leach;
        self.mineral_n -= out.leached_n;
        out
    }
}

/// Nutrient delivery of one fertiliser item (in kg of N, P₂O₅, K₂O, and organic `fresh_n` per tonne of product,
/// matching `docs/specs/farm.md` sourced compositions; 1 inventory item = `ITEM_KG` = 10 kg).
#[derive(Clone, Copy, Debug)]
pub struct FertiliserSpec {
    pub item: ItemId,
    /// Fast mineral N (kg/t).
    pub n_kg_t: f64,
    /// Organic residue N entering `fresh_n` (kg/t).
    pub fresh_n_kg_t: f64,
    /// Available phosphate P₂O₅ (kg/t).
    pub p_kg_t: f64,
    /// Available potash K₂O (kg/t).
    pub k_kg_t: f64,
}

/// First-era & mid-game fertilisers usable by hand (`Action::Fertilize`) or loaded into a Farm Depot (`FARM-SOIL`).
/// Composition is real agronomic kg/tonne; boosted modestly in effective dose rate per item so hand-spreading
/// feels responsive on 1–64 cell plots while large 16×16 fields consume realistic stacks of straw, ash, and meal.
pub const FERTILISERS: &[FertiliserSpec] = &[
    // Wood ash (~0-1-5% P2O5/K2O, concentrated ×10 as dry kiln ash bags for playable K replenishment).
    FertiliserSpec { item: item::WOOD_ASH, n_kg_t: 0.0, fresh_n_kg_t: 0.0, p_kg_t: 100.0, k_kg_t: 500.0 },
    // Ploughed straw: organic fresh N + strong K2O + light P2O5 (OSU/PDA ratios).
    FertiliserSpec { item: item::STRAW, n_kg_t: 0.0, fresh_n_kg_t: 55.0, p_kg_t: 20.0, k_kg_t: 120.0 },
    // Soymeal organic N-rich press cake (~7% N, 1.5% P2O5, 2.2% K2O → strong N + P + K boost).
    FertiliserSpec { item: item::SOYMEAL, n_kg_t: 120.0, fresh_n_kg_t: 220.0, p_kg_t: 60.0, k_kg_t: 90.0 },
    // Farmyard Manure FYM (`FARM-STOCK`): balanced complete N + humus + P + K organic fertiliser (Broadbalk Row 4).
    FertiliserSpec { item: item::MANURE, n_kg_t: 80.0, fresh_n_kg_t: 260.0, p_kg_t: 110.0, k_kg_t: 180.0 },
    // Raw Sheep Wool fleece mulch/pellets (`FARM-STOCK`): real slow-release keratin nitrogen + potash mulch.
    FertiliserSpec { item: item::WOOL, n_kg_t: 40.0, fresh_n_kg_t: 240.0, p_kg_t: 15.0, k_kg_t: 65.0 },
    // Blue-ring Abattoir Bone Meal (`FOOD-DAIRY`): concentrated phosphate P₂O₅ + trace organic N.
    FertiliserSpec { item: item::BONE_MEAL, n_kg_t: 40.0, fresh_n_kg_t: 40.0, p_kg_t: 480.0, k_kg_t: 0.0 },
    // Blue-ring Abattoir Blood Meal (`FOOD-DAIRY`): concentrated fast & organic nitrogen fertiliser.
    FertiliserSpec { item: item::BLOOD_MEAL, n_kg_t: 340.0, fresh_n_kg_t: 360.0, p_kg_t: 15.0, k_kg_t: 10.0 },
    // Abattoir Hide (hydrolysed leather meal mulch): slow-release organic nitrogen + humus.
    FertiliserSpec { item: item::HIDE, n_kg_t: 50.0, fresh_n_kg_t: 260.0, p_kg_t: 10.0, k_kg_t: 10.0 },
];

/// Returns the fertiliser nutrient profile for `item`, if it can be spread onto farmland.
pub fn fertiliser_of_item(item: ItemId) -> Option<&'static FertiliserSpec> {
    FERTILISERS.iter().find(|f| f.item == item)
}

/// True if `item` can be applied to farmland as a fertiliser.
#[inline]
pub fn is_fertiliser(item: ItemId) -> bool {
    fertiliser_of_item(item).is_some()
}

/// Converts `count` items of `spec` spread over `cells` farmland cells into per-hectare `SoilInputs`.
pub fn items_to_ha_inputs(spec: &FertiliserSpec, count: u32, cells: u16) -> SoilInputs {
    let ha = (f64::from(cells.max(1)) * CELL_M2 as f64) / 10_000.0;
    let tonnes = (f64::from(count) * ITEM_KG as f64) / 1000.0;
    let t_per_ha = tonnes / ha;
    SoilInputs {
        n: spec.n_kg_t * t_per_ha,
        fresh_n: spec.fresh_n_kg_t * t_per_ha,
        p: spec.p_kg_t * t_per_ha,
        k: spec.k_kg_t * t_per_ha,
        fym_t: 0.0,
        straw_off: true,
    }
}
