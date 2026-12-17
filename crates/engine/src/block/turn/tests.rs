use super::*;
use crate::block::{looks, tex};

fn mode(layer: u16) -> u32 {
    MASK[(layer / 16) as usize] >> (2 * (layer % 16)) & 3
}

#[test]
fn natural_layers_and_their_alternates_turn_but_machines_and_leaves_do_not() {
    assert!(mode(tex::STONE) == 3 && mode(tex::GRASS_TOP) == 3 && mode(tex::URANIUM_ORE) == 3);
    assert!(mode(tex::SANDSTONE) == 2 && mode(tex::SAND) == 2);
    assert!(mode(tex::GRASS_SIDE) == 1 && mode(tex::PALE_GRASS_SIDE) == 1);
    let first = tex::alternates(tex::LIMESTONE);
    assert!((first..first + looks::ALTERNATES).all(|l| mode(l) == 2));
    let coal = tex::alternates(tex::COAL_ORE);
    assert!((coal..coal + looks::ALTERNATES).all(|l| mode(l) == 3));
    let leaves = tex::alternates(tex::LEAVES);
    assert!(mode(tex::LEAVES) == 0 && (leaves..leaves + looks::ALTERNATES).all(|l| mode(l) == 0));
    assert!(mode(tex::BELT_TOP) == 0 && mode(tex::STONE_BRICKS) == 0 && mode(tex::WATER) == 0);
    // Plain concrete turns; the tinted concretes keep their formwork seams in line.
    assert!(mode(tex::CONCRETE) == 3 && mode(tex::tint_layer(0)) == 0 && mode(tex::TINT_LAST) == 0);
    let limit = tex::COUNT.min(MASK_WORDS * 16) as u16;
    let turning = (0..limit).filter(|&l| mode(l) != 0).count();
    // The extra looks (`block/looks.rs`) turn like their layer.
    let new = looks::NEW_LAYERS;
    assert_eq!(turning, TURNS.len() + LAYERED.len() + UPRIGHT.len() + 5 * looks::ALTERNATES as usize + new);
    assert_eq!(MASK_WORDS * 16, 2048);
    assert_eq!(mode(601), 0);
    assert_eq!(mode(2047), 0);
}
