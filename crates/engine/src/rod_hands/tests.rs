//! One click, one cast; the next click, one reel: however many frames the button is held.

use crate::block::{STONE, WATER};
use crate::item::{ItemId, FISHING_ROD, ROPE_ITEM};
use crate::math::IVec3;
use crate::Game;

/// A player over a pool high in the air, looking down at it, with `item` in hand.
fn over_a_pool(item: ItemId) -> Game {
    let mut g = Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    g.toggle_fly();
    g.teleport(3.5, 200.0, 3.5);
    for (x, z) in (0..7).flat_map(|x| (0..7).map(move |z| (x, z))) {
        g.sim.world.set_block_anywhere(IVec3::new(x, 195, z), WATER);
    }
    g.give(item.0, 6);
    g.run_ticks(1);
    let slot = g.inventory().slots.iter().position(|s| s.item == item).unwrap();
    g.select_slot(slot as u32);
    g.set_look(0.0, -1.5);
    g.run_ticks(1);
    g
}

/// The host reports the button every frame while it is down.
fn press(g: &mut Game, frames: u32) {
    for _ in 0..frames {
        g.set_using(true);
        g.update(1.0 / 60.0);
    }
    g.set_using(false);
    g.update(1.0 / 60.0);
}

#[test]
fn a_held_click_casts_once_and_the_next_one_reels_once() {
    let mut g = over_a_pool(FISHING_ROD);
    for frames in [1, 4, 40] {
        let mut seen = Vec::new();
        for _ in 0..frames {
            g.set_using(true);
            g.update(1.0 / 60.0);
            seen.push(g.sim.fish.cast(g.local).is_some());
        }
        g.set_using(false);
        g.update(1.0 / 60.0);
        seen.push(g.sim.fish.cast(g.local).is_some());
        assert!(*seen.last().unwrap(), "cast after {frames} frames");
        assert!(seen.windows(2).filter(|w| w[0] != w[1]).count() <= 1, "one change a press: {seen:?}");
        press(&mut g, frames);
        assert!(g.sim.fish.cast(g.local).is_none(), "reeled in after {frames} frames");
    }
}

#[test]
fn a_held_click_hangs_one_coil_of_rope() {
    let mut g = over_a_pool(ROPE_ITEM);
    let ledge = IVec3::new(3, 197, 1);
    g.sim.world.set_block_anywhere(ledge, STONE);
    g.teleport(3.5, 197.0, 4.5);
    g.set_look(0.0, -0.4);
    g.update(1.0 / 60.0);
    assert_eq!(g.target.map(|h| h.block), Some(ledge));
    press(&mut g, 30);
    assert_eq!(g.inventory().count(ROPE_ITEM), 5);
}
