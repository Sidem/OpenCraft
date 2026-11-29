use super::*;
use crate::item::MINER_MK3;

#[test]
fn the_standard_palette_is_the_default_and_the_colour_blind_one_replaces_every_colour() {
    let mut g = Game::new(7, 2);
    assert_eq!(g.item_tier_colour(MINER_MK3.0), TIER_COLOURS[2], "the standard palette until one is chosen");
    g.set_tier_palette(COLOUR_BLIND);
    assert_eq!(g.item_tier_colour(MINER_MK3.0), TIER_COLOURS_CB[2]);
    for tier in 0..5u8 {
        assert_eq!(g.tier_colour(tier), TIER_COLOURS_CB[tier as usize]);
        assert!(!TIER_COLOURS.contains(&TIER_COLOURS_CB[tier as usize]), "Mk{} keeps no standard colour", tier + 1);
    }
    assert_eq!(g.tier_palette_colours(COLOUR_BLIND), TIER_COLOURS_CB.to_vec());
    assert_eq!(g.tier_palette_colours(STANDARD), TIER_COLOURS.to_vec());
    assert_eq!(colours(200), TIER_COLOURS, "an unknown palette is the standard one");
    assert!(g.tier_numbers_shown(), "the colour-blind palette puts the Mk number on icons");
    g.set_tier_palette(STANDARD);
    assert!(!g.tier_numbers_shown(), "the standard one shows colour alone");
}

#[test]
fn the_standard_palette_is_the_rarity_ladder_and_red_is_left_for_a_later_tier() {
    // White (common), green, blue, purple, orange-gold (legendary): the layers are recoloured from what they are painted in.
    assert_eq!(TIER_COLOURS, [0xf2f2f2, 0x4caf50, 0x3f7fd9, 0xa040e8, 0xf29a1f]);
    assert_ne!(PAINTED, TIER_COLOURS, "the host recolours even the standard palette until the art is redrawn");
    let reddish = |c: u32| (c >> 16) > 0xc0 && (c >> 8 & 0xff) < 0x60 && (c & 0xff) < 0x60;
    assert!(!TIER_COLOURS.iter().any(|&c| reddish(c)), "no tier is red yet");
}

#[test]
fn the_recoloured_layers_are_the_nineteen_that_wear_a_tier_colour() {
    let all = layers();
    assert_eq!(all.len(), 19 * 3, "5 stripes, 5 paints, the 4 kit cases and the 5 science packs");
    let mut seen: Vec<u16> = all.chunks(3).map(|t| t[0]).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 19, "no layer twice");
    for t in all.chunks(3) {
        assert!(t[1] < 5 && t[2] < 4 && usize::from(t[0]) < tex::COUNT, "{t:?}");
    }
}

#[test]
fn each_science_pack_wears_the_tier_colour_of_the_ring_it_opens() {
    use crate::research::{Ring, PACKS};
    let packs: Vec<u16> = layers().chunks(3).filter(|t| t[2] == 3).map(|t| t[0]).collect();
    assert_eq!(packs, PACK_LAYERS.to_vec());
    for (tier, pack) in PACKS.iter().enumerate() {
        assert_eq!(crate::item::def(*pack).unwrap().tex[1], PACK_LAYERS[tier], "pack {tier} is drawn with its layer");
        let ring = Ring::from_u8(tier as u8).unwrap();
        assert!(ring.milestone_pack().is_none_or(|p| p == *pack), "pack {tier} opens ring {tier}");
    }
    let mut g = Game::new(7, 2);
    assert_eq!(g.ring_colour(0), TIER_COLOURS[0] as i32, "the first ring is white, like its pack");
    assert_eq!(g.ring_colour(5), -1, "the sky ring has no pack");
    g.set_tier_palette(COLOUR_BLIND);
    assert_eq!(g.ring_colour(3), TIER_COLOURS_CB[3] as i32, "rings follow the chosen palette");
}

#[test]
fn the_colour_blind_palette_runs_dark_to_light() {
    let lightness =
        |c: u32| 0.2126 * f64::from(c >> 16) + 0.7152 * f64::from(c >> 8 & 0xff) + 0.0722 * f64::from(c & 0xff);
    for pair in TIER_COLOURS_CB.windows(2) {
        assert!(lightness(pair[0]) < lightness(pair[1]), "{:06x} then {:06x}", pair[0], pair[1]);
    }
}

#[test]
fn choosing_a_palette_leaves_the_state_hash_alone() {
    let mut a = Game::new(7, 2);
    a.run_ticks(3);
    a.set_tier_palette(COLOUR_BLIND);
    a.run_ticks(3);
    let mut b = Game::new(7, 2);
    b.run_ticks(6);
    assert_eq!(a.state_hash(), b.state_hash(), "a palette is not core state");
}
