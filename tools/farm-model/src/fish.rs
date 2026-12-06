//! Fish: one surplus-production stock per fishing ground (Schaefer: growth r·B·(1 − B/K) a real year), stepped once a
//! game day at biology k with daily Euler steps (as the engine would), every boat and platform on a ground sharing one
//! stock. Real units: tonnes of whole fish, km². The sea doesn't freeze, so stocks grow all year (no season curve).

use crate::climate::YEAR_DAYS;

/// A stock kind: intrinsic growth r a real year (within the CMSY prior ranges by resilience, Froese et al. 2017:
/// high 0.6–1.5, medium 0.2–0.8, low 0.05–0.5), the edible share of a whole fish (assumed) and its food energy
/// (USDA raw: Atlantic herring 158, Atlantic cod 82 kcal per 100 g).
pub struct Kind {
    pub name: &'static str,
    pub r: f64,
    pub edible: f64,
    pub kcal_kg: f64,
}

pub const OILY: Kind = Kind { name: "oily (herring)", r: 1.0, edible: 0.5, kcal_kg: 1580.0 };
pub const WHITE: Kind = Kind { name: "white (cod)", r: 0.5, edible: 0.4, kcal_kg: 820.0 };
pub const SLOW: Kind = Kind { name: "slow (low resilience)", r: 0.25, edible: 0.4, kcal_kg: 900.0 };

/// Sustainable yield of a shelf sea, t/km²/yr: North Sea landings about 2 Mt (ICES) over 575,000 km², with most
/// assessed stocks fished at or below F_MSY (ICES), so landings stand in for the surplus.
pub const SHELF_T_KM2: f64 = 3.5;
/// Fishmeal and fish oil from a tonne of raw fish (IFFO standard yields 22.5% and 4.8%).
pub const MEAL: f64 = 0.225;
pub const OIL: f64 = 0.048;

/// One ground: unfished biomass `k_t` and the stock now.
pub struct Ground {
    pub k_t: f64,
    pub b: f64,
}

impl Ground {
    /// A ground of `km2` holding a stock of `kind` whose MSY is the shelf yield.
    pub fn new(kind: &Kind, km2: f64) -> Self {
        let k_t = 4.0 * SHELF_T_KM2 * km2 / kind.r;
        Ground { k_t, b: k_t }
    }

    /// One game day: growth at biology `k`, then `boats` each taking `f_boat` of the stock a game year (fishing
    /// mortality). Managed: no catch while the stock is at or below half its unfished size (B_MSY), as a pen stops at
    /// its residual. Returns the day's catch in tonnes.
    pub fn day(&mut self, kind: &Kind, k: f64, boats: u32, f_boat: f64, managed: bool) -> f64 {
        let days = YEAR_DAYS as f64;
        self.b += kind.r * k / days * self.b * (1.0 - self.b / self.k_t);
        let want = f64::from(boats) * f_boat / days * self.b;
        let catch = if managed { want.min((self.b - self.k_t / 2.0).max(0.0)) } else { want };
        self.b -= catch;
        catch
    }
}

/// Game days for an unfished stock to grow from `from` to `to` of its unfished size at biology `k`.
pub fn recovery_days(kind: &Kind, k: f64, from: f64, to: f64) -> u32 {
    let mut g = Ground { k_t: 1.0, b: from };
    let mut d = 0;
    while g.b < to && d < 100_000 {
        g.day(kind, k, 0, 0.0, false);
        d += 1;
    }
    d
}

/// Catch a game year (share of the ground's MSY at k) and stock left (share of unfished) after `years` game years.
pub fn run(kind: &Kind, k: f64, boats: u32, f_boat: f64, managed: bool, years: u32) -> (f64, f64) {
    let mut g = Ground::new(kind, 1.0);
    let mut last = 0.0;
    for y in 0..years {
        let mut c = 0.0;
        for _ in 0..YEAR_DAYS {
            c += g.day(kind, k, boats, f_boat, managed);
        }
        if y == years - 1 {
            last = c;
        }
    }
    (last / (kind.r * k * g.k_t / 4.0), g.b / g.k_t)
}

/// Fish for a harbour that takes its meat share (25% of food energy) as fish: whole fish a real year, the sea it
/// needs at biology k (km² and a square's side in cells of `cell_m2`), fish crates a minute, and offal turned to meal.
pub struct Harbour {
    pub whole_t: f64,
    pub km2: f64,
    pub side: f64,
    pub crates_min: f64,
    pub meal_t: f64,
    pub oil_t: f64,
}

pub fn harbour(kind: &Kind, people: f64, k: f64, cell_m2: f64) -> Harbour {
    let kcal = people * 2500.0 * 365.0 * 0.25;
    let edible_kg = kcal / kind.kcal_kg;
    let whole_t = edible_kg / kind.edible / 1000.0;
    let km2 = whole_t / SHELF_T_KM2 / k;
    let offal = whole_t * (1.0 - kind.edible);
    Harbour {
        whole_t,
        km2,
        side: (km2 * 1e6 / cell_m2).sqrt(),
        crates_min: edible_kg / 20.0 / (YEAR_DAYS as f64 * 20.0),
        meal_t: offal * MEAL,
        oil_t: offal * OIL,
    }
}
