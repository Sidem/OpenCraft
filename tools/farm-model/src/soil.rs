//! A field's soil, one record per field, stepped once a crop year. Nitrogen: a slow humus pool, a fast residue pool and
//! mineral N; the crop takes a share of the mineral N, the rest of what it leaves washes out over winter in part.
//! Phosphate and potash: an available pool the crop draws on, refilled slowly from a large reserve in the soil
//! minerals (weathering, slow release of fixed phosphate); neither washes out. Yield is the least of what
//! climate, N, P and K allow (Liebig's law of the minimum). Per hectare, kg.

use crate::crop::Crop;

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

#[derive(Clone, Copy, Default)]
pub struct Inputs {
    /// Mineral fertiliser (kg N, P2O5, K2O).
    pub n: f64,
    pub p: f64,
    pub k: f64,
    /// Cattle farmyard manure, tonnes fresh (RB209: 6.0 N, 3.2 P2O5, 9.4 K2O per tonne).
    pub fym_t: f64,
    /// Straw carted off (bedding) or ploughed back.
    pub straw_off: bool,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Year {
    pub yield_t: f64,
    pub uptake_n: f64,
    pub leached_n: f64,
    /// N carried off the field (grain, and straw if carted), and N that came in (air, fertiliser, manure, fixation).
    pub removed_n: f64,
    pub added_n: f64,
    pub limit: char,
}

pub struct Params {
    /// N from the air without legumes (rain, dust, free-living fixers), kg/ha/yr: the one number fitted to Broadbalk.
    pub deposit_n: f64,
    /// Share of the humus and residue pools that turns mineral each year.
    pub humus_rate: f64,
    pub fresh_rate: f64,
    /// Share of mineral N a crop can take up; share of what is left that washes out over winter.
    pub recovery: f64,
    pub leach: f64,
    /// Share of the reserves released into the available pools each year, and the share of each available pool a
    /// crop can take up in a year.
    pub release: f64,
    pub reach_p: f64,
    pub reach_k: f64,
}

pub const REAL: Params = Params {
    deposit_n: 0.0, // fitted
    humus_rate: 0.02,
    fresh_rate: 0.5,
    recovery: 0.7,
    leach: 0.5,
    release: 0.002,
    reach_p: 0.4,
    reach_k: 0.4,
};

impl Soil {
    pub fn new() -> Soil {
        Soil::virgin(2500.0)
    }

    /// Ground with `humus_n` kg/ha of organic N: old grassland or prairie holds far more than worn arable land.
    pub fn virgin(humus_n: f64) -> Soil {
        // Available pools at a middling soil index (higher under old grass), reserves in the minerals of the rooted
        // profile (kg P2O5, K2O per ha): assumed.
        let rich = humus_n > 2500.0;
        let (p, k) = if rich { (300.0, 500.0) } else { (150.0, 300.0) };
        Soil { humus_n, fresh_n: 0.0, mineral_n: 0.0, p, k, reserve_p: 6000.0, reserve_k: 20000.0 }
    }

    /// One crop year: inputs go on in spring, the crop grows and is harvested, the rest washes out over winter.
    pub fn year(&mut self, crop: &Crop, inp: Inputs, pr: &Params) -> Year {
        // Manure: about a tenth of its N is ready this year, the rest becomes humus; its P and K join the pools.
        let fym_n = inp.fym_t * 6.0;
        self.humus_n += fym_n * 0.9;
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

        let mut out = Year { added_n: pr.deposit_n + inp.n + fym_n + crop.fixes, ..Year::default() };
        if crop.fixes > 0.0 {
            // A legume ley feeds itself from the air; its cut herbage carries 60% of what it fixed off as forage, its
            // roots and stubble leave 40%.
            self.fresh_n += crop.fixes * 0.4;
            out.removed_n = crop.fixes * 0.6;
            let take_p = (crop.ymax * crop.p_per_t).min(self.p * pr.reach_p);
            let take_k = (crop.ymax * crop.k_per_t).min(self.k * pr.reach_k);
            self.p -= take_p;
            self.k -= take_k;
            out.yield_t = crop.ymax;
            out.limit = 'L';
        } else {
            let by_n = self.mineral_n * pr.recovery / crop.n_per_t;
            let by_p = self.p * pr.reach_p / crop.p_per_t;
            let by_k = self.k * pr.reach_k / crop.k_per_t;
            let y = crop.ymax.min(by_n).min(by_p).min(by_k);
            out.limit = if y == crop.ymax {
                'C'
            } else if y == by_n {
                'N'
            } else if y == by_p {
                'P'
            } else {
                'K'
            };
            let n = y * crop.n_per_t;
            self.mineral_n -= n;
            self.p -= y * crop.p_per_t;
            self.k -= y * crop.k_per_t;
            // The straw (and the N in it) goes back unless it is carted off.
            let straw_n = n * (1.0 - crop.n_in_product);
            if !inp.straw_off {
                self.fresh_n += straw_n;
            }
            out.removed_n = if inp.straw_off { n } else { n - straw_n };
            out.yield_t = y;
            out.uptake_n = n;
        }
        out.leached_n = self.mineral_n * pr.leach;
        self.mineral_n -= out.leached_n;
        out
    }

    pub fn total_n(&self) -> f64 {
        self.humus_n + self.fresh_n + self.mineral_n
    }
}
