use super::*;
use crate::block::turn;

fn turns(layer: u16) -> bool {
    turn::MASK[(layer / 16) as usize] >> (2 * (layer % 16)) & 3 != 0
}

#[test]
fn the_six_looks_sit_after_every_other_layer_and_fit_the_box_layer_field() {
    assert_eq!(tex::LOOKS_FIRST, 631);
    assert_eq!(NEW_LAYERS, 35 * 5 - 5 * 3);
    assert_eq!(tex::COUNT, tex::LOOKS_FIRST as usize + NEW_LAYERS);
    const { assert!(tex::COUNT <= 1024, "box_pack keeps a layer in 10 bits") };
}

#[test]
fn every_layer_with_six_looks_turns_and_each_new_layer_belongs_to_exactly_one() {
    let mut owner = vec![None; tex::COUNT];
    for (i, &base) in WITH_LOOKS.iter().enumerate() {
        assert!(turns(base), "layer {base} has six looks but no direction-free turn");
        assert!(!WITH_LOOKS[..i].contains(&base), "layer {base} listed twice");
        for (k, other) in others(base).into_iter().enumerate() {
            assert!(other != 0 && other != base && (other as usize) < tex::COUNT);
            assert_eq!(look(other), (base, k as u16 + 1), "look {} of layer {base}", k + 1);
            assert!(owner[other as usize].replace(base).is_none(), "layer {other} is two looks");
        }
    }
    assert!((tex::LOOKS_FIRST as usize..tex::COUNT).all(|l| owner[l].is_some()), "a new layer nobody draws");
    assert_eq!(others(tex::BELT_TOP), [0; 5]);
    assert_eq!(look(tex::BELT_TOP), (tex::BELT_TOP, 0));
}

#[test]
fn ores_use_their_alternates_as_looks_and_only_the_leaves_are_still_picked_per_block() {
    let coal = alternates(tex::COAL_ORE);
    assert_eq!(others(tex::COAL_ORE)[..3], [coal, coal + 1, coal + 2]);
    assert!(others(tex::COAL_ORE)[3] >= tex::LOOKS_FIRST);
    assert_eq!(picked_per_block(tex::COAL_ORE), 0);
    assert_eq!(picked_per_block(tex::LEAVES), alternates(tex::LEAVES));
    assert_eq!(look(alternates(tex::LEAVES)), (tex::LEAVES, 1));
}

#[test]
fn the_table_holds_five_words_a_layer() {
    let t = table();
    assert_eq!(t.len(), tex::COUNT * 5);
    let at = |l: u16| &t[l as usize * 5..l as usize * 5 + 5];
    assert_eq!(at(tex::CONCRETE), others(tex::CONCRETE));
    assert_eq!(at(tex::FRAME), [0; 5]);
}

/// The art pack paints the new looks where the engine expects them: `pack_looks.json` lists `[layer, base, look]`.
#[test]
fn the_art_pack_paints_every_new_look_at_its_layer() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/art/pack_looks.json");
    let Ok(text) = std::fs::read_to_string(path) else { return }; // the pack is built by tools/art; absent is fine
    let nums: Vec<u16> = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().expect("a layer number"))
        .collect();
    assert_eq!(nums.len() % 3, 0);
    let mut painted = 0;
    for row in nums.chunks(3) {
        let (layer, base, k) = (row[0], row[1], row[2]);
        assert!((1..LOOKS).contains(&k), "look {k}");
        assert_eq!(others(base)[k as usize - 1], layer, "look {k} of layer {base}");
        painted += usize::from(layer >= tex::LOOKS_FIRST);
    }
    assert_eq!(painted, NEW_LAYERS, "every new look painted");
}
