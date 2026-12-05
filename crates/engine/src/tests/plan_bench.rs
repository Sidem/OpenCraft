//! Frame cost of planning and building blueprints in a real save (ignored; needs an unpacked one):
//!   OC_SAVE=path\to\world.raw cargo test --release -q bench_plans -- --ignored --nocapture
//! A frame here is `Game::update` at 60 a second and the mesh and box work after it, as the host runs them.

use std::time::Instant;

use super::run_until_ready;
use crate::action::Action;
use crate::blueprint::{Blueprint, Entry, MAX_ENTRIES};
use crate::math::IVec3;
use crate::Game;

/// Milliseconds of each of `n` frames: the middle one, the slowest in twenty, the slowest.
fn frames(name: &str, g: &mut Game, n: usize) {
    let mut ms: Vec<f64> = Vec::new();
    for _ in 0..n {
        let t = Instant::now();
        g.update(1.0 / 60.0);
        g.begin_work();
        while g.work_step() {}
        ms.push(t.elapsed().as_secs_f64() * 1000.0);
        while g.next_event() != 0 {}
        while g.next_static_box_event() != 0 {}
        g.sounds.clear();
    }
    ms.sort_by(f64::total_cmp);
    println!("{name:44} {:7.2} {:7.2} {:7.2} ms", ms[n / 2], ms[n * 19 / 20], ms[n - 1]);
}

#[test]
#[ignore]
fn bench_plans() {
    let bytes = std::fs::read(std::env::var("OC_SAVE").expect("set OC_SAVE")).expect("save");
    let mut g = Game::from_save(&bytes, 8).expect("load");
    run_until_ready(&mut g);
    frames("settling", &mut g, 120);
    frames("idle", &mut g, 120);
    // The fullest box of the factory round the player.
    let me = g.body().pos.floor();
    let near = |x: i32, z: i32| IVec3::new(me.x - 72 + x * 24, me.y - 24, me.z - 72 + z * 24);
    let copies = (0..36).filter_map(|i| {
        let lo = near(i % 6, i / 6);
        Blueprint::copy(&g.sim, lo, lo + IVec3::new(47, 40, 47), String::new()).ok()
    });
    let bp = copies.max_by_key(|b| b.entries.len()).expect("something to copy");
    println!("blueprint: {} pieces", bp.entries.len());
    // And the largest there can be: a floor of machines of one cell.
    let cell = |i: i32| IVec3::new(i % 47, 0, i / 47);
    let one = |i: i32| Entry { off: cell(i), block: crate::block::BELT, facing: (i % 4) as u8, tier: 0, setup: vec![] };
    let full = Blueprint::new("Full".into(), IVec3::new(47, 1, 47), (0..MAX_ENTRIES as i32).map(one).collect());
    g.ghost_mode = true;
    frames("ghost mode, nothing in hand", &mut g, 60);
    for (bp, name) in [(full, "2048 pieces"), (bp.clone(), "copied")] {
        let i = g.library.keep(bp).unwrap();
        g.library.hold(i);
        frames(&format!("{name} in hand, still"), &mut g, 120);
        for turn in 0..4 {
            g.library.turns = turn;
            g.body_mut().pitch = -0.4 - 0.1 * f64::from(turn);
            frames(&format!("{name} in hand, moved"), &mut g, 1);
        }
        g.library.held = None;
    }
    // Planned in the air round the player, as a stamp sends it.
    let at = me + IVec3::new(-bp.size.x / 2, 14, -bp.size.z / 2);
    for e in &bp.entries {
        g.library.stamps.queue.push((e.ghost_at(at), e.clone()));
    }
    frames("being planned", &mut g, 100);
    frames("planned, still", &mut g, 60);
    let plans: Vec<_> = g.sim.ghosts.iter().copied().collect();
    println!("{} ghosts stand", plans.len());
    let local = g.local;
    let mut stacks: Vec<(crate::item::ItemId, u32)> = Vec::new();
    for p in plans {
        match stacks.iter_mut().find(|s| s.0 == p.item()) {
            Some(s) => s.1 += 1,
            None => stacks.push((p.item(), 1)),
        }
    }
    for (slot, (item, count)) in stacks.into_iter().take(27).enumerate() {
        let core = g.sim.players[local.0 as usize].as_mut().unwrap();
        core.inventory.slots[slot] = crate::inventory::Stack { item, count };
    }
    // Among the plans, on a block of their own.
    let mid = g.sim.ghosts.iter().map(|p| p.pos).min_by_key(|p| (p.x - me.x).abs() + (p.z - me.z).abs()).unwrap();
    let stand = IVec3::new(mid.x + 1, mid.y + 6, mid.z);
    g.sim.world.set_block_anywhere(stand, crate::block::STONE);
    g.body_mut().pos = stand.as_vec3() + crate::math::Vec3::new(0.5, 1.0, 0.5);
    frames("moved there", &mut g, 30);
    let before = g.sim.ghosts.len();
    g.hold_build(true);
    frames("X held", &mut g, 300);
    let eye = g.body().eye();
    let near = g.sim.ghosts.iter().filter(|p| (p.pos.as_vec3() - eye).length() < 15.0).count();
    println!("{} built in 5 s, {near} left in reach", before - g.sim.ghosts.len());
    g.hold_build(false);
    frames("after", &mut g, 60);
    // One belt after another, and nothing else planned: what any placing costs in this base.
    let spot = me + IVec3::new(3, 40, 3);
    for i in 0..30 {
        g.act(Action::PlantGhost { pos: spot + IVec3::new(i, 0, 0), block: crate::block::BELT, facing: 1, tier: 0 });
    }
    frames("30 belts planned", &mut g, 5);
    for i in 0..30 {
        g.act(Action::BuildGhost { pos: spot + IVec3::new(i, 0, 0) });
    }
    frames("30 belts built in one tick", &mut g, 5);
}
