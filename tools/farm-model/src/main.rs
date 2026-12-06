//! OpenCraft farming model: crops on the game's calendar and climate, soil fitted to Broadbalk, herds as age groups,
//! grazing, a ratio solver for town food, and the core cost of two designs. `cargo run --release`.

mod bench;
mod climate;
mod crop;
mod fish;
mod herd;
mod soil;

/// Ground one field, pasture or fishing-ground cell stands for (user, 2026-12-05: a city's land in 64×64 cells).
const CELL_M2: f64 = 225.0;

use climate::{CLIMATES, R};
use crop::{cycles, season, BARLEY, CLOVER, MAIZE, WHEAT, WINTER_WHEAT};
use herd::{graze, graze_floor, graze_plan, Herd, Tally, BEEF, DAIRY, LAYERS, PIGS, SHEEP};
use soil::{Inputs, Params, Soil, REAL};

struct Check {
    name: &'static str,
    got: f64,
    want: f64,
    tol: f64,
    kind: &'static str,
    source: &'static str,
}

fn main() {
    let mut checks: Vec<Check> = Vec::new();

    // 1. The crop calendar on the game's climate.
    println!("== 1. Crop calendar (game days; a day = 20 min of play, {R:.1} real days)");
    for (name, warmth) in CLIMATES {
        let mut line = format!("{name:>10} mean {:>5.1}°C:", climate::day_mean_c(warmth, 0) / 2.0 + climate::day_mean_c(warmth, 18) / 2.0);
        for c in [&WINTER_WHEAT, &WHEAT, &BARLEY, &MAIZE, &CLOVER] {
            match season(c, warmth) {
                Some(s) => line += &format!("  {} sow d{} ripe d{} ({} d, {:.1} h)", c.name, s.sow, s.harvest, s.harvest - s.sow, (s.harvest - s.sow) as f64 / 3.0),
                None => line += &format!("  {} never ripens", c.name),
            }
        }
        println!("{line}");
    }
    // Biology speed: harvests a year and the longest wait between two, temperate and cool, re-sowing when warm.
    println!("biology speed k (growth k× the calendar): spring wheat harvests a year / longest gap in game days");
    for k in [1.0, 2.0, 4.0, 6.0, 8.0] {
        let (h_t, g_t) = cycles(&WHEAT, 0, k);
        let (h_c, g_c) = cycles(&WHEAT, -200, k);
        let w = season(&WHEAT, 0).unwrap();
        println!(
            "  k={k}: temperate {h_t} a year, gap {g_t} d (store {:.0}% of a year) | cool {h_c} a year, gap {g_c} d | first harvest {:.1} h after sowing",
            g_t as f64 / 36.0 * 100.0,
            (w.harvest - w.sow) as f64 / k / 3.0
        );
    }
    let w = season(&WHEAT, 0).unwrap();
    checks.push(Check {
        name: "temperate wheat sowing→harvest (real days)",
        got: (w.harvest - w.sow) as f64 * R,
        want: 120.0,
        tol: 0.25,
        kind: "emergent",
        source: "spring wheat 100–140 days (general agronomy; assumed thermal time)",
    });

    // 2. Soil: fit the one free number (N from the air) to Broadbalk's unfertilised plot, then test the others.
    println!("\n== 2. Soil (per ha, 170 years each, mean of the last 20)");
    let run = |pr: &Params, plan: &dyn Fn(usize) -> (&'static crop::Crop, Inputs), years: usize| {
        let mut s = Soil::new();
        let n0 = s.total_n();
        let (mut add, mut rem, mut leach) = (0.0, 0.0, 0.0);
        let mut ys = Vec::new();
        for y in 0..years {
            let (c, i) = plan(y);
            let o = s.year(c, i, pr);
            add += o.added_n;
            rem += o.removed_n;
            leach += o.leached_n;
            ys.push((c.name, o));
        }
        let balance = n0 + add - rem - leach - s.total_n();
        (ys, balance, s)
    };
    let tail = |ys: &[(&str, soil::Year)], crop: &str, k: usize| {
        let v: Vec<f64> = ys.iter().rev().filter(|(n, _)| *n == crop).take(k).map(|(_, y)| y.yield_t).collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    let none = Inputs { straw_off: true, ..Inputs::default() };
    let npk = Inputs { n: 192.0, p: 65.0, k: 90.0, straw_off: true, fym_t: 0.0 };
    let fym = Inputs { fym_t: 35.0, straw_off: true, ..Inputs::default() };
    let n_only = Inputs { n: 192.0, straw_off: true, ..Inputs::default() };
    let (mut lo, mut hi) = (0.0, 100.0);
    for _ in 0..50 {
        let mid = (lo + hi) / 2.0;
        let pr = Params { deposit_n: mid, ..REAL };
        let (ys, _, _) = run(&pr, &|_| (&WHEAT, none), 170);
        if tail(&ys, "wheat", 20) < 1.0 { lo = mid } else { hi = mid }
    }
    let pr = Params { deposit_n: lo, ..REAL };
    println!("fitted: N from the air = {lo:.1} kg/ha/yr (Rothamsted deposition was ~35–45 in the 1980s)");
    let (y_none, b0, _) = run(&pr, &|_| (&WHEAT, none), 170);
    let (y_npk, b1, _) = run(&pr, &|_| (&WHEAT, npk), 170);
    let (y_fym, b2, _) = run(&pr, &|_| (&WHEAT, fym), 170);
    let (y_rot, b3, _) = run(&pr, &|y| if y % 2 == 0 { (&CLOVER, none) } else { (&WHEAT, none) }, 170);
    let (y_n, b4, _) = run(&pr, &|_| (&WHEAT, n_only), 170);
    let c_none = tail(&y_none, "wheat", 20);
    let c_npk = tail(&y_npk, "wheat", 20);
    let c_fym = tail(&y_fym, "wheat", 20);
    let c_rot = tail(&y_rot, "wheat", 10);
    let n_early: f64 = y_n[5..15].iter().map(|(_, y)| y.yield_t).sum::<f64>() / 10.0;
    let n_late = tail(&y_n, "wheat", 20);
    let leach_npk: f64 = y_npk[150..].iter().map(|(_, y)| y.leached_n).sum::<f64>() / 20.0;
    let leach_none: f64 = y_none[150..].iter().map(|(_, y)| y.leached_n).sum::<f64>() / 20.0;
    let lim = |ys: &[(&str, soil::Year)]| ys.last().map(|(_, y)| y.limit).unwrap_or('?');
    println!("unfertilised {c_none:.2} t/ha [{}]  NPK 192 {c_npk:.2} [{}]  FYM 35 t {c_fym:.2} [{}]", lim(&y_none), lim(&y_npk), lim(&y_fym));
    println!("clover-wheat rotation, no inputs: wheat {c_rot:.2}  (×{:.2} of continuous)", c_rot / c_none);
    println!("N only: years 5–15 {n_early:.2} → last 20 {n_late:.2} [{}]", lim(&y_n));
    let n_only_curve: Vec<String> = [0, 10, 25, 50, 100, 169].iter().map(|&i| format!("y{}:{:.1}{}", i + 1, y_n[i].1.yield_t, y_n[i].1.limit)).collect();
    println!("N only over time: {}", n_only_curve.join(" "));
    println!("leaching: NPK {leach_npk:.0}, none {leach_none:.0} kg N/ha/yr");
    let worst = [b0, b1, b2, b3, b4].iter().fold(0.0_f64, |a, b| a.max(b.abs()));
    println!("N balance error over 170 years, worst of five plans: {worst:.2e} kg/ha");
    // FYM build-up: years to 80% of the long-run gain, at the real humus rate and ten times it (game).
    let ramp = |rate: f64| {
        let p = Params { humus_rate: rate, ..pr };
        let (ys, _, _) = run(&p, &|_| (&WHEAT, fym), 170);
        let end = tail(&ys, "wheat", 20);
        let start = ys[0].1.yield_t;
        ys.iter().position(|(_, y)| y.yield_t >= start + 0.8 * (end - start)).unwrap_or(999)
    };
    println!("FYM: years to 80% of its long-run yield: {} crops", ramp(0.02));
    // Virgin ground: old grassland (humus N 6,000 kg/ha, assumed) cropped with nothing added, game humus rate.
    {
        let mut s = Soil::virgin(6000.0);
        let ys: Vec<soil::Year> = (0..170).map(|_| s.year(&WHEAT, none, &pr)).collect();
        let pts: Vec<String> = [0, 4, 9, 24, 49, 99, 169].iter().map(|&i| format!("c{}:{:.1}{}", i + 1, ys[i].yield_t, ys[i].limit)).collect();
        println!("virgin grassland, unfertilised, by crop: {}", pts.join(" "));
    }
    let soil_src ="Broadbalk, Rothamsted guides 1991/2012 (e-RA)";
    checks.push(Check { name: "unfertilised continuous wheat t/ha (fitted)", got: c_none, want: 1.0, tol: 0.05, kind: "fitted", source: soil_src });
    checks.push(Check { name: "NPK continuous wheat t/ha", got: c_npk, want: 6.5, tol: 0.2, kind: "emergent", source: soil_src });
    checks.push(Check { name: "FYM continuous wheat t/ha", got: c_fym, want: 6.5, tol: 0.2, kind: "emergent", source: soil_src });
    checks.push(Check { name: "rotation ÷ continuous, unfertilised", got: c_rot / c_none, want: 2.6 / 1.2, tol: 0.25, kind: "emergent", source: soil_src });
    checks.push(Check { name: "N leached under NPK, kg/ha/yr", got: leach_npk, want: 31.0, tol: 0.7, kind: "emergent", source: "NZ FAR, SRUC, lysimeters, N-LES: 10–52" });

    // 3. Herds: ten game years each, exact by day and in 5 age groups.
    println!("\n== 3. Herds (20 mothers, 10 game years; per mother per year in the last year)");
    let mut herd_rows = Vec::new();
    for sp in [&DAIRY, &BEEF, &PIGS, &LAYERS, &SHEEP] {
        let mut exact = Herd::new(sp, 20.0, usize::MAX);
        let (te, counts) = exact.run(10);
        let mut coarse = Herd::new(sp, 20.0, 5);
        let (tc, _) = coarse.run(10);
        let drift = counts[2..].iter().fold(0.0_f64, |a, c| a.max((c - 20.0).abs() / 20.0));
        let per = |t: &Tally, v: f64| v / 20.0 + 0.0 * t.feed;
        println!(
            "{:>7}: groups {:>3} | milk {:>6.0} kg  eggs {:>4.0}  wool {:>4.1} kg  carcass {:>6.1} kg  feed {:>6.0} kg  feed/carcass {:>5.2}  manure N {:>5.1} kg | mothers drift {:.1}% | 5 groups vs exact: carcass {:+.1}%, feed {:+.1}%",
            sp.name, exact.groups(), per(&te, te.milk), per(&te, te.eggs), per(&te, te.wool), per(&te, te.carcass), per(&te, te.feed),
            te.feed / te.carcass.max(1e-9), per(&te, te.manure_n), drift * 100.0,
            (tc.carcass / te.carcass - 1.0) * 100.0, (tc.feed / te.feed - 1.0) * 100.0
        );
        herd_rows.push((sp.name, te));
    }
    println!("growing from 2 mothers to 20 (game years to 18 mothers; hours of play at 12 h a year), exact vs 5 groups:");
    for sp in [&DAIRY, &BEEF, &PIGS, &LAYERS, &SHEEP] {
        let grow = |groups: usize| {
            let mut h = Herd::starter(sp, 20.0, 2.0, groups);
            let mut t = Tally::default();
            for d in 0..36 * 40 {
                h.day(&mut t);
                if h.mothers() >= 18.0 {
                    return d as f64 / 36.0;
                }
            }
            f64::INFINITY
        };
        let (a, b) = (grow(usize::MAX), grow(5));
        println!("{:>7}: {a:.1} y ({:.0} h) vs {b:.1} y ({:+.0}%)", sp.name, a * 12.0, (b / a - 1.0) * 100.0);
    }
    let t = |n: &str| herd_rows.iter().find(|(m, _)| *m == n).unwrap().1;
    checks.push(Check { name: "milk per cow-year, kg", got: t("dairy").milk / 20.0, want: 30.5 * 305.0 * 365.0 / 395.0, tol: 0.02, kind: "input", source: "OSU 30.5 kg/d; 305-d lactation" });
    checks.push(Check { name: "eggs per hen, 18 to 72 weeks", got: t("layers").eggs / 20.0 * 378.0 / 365.0, want: 336.0, tol: 0.03, kind: "input", source: "Hy-Line Brown 329–343 to 72 wk" });
    checks.push(Check { name: "dairy-beef share of a cow's carcass output, kg/yr", got: t("dairy").carcass / 20.0, want: (365.0 / 395.0 - 1.0 / 3.0 * 365.0 / 395.0) * 600.0 * 0.62 + 650.0 * 0.62 / 3.0 * 365.0 / 395.0, tol: 0.15, kind: "consistency", source: "derived from the inputs above (a consistency check, not a source)" });
    checks.push(Check { name: "pig system feed per kg carcass", got: t("pigs").feed / t("pigs").carcass, want: 3.28 / 0.70 * 1.15, tol: 0.2, kind: "emergent", source: "FCR 3.28 (US), dressing 70% (MSU), +15% for the sow (assumed)" });
    checks.push(Check { name: "wool per ewe-year, kg", got: t("sheep").wool / 20.0, want: 4.4, tol: 0.05, kind: "input", source: "AWI 4.31–4.59 kg greasy" });

    // 4. Grazing.
    println!("\n== 4. Grazing (14 t DM/ha/yr, 500 kg concentrate a cow; share of forage from own land)");
    for (label, dmi) in [("grass-fed cow, 14.5 kg DM/d (assumed)", 14.5), ("high-yield cow, 21 kg DM/d (OSU)", 21.0)] {
        let mut line = format!("{label:>40}:");
        let mut best = 0.0;
        for s in [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0] {
            let (met, cover) = graze(s, 14.0, dmi, 500.0, 10);
            line += &format!("  {s}/ha {:.0}% (cover {:.0})", met * 100.0, cover);
            if met >= 0.97 { best = s; }
        }
        println!("{line}  → most self-fed: {best}/ha");
        if dmi == 14.5 {
            checks.push(Check { name: "cows per ha fed by 14 t DM/ha", got: best, want: 2.5, tol: 0.2, kind: "emergent", source: "Teagasc: 14 t DM/ha → 2.5 cows/ha with 500 kg conc." });
        }
    }

    let (fed, _) = graze_plan(&|y| if y < 3 { 3.0 } else { 2.0 }, 14.0, 14.5, 500.0, 5);
    let pct: Vec<String> = fed.iter().map(|f| format!("{:.0}%", f * 100.0)).collect();
    println!("overstocked at 3/ha for 3 years, then 2/ha: fed {}", pct.join(" "));
    let (fed, cover) = graze_floor(&|y| if y < 3 { 3.0 } else { 2.0 }, 14.0, 14.5, 500.0, 5, 1500.0);
    let pct: Vec<String> = fed.iter().map(|f| format!("{:.0}%", f * 100.0)).collect();
    println!("same, managed pen (never below 1,500): fed from own land {} (end cover {cover:.0})", pct.join(" "));

    // 5. Food for towns.
    let rows: Vec<(&str, Tally)> = herd_rows.iter().map(|(n, t)| (*n, *t)).collect();
    solver(&rows, c_npk, 1.0);
    let towns = solver(&rows, c_npk, 6.0);

    // 6. Cost.
    println!("\n== 6. Core cost of one game year (2.59 M ticks)");
    let ticks = bench::years_ticks(1);
    for (fields, side) in [(16, 32), (64, 64), (256, 64)] {
        let c = bench::per_cell(fields, side, ticks);
        println!(
            "per cell : {fields:>3} fields of {side}×{side} ({:>7} cells): {:>7.1} ns/tick, {:>8} block edits, {:>7} chunk remeshes, {:>7} timers at once (engine cap 4,096)",
            fields * side * side, c.ns_per_tick, c.edits, c.remeshes, c.peak_timers
        );
    }
    for groups in [usize::MAX, 5] {
        let (c, _) = bench::per_field(256, 64, ticks, groups);
        println!("per field: 256 fields + 64 pens (groups {}): {:>6.1} ns/tick, 0 edits, 0 remeshes while growing", if groups == usize::MAX { "by day".into() } else { groups.to_string() }, c.ns_per_tick);
    }
    let (fb, hb) = bench::saved_bytes(5 * 3);
    println!("saved: a field {fb} B, a herd in 3 tracks of 5 groups {hb} B (by day, a dairy herd would hold {} groups)", Herd::new(&DAIRY, 20.0, usize::MAX).groups());

    // 7. Fish.
    println!("\n== 7. Fish (Schaefer stock per ground, MSY at the shelf's {} t/km²/yr, biology k = 6)", fish::SHELF_T_KM2);
    for kind in [&fish::OILY, &fish::WHITE, &fish::SLOW] {
        let (a, b) = (fish::recovery_days(kind, 6.0, 0.1, 0.5), fish::recovery_days(kind, 6.0, 0.1, 0.9));
        println!("{:>22} r {:.2}: closed at 10% of unfished, back to half in {a} game days ({:.1} h), to 90% in {b} d ({:.1} h)", kind.name, kind.r, f64::from(a) / 3.0, f64::from(b) / 3.0);
    }
    // Each boat or platform fishes a quarter of F_MSY, so four of them take the MSY.
    let f_boat = fish::WHITE.r * 6.0 / 2.0 / 4.0;
    println!("white fish, boats each at F_MSY/4, after 10 game years: catch a year as share of MSY, stock as share of unfished");
    for boats in [1, 2, 4, 6, 8, 16] {
        let (oc, ob) = fish::run(&fish::WHITE, 6.0, boats, f_boat, false, 10);
        let (mc, mb) = fish::run(&fish::WHITE, 6.0, boats, f_boat, true, 10);
        println!("  {boats:>2} boats: open {:>4.0}% (stock {:>3.0}%) | managed {:>4.0}% (stock {:>3.0}%) | managed per boat {:>4.0}%", oc * 100.0, ob * 100.0, mc * 100.0, mb * 100.0, mc * 100.0 / f64::from(boats));
        if boats == 16 {
            checks.push(Check { name: "managed ground, 16 boats: catch ÷ MSY", got: mc, want: 1.0, tol: 0.05, kind: "consistency", source: "Schaefer: MSY = rK/4 at B = K/2" });
        }
    }
    let side = 128.0;
    let km2 = side * side * CELL_M2 / 1e6;
    let msy_t = fish::SHELF_T_KM2 * km2 * 6.0;
    println!("a ground of {side}×{side} cells ({km2:.2} km²) yields {msy_t:.0} t whole fish a game year at MSY: white {:.1}, oily {:.1} fish crates (20 kg) a minute",
        msy_t * fish::WHITE.edible * 50.0 / 720.0, msy_t * fish::OILY.edible * 50.0 / 720.0);
    println!("harbours taking their meat share (25% of food energy) as fish, k = 6, cells of {CELL_M2} m²:");
    for (stage, people) in &towns {
        let w = fish::harbour(&fish::WHITE, *people, 6.0, CELL_M2);
        let o = fish::harbour(&fish::OILY, *people, 6.0, CELL_M2);
        println!("  {stage:>8} {people:>5.0}: white {:>5.0} t/yr, {:>5.1} km² = {:>4.0}² cells, {:>4.1} crates/min, offal → meal {:>4.0} t, oil {:>3.0} t | oily {:>4.0} t/yr, {:>4.1} km² = {:>4.0}²",
            w.whole_t, w.km2, w.side, w.crates_min, w.meal_t, w.oil_t, o.whole_t, o.km2, o.side);
    }
    checks.push(Check { name: "shelf sustainable yield, t/km²/yr", got: fish::SHELF_T_KM2, want: 3.5, tol: 0.25, kind: "input", source: "North Sea ~2 Mt (ICES) over 575,000 km²" });
    checks.push(Check { name: "fishmeal per t raw fish", got: fish::MEAL, want: 0.225, tol: 0.05, kind: "input", source: "IFFO standard yield 22.5% (oil 4.8%)" });

    // The ledger.
    println!("\n== Ledger");
    let mut pass = [0, 0];
    for c in &checks {
        let err = (c.got - c.want) / c.want;
        let ok = err.abs() <= c.tol;
        if c.kind == "emergent" {
            pass[usize::from(ok)] += 1;
        }
        println!("{} {:<46} got {:>8.2} want {:>8.2} ({:+.0}%, ±{:.0}%) [{}] {}", if ok { "ok  " } else { "FAIL" }, c.name, c.got, c.want, err * 100.0, c.tol * 100.0, c.kind, c.source);
    }
    println!("emergent checks: {} pass, {} fail", pass[1], pass[0]);
}

/// Land, herds, items and storage to feed a town, calendar-true.
fn solver(herds: &[(&str, Tally)], wheat_t_ha: f64, k: f64) -> Vec<(&'static str, f64)> {
    // Biology k times the calendar: crops ripen k times sooner (more harvests in the warm season, none in winter);
    // herds give k times as much per game day, so k times fewer animals (and their grass) feed the same town.
    let (h1, _) = cycles(&WHEAT, 0, 1.0);
    let (hk, gap) = cycles(&WHEAT, 0, k);
    let crop_gain = if k == 1.0 { 1.0 } else { f64::from(hk) / f64::from(h1) };
    let store_share = if k == 1.0 { 1.0 } else { gap as f64 / 36.0 };
    println!("\n== 5. Feeding towns, biology {k}× the calendar (land for crops ÷{crop_gain:.1}, herds ÷{k}; grain store {:.0}% of a year)", store_share * 100.0);
    // Diet by energy (assumed, a rounded European plate): bread 55%, dairy 15%, pork 12%, beef 8%, eggs 5%, lamb 5%.
    // kcal/kg (assumed, USDA-like): bread 2,650, milk 640, pork 2,600, beef 2,500, eggs 1,430, lamb 2,800 (carcass).
    // 2,500 kcal a person a real day; flour 75% of grain (ASBE 72–76%), bread 1.45 kg per kg flour (assumed).
    const KCAL: f64 = 2500.0;
    let per = |n: &str| herds.iter().find(|(m, _)| *m == n).unwrap().1;
    let (dairy, beef_h, pigs, layers, sheep) = (per("dairy"), per("beef"), per("pigs"), per("layers"), per("sheep"));
    let wheat_per_bread = 1.0 / (1.45 * 0.75);
    // Grain land per kg: yield less seed.
    let grain_kg_ha = wheat_t_ha * 1000.0 - WHEAT.seed;
    // Pasture per head from the grazing runs: the OSU cow 1.5/ha; a suckler cow at 12 kg DM/d and ewes by the same
    // forage maths (assumed: 12 → about 3/ha, ewes at 1.6 → about 20/ha).
    let cows_per_ha = 1.5;
    let sucklers_per_ha = 3.0;
    let ewes_per_ha = 20.0;
    // Food items a person eats a minute of play, to size towns so food is a third of today's upkeep.
    let items_per_person_min = {
        let kcal_yr = KCAL * 365.0;
        let kg = kcal_yr * 0.55 / 2650.0 / 10.0 + kcal_yr * 0.15 / 640.0 / 20.0 + kcal_yr * 0.25 / 2600.0 / 20.0;
        let eggs = kcal_yr * 0.05 / 1430.0 / 0.062 / 30.0;
        (kg + eggs) / (36.0 * 20.0)
    };
    let upkeep = [20.0, 60.0, 150.0, 300.0, 600.0];
    let names = ["camp", "hamlet", "village", "town", "city"];
    println!("a person eats {:.4} food items a minute of play; towns sized so food is 1/3 of upkeep", items_per_person_min);
    println!("{:>8} {:>6} | {:>8} {:>8} {:>9} {:>9} | {:>5} {:>5} {:>5} {:>6} {:>6} | {:>8} {:>8} {:>8} | {:>9} | winter store",
        "stage", "people", "grain ha", "grass ha", "side@100m²", "side@225m²", "dairy", "beef", "sows", "hens", "ewes", "bread/min", "milk/min", "meat/min", "items/min");
    let mut towns = Vec::new();
    for (stage, up) in names.iter().zip(upkeep) {
        let people = (up / 3.0 / items_per_person_min).round();
        towns.push((*stage, people));
        let kcal_yr = people * KCAL * 365.0;
        let bread = kcal_yr * 0.55 / 2650.0;
        let milk = kcal_yr * 0.15 / 640.0;
        let pork = kcal_yr * 0.12 / 2600.0;
        let beef = kcal_yr * 0.08 / 2500.0;
        let eggs_kg = kcal_yr * 0.05 / 1430.0;
        let lamb = kcal_yr * 0.05 / 2800.0;
        let cows = milk / (dairy.milk / 20.0) / k;
        let beef_from_dairy = cows * k * dairy.carcass / 20.0;
        let sucklers = (beef - beef_from_dairy).max(0.0) / (beef_h.carcass / 20.0) / k;
        let sows = pork / (pigs.carcass / 20.0) / k;
        let hens = eggs_kg / 0.062 / (layers.eggs / 20.0) / k;
        let ewes = lamb / (sheep.carcass / 20.0) / k;
        // Grain: bread, pig and hen feed (all grain), the cows' 500 kg concentrate, the beef young's finishing third.
        let grain = bread * wheat_per_bread
            + k * (sows * pigs.feed / 20.0 + hens * layers.feed / 20.0 + cows * 500.0 + sucklers * beef_h.feed / 20.0 / 3.0);
        let grain_ha = grain / grain_kg_ha / crop_gain;
        let grass_ha = cows / cows_per_ha + sucklers / sucklers_per_ha + ewes / ewes_per_ha;
        let m2 = (grain_ha + grass_ha) * 10_000.0;
        // Items: bread crate 10 kg, milk churn 20 kg, meat crate 20 kg, egg tray 30 eggs; a game day is 20 minutes.
        let per_min = |kg_yr: f64, item: f64| kg_yr / item / (36.0 * 20.0);
        let (b, m, me, e) = (per_min(bread, 10.0), per_min(milk, 20.0), per_min(pork + beef + lamb, 20.0), per_min(eggs_kg / 0.062, 30.0));
        // Grain is stored as grain (it keeps; flour doesn't): what the longest gap between harvests eats, 25 kg sacks.
        let store = grain * store_share / 25.0 / 64.0;
        println!("{stage:>8} {people:>6.0} | {grain_ha:>8.1} {grass_ha:>8.1} {:>9.0} {:>9.0} | {cows:>5.0} {sucklers:>5.0} {sows:>5.0} {hens:>6.0} {ewes:>6.0} | {b:>8.1} {m:>8.1} {me:>8.1} | {:>9.1} | {store:>4.0} stacks",
            (m2 / 100.0).sqrt(), (m2 / CELL_M2).sqrt(), b + m + me + e);
    }
    towns
}
