use super::*;

fn layer_px(layer: u16) -> Vec<[u8; 4]> {
    (0..16).flat_map(|y| (0..16).map(move |x| pixel(layer, x, y))).collect()
}

/// A layer and its alternates.
fn looks(layer: u16) -> Vec<u16> {
    let first = tex::alternates(layer);
    std::iter::once(layer).chain(first..first + crate::block::looks::ALTERNATES).collect()
}

/// The pigment heaps wear the colour of the concrete they tint (`decor.rs`), so a heap and its block read as a pair.
#[test]
fn each_pigment_heap_matches_its_concrete() {
    let mean = |layer: u16| {
        let px = layer_px(layer);
        [0, 1, 2].map(|c| px.iter().map(|p| i32::from(p[c])).sum::<i32>() / px.len() as i32)
    };
    for (heap, concrete) in [
        (tex::PIGMENT_RED, tex::RED_CONCRETE),
        (tex::PIGMENT_GREEN, tex::GREEN_CONCRETE),
        (tex::PIGMENT_BLACK, tex::BLACK_CONCRETE),
        (tex::PIGMENT_WHITE, tex::WHITE_CONCRETE),
        (tex::PIGMENT_YELLOW, tex::YELLOW_CONCRETE),
    ] {
        let (a, b) = (mean(heap), mean(concrete));
        assert!((0..3).all(|c| (a[c] - b[c]).abs() < 40), "layer {heap} {a:?} against {concrete} {b:?}");
    }
}

/// Sixteen coloured concretes (five ground, eleven mixed) are told apart on sight: no two share a mean colour within 40.
#[test]
fn the_sixteen_concretes_are_far_apart_in_colour() {
    let mean = |layer: u16| {
        let px = layer_px(layer);
        [0, 1, 2].map(|c| px.iter().map(|p| f64::from(p[c])).sum::<f64>() / px.len() as f64)
    };
    let layers: Vec<u16> =
        [tex::RED_CONCRETE, tex::GREEN_CONCRETE, tex::BLACK_CONCRETE, tex::WHITE_CONCRETE, tex::YELLOW_CONCRETE]
            .into_iter()
            .chain(tex::TINT_FIRST..=tex::TINT_LAST)
            .collect();
    assert_eq!(layers.len(), 16);
    for (i, &a) in layers.iter().enumerate() {
        for &b in &layers[i + 1..] {
            let (m, n) = (mean(a), mean(b));
            let d = ((m[0] - n[0]).powi(2) + (m[1] - n[1]).powi(2) + (m[2] - n[2]).powi(2)).sqrt();
            assert!(d >= 40.0, "layers {a} and {b} are {d:.0} apart");
        }
    }
}

/// Sixteen stained glass layers are translucent inside an opaque border and distinct from each other in colour.
#[test]
fn stained_glass_layers_are_translucent_and_distinct() {
    let interior_mean = |layer: u16| {
        let mut sum = [0.0; 3];
        let mut count = 0.0;
        for y in 1..15 {
            for x in 1..15 {
                let c = pixel(layer, x, y);
                assert!(c[3] > 0 && c[3] < 255, "layer {layer} ({x},{y}) should be translucent, got alpha {}", c[3]);
                for i in 0..3 {
                    sum[i] += f64::from(c[i]);
                }
                count += 1.0;
            }
        }
        assert_eq!(pixel(layer, 0, 0)[3], 255, "frame border is opaque");
        sum.map(|s| s / count)
    };
    let layers: Vec<u16> = (tex::STAINED_GLASS_FIRST..=tex::STAINED_GLASS_LAST).collect();
    assert_eq!(layers.len(), 16);
    for (i, &a) in layers.iter().enumerate() {
        let ma = interior_mean(a);
        for &b in &layers[i + 1..] {
            let mb = interior_mean(b);
            let d = ((ma[0] - mb[0]).powi(2) + (ma[1] - mb[1]).powi(2) + (ma[2] - mb[2]).powi(2)).sqrt();
            assert!(d >= 40.0, "stained glass layers {a} and {b} are {d:.0} apart");
        }
    }
}

#[test]
fn every_layer_is_generated() {
    let px = generate();
    let bytes = TEX_SIZE * TEX_SIZE * 4;
    assert_eq!(px.len(), tex::COUNT * bytes);
    for layer in 0..tex::COUNT {
        let slice = &px[layer * bytes..(layer + 1) * bytes];
        let magenta = slice.chunks(4).filter(|c| c == &[255, 0, 255, 255]).count();
        assert_eq!(magenta, 0, "layer {layer} fell through to the placeholder");
    }
}

#[test]
fn painted_layers_are_repeated_and_plants_are_finer() {
    let px = generate();
    let at = |layer: u16, x: usize, y: usize| {
        let i = ((usize::from(layer) * TEX_SIZE + y) * TEX_SIZE + x) * 4;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    };
    let scale = TEX_SIZE / BASE;
    for (x, y) in [(0, 0), (5, 9), (15, 15)] {
        let want = pixel(tex::STONE, x as i32, y as i32);
        assert_eq!(
            at(tex::STONE, x * scale + scale - 1, y * scale),
            want,
            "a block's texel fills its {scale} x {scale} square"
        );
    }
    // A plant is drawn texel by texel: many more distinct colours than a repeated 16 x 16 pattern could hold per quadrant.
    for layer in [tex::GRASS_TUFT, tex::FERN, tex::INDICATOR_COAL, tex::SAPLING] {
        assert!(hires::covers(layer));
        let colours: std::collections::HashSet<[u8; 4]> =
            (0..TEX_SIZE).flat_map(|y| (0..TEX_SIZE).map(move |x| (x, y))).map(|(x, y)| at(layer, x, y)).collect();
        assert!(colours.len() > 60, "layer {layer} has only {} colours", colours.len());
    }
}

#[test]
fn plants_are_cutouts_that_keep_their_colour_and_stand_on_the_ground() {
    let px = generate();
    let at = |layer: u16, x: usize, y: usize| {
        let i = ((usize::from(layer) * TEX_SIZE + y) * TEX_SIZE + x) * 4;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    };
    let plants = (tex::GRASS_TUFT..=tex::LICHEN).chain(tex::BIRCH_SAPLING..=tex::INDICATOR_PALE).chain([tex::SAPLING]);
    for layer in plants {
        let (mut open, mut solid) = (0, 0);
        for y in 0..TEX_SIZE {
            for x in 0..TEX_SIZE {
                let c = at(layer, x, y);
                assert!(c[3] == 0 || c[3] == 255, "layer {layer}: alpha is all or nothing");
                if c[3] == 0 {
                    open += 1;
                    assert!(
                        c[0] != 0 || c[1] != 0 || c[2] != 0,
                        "layer {layer}: a transparent texel needs its plant's colour"
                    );
                } else {
                    solid += 1;
                }
            }
        }
        let area = TEX_SIZE * TEX_SIZE;
        assert!(solid > area / 40 && open > area / 3, "layer {layer}: {solid} solid and {open} open of {area}");
        let rooted = layer == tex::LICHEN
            || (0..TEX_SIZE).any(|x| at(layer, x, TEX_SIZE - 1)[3] == 255 || at(layer, x, TEX_SIZE - 2)[3] == 255);
        assert!(rooted, "layer {layer} should touch the ground");
    }
}

#[test]
fn alternates_map_back_to_their_base() {
    for base in crate::block::looks::WITH_ALTERNATES {
        for (i, layer) in looks(base).into_iter().enumerate() {
            assert_eq!(tex::look(layer), (base, i as u16));
        }
    }
    assert_eq!(usize::from(tex::FIRST_ALT + 6 * crate::block::looks::ALTERNATES), usize::from(tex::RUSTY_GRASS_TOP));
    assert_eq!(tex::look(tex::STONE), (tex::STONE, 0));
}

#[test]
fn natural_surfaces_have_no_tile_border() {
    // Compare wrap-edge jumps with interior pixel jumps, not identical first/last pixels:
    // neighbouring texels should remain neighbours when a greedy quad repeats the texture.
    let mut layers = vec![
        tex::STONE,
        tex::DIRT,
        tex::GRASS_TOP,
        tex::SAND,
        tex::BEDROCK,
        tex::SPENT_ROCK,
        tex::GRANITE,
        tex::SANDSTONE,
        tex::BASALT,
        tex::GAS_SHALE,
    ];
    layers.extend(tex::RUSTY_SOIL..=tex::PALE_SOIL);
    layers.extend(tex::RUSTY_GRASS_TOP..=tex::PALE_GRASS_TOP);
    layers.extend(tex::RUSTY_SAND..=tex::PALE_SAND);
    layers.extend(crate::block::looks::WITH_ALTERNATES.iter().flat_map(|&l| looks(l)));
    for layer in layers {
        let mut interior = 0u32;
        let mut seam = 0u32;
        let difference = |a: [u8; 4], b: [u8; 4]| (0..3).map(|i| a[i].abs_diff(b[i]) as u32).sum::<u32>();
        for y in 0..16 {
            for x in 0..16 {
                let p = pixel(layer, x, y);
                for (xx, yy, edge) in [((x + 1) % 16, y, x == 15), (x, (y + 1) % 16, y == 15)] {
                    let d = difference(p, pixel(layer, xx, yy));
                    if edge {
                        seam += d;
                    } else {
                        interior += d;
                    }
                }
            }
        }
        assert!(seam * 15 <= interior * 2 + 480, "layer {layer} has a visible wrap border");
    }
}

#[test]
fn surface_hints_are_a_shade_off_their_plain_surface() {
    let pairs = [
        (tex::DIRT, tex::RUSTY_SOIL),
        (tex::GRASS_TOP, tex::RUSTY_GRASS_TOP),
        (tex::GRASS_SIDE, tex::RUSTY_GRASS_SIDE),
        (tex::SAND, tex::RUSTY_SAND),
    ];
    for (plain, first) in pairs {
        for hint in first..first + 4 {
            let delta: u32 = layer_px(plain)
                .into_iter()
                .zip(layer_px(hint))
                .map(|(a, b)| (0..3).map(|i| a[i].abs_diff(b[i]) as u32).sum::<u32>())
                .sum();
            let average = delta / (16 * 16 * 3);
            assert!((4..=24).contains(&average), "hint layer {hint} differs from {plain} by {average} levels");
        }
    }
}

#[test]
fn ores_read_by_value_and_hue_in_every_look() {
    let luma = |c: [u8; 4]| (u32::from(c[0]) * 54 + u32::from(c[1]) * 183 + u32::from(c[2]) * 19) / 256;
    let count = |layer: u16, f: &dyn Fn([u8; 4]) -> bool| layer_px(layer).into_iter().filter(|&c| f(c)).count();
    for layer in looks(tex::COAL_ORE) {
        assert!(count(layer, &|c| luma(c) < 50) > 25, "coal look {layer} needs dark lumps");
    }
    for layer in looks(tex::IRON_ORE) {
        assert!(count(layer, &|c| c[0] as i32 > c[1] as i32 + 40) > 20, "iron look {layer} needs rust nodules");
    }
    for layer in looks(tex::COPPER_ORE) {
        assert!(count(layer, &|c| c[1] as i32 > c[0] as i32 + 40) > 15, "copper look {layer} needs green crusts");
    }
    for layer in looks(tex::QUARTZ_ORE) {
        assert!(count(layer, &|c| luma(c) > 200) > 20, "quartz look {layer} needs bright crystals");
    }
    for base in crate::block::looks::WITH_ALTERNATES {
        let base_px = layer_px(base);
        for alt in looks(base).into_iter().skip(1) {
            let differ = layer_px(alt).iter().zip(&base_px).filter(|(a, b)| a != b).count();
            assert!(differ > 30, "alternate {alt} looks too much like {base}");
        }
    }
}

#[test]
fn foliage_keeps_cutouts_and_colour_for_mipmaps() {
    for layer in looks(tex::LEAVES) {
        let mut holes = 0;
        for c in layer_px(layer) {
            assert!(c[3] == 0 || c[3] == 255);
            if c[3] == 0 {
                holes += 1;
                assert!(c[1] > c[0] && c[1] > c[2], "transparent texels must retain leaf RGB");
            }
        }
        assert!((25..=80).contains(&holes), "foliage needs 10–31% open area, got {holes}/256 in {layer}");
    }
}

/// Writes every layer as raw RGBA for the art tool: `OC_DUMP=<file> cargo test -q --release dump_layers -- --ignored`.
/// The file is `TEX_SIZE` and the layer count as little-endian u32s, then the layers' texels.
#[test]
#[ignore]
fn dump_layers() {
    let Ok(path) = std::env::var("OC_DUMP") else { return };
    let mut bytes = (TEX_SIZE as u32).to_le_bytes().to_vec();
    bytes.extend((tex::COUNT as u32).to_le_bytes());
    bytes.extend(generate());
    std::fs::write(path, bytes).unwrap();
}
