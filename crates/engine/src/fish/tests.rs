//! Fishing grounds: placement pinned by seed, the Schaefer stock against `tools/farm-model` (recovery days, MSY,
//! open access and managed hauls), and saves (an untouched ground writes nothing; older saves load with none fished).

use crate::bytes::{ByteReader, ByteWriter};
use crate::daytime::{DAY_TICKS, YEAR_DAYS};
use crate::item::WHITE_FISH;
use crate::sim::Sim;
use crate::worldgen::WorldGen;

use super::haul::HAUL_TICKS;
use super::rod::WHITE_FISH_KG;
use super::stock::{grow_day, Record, BIOLOGY_K};
use super::{Fisheries, Ground, KINDS, OILY, SLOW, WHITE};

/// Every ground whose anchor square lies within `r` squares of spawn.
fn grounds_near(gen: &WorldGen, f: &Fisheries, r: i32) -> Vec<Ground> {
    let mut out = Vec::new();
    for cz in -r..=r {
        for cx in -r..=r {
            if let Some(g) = f.ground(gen, (cx, cz)) {
                out.push((*g).clone());
            }
        }
    }
    out
}

#[test]
fn grounds_are_placed_by_the_seed_alone() {
    let gen = WorldGen::new(1337);
    let f = Fisheries::default();
    let grounds = grounds_near(&gen, &f, 4);
    assert_eq!(grounds.len(), 38);
    let pin = |id: (i32, i32)| grounds.iter().find(|g| g.id == id).map(|g| (g.kind, g.cells, g.k_kg / 1000));
    assert_eq!(pin((0, 0)), Some((OILY, 3776, 242)));
    assert_eq!(pin((-1, 1)), Some((WHITE, 27904, 3167)));
    assert_eq!(pin((1, 1)), None);
    // A column of a ground's best spot belongs to it, from a fresh cache too.
    let g = &grounds[0];
    let (x, z) = g.hot[0];
    assert_eq!(Fisheries::default().ground_at(&gen, x, z).map(|h| h.id), Some(g.id));
    assert!(f.ground_at(&gen, 0, 0).is_none(), "spawn is land");
    let other = WorldGen::new(2024);
    assert_eq!(grounds_near(&other, &Fisheries::default(), 4).len(), 43);
}

/// Game days for an unfished stock to grow from `from` to `to` thousandths of its unfished size.
fn recovery_days(r_milli: u64, from: u64, to: u64) -> u32 {
    let k = 10_000_000;
    let (mut b, mut d) = (k * from / 1000, 0);
    while b < k * to / 1000 {
        b = grow_day(b, k, r_milli);
        d += 1;
    }
    d
}

#[test]
fn a_ground_fished_to_a_tenth_recovers_to_half_in_the_model_days() {
    // `tools/farm-model` (`docs/specs/fish.md` 1.2): 14 game days oily, 27 white, 54 slow.
    let days: Vec<u32> =
        [OILY, WHITE, SLOW].iter().map(|&k| recovery_days(KINDS[k as usize].r_milli, 100, 500)).collect();
    for (got, want) in days.iter().zip([14u32, 27, 54]) {
        assert!(got.abs_diff(want) <= 1, "recovery days {days:?}, model 14, 27, 54");
    }
}

/// Fishes a 1 km² white ground with `boats`, each at a quarter of the MSY mortality, for `years` game years: the last
/// year's catch (thousandths of MSY) and the stock left (thousandths of unfished).
fn fish_years(boats: u32, years: u32) -> (u64, u64) {
    let ground = Ground { id: (0, 0), kind: WHITE, cells: 4444, rich_milli: 1000, k_kg: 28_000_000, hot: Vec::new() };
    let f_boat = (ground.r_milli() * BIOLOGY_K / 8) as u32; // F_MSY = r·k/2 a game year, a quarter each
    let mut f = Fisheries::default();
    let mut last = 0u64;
    for day in 1..=years * YEAR_DAYS as u32 {
        let caught = u64::from(f.take(&ground, day, f_boat * boats)); // all boats fish the day's stock
        if day > (years - 1) * YEAR_DAYS as u32 {
            last += caught;
        }
    }
    let left = f.stock_kg(&ground, years * YEAR_DAYS as u32);
    (last * 1000 / ground.msy_kg_year(), left * 1000 / ground.k_kg)
}

#[test]
fn four_boats_take_the_msy_and_eight_collapse_an_open_ground() {
    // `tools/farm-model` section 7, open access after 10 game years: (boats, catch % of MSY, stock % of unfished).
    let model = [(1, 44, 87), (2, 76, 74), (4, 100, 48), (6, 64, 20), (8, 4, 1), (16, 0, 0)];
    for (boats, catch, stock) in model {
        let (c, s) = fish_years(boats, 10);
        assert!(c.abs_diff(catch * 10) <= 10 && s.abs_diff(stock * 10) <= 10, "{boats} boats: {c}‰ MSY, {s}‰ stock");
    }
}

/// The same ground and years fished by `boats` that each land one managed haul after another (`haul.rs`), as Fishing
/// Platforms do: the last year's catch (thousandths of MSY), the stock left (thousandths) and the lowest it ever was.
fn managed_years(boats: usize, years: u32) -> (u64, u64, u64) {
    let ground = Ground { id: (0, 0), kind: WHITE, cells: 4444, rich_milli: 1000, k_kg: 28_000_000, hot: Vec::new() };
    let mut f = Fisheries::default();
    let mut carry = vec![0; boats];
    let (mut last, mut lowest) = (0u64, ground.k_kg);
    for day in 1..=years * YEAR_DAYS as u32 {
        for _ in 0..DAY_TICKS / HAUL_TICKS {
            for c in &mut carry {
                let (item, landed) = f.haul(&ground, day, c, u32::MAX);
                assert_eq!(item, WHITE_FISH);
                if day > (years - 1) * YEAR_DAYS as u32 {
                    last += u64::from(landed * WHITE_FISH_KG);
                }
            }
        }
        lowest = lowest.min(f.stock_kg(&ground, day));
    }
    let left = f.stock_kg(&ground, years * YEAR_DAYS as u32);
    (last * 1000 / ground.msy_kg_year(), left * 1000 / ground.k_kg, lowest * 1000 / ground.k_kg)
}

#[test]
fn managed_boats_share_the_msy_and_never_take_a_ground_below_half() {
    // `docs/specs/fish.md` section 1.3, managed (stop at K/2) after 10 game years: boats, catch % of MSY, stock %.
    for (boats, catch, stock) in [(1, 44, 87), (4, 100, 50), (6, 100, 50), (8, 100, 50), (16, 100, 50)] {
        let (c, s, lowest) = managed_years(boats, 10);
        assert!(c.abs_diff(catch * 10) <= 10 && s.abs_diff(stock * 10) <= 10, "{boats} boats: {c}‰ MSY, {s}‰ stock");
        assert!(lowest >= 500, "{boats} boats took the stock down to {lowest}‰");
    }
}

#[test]
fn a_haul_lands_whole_fish_and_keeps_the_rest_for_the_next() {
    let ground = Ground { id: (5, 5), kind: OILY, cells: 1000, rich_milli: 1000, k_kg: 2000, hot: Vec::new() };
    let mut f = Fisheries::default();
    let (mut carry, mut landed) = (0, 0);
    for _ in 0..30 {
        landed += f.haul(&ground, 0, &mut carry, u32::MAX).1;
    }
    // 2 t of fish at a quarter of the MSY mortality (0.75 a game year): about 41 kg a day, 1.4 kg a haul.
    assert!((39..=42).contains(&landed), "{landed} fish");
    assert_eq!(f.stock_kg(&ground, 0), 2000 - u64::from(landed), "the stock gives exactly what was landed");
    // A full box lands nothing and takes nothing from the sea.
    assert_eq!(f.haul(&ground, 0, &mut carry, 0).1, 0);
    assert_eq!(f.stock_kg(&ground, 0), 2000 - u64::from(landed));
}

#[test]
fn a_stock_left_alone_replays_each_missed_day() {
    let ground = Ground { id: (3, 4), kind: OILY, cells: 1000, rich_milli: 1000, k_kg: 1_000_000, hot: Vec::new() };
    let mut daily = Record { b_kg: 100_000, day: 0 };
    for day in 1..=20 {
        daily.catch_up(ground.k_kg, ground.r_milli(), day);
    }
    let mut once = Record { b_kg: 100_000, day: 0 };
    once.catch_up(ground.k_kg, ground.r_milli(), 20);
    assert_eq!(daily, once);
}

#[test]
fn an_untouched_ground_saves_nothing_and_old_saves_load_with_none_fished() {
    let mut sim = Sim::new(1337, 1);
    let gen = sim.world.generator();
    let ground = grounds_near(gen, &sim.fish, 4).into_iter().next().expect("a ground near spawn");
    // Looking at a ground writes nothing.
    assert_eq!(sim.fish.stock_kg(&ground, 50), ground.k_kg);
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let untouched = w.bytes.len();
    assert!(sim.fish.records.is_empty());
    // Fishing it once writes its record (16 bytes), which round-trips.
    let caught = sim.fish.take(&ground, 50, 2000);
    assert!(caught > 0);
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    assert_eq!(w.bytes.len(), untouched + 16);
    let mut back = Sim::new(1337, 1);
    let mut r = ByteReader::new(&w.bytes);
    r.version = crate::save::SAVE_VERSION;
    back.read_state(&mut r).expect("loads");
    assert!(r.is_done());
    assert_eq!(back.fish.records, sim.fish.records);
    // A version 112 save ends before the fisheries (two empty counts: records, lines in the water): none fished. After
    // them come no signal wires and no solved puzzle (24, save 115), no sensor at work (1, save 117), forage (4, save
    // 120), starter grants (10, save 120); inside PlayerCore sits hunger (save 121) and inside Farms sits starter_bed (1, save 120).
    let fresh = Sim::new(1337, 1);
    let mut w = ByteWriter::default();
    fresh.write_state(&mut w);
    for p in fresh.players.iter().flatten() {
        let mut lead = ByteWriter::default();
        p.inventory.write_state(&mut lead);
        lead.u64(p.key);
        p.crafts.write_state(&mut lead);
        p.helpers.write_state(&mut lead);
        let mut hw = ByteWriter::default();
        p.hunger.write_state(&mut hw);
        let hat = w.bytes.windows(lead.bytes.len()).position(|b| b == lead.bytes.as_slice()).expect("player bytes");
        w.bytes.drain(hat + lead.bytes.len()..hat + lead.bytes.len() + hw.bytes.len());
    }
    // Strip the 1-byte `starter_bed` flag appended to empty Farms in save 120 (immediately before empty stock + fish + signals + puzzles + automatic + forage + starter_grants + quests).
    // ... + dispatch and pickup filter (13, save 127).
    let end_after_farms = 8 + 8 + 25 + 14 + 8 + 13;
    w.bytes.remove(w.bytes.len() - end_after_farms - 1);
    let old = &w.bytes[..w.bytes.len() - 8 - 25 - 14 - 8 - 13];
    let mut old_sim = Sim::new(1337, 1);
    let mut r = ByteReader::new(old);
    r.version = 112;
    old_sim.read_state(&mut r).expect("a 112 save loads");
    assert!(r.is_done() && old_sim.fish.records.is_empty());
}

/// A ground's card (`fish/card.rs`): its kind, one Stock bar that falls as it is fished, and its fish.
#[test]
fn a_grounds_card_shows_its_stock_falling_as_it_is_fished() {
    let sim = Sim::new(1337, 1);
    let gen = sim.world.generator();
    let ground = grounds_near(gen, &sim.fish, 4).into_iter().next().expect("a ground near spawn");
    let full = super::card::ground_card(&ground, ground.k_kg);
    assert_eq!(full.state, KINDS[usize::from(ground.kind)].name);
    assert_eq!((full.health, full.pct, full.tone), ("Stock", Some(100), "ok"));
    let fish = if ground.kind == OILY { crate::item::OILY_FISH } else { crate::item::WHITE_FISH };
    assert!(full.yields[0].0 == fish && full.yields[0].1 > 0, "a day's sustainable catch: {:?}", full.yields);
    let fished = super::card::ground_card(&ground, ground.k_kg / 5);
    assert!(fished.pct.is_some_and(|p| p <= 20) && fished.tone == "err", "a fifth of its stock is poor");
}
