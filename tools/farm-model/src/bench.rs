//! Cost of a year of farming in the core, two ways:
//! - per cell: every crop block a timer that edits it at each growth stage (what "crops on the block timers, like
//!   saplings" means), each edit dirtying its chunk's mesh;
//! - per field: one record a field, its harvest tick worked out at sowing from the climate (thermal time), its look a
//!   pure function of (sown, ripe, tick) drawn by the host, one daily check a field (weather) and a herd step a pen.

use crate::climate::{DAY_TICKS, YEAR_DAYS, YEAR_TICKS};
use crate::crop::{season, WHEAT};
use crate::herd::{Herd, Tally, DAIRY, LAYERS, PIGS, SHEEP};
use crate::soil::{Inputs, Soil, REAL};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::time::Instant;

pub struct Cost {
    pub ns_per_tick: f64,
    pub edits: u64,
    pub remeshes: u64,
    pub peak_timers: usize,
}

const STAGES: u64 = 4;

/// Per-cell timers: `fields` square fields of `side` cells, sown together in spring.
pub fn per_cell(fields: usize, side: usize, ticks: u64) -> Cost {
    let cells = fields * side * side;
    let s = season(&WHEAT, 0).unwrap();
    let grow = (s.harvest - s.sow) * DAY_TICKS;
    let mut heap: BinaryHeap<Reverse<(u64, u32, u8)>> = BinaryHeap::with_capacity(cells);
    let mut rng = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let sow = s.sow * DAY_TICKS;
    for c in 0..cells {
        heap.push(Reverse((sow + grow / STAGES + next() % (DAY_TICKS / 4), c as u32, 1)));
    }
    let mut blocks = vec![0u8; cells];
    let mut dirty = vec![u64::MAX; cells / 256 + 1];
    let (mut edits, mut remeshes, peak) = (0u64, 0u64, heap.len());
    let start = Instant::now();
    for tick in 0..ticks {
        while let Some(&Reverse((due, c, stage))) = heap.peek() {
            if due > tick {
                break;
            }
            heap.pop();
            blocks[c as usize] = stage;
            edits += 1;
            // Cells of a field lie in 16×16 chunk columns: one remesh per chunk per tick.
            let chunk = c as usize / 256;
            if dirty[chunk] != tick {
                dirty[chunk] = tick;
                remeshes += 1;
            }
            if u64::from(stage) < STAGES {
                heap.push(Reverse((due + grow / STAGES + next() % (DAY_TICKS / 4), c, stage + 1)));
            }
        }
    }
    let ns = start.elapsed().as_nanos() as f64 / ticks as f64;
    std::hint::black_box(&blocks);
    Cost { ns_per_tick: ns, edits, remeshes, peak_timers: peak }
}

struct Field {
    sown: u64,
    ripe: u64,
    soil: Soil,
    rain_days: u32,
}

/// Per field: `fields` field records and `pens` herds (a mix of the four species), for `ticks` ticks.
pub fn per_field(fields: usize, pens: usize, ticks: u64, groups: usize) -> (Cost, Tally) {
    let s = season(&WHEAT, 0).unwrap();
    let mut fs: Vec<Field> = (0..fields)
        .map(|i| Field {
            sown: s.sow * DAY_TICKS + i as u64,
            ripe: s.harvest * DAY_TICKS + i as u64,
            soil: Soil::new(),
            rain_days: 0,
        })
        .collect();
    let kinds = [&DAIRY, &PIGS, &LAYERS, &SHEEP];
    let mut herds: Vec<Herd> = (0..pens).map(|i| Herd::new(kinds[i % 4], 20.0, groups)).collect();
    // The next event of each field: its harvest (a min-heap keyed by tick), peeked once a tick.
    let mut events: BinaryHeap<Reverse<(u64, u32)>> = fs.iter().enumerate().map(|(i, f)| Reverse((f.ripe, i as u32))).collect();
    let mut tally = Tally::default();
    let mut harvested = 0.0;
    let start = Instant::now();
    for tick in 0..ticks {
        while let Some(&Reverse((due, i))) = events.peek() {
            if due > tick {
                break;
            }
            events.pop();
            let f = &mut fs[i as usize];
            let y = f.soil.year(&WHEAT, Inputs { n: 120.0, p: 50.0, k: 70.0, ..Inputs::default() }, &REAL);
            harvested += y.yield_t;
            f.sown += YEAR_TICKS;
            f.ripe += YEAR_TICKS;
            events.push(Reverse((f.ripe, i)));
        }
        // Once a game day, spread over the day's ticks by index: each field reads its weather, each pen steps.
        let phase = tick % DAY_TICKS;
        if (phase as usize) < fields {
            let f = &mut fs[phase as usize];
            let h = (tick / DAY_TICKS).wrapping_mul(0x9E37_79B9) ^ phase;
            f.rain_days += u32::from(h % 3 == 0 && tick >= f.sown && tick < f.ripe);
        }
        if phase >= 30_000 && ((phase - 30_000) as usize) < pens {
            herds[(phase - 30_000) as usize].day(&mut tally);
        }
    }
    let ns = start.elapsed().as_nanos() as f64 / ticks as f64;
    std::hint::black_box((harvested, &fs));
    (Cost { ns_per_tick: ns, edits: 0, remeshes: 0, peak_timers: fields }, tally)
}

/// Saved bytes: a field record (anchor, size, crop, sown and ripe ticks, four soil numbers as i32) and a herd (species,
/// target, age groups as u16 counts plus a u16 remainder each).
pub fn saved_bytes(groups: usize) -> (usize, usize) {
    let field = 12 + 2 + 1 + 8 + 8 + 4 * 4 + 4;
    let herd = 1 + 2 + groups * 4;
    (field, herd)
}

pub fn years_ticks(years: u64) -> u64 {
    years * YEAR_DAYS * DAY_TICKS
}
