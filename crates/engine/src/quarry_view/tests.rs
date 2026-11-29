//! The bird's-eye view on hand-built ground by the spawn: turned to the quarry's facing, the pit darker, leaves left out.

use super::*;
use crate::action::Action;
use crate::block::{LEAVES, QUARRY, STONE, WATER};
use crate::tests::run_until_ready;

const EAST: u8 = 1;

#[test]
fn the_view_turns_with_the_quarry_and_darkens_the_pit() {
    let mut g = Game::new(2024, 2);
    run_until_ready(&mut g);
    let p = g.body().pos.floor() + IVec3::new(4, 0, 0);
    let world = &mut g.sim.world;
    for x in p.x - 4..=p.x + 20 {
        for z in p.z - 11..=p.z + 11 {
            for y in p.y - 8..=p.y + 6 {
                world.set_block_anywhere(IVec3::new(x, y, z), if y < p.y { STONE } else { AIR });
            }
        }
    }
    g.act(Action::Give { item: QUARRY.into(), count: 1 });
    g.run_ticks(1);
    let slot = g.inventory().slots.iter().position(|s| s.item == QUARRY.into()).unwrap() as u8;
    g.act(Action::PlaceBlock { pos: p, slot, facing: EAST, against: p - IVec3::new(0, 1, 0) });
    g.run_ticks(1);
    // Facing east, ahead is +X and its right +Z: water 3 ahead on the right, a dug column 3 ahead on the left, leaves
    // over the ground 2 ahead.
    let world = &mut g.sim.world;
    world.set_block_anywhere(p + IVec3::new(3, -1, 1), WATER);
    for y in 1..=5 {
        world.set_block_anywhere(p + IVec3::new(3, -y, -1), AIR);
    }
    world.set_block_anywhere(p + IVec3::new(2, 3, 0), LEAVES);

    let v = g.quarry_view_at(p);
    let (cols, rows) = (v[0] as i32, v[1] as i32);
    let half = i32::from(MAX_WIDTH) / 2 + MARGIN;
    assert_eq!((cols, rows, v[2] as i32), (2 * half + 1, i32::from(MAX_WIDTH) + 2 * MARGIN + 1, MARGIN));
    assert_eq!(v.len(), VIEW_HEADER + (cols * rows * 4) as usize);
    let cell = |ahead: i32, side: i32| {
        let i = VIEW_HEADER + (((i32::from(MAX_WIDTH) + MARGIN - ahead) * cols + side + half) * 4) as usize;
        [v[i], v[i + 1], v[i + 2], v[i + 3]]
    };
    let rgba = |c: [u8; 3]| [c[0], c[1], c[2], 255];
    let stone = rgba(g.minimap.block_color(STONE));
    assert_eq!(cell(2, 0), stone, "level ground in its own colour, leaves left out");
    assert_eq!(cell(3, 1), rgba(g.minimap.block_color(WATER)), "the right-hand side is the quarry's right");
    let pit = cell(3, -1);
    assert!(pit[3] == 255 && pit[0] < stone[0] && pit[1] < stone[1], "the dug column is darker: {pit:?} vs {stone:?}");
    assert_ne!(cell(0, 0), stone, "the quarry itself");
    assert_eq!(g.sim.pending_len(), 0);
}
