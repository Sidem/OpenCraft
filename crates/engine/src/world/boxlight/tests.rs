use super::*;
use crate::block::{AIR, GLASS, LAMP, LEAVES, STAINED_GLASS_FIRST, STONE, TORCH, WATER};
use crate::math::Vec3;

fn streamed_world() -> (World, IVec3) {
    let mut w = World::new(5, 2);
    let ground = w.generator().height_at(0, 0);
    w.update_streaming(Vec3::new(0.5, ground as f64 + 1.0, 0.5), &[]);
    loop {
        w.begin_work();
        if !w.work_step() {
            break;
        }
    }
    (w, IVec3::new(0, ground + 3, 0))
}

fn blocks_of(light: u8) -> (u8, u8) {
    (light & 15, light >> 4)
}

fn settle(w: &mut World) {
    w.begin_work();
    while w.work_step() {}
}

#[test]
fn open_air_is_daylit_and_a_lamp_lights_it_when_the_work_runs() {
    let (mut w, air) = streamed_world();
    assert_eq!(blocks_of(w.light_at(air)), (15, 0));

    // The lit chunk is cached; the edit makes it stale: it reads as before until the work step lights it again.
    assert!(w.set_block(air + IVec3::new(2, 0, 0), LAMP));
    assert_eq!(blocks_of(w.light_at(air)).1, 0, "still the old light");
    settle(&mut w);
    assert_eq!(blocks_of(w.light_at(air)).1, 15, "two blocks from a lamp is full block light");
    let far = air + IVec3::new(0, 0, 25);
    assert!(blocks_of(w.light_at(far)).1 < 15, "and it fades with distance");

    // A roof over the cell takes the sky light away.
    for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
        w.set_block(air + IVec3::new(dx, 1, dz), STONE);
    }
    settle(&mut w);
    assert!(blocks_of(w.light_at(air)).0 < 15);
}

#[test]
fn an_edit_that_changes_no_light_leaves_the_cache_alone() {
    let (mut w, air) = streamed_world();
    w.light_at(air);
    w.set_block(air, STONE);
    settle(&mut w);
    w.light_at(air);
    // Stone to dirt: same light behaviour, so nothing is stale and nothing is dirty.
    settle(&mut w);
    w.dirty.clear();
    w.set_block(air, crate::block::DIRT);
    assert!(w.light_cache.values().all(|e| !e.stale));
    assert_eq!(w.dirty_count(), 0, "the chunk itself is meshed at once, no other waits");
}

#[test]
fn a_block_that_only_stops_the_sky_dirties_fewer_chunks_than_a_lamp() {
    let (mut w, air) = streamed_world();
    let high = air + IVec3::new(0, 20, 0);
    w.set_block(high, crate::block::LEAVES);
    w.dirty.clear();
    w.set_block(high, crate::block::AIR);
    let leaf = w.dirty_count();
    w.set_block(high, LAMP);
    assert!(leaf < w.dirty_count(), "{leaf} chunks for a leaf, {} for a lamp", w.dirty_count());
}

#[test]
fn a_big_spread_of_boxes_is_lit_once_not_every_frame() {
    // A factory in view spans dozens of chunks; reading them all again must not light any chunk again
    // (a cache smaller than the spread was lighting every chunk each frame: 45 ms a frame).
    let (mut w, _) = streamed_world();
    let cells: Vec<IVec3> = (-1..=1)
        .flat_map(|x| (-1..=1).flat_map(move |z| (0..6).map(move |y| IVec3::new(x * 32 + 5, y * 32 + 5, z * 32 + 5))))
        .collect();
    let lit = |w: &World| {
        let mut all: Vec<_> = w.light_cache.values().filter_map(|e| e.lit.as_ref().map(|b| b.as_ptr())).collect();
        all.sort();
        all
    };
    for _ in 0..cells.len() {
        w.begin_work(); // a new frame: its budget of new chunks
        cells.iter().for_each(|&c| _ = w.light_at(c));
    }
    let first = lit(&w);
    assert!(first.len() > 24, "only {} chunks lit", first.len());
    w.begin_work();
    cells.iter().for_each(|&c| _ = w.light_at(c));
    assert!(lit(&w) == first, "the same lit chunks, none lit again");
}

#[test]
fn a_frame_lights_only_a_few_new_chunks_and_the_rest_read_as_daylight() {
    let (mut w, _) = streamed_world();
    let cells: Vec<IVec3> = (0..12).map(|y| IVec3::new(5, y * 16 + 5, 5)).collect(); // six chunks, two cells each
    w.light_cache.clear(); // meshing already lit these (`offer_lit`); the budget is for chunks it did not
    w.begin_work();
    cells.iter().for_each(|&c| _ = w.light_at(c));
    assert_eq!(w.light_cache.values().filter(|e| e.lit.is_some()).count(), LIGHTS_PER_FRAME as usize);
    w.begin_work();
    cells.iter().for_each(|&c| _ = w.light_at(c));
    assert_eq!(w.light_cache.values().filter(|e| e.lit.is_some()).count(), 2 * LIGHTS_PER_FRAME as usize);
}

#[test]
fn the_cache_evicts_the_chunk_read_longest_ago() {
    let (mut w, _) = streamed_world();
    let (keep, spare) = (IVec3::new(5, 69, 5), IVec3::new(37, 69, 5));
    w.light_at(keep);
    w.light_at(spare);
    for i in 0..LIGHT_CHUNKS as i32 {
        w.begin_work();
        w.light_at(keep); // read again and again: never the stalest
        w.light_at(IVec3::new(5, 69, 5 + 32 * (i + 1)));
    }
    let has = |c: IVec3| w.light_cache.contains_key(&chunk_of(c));
    assert!(has(keep) && !has(spare));
    assert!(w.light_cache.len() <= LIGHT_CHUNKS);
}

#[test]
fn an_unlit_place_reads_as_plain_daylight() {
    let (mut w, air) = streamed_world();
    let unloaded = air + IVec3::new(4000, 0, 0);
    assert_eq!(w.light_at(unloaded), DAYLIGHT);
    assert_eq!(w.light_at(IVec3::new(0, -5, 0)), DAYLIGHT);
    assert_eq!(w.light_at(IVec3::new(0, WORLD_HEIGHT + 5, 0)), DAYLIGHT);
}

#[test]
fn meshing_a_chunk_keeps_its_light_for_boxes() {
    let (mut w, air) = streamed_world();
    let c = chunk_of(air);
    assert!(w.light_cache.get(&c).is_some_and(|e| e.lit.is_some()), "lit as it meshed");
    w.begin_work();
    w.light_at(air);
    assert_eq!(w.light_budget(), LIGHTS_PER_FRAME, "reading it lit nothing new");
}

/// What the mesher lights chunk `c` with (`streaming.rs` `remesh`), or None if it can't be lit yet.
fn mesher_light(w: &mut World, c: IVec3) -> Option<(Vec<u8>, Option<Vec<u16>>)> {
    let refs = neighbourhood(&w.chunks, &w.air, &w.floor, c)?;
    let (above, count) = chunks_above(&w.chunks, &w.air, c)?;
    let origin = IVec3::new(c.x << 5, c.y << 5, c.z << 5);
    w.lighting.light_with_leds(&refs, &std::array::from_fn(|i| &above[i][..count]), origin, &w.led_colours);
    Some((w.lighting.pad.clone(), w.lighting.has_rgb.then(|| w.lighting.pad_rgb.clone())))
}

/// Random edits by the surface, in the air and under a lamp: every chunk whose light (or its colour) changed is one
/// `light_reach` names, so the edit remeshes it. The chunks it leaves out are lit before and after; `light_reach` itself
/// stays out of the comparison, so a chunk it names is never lit (the test stays fast where it reaches far).
#[test]
fn light_reach_names_every_chunk_whose_light_changes() {
    let mut w = World::new(1337, 2);
    let ground = w.generator().height_at(0, 0);
    w.update_streaming(Vec3::new(0.5, ground as f64 + 1.0, 0.5), &[]);
    settle(&mut w);
    let lamp = IVec3::new(20, w.generator().height_at(20, -20) + 2, -20);
    assert!(w.set_block(lamp, LAMP));
    settle(&mut w);
    let mut rng = crate::math::Rng::new(11);
    let kinds = [AIR, STONE, GLASS, STAINED_GLASS_FIRST, LEAVES, WATER, LAMP, TORCH];
    // First a stone, leaves and water high over the ground (the ground's chunk more than a sky light's reach under
    // them, lit by the column), then random edits by the ground or in the air.
    let high = |w: &World, x: i32, z: i32| IVec3::new(x, ((w.generator().height_at(x, z) >> 5) + 1) * 32 + 16, z);
    let mut edits = vec![(high(&w, 9, 9), STONE), (high(&w, -9, 12), LEAVES), (high(&w, 12, -30), WATER)];
    for _ in 0..24 {
        let (x, z) = (rng.below(64) as i32 - 32, rng.below(64) as i32 - 32);
        let up = if rng.below(4) == 0 { 16 + rng.below(32) as i32 } else { rng.below(14) as i32 - 4 };
        edits.push((
            IVec3::new(x, w.generator().height_at(x, z) + up, z),
            kinds[rng.below(kinds.len() as u32) as usize],
        ));
    }
    let (mut checked, mut narrowed) = (0, 0);
    for (p, new) in edits {
        let old = w.get_block(p).expect("loaded");
        if old == new {
            continue;
        }
        // Every chunk whose field holds `p`: its 3×3 columns, the layer under it and everything above.
        let around: Vec<IVec3> = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)))
            .flat_map(|(dx, dz)| (chunk_of(p).y - 1..WORLD_HEIGHT_CHUNKS).map(move |y| (dx, y, dz)))
            .map(|(dx, y, dz)| IVec3::new(chunk_of(p).x + dx, y, chunk_of(p).z + dz))
            .collect();
        let before: Vec<_> = around.iter().map(|&c| mesher_light(&mut w, c)).collect();
        assert!(w.set_block(p, new));
        let reach = w.light_reach(p, old, 0, new, 0);
        narrowed += usize::from(!reach.is_empty() && reach.len() < around.len());
        for (c, was) in around.iter().zip(before) {
            if !reach.contains(c) && was.is_some() {
                checked += 1;
                assert!(
                    mesher_light(&mut w, *c) == was,
                    "{old} -> {new} at {p:?} changed the light of {c:?}, not named"
                );
            }
        }
        settle(&mut w);
    }
    assert!(checked > 100 && narrowed > 3, "too few chunks left out to judge: {checked} checked, {narrowed} narrowed");
}

#[test]
fn a_reader_reads_what_light_at_gives_across_chunks() {
    let (mut w, air) = streamed_world();
    assert!(w.set_block(air + IVec3::new(2, 0, 0), LAMP));
    settle(&mut w);
    let cells: Vec<IVec3> = (-40..40)
        .flat_map(|x| (-2..3).map(move |y| air + IVec3::new(x, y * 7, x / 3)))
        .chain([IVec3::new(0, -3, 0)])
        .collect();
    let mut reader = LightReader::default();
    for &p in &cells {
        assert_eq!(reader.read(&mut w, p), w.light_at(p), "at {p:?}");
    }
}
