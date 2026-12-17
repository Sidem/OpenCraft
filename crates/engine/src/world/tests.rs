use super::*;

fn drain(w: &mut World) -> (usize, usize) {
    let (mut meshes, mut unloads) = (0, 0);
    loop {
        w.begin_work();
        if !w.work_step() {
            break;
        }
    }
    while let Some(e) = w.events.pop_front() {
        match e {
            Event::Mesh(_) => meshes += 1,
            Event::Unload(_) => unloads += 1,
        }
    }
    (meshes, unloads)
}

#[test]
fn streams_meshes_and_edits() {
    let mut w = World::new(5, 2);
    let spawn = Vec3::new(0.5, w.generator().height_at(0, 0) as f64 + 1.0, 0.5);
    w.update_streaming(spawn, &[]);
    let (meshes, _) = drain(&mut w);
    assert!(meshes > 0);
    assert!(w.area_ready(1));

    // Break the block under the player: its chunk (and maybe neighbours) must remesh right away.
    let below = spawn.floor() - IVec3::new(0, 1, 0);
    assert_ne!(w.get_block(below), Some(AIR));
    assert!(w.set_block(below, AIR));
    assert_eq!(w.get_block(below), Some(AIR));
    assert!(!w.events.is_empty());
    assert!(!w.set_block(below, AIR), "no-op edits are ignored");
}

#[test]
fn edits_survive_unload() {
    let mut w = World::new(9, 2);
    w.update_streaming(Vec3::new(0.5, 100.0, 0.5), &[]);
    drain(&mut w);
    let p = IVec3::new(3, 200, 3);
    assert!(w.set_block(p, STONE));
    w.update_streaming(Vec3::new(5000.0, 100.0, 0.5), &[]);
    let (_, unloads) = drain(&mut w);
    assert!(unloads > 0);
    assert_eq!(w.get_block(p), None);
    w.update_streaming(Vec3::new(0.5, 100.0, 0.5), &[]);
    drain(&mut w);
    assert_eq!(w.get_block(p), Some(STONE));
}

#[test]
fn rewriting_a_block_is_not_an_edit_anywhere() {
    let mut w = World::new(9, 2);
    let p = IVec3::new(700, 200, 700);
    assert!(!w.set_block_anywhere(p, AIR), "already air");
    assert_eq!(w.block_anywhere(p), None, "no stored copy was made");
    assert!(w.set_block_anywhere(p, STONE));
    assert!(!w.set_block_anywhere(p, STONE));
    assert_eq!(w.block_anywhere(p), Some(STONE));
}

/// Remeshes every loaded chunk of a seed-1337 world around spawn and prints the time per chunk
/// (`cargo test --release -q bench_meshing -- --ignored --nocapture`).
#[test]
#[ignore]
fn bench_meshing() {
    let mut w = World::new(1337, 4);
    let spawn = Vec3::new(0.5, w.generator().height_at(0, 0) as f64 + 1.0, 0.5);
    w.update_streaming(spawn, &[]);
    drain(&mut w);
    let all: Vec<IVec3> = w.chunks.keys().copied().collect();
    let start = std::time::Instant::now();
    let mut meshed = 0;
    for _ in 0..3 {
        for &p in &all {
            meshed += usize::from(w.remesh(p));
        }
    }
    let per = start.elapsed().as_secs_f64() * 1000.0 / meshed as f64;
    let with_faces = w.events.iter().filter(|e| matches!(e, Event::Mesh(m) if !m.verts.is_empty())).count() / 3;
    println!("{meshed} remeshes of {} chunks ({with_faces} with faces): {per:.3} ms per chunk", all.len());
}

/// One remesh of a real save's chunks around the player, split into its lighting and its meshing, worst chunks first:
/// what a growth or edit remesh costs (`OC_SAVE=<unpacked save> cargo test --release -q bench_save_remesh -- --ignored
/// --nocapture`).
#[test]
#[ignore]
fn bench_save_remesh() {
    let path = std::env::var("OC_SAVE").expect("set OC_SAVE to an unpacked .ocworld");
    let mut g = crate::Game::from_save(&std::fs::read(path).expect("save"), 8).expect("load");
    crate::tests::run_until_ready(&mut g);
    let c = chunk_of(g.render_eye.floor());
    let w = &mut g.sim.world;
    drain(w);
    let mut rows = Vec::new();
    for dy in -1..=1 {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let p = c + IVec3::new(dx, dy, dz);
                let Some(refs) = streaming::neighbourhood(&w.chunks, &w.air, &w.floor, p) else { continue };
                if crate::mesher::Mesher::is_trivially_empty(&refs) {
                    continue;
                }
                let (above, count) = streaming::chunks_above(&w.chunks, &w.air, p).expect("above");
                let origin = IVec3::new(p.x << CHUNK_SHIFT, p.y << CHUNK_SHIFT, p.z << CHUNK_SHIFT);
                let t = std::time::Instant::now();
                for _ in 0..5 {
                    w.lighting.light_with_leds(
                        &refs,
                        &std::array::from_fn(|i| &above[i][..count]),
                        origin,
                        &w.led_colours,
                    );
                }
                let light = t.elapsed().as_secs_f64() * 200.0;
                let t = std::time::Instant::now();
                for _ in 0..5 {
                    w.remesh(p);
                }
                rows.push((t.elapsed().as_secs_f64() * 200.0, light, p));
            }
        }
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let total: f64 = rows.iter().map(|r| r.0).sum();
    println!("{} chunks, a whole remesh {:.2} ms on average", rows.len(), total / rows.len() as f64);
    for (all, light, p) in rows.iter().take(8) {
        println!("  {p:?}: remesh {all:.2} ms, of it lighting {light:.2} ms");
    }
}

/// Fingerprint of every mesh a seed-1337 world makes around spawn (view radius 3), sorted by chunk. Recorded from the
/// mesher before ground cover could be cleared (U3): an empty cleared set must keep producing exactly these bytes.
/// Re-recorded on purpose 2026-11-04 when grassland got denser cover (`mesher/cover.rs`, the key-art pass), and
/// 2026-11-07 when trees left the cubes for the shaped list (round trunks and canopies, `mesher/shaped.rs`), and
/// 2026-11-14 when canopies became leaf cards and logs branching limbs (`mesher/foliage.rs`, `mesher/logs.rs`), and
/// 2026-11-20 when ground cover left crossed quads for compact 3D botanical shapes in the shaped list
/// (`mesher/cover/shape.rs`), and 2026-11-20 when tree branches and trunk joints were reworked to eliminate cut-log
/// underside caps, false 2x2 saucers, and branch-ladder loops (`mesher/logs.rs`, `mesher/logs/node.rs`, `ring.rs`), and
/// 2026-11-26 when turf's lit sides turned green and its shaded ones soil (`mesher/face_layer.rs`, GRASS-SIDES), and
/// 2026-11-27 when leaf cards gained species/drop-hash metadata and deciduous canopies gained ground litter
/// (`mesher/foliage.rs`, `mesher/cover.rs`, SEASON-TREES), and 2026-11-27 when ground cover plants were reworked into
/// sculpted multi-segment 3D shapes (cupped/domed blossoms, curved stems, 3-segment ferns, 2-segment reeds/bellflowers,
/// peaked shrub domes; `mesher/cover/shape.rs`, `mesher/plants.rs`), and 2026-11-29 when turf undersides became
/// soil (`face_layer.rs`) and `LOG` (this generator's oak trunks, now placed logs) straight pillars (`logs/node.rs`),
/// and 2026-12-04 when tree trunks gained canonical miter rings, watertight side-count stitching, translation-invariant
/// ring vertex quantization and closed tapered tips (`mesher/logs.rs`, `mesher/logs/ring.rs`), and 2026-12-08 when
/// soft natural terrain gained material-hardness outer-edge blob smoothing (`mesher/blob/mod.rs`), 2026-12-14
/// when that smoothing got a lower cap and softer lone outer corners, and later 2026-12-14 when flat-to-blob
/// T-junctions were closed (`mesher/faces.rs`), wildflowers gained per-plant seasonal hashes (`mesher/cover/shape.rs`),
/// and soft terrain returned to full symmetric corner rounding (`MAX_DISP = 0.38`, `SOFT_EARTH`/`SOFT_CLAY`/`SOFT_SAND`),
/// and 2026-12-16 when ores, limestone and quartz stopped taking a per-block alternate (the shader picks one of six looks
/// per face now, `block/looks.rs`), so their faces carry the base layer and merge like other ground.
#[test]
fn untouched_chunks_mesh_as_they_always_did() {
    // Generator version 10, so a new terrain version (11 flattened the spawn) never moves what this guards: the mesher.
    let mut w = World::with_generator(crate::worldgen::WorldGen::with_version(1337, 10), 3);
    let spawn = Vec3::new(0.5, w.generator().height_at(0, 0) as f64 + 1.0, 0.5);
    w.update_streaming(spawn, &[]);
    drain_meshes(&mut w);
    let mut meshes: Vec<MeshData> =
        w.events.drain(..).filter_map(|e| if let Event::Mesh(m) = e { Some(m) } else { None }).collect();
    meshes.sort_by_key(|m| (m.pos.x, m.pos.y, m.pos.z));
    let mut bytes = Vec::new();
    for m in &meshes {
        let head = [m.pos.x, m.pos.y, m.pos.z, m.opaque_quads as i32, m.cutout_quads as i32, m.liquid_quads as i32];
        bytes.extend(head.iter().flat_map(|v| v.to_le_bytes()));
        bytes.extend(m.verts.iter().flat_map(|v| v.to_le_bytes()));
        bytes.extend([m.shaped_opaque, m.shaped_cutout].iter().flat_map(|v| v.to_le_bytes()));
        bytes.extend(m.shaped.iter().flat_map(|v| v.to_le_bytes()));
    }
    let cutout: u32 = meshes.iter().map(|m| m.cutout_quads).sum();
    // 39 chunks and 0 cube-cutout quads (cube vertices carry `[light, paint/layerHi, rg, b/skyTint]` for GFX-RGB).
    assert_eq!((meshes.len(), cutout, crate::bytes::fnv1a(&bytes)), (39, 0, 12_183_739_525_304_397_575));
}

fn drain_meshes(w: &mut World) {
    loop {
        w.begin_work();
        if !w.work_step() {
            break;
        }
    }
}

#[test]
fn the_view_radius_changes_while_playing_and_edits_survive() {
    let mut w = World::new(9, 5);
    let at = Vec3::new(0.5, 100.0, 0.5);
    w.update_streaming(at, &[]);
    drain(&mut w);
    let wide = w.chunks.len();
    let far = IVec3::new(5 * CHUNK_SIZE + 3, 200, 3);
    assert!(w.set_block(far, STONE), "only the wide view loads this chunk");

    w.set_view_radius(2);
    w.update_streaming(at, &[]);
    let (_, unloads) = drain(&mut w);
    assert!(unloads > 0 && w.chunks.len() < wide);
    assert_eq!(w.get_block(far), None);

    w.set_view_radius(5);
    w.update_streaming(at, &[]);
    drain(&mut w);
    assert_eq!(w.chunks.len(), wide, "the same ground as before");
    assert_eq!(w.get_block(far), Some(STONE));

    w.set_view_radius(0);
    assert_eq!(w.view_distance(), (streaming::MIN_VIEW_RADIUS * CHUNK_SIZE) as f64);
}
