use crate::block::{
    AIR, BELT, DIRT, GLASS, GRASS, LAMP, LEAVES, LED, PLANKS, SAND, STAINED_GLASS_FIRST, STONE, TORCH, WATER,
};
use crate::math::{IVec3, Rng, Vec3};
use crate::world::World;

fn work(w: &mut World) {
    loop {
        w.begin_work();
        if !w.work_step() {
            break;
        }
    }
    w.events.clear();
}

/// Random edits of every kind around the player, remeshed as they come: every chunk lit from kept light is lit again
/// and compared (`LitPads::light` in test builds), and growth (grass and dirt trading places) must use kept light.
#[test]
fn kept_light_is_what_lighting_computes_again() {
    let mut w = World::new(1337, 2);
    let spawn = Vec3::new(0.5, w.generator().height_at(0, 0) as f64 + 1.0, 0.5);
    w.update_streaming(spawn, &[]);
    work(&mut w);
    let mut rng = Rng::new(7);
    let kinds = [AIR, DIRT, STONE, SAND, GLASS, STAINED_GLASS_FIRST, LEAVES, PLANKS, WATER, TORCH, LAMP, LED];
    let mut leds = Vec::new();
    for _ in 0..160 {
        let (x, z) = (rng.below(48) as i32 - 24, rng.below(48) as i32 - 24);
        let top = IVec3::new(x, w.generator().height_at(x, z), z);
        let near = top + IVec3::new(0, rng.below(12) as i32 - 6, 0);
        match rng.below(20) {
            0..=13 => {
                let b = if w.get_block(top) == Some(GRASS) { DIRT } else { GRASS };
                w.grow_block_anywhere(top, b);
            }
            14 => {
                // A belt (light passes it as it does air) on the grass, flooded to a random level.
                let at = top + IVec3::new(0, 1, 0);
                w.set_block_anywhere_later(at, BELT);
                w.set_wet_anywhere_later(at, 1 + rng.below(8) as u8);
            }
            15 => {
                if let Some(&p) = leds.get(rng.below(leds.len().max(1) as u32) as usize) {
                    w.set_led_colour(p, Some(rng.next_u32() & 0xff_ffff));
                }
            }
            16 => {
                w.set_shaped_anywhere(near, PLANKS, rng.below(64) as u8);
            }
            17 => {
                // A lamp lit or put out in the top cell of the chunk under the grass: light from the chunk below.
                let under = IVec3::new(x, (top.y & !31) - 1, z);
                w.set_block_anywhere(under, if w.get_block(under) == Some(LAMP) { STONE } else { LAMP });
            }
            _ => {
                let b = kinds[rng.below(kinds.len() as u32) as usize];
                if b == LED {
                    leds.push(near);
                }
                // At once (the player's hands: the chunks next to it remesh inside the edit) or with the queue.
                if rng.below(2) == 0 {
                    w.set_block_anywhere(near, b);
                } else {
                    w.set_block_anywhere_later(near, b);
                }
            }
        }
        w.advance_clock(rng.range(0.0, 4.0));
        work(&mut w);
    }
    assert!(w.lit_pads.taken >= 20, "growth used kept light only {} times", w.lit_pads.taken);
}

/// Stained glass lets light through as air does (`light::reach_shaped` 0) but tints the sky under it: light kept from
/// before it was put up must not hide the tint.
#[test]
fn stained_glass_overhead_tints_kept_light() {
    let mut w = World::new(1337, 2);
    let spawn = Vec3::new(0.5, w.generator().height_at(0, 0) as f64 + 1.0, 0.5);
    w.update_streaming(spawn, &[]);
    work(&mut w);
    let top = IVec3::new(3, w.generator().height_at(3, 5), 5);
    for glass in [AIR, STAINED_GLASS_FIRST, AIR] {
        w.set_block_anywhere(top + IVec3::new(0, 3, 0), glass);
        work(&mut w);
        for _ in 0..2 {
            let b = if w.get_block(top) == Some(GRASS) { DIRT } else { GRASS };
            w.grow_block_anywhere(top, b);
            w.advance_clock(3.1);
            work(&mut w);
        }
    }
    assert!(w.lit_pads.taken > 0, "growth never used kept light");
}

/// Stands still in a save for 30 s as the frame loop would (unlimited work budget) and prints the remeshes, how many
/// took kept light, how often it was dropped, and the time the work took. Release, so taken light is not checked:
///   $env:OC_SAVE='<unpacked .ocworld>'; cargo test --release -q bench_save_still -- --ignored --nocapture
#[test]
#[ignore]
fn bench_save_still() {
    let path = std::env::var("OC_SAVE").expect("set OC_SAVE to an unpacked .ocworld");
    let mut g = crate::Game::from_save(&std::fs::read(path).expect("save"), 8).expect("load");
    crate::tests::run_until_ready(&mut g);
    for _ in 0..120 {
        g.update(1.0 / 60.0);
        g.begin_work();
        while g.work_step() {}
        g.sim.world.events.clear();
    }
    let p = &g.sim.world.lit_pads;
    let (taken, lit, forgot, unsettled) = (p.taken, p.lit, p.forgot, p.unsettled);
    let (mut work, mut worst) = (0.0f64, 0.0f64);
    let mut meshed = rustc_hash::FxHashMap::<IVec3, u32>::default();
    for _ in 0..1800 {
        g.update(1.0 / 60.0);
        let t = std::time::Instant::now();
        g.begin_work();
        while g.work_step() {}
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        (work, worst) = (work + ms, worst.max(ms));
        for e in g.sim.world.events.drain(..) {
            if let crate::world::Event::Mesh(m) = e {
                *meshed.entry(m.pos).or_default() += 1;
            }
        }
    }
    let p = &g.sim.world.lit_pads;
    let (taken, lit) = (p.taken - taken, p.lit - lit);
    let (forgot, unsettled) = (p.forgot - forgot, p.unsettled - unsettled);
    let remeshes: u32 = meshed.values().sum();
    println!("30 s still: {remeshes} meshes of {} chunks; light taken kept {taken} times, lit {lit} ({unsettled} while a liquid edit settled); kept light dropped {forgot} times", meshed.len());
    let mut top: Vec<_> = meshed.into_iter().collect();
    top.sort_by_key(|&(c, n)| (std::cmp::Reverse(n), c.x, c.y, c.z));
    println!(
        "most remeshed: {}",
        top.iter().take(12).map(|(c, n)| format!("{},{},{}: {n}", c.x, c.y, c.z)).collect::<Vec<_>>().join("  ")
    );
    println!("work {work:.0} ms in all, worst frame {worst:.1} ms");
}

/// A pump high over growing grass: its water flickers in and out faster than liquid edits settle, so the grass may
/// remesh while water is in the sky column but not yet announced. That light must not be kept, or the next growth
/// would show water that is long gone.
#[test]
fn light_is_not_kept_while_a_liquid_edit_settles_overhead() {
    let mut w = World::new(1337, 2);
    let spawn = Vec3::new(0.5, w.generator().height_at(0, 0) as f64 + 1.0, 0.5);
    w.update_streaming(spawn, &[]);
    work(&mut w);
    let top = IVec3::new(3, w.generator().height_at(3, 5), 5);
    // Two chunks up: a remesh flushes the edits next to its own chunk first (`settle.rs` `flush_near`), not these.
    let pump = IVec3::new(top.x, ((top.y >> 5) + 2) * 32 + 16, top.z);
    assert_eq!(w.get_block(pump), Some(AIR));
    for i in 0..6 {
        let b = if w.get_block(top) == Some(GRASS) { DIRT } else { GRASS };
        w.grow_block_anywhere(top, b);
        w.advance_clock(3.1);
        let pumping = i % 2 == 0; // every other growth remeshes with the sky column clear, as lighting it again would
        if pumping {
            w.set_block_anywhere_later(pump, WATER); // waits to settle while the grass remeshes
        }
        w.advance_clock(0.01);
        work(&mut w);
        if pumping {
            w.set_block_anywhere_later(pump, AIR); // gone again before it ever settled
        }
        w.advance_clock(0.2);
        work(&mut w);
    }
    assert!(w.lit_pads.taken > 0, "the clear growths never used kept light");
}
