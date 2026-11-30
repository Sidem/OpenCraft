//! A herd as age groups, never as animals: counts per game-day of age, stepped once a game day. Breeding females give
//! young at their yearly rate; the young needed to replace culled mothers are kept, the rest are sold for meat at their
//! sale age; mothers are culled after their working life. Feed follows growth (feed conversion) and upkeep.

use crate::climate::{R, YEAR_DAYS};

pub struct Species {
    pub name: &'static str,
    /// Young reared per breeding female per year; 0 = replacements hatched to order (layers).
    pub young_per_year: f64,
    /// Real days: first breeding (or first egg), the age young are sold, and a mother's working life.
    pub breed_age: f64,
    pub sell_age: f64,
    pub work_life: f64,
    /// Live weights (kg): at birth, at sale, an adult.
    pub birth_kg: f64,
    pub sell_kg: f64,
    pub adult_kg: f64,
    /// kg feed per kg live-weight gain while growing; kg feed per adult per real day.
    pub fcr: f64,
    pub adult_feed: f64,
    pub dressing: f64,
    /// Per adult per real day, averaged over the year: milk kg, eggs; wool kg per adult per year.
    pub milk: f64,
    pub eggs: f64,
    pub wool: f64,
    /// N in dung and urine per adult per real day (kg).
    pub manure_n: f64,
}

/// Dairy: OSU (DMI 21 kg/d, milk 30.5 kg/d), 305-day lactation in a 395-day calving interval (assumed), so per cow-day
/// over the year 30.5 × 305/395; calves 365/395 a year; heifers calve at 2 years and cows last 3 lactations (assumed);
/// bull and surplus heifer calves are reared for beef: FCR 6 to 600 kg at 600 days (FCR from Wikipedia/USDA, the
/// rest assumed); dressing dairy 59% (MSU: beef 62, dairy 3 lower). Manure N 0.4 kg/d (Cornell, agproud, PMC).
pub const DAIRY: Species = Species {
    name: "dairy",
    young_per_year: 365.0 / 395.0,
    breed_age: 730.0,
    sell_age: 600.0,
    work_life: 3.0 * 395.0,
    birth_kg: 40.0,
    sell_kg: 600.0,
    adult_kg: 650.0,
    fcr: 6.0,
    adult_feed: 21.0,
    dressing: 0.62,
    milk: 30.5 * 305.0 / 395.0,
    eggs: 0.0,
    wool: 0.0,
    manure_n: 0.4,
};
/// Suckler beef: a calf a cow most years (0.9, assumed), reared on grass and grain to 600 kg at 600 days (FCR 6, as
/// above), cows of 650 kg eating 12 kg DM/d (assumed) for 8 years; dressing 62% (MSU).
pub const BEEF: Species = Species {
    name: "beef",
    young_per_year: 0.9,
    breed_age: 730.0,
    sell_age: 600.0,
    work_life: 8.0 * 365.0,
    birth_kg: 40.0,
    sell_kg: 600.0,
    adult_kg: 650.0,
    fcr: 6.0,
    adult_feed: 12.0,
    dressing: 0.62,
    milk: 0.0,
    eggs: 0.0,
    wool: 0.0,
    manure_n: 0.25,
};
/// Pigs: 27.8 weaned per sow a year (AHDB), slaughter at 174 days (study of 4,574 pigs), FCR 3.28 (US grower-finisher
/// mean); 115 kg at slaughter, sow feed 3.3 kg/d, gilts bred at 240 days (UMD: about 8 months), 2.5 years' work assumed;
/// dressing 70% (MSU).
pub const PIGS: Species = Species {
    name: "pigs",
    young_per_year: 27.8,
    breed_age: 240.0,
    sell_age: 174.0,
    work_life: 2.5 * 365.0,
    birth_kg: 1.5,
    sell_kg: 115.0,
    adult_kg: 250.0,
    fcr: 3.28,
    adult_feed: 3.3,
    dressing: 0.70,
    milk: 0.0,
    eggs: 0.0,
    wool: 0.0,
    manure_n: 0.045,
};
/// Laying hens (Hy-Line Brown): 118 g feed a day, 329–343 eggs by 72 weeks; laying from 18 weeks; pullets eat about
/// 6.5 kg to 18 weeks (assumed). Kept to 72 weeks. Spent hens 1.8 kg at 71% (MSU broilers' dressing, assumed).
pub const LAYERS: Species = Species {
    name: "layers",
    young_per_year: 0.0,
    breed_age: 126.0,
    sell_age: 0.0,
    work_life: 504.0 - 126.0,
    birth_kg: 0.04,
    sell_kg: 0.0,
    adult_kg: 1.8,
    fcr: 6.5 / 1.76,
    adult_feed: 0.118,
    dressing: 0.71,
    milk: 0.0,
    eggs: 336.0 / (504.0 - 126.0),
    wool: 0.0,
    manure_n: 0.0016,
};
/// Sheep: 1.33 lambs reared per ewe (AHDB Farmbench), wool 4.4 kg greasy (AWI 4.3–4.6), dressing 50% (MSU); lambs sold
/// at 150 days and 40 kg, ewes 70 kg eating 1.6 kg DM/d, bred at 18 months, 5 years' work, FCR 5 (assumed).
pub const SHEEP: Species = Species {
    name: "sheep",
    young_per_year: 1.33,
    breed_age: 545.0,
    sell_age: 150.0,
    work_life: 5.0 * 365.0,
    birth_kg: 4.5,
    sell_kg: 40.0,
    adult_kg: 70.0,
    fcr: 5.0,
    adult_feed: 1.6,
    dressing: 0.50,
    milk: 0.0,
    eggs: 0.0,
    wool: 4.4,
    manure_n: 0.03,
};

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub feed: f64,
    pub milk: f64,
    pub eggs: f64,
    pub wool: f64,
    pub carcass: f64,
    pub live_sold: f64,
    pub manure_n: f64,
    pub head_sold: f64,
}

/// One age track: groups of `w` game days each; a day moves 1/w of each group on (exact when w = 1).
struct Track {
    v: Vec<f64>,
    w: f64,
}

impl Track {
    fn new(days: usize, groups: usize, fill: f64) -> Track {
        let n = days.min(groups).max(1);
        let w = days as f64 / n as f64;
        Track { v: vec![fill * w; n], w }
    }
    fn step(&mut self, inflow: f64) -> f64 {
        let mut carry = inflow;
        for g in self.v.iter_mut() {
            let out = *g / self.w;
            *g += carry - out;
            carry = out;
        }
        carry
    }
    fn sum(&self) -> f64 {
        self.v.iter().sum()
    }
    pub fn groups(&self) -> usize {
        self.v.len()
    }
}

pub struct Herd {
    pub sp: &'static Species,
    /// Young (sold at `sell_age`), kept replacements (until `breed_age`), mothers (until culled), by age.
    young: Track,
    kept: Track,
    mothers: Track,
    target: f64,
}

fn game_days(real: f64) -> usize {
    (real / R).round().max(1.0) as usize
}

impl Herd {
    /// A balanced herd of `target` mothers of every working age, with its young and replacements on the way (as a town
    /// would sell one), its tracks in at most `groups` age groups each.
    pub fn new(sp: &'static Species, target: f64, groups: usize) -> Herd {
        let life = game_days(sp.work_life);
        let need = target / life as f64;
        let born = target * sp.young_per_year * R / 365.0;
        Herd {
            sp,
            young: Track::new(game_days(sp.sell_age), groups, (born - need).max(0.0)),
            kept: Track::new(game_days(sp.breed_age), groups, need),
            mothers: Track::new(life, groups, need),
            target,
        }
    }

    /// A starter herd: `mothers` breeding females and nothing on the way, growing toward `target`.
    pub fn starter(sp: &'static Species, target: f64, mothers: f64, groups: usize) -> Herd {
        let life = game_days(sp.work_life);
        Herd {
            sp,
            young: Track::new(game_days(sp.sell_age), groups, 0.0),
            kept: Track::new(game_days(sp.breed_age), groups, 0.0),
            mothers: Track::new(life, groups, mothers / life as f64),
            target,
        }
    }

    pub fn mothers(&self) -> f64 {
        self.mothers.sum()
    }

    pub fn groups(&self) -> usize {
        self.young.groups() + self.kept.groups() + self.mothers.groups()
    }

    /// One game day.
    pub fn day(&mut self, t: &mut Tally) {
        let sp = self.sp;
        let m = self.mothers();
        // Births (or hatching to order): half the young are female; keep as many as replace a day's culls.
        // Replacements follow the culls, plus a tenth of any gap between the herd (mothers and those on the way, as
        // mother-equivalents) and its target, so a herd that lost mothers grows back.
        let kept_now = self.kept.sum() * game_days(sp.work_life) as f64 / game_days(sp.breed_age) as f64;
        let gap = self.target * 2.0 - m - kept_now;
        let need = (self.target / game_days(sp.work_life) as f64 + gap * 0.1 / game_days(sp.breed_age) as f64).max(0.0);
        let (keep, born) = if sp.young_per_year > 0.0 {
            let born = m * sp.young_per_year * R / 365.0;
            (need.min(born / 2.0), born)
        } else {
            (need, need)
        };
        // Kept replacements that reach breeding age join the mothers; the oldest mothers leave for meat.
        let ready = self.kept.step(keep);
        let culled = self.mothers.step(ready);
        t.carcass += culled * sp.adult_kg * sp.dressing;
        t.live_sold += culled * sp.adult_kg;
        t.head_sold += culled;
        // Young that reach sale age are sold.
        let sold = if sp.young_per_year > 0.0 { self.young.step(born - keep) } else { 0.0 };
        t.carcass += sold * sp.sell_kg * sp.dressing;
        t.live_sold += sold * sp.sell_kg;
        t.head_sold += sold;
        // Feed: growth by feed conversion for the young and the kept, upkeep for the mothers.
        let grow = |to_kg: f64, days: f64| (to_kg - sp.birth_kg) / days * sp.fcr * R;
        let young: f64 = self.young.sum();
        let kept: f64 = self.kept.sum();
        let kept_to = if sp.young_per_year > 0.0 { sp.adult_kg * 0.85 } else { sp.adult_kg };
        t.feed += young * grow(sp.sell_kg, sp.sell_age.max(1.0)) + kept * grow(kept_to, sp.breed_age);
        t.feed += m * sp.adult_feed * R;
        t.milk += m * sp.milk * R;
        t.eggs += m * sp.eggs * R;
        t.wool += m * sp.wool * R / 365.0;
        t.manure_n += (m + 0.5 * (young + kept)) * sp.manure_n * R;
    }

    /// Run `years` game years, returning the last year's tally and the mother count each year.
    pub fn run(&mut self, years: usize) -> (Tally, Vec<f64>) {
        let mut counts = Vec::new();
        let mut last = Tally::default();
        for _ in 0..years {
            let mut t = Tally::default();
            for _ in 0..YEAR_DAYS {
                self.day(&mut t);
            }
            counts.push(self.mothers());
            last = t;
        }
        (last, counts)
    }
}

/// Grazing on `ha` hectares growing `annual` t DM/ha a year (spring flush), by `cows` cows each eating `dmi` kg DM a day
/// and fed `conc` kg concentrate a year. Spring surplus over 3 t DM/ha is cut for silage (75% kept) and fed in winter.
/// Returns the share of the herd's forage need its own land met in the last year, and the end-of-year cover (kg DM/ha).
pub fn graze(cows_per_ha: f64, annual: f64, dmi: f64, conc: f64, years: usize) -> (f64, f64) {
    let (met, cover) = graze_plan(&|_| cows_per_ha, annual, dmi, conc, years);
    (*met.last().unwrap(), cover)
}

/// As `graze`, the stocking rate set year by year; the share fed each year.
pub fn graze_plan(stock: &dyn Fn(usize) -> f64, annual: f64, dmi: f64, conc: f64, years: usize) -> (Vec<f64>, f64) {
    graze_floor(stock, annual, dmi, conc, years, 600.0)
}

/// As `graze_plan`, hungry cows grazing down to `floor` kg DM/ha (600: overgrazing; 1,500: a managed pen that stops
/// at the residual and asks for bought feed instead).
pub fn graze_floor(stock: &dyn Fn(usize) -> f64, annual: f64, dmi: f64, conc: f64, years: usize, floor: f64) -> (Vec<f64>, f64) {
    let mut fed = Vec::new();
    // Share of the year's growth by season (spring, summer, autumn, winter): assumed, a temperate ryegrass curve.
    const SHARE: [f64; 4] = [0.42, 0.33, 0.20, 0.05];
    let mut cover = 2000.0_f64;
    let mut silage = 0.0_f64;
    for year in 0..years {
        let cows_per_ha = stock(year);
        let (mut need_sum, mut got_sum) = (0.0, 0.0);
        for d in 0..YEAR_DAYS as usize {
            let season = d / 9;
            let potential = annual * 1000.0 * SHARE[season] / 9.0;
            // Regrowth needs leaf: below 1,500 kg DM/ha it slows in proportion.
            cover += potential * (cover / 1500.0).min(1.0);
            let need = cows_per_ha * (dmi * 365.0 - conc) / YEAR_DAYS as f64;
            // Grazing takes the cover down to 1,500; then silage; then hungry cows graze on down to 600 (overgrazing).
            let mut got = (cover - 1500.0).clamp(0.0, need);
            cover -= got;
            let from_silage = silage.min(need - got);
            silage -= from_silage;
            got += from_silage;
            let deep = (cover - floor).clamp(0.0, need - got);
            cover -= deep;
            got += deep;
            if season < 2 && cover > 3000.0 {
                silage += (cover - 3000.0) * 0.75;
                cover = 3000.0;
            }
            need_sum += need;
            got_sum += got;
        }
        fed.push(got_sum / need_sum);
    }
    (fed, cover)
}
