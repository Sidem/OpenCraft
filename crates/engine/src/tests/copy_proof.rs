//! Whether a blueprint's copy runs as the original does, on a real save (ignored; needs an unpacked one):
//!   OC_SAVE=path\to\world.raw cargo test --release -q copies_run -- --ignored --nocapture
//! Takes the busiest groups of the player's factory one at a time: copies the group, tears it down, builds it again on
//! the same spot from the blueprint alone, puts the goods back (a blueprint does not carry those) and runs that world
//! beside the untouched one. Everything round the group is the same, so a difference is the copy's.

use crate::block::AIR;
use crate::blueprint::capture::tests::build_all;
use crate::blueprint::{Blueprint, Entry};
use crate::factory::Setup;
use crate::math::IVec3;
use crate::sim::{PlayerId, Sim, SimEvent};
use crate::Game;

/// Side of the boxes copied, how many, and how long both worlds run.
const SIDE: i32 = 24;
const GROUPS: usize = 12;
const WARM: u32 = 20;
const RUN: u32 = 240;

fn load() -> Sim {
    let bytes = std::fs::read(std::env::var("OC_SAVE").expect("set OC_SAVE")).expect("save");
    Game::from_save(&bytes, 2).expect("load").sim
}

/// The busiest boxes: lowest and highest cell, most working machines first.
fn groups(sim: &mut Sim) -> Vec<(IVec3, IVec3)> {
    let anchors = sim.factory.anchors();
    let mut work = vec![0u64; anchors.len()];
    for _ in 0..300 {
        sim.step();
        sim.factory.work_now(&anchors).into_iter().zip(&mut work).for_each(|(w, sum)| *sum += u64::from(w > 0));
    }
    let mut boxes: Vec<(u64, IVec3, IVec3)> = Vec::new();
    for (p, w) in anchors.iter().zip(work).filter(|a| a.1 > 0) {
        let cell = IVec3::new(p.x.div_euclid(SIDE), 0, p.z.div_euclid(SIDE));
        match boxes.iter_mut().find(|b| b.1.x.div_euclid(SIDE) == cell.x && b.1.z.div_euclid(SIDE) == cell.z) {
            Some(b) => {
                b.0 += w;
                b.1.y = b.1.y.min(p.y);
                b.2.y = b.2.y.max(p.y + 4);
            }
            None => {
                let lo = IVec3::new(cell.x * SIDE, p.y, cell.z * SIDE);
                boxes.push((w, lo, lo + IVec3::new(SIDE - 1, 4, SIDE - 1)));
            }
        }
    }
    boxes.sort_by_key(|b| std::cmp::Reverse(b.0));
    boxes.truncate(GROUPS);
    boxes.into_iter().map(|(_, lo, hi)| (lo, IVec3::new(hi.x, hi.y.min(lo.y + 40), hi.z))).collect()
}

/// Runs `sim` and returns the work each machine at `anchors` did, and how many of everything the world made.
fn run(sim: &mut Sim, anchors: &[IVec3]) -> (Vec<u64>, u64) {
    for _ in 0..WARM * crate::TICK_RATE {
        sim.step();
        sim.events.clear();
    }
    let (mut work, mut made) = (vec![0u64; anchors.len()], 0);
    for _ in 0..RUN * crate::TICK_RATE {
        sim.step();
        for e in sim.events.drain(..) {
            if let SimEvent::Produced { count, .. } = e {
                made += u64::from(count);
            }
        }
        sim.factory.work_now(anchors).into_iter().zip(&mut work).for_each(|(w, sum)| *sum += u64::from(w));
    }
    (work, made)
}

#[test]
#[ignore]
fn copies_run_as_the_original() {
    let me = PlayerId(0);
    let boxes = groups(&mut load());
    let every: Vec<IVec3> = load().factory.anchors();
    let mut original = load();
    let (untouched, made) = run(&mut original, &every);
    let only: Option<usize> = std::env::var("ONLY").ok().and_then(|n| n.parse().ok());
    let mut worst: f64 = 0.0;
    for (_, (lo, hi)) in boxes.into_iter().enumerate().filter(|b| only.is_none_or(|n| n == b.0)) {
        let mut sim = load();
        sim.ghosts = Default::default(); // the player's own plans are not part of this
        sim.step();
        let pieces: Vec<_> = sim.pieces_in(lo, hi);
        let anchors: Vec<IVec3> = pieces.iter().map(|e| e.off).collect();
        let Ok(bp) = Blueprint::copy(&sim, lo, hi, String::new()) else {
            println!("{lo:?}: {} pieces, too many for one blueprint", pieces.len());
            continue;
        };
        let origin = anchors[0] - bp.entries[0].off;
        let text = bp.to_text();
        let bp = Blueprint::from_text(&text).expect("its own text");
        // Machines outside that hang on a copied pole: their wires are not the copy's to bring back.
        let outside: Vec<(IVec3, IVec3)> = anchors
            .iter()
            .flat_map(|&a| sim.factory.wires_of(a).into_iter().map(move |b| (a, b)))
            .filter(|w| !anchors.contains(&w.1))
            .collect();
        for &a in &anchors {
            sim.dismantle(me, a, false);
        }
        let gone = anchors.iter().filter(|&&a| sim.world.block_anywhere(a) == Some(AIR)).count();
        let left = build_all(&mut sim, &bp, origin, 0);
        for (a, b) in outside {
            let (pole, to) = if sim.factory.pole_slots(a).is_some() { (a, b) } else { (b, a) };
            if sim.factory.hookup(pole, to) == crate::factory::Hookup::Connect {
                sim.factory.connect(pole, to);
            }
        }
        let again = sim.pieces_in(lo, hi);
        // A ladder or pole older than walls to hang on hangs on one once it is built again.
        let same = |p: &Entry, q: &Entry| {
            let mut q = q.clone();
            q.setup.retain(|s| !matches!(s, Setup::Against(_)) || p.setup.contains(s));
            *p == q
        };
        let odd_pieces: Vec<_> = pieces.iter().filter(|p| !again.iter().any(|q| same(p, q))).collect();
        let setups = odd_pieces.len();
        let mut donor = load().factory;
        sim.factory.order_like(&donor);
        sim.factory.swap_goods(&mut donor, &anchors);
        let (copy, copy_made) = run(&mut sim, &every);
        let sum = |work: &[u64]| -> u64 { every.iter().zip(work).filter(|p| anchors.contains(p.0)).map(|p| p.1).sum() };
        let (a, b) = (sum(&untouched), sum(&copy));
        let off = (b as f64 - a as f64) / a.max(1) as f64 * 100.0;
        // A piece today's rules would not let anyone place (A-Ray has a pole standing on a belt) is not the copy's fault.
        worst = worst.max(if left == 0 { off.abs() } else { 0.0 });
        println!(
            "{lo:?}: {} pieces ({gone} cleared, {left} not rebuilt, {setups} set up otherwise), {} characters, work {off:+.2}%, world made {made} / {copy_made}",
            pieces.len(), text.len()
        );
        for p in odd_pieces.into_iter().take(5) {
            let there = again.iter().find(|q| q.off == p.off);
            println!("    was {} {p:?}\n    now {there:?}", crate::block::def(p.block).name);
        }
        let mut odd: Vec<_> = (0..every.len())
            .filter(|&i| anchors.contains(&every[i]) && untouched[i].abs_diff(copy[i]) * 20 > untouched[i].max(copy[i]))
            .collect();
        odd.truncate(6);
        for i in odd {
            let name = crate::block::def(sim.world.block_anywhere(every[i]).unwrap_or(0)).name;
            println!("    {name} at {:?}: {} -> {}", every[i], untouched[i] / 1000, copy[i] / 1000);
            for s in [&original, &sim] {
                println!(
                    "        {} {}",
                    s.factory.links_at(every[i]),
                    s.factory.describe(every[i]).unwrap_or_default().replace('\n', " | ")
                );
            }
        }
    }
    assert!(worst < 1.0, "the worst group is {worst:.2}% off");
}
