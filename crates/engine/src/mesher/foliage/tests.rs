use std::collections::HashMap;

use crate::block::{BlockId, AIR, BIRCH_LEAVES, LEAVES, LOG};
use crate::chunk::Chunk;
use crate::mesher::{neighbor_index, MeshOutput, Mesher, PAD_VOLUME};

static DAYLIGHT: [u8; PAD_VOLUME] = [15; PAD_VOLUME];

/// Chunks -2..=1 on each axis, filled from `block(x, y, z)` in world blocks.
fn world(block: impl Fn(i32, i32, i32) -> BlockId) -> HashMap<[i32; 3], Chunk> {
    let mut out = HashMap::new();
    for cy in -2..=1 {
        for cz in -2..=1 {
            for cx in -2..=1 {
                let mut c = Chunk::uniform(AIR);
                for y in 0..32 {
                    for z in 0..32 {
                        for x in 0..32 {
                            let b = block(cx * 32 + x as i32, cy * 32 + y as i32, cz * 32 + z as i32);
                            if b != AIR {
                                c.set(x, y, z, b);
                            }
                        }
                    }
                }
                out.insert([cx, cy, cz], c);
            }
        }
    }
    out
}

fn mesh(m: &mut Mesher, w: &HashMap<[i32; 3], Chunk>, c: [i32; 3]) -> MeshOutput {
    let air = Chunk::uniform(AIR);
    let mut refs = [&air; 27];
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                if let Some(n) = w.get(&[c[0] + dx, c[1] + dy, c[2] + dz]) {
                    refs[neighbor_index(dx, dy, dz)] = n;
                }
            }
        }
    }
    m.set_origin(c.map(|v| v * 32));
    m.mesh(&refs, &DAYLIGHT, None)
}

/// The cards (kind 0 in the cutout list): per quad its four positions in chunk-local blocks and its normal.
fn cards(out: &MeshOutput) -> Vec<([[f32; 3]; 4], [f32; 3])> {
    let start = out.shaped_opaque as usize * 12;
    out.shaped[start..]
        .chunks(12)
        .filter(|q| q[0] >> 24 & 7 == 0)
        .map(|q| {
            let p = std::array::from_fn(|i| {
                let w = &q[i * 3..i * 3 + 3];
                [w[0] & 4095, w[0] >> 12 & 4095, w[1] & 4095].map(|v| v as f32 / 100.0 - 2.0)
            });
            (p, octahedral(q[2] & 0xFFFF))
        })
        .collect()
}

/// `shaped::octahedral` undone (as `render/shaped.ts` does).
fn octahedral(bits: u32) -> [f32; 3] {
    let e = [(bits & 255) as f32 / 255.0 * 2.0 - 1.0, (bits >> 8) as f32 / 255.0 * 2.0 - 1.0];
    let mut n = [e[0], 1.0 - e[0].abs() - e[1].abs(), e[1]];
    if n[1] < 0.0 {
        let (x, z) = (n[0], n[2]);
        n[0] = (1.0 - z.abs()) * x.signum();
        n[2] = (1.0 - x.abs()) * z.signum();
    }
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    n.map(|v| v / l)
}

/// A ball of leaves round (16, 16, 16) of radius `r`, with a trunk up into it.
fn ball(r: i32) -> impl Fn(i32, i32, i32) -> BlockId {
    move |x, y, z| {
        let (dx, dy, dz) = (x - 16, y - 16, z - 16);
        if dx == 0 && dz == 0 && (6..=16).contains(&y) {
            LOG
        } else if dx * dx + dy * dy + dz * dz <= r * r {
            if dx > 1 {
                BIRCH_LEAVES
            } else {
                LEAVES
            }
        } else {
            AIR
        }
    }
}

#[test]
fn a_lone_leaf_is_three_cards_and_a_buried_one_one() {
    let lone = world(|x, y, z| if (x, y, z) == (5, 5, 5) { LEAVES } else { AIR });
    assert_eq!(cards(&mesh(&mut Mesher::new(), &lone, [0, 0, 0])).len(), 3);
    // A 3×3×3 block of leaves: 26 that show, one inside them.
    let cube =
        world(|x, y, z| if (4..7).contains(&x) && (4..7).contains(&y) && (4..7).contains(&z) { LEAVES } else { AIR });
    assert_eq!(cards(&mesh(&mut Mesher::new(), &cube, [0, 0, 0])).len(), 26 * 3 + 1);
}

#[test]
fn a_chunk_meshes_the_same_whatever_was_meshed_before() {
    let w = world(ball(6));
    let fresh = mesh(&mut Mesher::new(), &w, [0, 0, 0]);
    let mut m = Mesher::new();
    mesh(&mut m, &w, [-1, -1, -1]);
    mesh(&mut m, &w, [0, 0, -1]);
    let again = mesh(&mut m, &w, [0, 0, 0]);
    assert!(fresh.shaped_cutout > 0);
    assert_eq!((fresh.shaped, fresh.shaped_opaque), (again.shaped, again.shaped_opaque));
}

#[test]
fn a_crown_is_lit_as_a_ball() {
    // Cards on the outer shell of the ball have normals pointing out of it, so it shades as one rounded volume.
    let out = mesh(&mut Mesher::new(), &world(ball(6)), [0, 0, 0]);
    let (mut outer, mut out_facing) = (0, 0);
    for (p, n) in cards(&out) {
        let c: [f32; 3] = std::array::from_fn(|k| p.iter().map(|v| v[k]).sum::<f32>() / 4.0 - 16.5);
        let d = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        if d > 4.5 {
            outer += 1;
            out_facing += usize::from(c[0] * n[0] + c[1] * n[1] + c[2] * n[2] > 0.3 * d);
        }
    }
    assert!(outer > 300 && out_facing * 100 >= outer * 90, "{out_facing} of {outer} outer cards face out");
}

#[test]
fn leaves_on_a_chunk_border_are_drawn_once() {
    // A slab of leaves across x = 0: each chunk draws the cards of its own leaves only.
    let w = world(|x, y, z| if (-2..2).contains(&x) && y == 5 && (4..8).contains(&z) { LEAVES } else { AIR });
    let left = cards(&mesh(&mut Mesher::new(), &w, [-1, 0, 0])).len();
    let right = cards(&mesh(&mut Mesher::new(), &w, [0, 0, 0])).len();
    assert_eq!((left, right), (2 * 4 * 3, 2 * 4 * 3));
}

#[test]
fn evergreens_stay_full_and_drop_no_litter_all_year() {
    use super::season::{
        species_look, SPECIES_BAMBOO, SPECIES_EUCALYPTUS, SPECIES_PALM, SPECIES_PINE, SPECIES_REDWOOD,
    };
    for sp in [SPECIES_PINE, SPECIES_REDWOOD, SPECIES_EUCALYPTUS, SPECIES_PALM, SPECIES_BAMBOO] {
        for day in 0..36 {
            let look = species_look(sp as usize, day as f32 / 36.0);
            assert!(
                (look.cover - 1.0).abs() < 1e-5,
                "evergreen {sp} dropped leaves on day {day}: cover={}",
                look.cover
            );
            assert_eq!(look.litter_cover, 0.0, "evergreen {sp} dropped litter on day {day}");
            assert!(look.mix <= 0.30, "evergreen {sp} shifted colour too strongly on day {day}: mix={}", look.mix);
        }
    }
}

#[test]
fn deciduous_and_cherry_species_follow_accurate_phenology() {
    use super::season::{species_look, SPECIES_ACACIA, SPECIES_BAOBAB, SPECIES_BIRCH, SPECIES_CHERRY, SPECIES_OAK};
    // Birch: brilliant golden autumn, bare before winter, buds early in spring.
    let birch_aut = species_look(SPECIES_BIRCH as usize, 0.62);
    assert!(birch_aut.mix > 0.85 && birch_aut.a[0] > 0.75 && birch_aut.a[1] > 0.60 && birch_aut.a[2] < 0.25);
    assert_eq!(species_look(SPECIES_BIRCH as usize, 0.80).cover, 0.0);
    assert!(species_look(SPECIES_BIRCH as usize, 0.00).cover > 0.6);

    // Oak: russet/amber autumn, holds light marcescence into early winter, bare in mid-winter.
    let oak_aut = species_look(SPECIES_OAK as usize, 0.65);
    assert!(oak_aut.mix > 0.8 && oak_aut.a[0] > oak_aut.a[1]);
    let oak_early_win = species_look(SPECIES_OAK as usize, 0.77);
    assert!(oak_early_win.cover > 0.01 && oak_early_win.cover < 0.15);
    assert_eq!(species_look(SPECIES_OAK as usize, 0.88).cover, 0.0);

    // Cherry: pink sakura blossoms in spring (mix=0), pink petal litter late spring, green summer, red autumn, bare winter.
    let cherry_spr = species_look(SPECIES_CHERRY as usize, 0.08);
    assert_eq!(cherry_spr.mix, 0.0);
    assert_eq!(cherry_spr.cover, 1.0);
    let cherry_petals = species_look(SPECIES_CHERRY as usize, 0.14);
    assert!(cherry_petals.litter_cover > 0.7 && cherry_petals.litter_col[0] < 0.0);
    let cherry_sum = species_look(SPECIES_CHERRY as usize, 0.36);
    assert!(cherry_sum.mix > 0.95 && cherry_sum.a[1] > cherry_sum.a[0] && cherry_sum.a[1] > cherry_sum.a[2]);
    let cherry_aut = species_look(SPECIES_CHERRY as usize, 0.63);
    assert!(cherry_aut.mix > 0.95 && cherry_aut.a[0] > cherry_aut.a[1] && cherry_aut.a[0] > cherry_aut.a[2]);
    assert_eq!(species_look(SPECIES_CHERRY as usize, 0.82).cover, 0.0);

    // Savanna: baobab drops bare in dry season; acacia thins (~42%) rather than going bare.
    assert_eq!(species_look(SPECIES_BAOBAB as usize, 0.70).cover, 0.0);
    assert!(species_look(SPECIES_BAOBAB as usize, 0.20).cover > 0.95);
    let acacia_dry = species_look(SPECIES_ACACIA as usize, 0.75);
    assert!(acacia_dry.cover > 0.35 && acacia_dry.cover < 0.50);
    assert_eq!(species_look(SPECIES_ACACIA as usize, 0.25).cover, 1.0);
}

#[test]
fn leaf_cards_encode_species_and_consistent_drop_hash() {
    use super::season::species_of;
    use crate::block::{
        ACACIA_LEAVES, BAMBOO_LEAVES, BAOBAB_LEAVES, CHERRY_BLOSSOM, EUCALYPTUS_LEAVES, FACE_TEX, PALM_FRONDS,
        PINE_LEAVES, REDWOOD_NEEDLES,
    };
    let all = [
        LEAVES,
        BIRCH_LEAVES,
        PINE_LEAVES,
        CHERRY_BLOSSOM,
        PALM_FRONDS,
        BAOBAB_LEAVES,
        ACACIA_LEAVES,
        REDWOOD_NEEDLES,
        EUCALYPTUS_LEAVES,
        BAMBOO_LEAVES,
    ];
    for b in all {
        let w = world(|x, y, z| if (x, y, z) == (5, 5, 5) { b } else { AIR });
        let out = mesh(&mut Mesher::new(), &w, [0, 0, 0]);
        let start = out.shaped_opaque as usize * 12;
        let quads: Vec<&[u32]> = out.shaped[start..].chunks(12).filter(|q| q[0] >> 24 & 7 == 0).collect();
        assert!(!quads.is_empty(), "species block {b} emitted no leaf cards");
        let want_sp = u32::from(species_of(b));
        let base_layer = u32::from(FACE_TEX[b as usize][0]);
        for q in quads {
            let drop0 = ((q[0] >> 30) << 4) | ((q[1] >> 15) & 15);
            for i in 0..4 {
                let v = &q[i * 3..i * 3 + 3];
                let layer = (v[2] >> 16) & 2047;
                let sp = (v[2] >> 27) & 15;
                let is_litter = v[2] >> 31;
                let drop_i = ((v[0] >> 30) << 4) | ((v[1] >> 15) & 15);
                assert_eq!(sp, want_sp, "wrong species index for leaf block {b}");
                assert_eq!(is_litter, 0, "crown card must not be marked as litter");
                assert_eq!(drop_i, drop0, "all four corners of a card must share its drop hash");
                assert!(layer == base_layer || b == LEAVES, "layer mismatch for {b}: {layer}");
            }
        }
    }
}

#[test]
fn season_layers_and_ground_respect_grass_flowers_and_ore_indicators() {
    use super::season::{pack_ground, season_layers, ROLE_FLOWER, ROLE_GRASS, ROLE_NONE, ROLE_WOODLAND};
    use crate::block::tex;
    let mask = season_layers();
    let role = |l: u16| (mask[usize::from(l) >> 4] >> ((usize::from(l) & 15) * 2)) & 3;
    assert_eq!(role(tex::GRASS_TOP), ROLE_GRASS);
    assert_eq!(role(tex::GRASS_TUFT), ROLE_GRASS);
    assert_eq!(role(tex::FERN), ROLE_WOODLAND);
    assert_eq!(role(tex::REED), ROLE_WOODLAND);
    assert_eq!(role(tex::DAISY), ROLE_FLOWER);
    assert_eq!(role(tex::POPPY), ROLE_FLOWER);
    assert_eq!(role(tex::BLUEBELL), ROLE_FLOWER);
    for l in [tex::INDICATOR_IRON, tex::INDICATOR_COAL, tex::INDICATOR_COPPER, tex::INDICATOR_PALE, tex::STONE] {
        assert_eq!(role(l), ROLE_NONE, "layer {l} must stay unshifted year-round");
    }
    let spring = pack_ground(0.12);
    let autumn = pack_ground(0.64);
    let winter = pack_ground(0.82);
    assert!(spring[1] > spring[0], "spring grass is lush green");
    assert!(autumn[0] > autumn[2], "autumn grass warms toward yellow-ochre");
    assert_eq!(spring[9], 1.0, "meadows bloom in spring");
    assert_eq!(winter[9], 0.0, "wildflowers go dormant in winter");
    assert!(spring[10] > 1.0 && spring[11] > 0.95, "spring 3D grass is tall and dense");
    assert!(autumn[10] < spring[10] && autumn[10] > winter[10], "autumn 3D grass shortens toward winter");
    assert!(winter[10] < 0.5 && winter[11] < 0.5, "winter 3D grass is short and sparse");
}

#[test]
fn palm_fronds_connect_to_trunk_crown_and_stay_within_packing_bounds() {
    use crate::block::{PALM_LOG, SAND};
    use crate::math::IVec3;
    use crate::worldgen::{grow, height_of};
    const PALM: usize = 5;
    for seed in 1u32..=10 {
        let mut c = Chunk::uniform(AIR);
        for z in 0..32 {
            for x in 0..32 {
                c.set(x, 3, z, SAND);
            }
        }
        let mut top_log = IVec3::new(16, 0, 16);
        let h = height_of(PALM, seed.wrapping_mul(0x9E37_79B1));
        grow(PALM, IVec3::new(16, 3, 16), h, seed, |p, b, _| {
            if (0..32).contains(&p.x) && (0..32).contains(&p.z) && (0..32).contains(&p.y) {
                c.set(p.x as usize, p.y as usize, p.z as usize, b);
                if b == PALM_LOG && p.y > top_log.y {
                    top_log = p;
                }
            }
        });
        let air = Chunk::uniform(AIR);
        let mut refs = [&air; 27];
        refs[neighbor_index(0, 0, 0)] = &c;
        let out = Mesher::new().mesh(&refs, &DAYLIGHT, None);
        let frond_quads = cards(&out);
        assert!(frond_quads.len() >= 20, "palm seed {seed} emitted too few frond quads: {}", frond_quads.len());
        let hub = [top_log.x as f32 + 0.5, top_log.y as f32 + 0.8, top_log.z as f32 + 0.5];
        let mut touching_crown = 0usize;
        let mut radial_outward = 0usize;
        for (q, _) in &frond_quads {
            let base = [(q[0][0] + q[1][0]) * 0.5, (q[0][1] + q[1][1]) * 0.5, (q[0][2] + q[1][2]) * 0.5];
            let tip = [(q[2][0] + q[3][0]) * 0.5, (q[2][1] + q[3][1]) * 0.5, (q[2][2] + q[3][2]) * 0.5];
            let d_base = ((base[0] - hub[0]).powi(2) + (base[1] - hub[1]).powi(2) + (base[2] - hub[2]).powi(2)).sqrt();
            if d_base < 0.65 {
                touching_crown += 1;
            }
            let r_base = ((base[0] - hub[0]).powi(2) + (base[2] - hub[2]).powi(2)).sqrt();
            let r_tip = ((tip[0] - hub[0]).powi(2) + (tip[2] - hub[2]).powi(2)).sqrt();
            if r_tip > r_base {
                radial_outward += 1;
            }
        }
        assert!(
            touching_crown >= 10,
            "palm seed {seed} has too few frond bases connected to crown hub: {touching_crown}"
        );
        assert!(
            radial_outward * 100 >= frond_quads.len() * 90,
            "palm seed {seed}: only {radial_outward}/{} frond quads point radially outward",
            frond_quads.len()
        );
    }

    // Palm crown straddling x = 0 chunk border must not clamp any frond vertex to the -2.0 packing floor.
    let mut blocks = HashMap::new();
    let mut put = |p: IVec3, b: BlockId, _| {
        blocks.insert((p.x, p.y, p.z), b);
    };
    grow(PALM, IVec3::new(-1, 3, 16), 8, 7, &mut put);
    let w = world(|x, y, z| blocks.get(&(x, y, z)).copied().unwrap_or(if y == 3 { SAND } else { AIR }));
    for cx in [-1, 0] {
        let out = mesh(&mut Mesher::new(), &w, [cx, 0, 0]);
        for (q, _) in cards(&out) {
            for pt in q {
                assert!(pt[0] > -1.99 && pt[1] > -1.99 && pt[2] > -1.99, "frond vertex clamped on chunk {cx}: {pt:?}");
            }
        }
    }
}

/// Decodes far-LOD leaf cards (`MeshOutput::shaped_far`) into positions and normals.
fn far_cards(out: &MeshOutput) -> Vec<([[f32; 3]; 4], [f32; 3])> {
    out.shaped_far
        .chunks(12)
        .map(|q| {
            let p = std::array::from_fn(|i| {
                let w = &q[i * 3..i * 3 + 3];
                [w[0] & 4095, w[0] >> 12 & 4095, w[1] & 4095].map(|v| v as f32 / 100.0 - 2.0)
            });
            (p, octahedral(q[2] & 0xFFFF))
        })
        .collect()
}

fn card_width(p: [[f32; 3]; 4]) -> f32 {
    let d = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

#[test]
fn far_canopy_uses_fewer_larger_cards_and_skips_buried_leaves() {
    use crate::block::{
        ACACIA_LEAVES, BAMBOO_LEAVES, BAOBAB_LEAVES, CHERRY_BLOSSOM, EUCALYPTUS_LEAVES, PALM_FRONDS, PINE_LEAVES,
        REDWOOD_NEEDLES,
    };
    // A lone leaf emits 3 near cards and 1 larger far card.
    let lone = world(|x, y, z| if (x, y, z) == (5, 5, 5) { LEAVES } else { AIR });
    let lone_out = mesh(&mut Mesher::new(), &lone, [0, 0, 0]);
    let near = cards(&lone_out);
    let far = far_cards(&lone_out);
    assert_eq!((near.len(), far.len()), (3, 1));
    assert!(card_width(far[0].0) > card_width(near[0].0) * 1.35, "far card should be ~1.45x larger than near");

    // A 3x3x3 cube of leaves: 26 exposed (8 corners + 12 edges + 6 faces), 1 buried.
    // Near: 26 * 3 + 1 = 79 cards; Far: <= 26 (buried emits 0, dense flat faces half-thinned).
    let cube =
        world(|x, y, z| if (4..7).contains(&x) && (4..7).contains(&y) && (4..7).contains(&z) { LEAVES } else { AIR });
    let cube_out = mesh(&mut Mesher::new(), &cube, [0, 0, 0]);
    let (cn, cf) = (cards(&cube_out).len(), far_cards(&cube_out).len());
    assert_eq!(cn, 79);
    assert!(cf > 0 && cf <= 26, "expected far cube cards in 1..=26, got {cf}");

    // A full crown (ball radius 6): far vertex count is at most a third of near, and outer normals still face out.
    let crown_out = mesh(&mut Mesher::new(), &world(ball(6)), [0, 0, 0]);
    let (near_n, far_list) = (cards(&crown_out).len(), far_cards(&crown_out));
    assert!(far_list.len() * 3 <= near_n, "far crown cards ({}) should be <= 1/3 of near ({near_n})", far_list.len());
    let (mut outer, mut out_facing) = (0, 0);
    for (p, n) in &far_list {
        let c: [f32; 3] = std::array::from_fn(|k| p.iter().map(|v| v[k]).sum::<f32>() / 4.0 - 16.5);
        let d = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        if d > 4.5 {
            outer += 1;
            out_facing += usize::from(c[0] * n[0] + c[1] * n[1] + c[2] * n[2] > 0.3 * d);
        }
    }
    assert!(outer > 80 && out_facing * 100 >= outer * 90, "{out_facing} of {outer} far outer cards face out");

    // Every species (including eucalyptus hanging cards and palm fronds) stays strictly within packing bounds at x=0.
    for b in [
        LEAVES,
        BIRCH_LEAVES,
        PINE_LEAVES,
        CHERRY_BLOSSOM,
        PALM_FRONDS,
        BAOBAB_LEAVES,
        ACACIA_LEAVES,
        REDWOOD_NEEDLES,
        EUCALYPTUS_LEAVES,
        BAMBOO_LEAVES,
    ] {
        let w = world(|x, y, z| if (x, y, z) == (0, 0, 0) { b } else { AIR });
        let out = mesh(&mut Mesher::new(), &w, [0, 0, 0]);
        let fc = far_cards(&out);
        assert!(!fc.is_empty(), "species {b} emitted no far cards");
        assert!(fc.len() < cards(&out).len(), "species {b} far cards ({}) not fewer than near", fc.len());
        for (q, _) in fc {
            for pt in q {
                assert!(pt[0] > -1.99 && pt[1] > -1.99 && pt[2] > -1.99, "species {b} far vertex clamped: {pt:?}");
            }
        }
    }
}

#[test]
fn far_palm_crown_uses_fewer_quads_and_stays_in_bounds() {
    use crate::block::SAND;
    use crate::math::IVec3;
    use crate::worldgen::grow;
    const PALM: usize = 5;
    let mut blocks = HashMap::new();
    let mut put = |p: IVec3, b: BlockId, _| {
        blocks.insert((p.x, p.y, p.z), b);
    };
    grow(PALM, IVec3::new(16, 3, 16), 8, 7, &mut put);
    let w = world(|x, y, z| blocks.get(&(x, y, z)).copied().unwrap_or(if y == 3 { SAND } else { AIR }));
    let out = mesh(&mut Mesher::new(), &w, [0, 0, 0]);
    let (near_n, far_list) = (cards(&out).len(), far_cards(&out));
    assert!(far_list.len() * 3 <= near_n, "far palm quads ({}) should be <= 1/3 of near ({near_n})", far_list.len());
    for (q, _) in far_list {
        for pt in q {
            assert!(pt[0] > -1.99 && pt[1] > -1.99 && pt[2] > -1.99, "far palm vertex clamped: {pt:?}");
        }
    }
}
