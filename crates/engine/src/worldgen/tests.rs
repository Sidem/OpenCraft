use super::*;
use crate::deposits::Tier;

#[test]
fn generation_is_deterministic() {
    let mut a = WorldGen::new(7);
    let mut b = WorldGen::new(7);
    for p in [IVec3::new(0, 1, 0), IVec3::new(-3, 2, 5), IVec3::new(10, 0, -10)] {
        let (ca, cb) = (a.generate(p), b.generate(p));
        for i in 0..CHUNK_VOLUME {
            let (x, y, z) = (i & 31, i >> 10, (i >> 5) & 31);
            assert_eq!(ca.get(x, y, z), cb.get(x, y, z));
        }
    }
}

/// Blocks, heights and deposits that `version` generates for seed 1337 around spawn, a cave and a lode,
/// and from version 2 on a surface chunk of the first column found in each biome.
fn digest(version: u32) -> u64 {
    let mut g = WorldGen::with_version(1337, version);
    let mut bytes = Vec::new();
    for z in (-600..600).step_by(97) {
        for x in (-600..600).step_by(89) {
            bytes.extend_from_slice(&g.height_at(x, z).to_le_bytes());
        }
    }
    let lode = g.find_deposit(IVec3::new(0, 64, 0), Tier::Lode, 16).expect("a lode").center;
    let lode_chunk = IVec3::new(lode.x >> 5, lode.y >> 5, lode.z >> 5);
    let spawn_y = g.height_at(0, 0) >> 5;
    let mut chunks = vec![IVec3::new(0, spawn_y, 0), IVec3::new(0, spawn_y - 1, 0), IVec3::new(-3, 2, 5), lode_chunk];
    if version >= 2 {
        let mut seen = Vec::new();
        for z in (-1500..1500).step_by(64) {
            for x in (-1500..1500).step_by(64) {
                let h = g.height_at(x, z);
                let biome = g.biome_at(x, z, h);
                if !seen.contains(&biome) {
                    seen.push(biome);
                    bytes.push(biome as u8);
                    chunks.push(IVec3::new(x >> 5, h >> 5, z >> 5));
                }
            }
        }
        assert_eq!(seen.len(), Biome::ALL.len(), "every biome is sampled");
    }
    if version >= 3 {
        chunks
            .extend(g.starter_outcrops().iter().map(|d| IVec3::new(d.center.x >> 5, d.center.y >> 5, d.center.z >> 5)));
    }
    if version >= 10 {
        let door = (-3..=3).flat_map(|j| (-3..=3).map(move |i| (i, j))).find_map(|(i, j)| g.ruin_at(i, j)?.vault);
        let door = door.expect("a vault within three regions of spawn");
        chunks.push(IVec3::new(door.x >> 5, door.y >> 5, door.z >> 5));
    }
    if version >= 15 {
        let near = (-20..=20).flat_map(|cz| (-20..=20).map(move |cx| (cx, cz)));
        let springs = near.flat_map(|(cx, cz)| [g.river_headwaters_in(cx, cz), g.highland_springs_in(cx, cz)].concat());
        let springs: Vec<IVec3> = springs.collect();
        springs.iter().for_each(|p| [p.x, p.y, p.z].iter().for_each(|w| bytes.extend_from_slice(&w.to_le_bytes())));
        chunks.push(springs.first().map(|p| IVec3::new(p.x >> 5, p.y >> 5, p.z >> 5)).expect("a spring near spawn"));
    }
    if version >= 16 {
        let near = (-4..=4).flat_map(|j| (-4..=4).map(move |i| (i, j)));
        let wild: Vec<_> = near.filter_map(|(i, j)| g.ruin_at(i, j)?.wild).collect();
        for w in &wild {
            [w.min.x, w.min.y, w.min.z].iter().for_each(|v| bytes.extend_from_slice(&v.to_le_bytes()));
            bytes.extend([w.width, w.depth, w.crop as u8]);
        }
        let first = wild.first().expect("a wild field near spawn").min;
        chunks.push(IVec3::new(first.x >> 5, first.y >> 5, first.z >> 5));
    }
    for c in chunks {
        let chunk = g.generate(c);
        for i in 0..CHUNK_VOLUME {
            bytes.push(chunk.get(i & 31, i >> 10, (i >> 5) & 31) as u8);
        }
        for d in g.deposits_for_column(c.x, c.z) {
            let k = d.key;
            let words = [k.tier as i32, k.cx, k.cz, k.ore as i32, k.index as i32, d.center.x, d.center.y, d.center.z];
            words.iter().for_each(|w| bytes.extend_from_slice(&w.to_le_bytes()));
            d.radii.iter().for_each(|r| bytes.extend_from_slice(&r.to_bits().to_le_bytes()));
            bytes.extend_from_slice(&d.seed.to_le_bytes());
        }
    }
    crate::bytes::fnv1a(&bytes)
}

/// Worlds regenerate their untouched terrain from their own version, so released output is frozen.
/// Version 1 was recorded before Milestone 4, version 2 before Milestone 5, version 3 before version 4,
/// versions 4 and 5 before version 6, version 6 before version 7, version 7 before version 8, version 8 when R1c was pushed, version 9 (forests, ruins, logbooks) when R5b was pushed and version 10 (vaults) with R5c; if one fails, a
/// change leaked into a released version.
#[test]
fn released_versions_never_change() {
    assert_eq!(digest(1), 0xefee_9cc6_179e_584f, "version 1");
    assert_eq!(digest(2), 0x24f4_7dcb_aceb_e0c5, "version 2");
    assert_eq!(digest(3), 0x25cd_1e52_1d22_b1f1, "version 3");
    assert_eq!(digest(4), 0xeabc_f56c_e953_ede9, "version 4");
    assert_eq!(digest(5), 0x742c_d9cc_c3ab_3f75, "version 5");
    assert_eq!(digest(6), 0x08cc_c363_a4e3_5bee, "version 6");
    assert_eq!(digest(7), 0xd207_77b1_c4a4_339f, "version 7");
    assert_eq!(digest(8), 0xf662_465f_c7cd_b6a8, "version 8");
    assert_eq!(digest(9), 0xd202_3f1f_8f38_5ae0, "version 9");
    assert_eq!(digest(10), 0xac2b_b598_000a_659b, "version 10");
    assert_eq!(digest(11), 0x666a_ec6d_ac18_3ef8, "version 11");
    // Version 12 (grown trees, forest biomes): pinned 2026-11-14, re-pinned that day before release (grown oaks of their
    // own log, no wood dug into the ground, palm fronds arching lower).
    assert_eq!(digest(12), 0x1e26_f2b5_5860_7d5b, "version 12");
    // Version 13 (gas fields): pinned 2026-11-25; version 14 (clay beds & kaolin): pinned before v15 (springs).
    assert_eq!(digest(13), 0x1e26_f2b5_5860_7d5b, "version 13");
    assert_eq!(digest(14), 14_919_023_231_853_893_203, "version 14");
    // Version 15 (springs) and version 16 (wild crop plots beside ruins): pinned 2026-12-12, 15 from the live v0.20.5.
    assert_eq!(digest(15), 13_155_705_453_412_790_733, "version 15");
    assert_eq!(digest(16), 9_567_587_410_814_307_482, "version 16");
}

#[test]
fn v15_worlds_generate_headwater_and_highland_springs() {
    let mut g15 = WorldGen::with_version(1337, 15);
    let mut g14 = WorldGen::with_version(1337, 14);
    let (mut headwaters, mut highlands, mut v14_springs) = (0usize, 0usize, 0usize);
    for cz in -20..=20 {
        for cx in -20..=20 {
            let hw = g15.river_headwaters_in(cx, cz);
            let hl = g15.highland_springs_in(cx, cz);
            for &sp in hw.iter().chain(&hl) {
                let c = g15.generate(IVec3::new(cx, sp.y >> 5, cz));
                assert_eq!(c.get((sp.x & 31) as usize, (sp.y & 31) as usize, (sp.z & 31) as usize), SPRING);
                let c14 = g14.generate(IVec3::new(cx, sp.y >> 5, cz));
                if c14.get((sp.x & 31) as usize, (sp.y & 31) as usize, (sp.z & 31) as usize) == SPRING {
                    v14_springs += 1;
                }
            }
            headwaters += hw.len();
            highlands += hl.len();
        }
    }
    assert!(headwaters > 0, "v15 rivers should have headwater springs");
    assert!(highlands > 0, "v15 terrain should have standalone highland springs");
    assert_eq!(v14_springs, 0, "v14 worlds must never generate SPRING blocks");
}

#[test]
fn v16_wild_fields_vary_by_seed_and_cover_multiple_crops() {
    let g1 = WorldGen::with_version(1337, 16);
    let g2 = WorldGen::with_version(2024, 16);
    let w1 = g1.ruin_at(0, 0).unwrap().wild.expect("v16 wild field for seed 1337");
    let w2 = g2.ruin_at(0, 0).unwrap().wild.expect("v16 wild field for seed 2024");
    assert_ne!(w1.min, w2.min, "wild field location varies by seed");

    let mut crops = std::collections::HashSet::new();
    for rz in -6..=6 {
        for rx in -6..=6 {
            if let Some(w) = g1.ruin_at(rx, rz).and_then(|r| r.wild) {
                crops.insert(w.crop);
            }
        }
    }
    assert_eq!(crops.len(), 3, "exploring v16 ruins discovers all three crops, found {:?}", crops);

    let old = WorldGen::with_version(1337, 15);
    assert!((-6..=6).all(|rz| (-6..=6).all(|rx| old.ruin_at(rx, rz).is_none_or(|r| r.wild.is_none()))));
}

#[test]
fn bottom_is_bedrock_and_sky_is_empty() {
    let mut g = WorldGen::new(1);
    let bottom = g.generate(IVec3::new(0, 0, 0));
    assert_eq!(bottom.get(5, 0, 5), BEDROCK);
    assert_eq!(g.generate(IVec3::new(0, WORLD_HEIGHT_CHUNKS - 1, 0)).as_uniform(), Some(AIR));
}

#[test]
fn spawn_column_is_solid_below_surface() {
    let mut g = WorldGen::new(99);
    let h = g.height_at(0, 0);
    let c = g.generate(IVec3::new(0, h >> 5, 0));
    assert_ne!(c.get(0, (h & 31) as usize, 0), AIR);
    assert!(h > 4 && h < WORLD_HEIGHT - 16);
}

#[test]
fn ore_is_owned_and_some_is_visible_near_spawn() {
    let mut g = WorldGen::new(1337);
    let (mut ore, mut exposed) = (0, 0);
    let mut tiers = [0u32; 3];
    for cz in -2..=2 {
        for cx in -2..=2 {
            for cy in 0..WORLD_HEIGHT_CHUNKS {
                let c = g.generate(IVec3::new(cx, cy, cz));
                for i in 0..CHUNK_VOLUME {
                    let (x, y, z) = (i & 31, i >> 10, (i >> 5) & 31);
                    let b = c.get(x, y, z);
                    if !is_ore(b) {
                        continue;
                    }
                    ore += 1;
                    let p = IVec3::new(cx * 32 + x as i32, cy * 32 + y as i32, cz * 32 + z as i32);
                    let d = g.deposit_at(p).expect("every ore block belongs to a deposit");
                    assert_eq!(d.ore(), b);
                    tiers[d.tier() as usize] += 1;
                    if y < 31 && c.get(x, y + 1, z) == AIR {
                        exposed += 1;
                    }
                }
            }
        }
    }
    println!("ore blocks {ore}, exposed {exposed}, by tier (lode, vein, outcrop) {tiers:?}");
    assert!(tiers[Tier::Outcrop as usize] > 0 && tiers[Tier::Vein as usize] > 0);
    assert!(exposed > 20, "only {exposed} ore blocks see the sky or a cave");
}

#[test]
fn lodes_exist_within_prospecting_range() {
    let g = WorldGen::new(1337);
    let lode = g.find_deposit(IVec3::new(0, 64, 0), Tier::Lode, 16).expect("a lode within ~500 blocks");
    assert!(lode.center.y < 32, "lodes sit near bedrock");
}

#[test]
fn terrain_height_distribution_is_reasonable() {
    let g = WorldGen::new(1337);
    let (mut lo, mut hi, mut sum, mut n) = (i32::MAX, i32::MIN, 0i64, 0i64);
    for z in (-4000..4000).step_by(37) {
        for x in (-4000..4000).step_by(37) {
            let h = g.height_at(x, z);
            lo = lo.min(h);
            hi = hi.max(h);
            sum += h as i64;
            n += 1;
        }
    }
    let mean = sum / n;
    println!("height min {lo} max {hi} mean {mean}");
    assert!(lo >= 4 && hi <= WORLD_HEIGHT - 16);
    assert!(hi - lo > 60, "terrain too flat: {lo}..{hi}");
}
