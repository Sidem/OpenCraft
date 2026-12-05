use super::*;
use crate::action::Action;
use crate::block::{ASSEMBLER, BELT, STORAGE};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::footprint;
use crate::ghosts::Ghosts;
use crate::item::ItemId;
use crate::sim::{PlayerId, Sim};

const P: PlayerId = PlayerId(0);

fn spot() -> IVec3 {
    IVec3::new(500, 200, -500)
}

pub(super) fn build(sim: &mut Sim, block: BlockId, pos: IVec3, facing: u8) {
    sim.apply(P, Action::Give { item: block.into(), count: 1 });
    let slot = sim.player(P).unwrap().inventory.slots.iter().position(|s| s.item == ItemId::block(block)).unwrap();
    sim.apply(P, Action::PlaceBlock { pos, slot: slot as u8, facing, against: pos - IVec3::new(0, 1, 0) });
}

/// Two belts east, then a box, then an assembler two cells further.
fn factory() -> Sim {
    let mut sim = Sim::new(7, 2);
    build(&mut sim, BELT, spot(), 1);
    build(&mut sim, BELT, spot() + IVec3::new(1, 0, 0), 1);
    build(&mut sim, STORAGE, spot() + IVec3::new(2, 0, 0), 0);
    build(&mut sim, ASSEMBLER, spot() + IVec3::new(4, 0, 0), 1);
    sim
}

fn whole_box(sim: &Sim) -> Blueprint {
    let far = spot() + IVec3::new(12, 4, 12);
    Blueprint::copy(sim, spot() - IVec3::new(0, 0, 8), far, "Test".into()).unwrap()
}

#[test]
fn copy_takes_machine_anchors_with_facing() {
    let mut sim = factory();
    let bp = whole_box(&sim);
    let blocks: Vec<BlockId> = bp.entries.iter().map(|e| e.block).collect();
    assert_eq!(blocks, vec![BELT, BELT, STORAGE, ASSEMBLER], "one entry per machine, not per cell");
    let cells: Vec<IVec3> = bp.ghosts_at(IVec3::ZERO, 0).iter().flat_map(|g| g.cells()).collect();
    assert_eq!(bounds(cells.into_iter()), Some((IVec3::ZERO, bp.size - IVec3::new(1, 1, 1))), "the box is trimmed");
    assert_eq!((bp.entries[0].facing, bp.entries[3].facing), (1, 1));
    assert_eq!(bp.needs(true).len(), 3);
    let empty = Blueprint::copy(&sim, spot() + IVec3::new(0, 20, 0), spot() + IVec3::new(2, 22, 2), String::new());
    assert_eq!(empty, Err("Nothing to copy there"));
    build(&mut sim, BELT, spot() + IVec3::new(MAX_SPAN, 0, 0), 1);
    let wide = Blueprint::copy(&sim, spot(), spot() + IVec3::new(MAX_SPAN, 0, 0), String::new());
    assert_eq!(wide, Err("That is too wide for one blueprint"));
}

#[test]
fn the_plan_shows_every_piece_from_above() {
    let bp = whole_box(&factory());
    let plan = bp.plan();
    assert_eq!(&plan[..3], &[bp.size.x, bp.size.y, bp.size.z]);
    let pieces: Vec<&[i32]> = plan[3..].chunks_exact(PLAN_FIELDS).collect();
    assert_eq!(pieces.len(), bp.entries.len(), "one piece per entry");
    let of = |item: ItemId| pieces.iter().filter(|p| p[5] == i32::from(item.0)).count() as u32;
    for (item, n) in bp.needs(true) {
        assert_eq!(of(item), n, "the plan holds what building it needs");
    }
    let belts: Vec<&&[i32]> = pieces.iter().filter(|p| p[5] == i32::from(ItemId::block(BELT).0)).collect();
    assert!(belts.iter().all(|p| (p[6], p[7]) == (1, 1)), "belts run east and show which way: {belts:?}");
    let asm = pieces.last().unwrap();
    assert_eq!(asm[5], i32::from(ItemId::block(ASSEMBLER).0), "the tallest piece is drawn last");
    assert_eq!((asm[2] - asm[0], asm[3] - asm[1], asm[7]), (1, 1, 0), "a 2×2 machine covers 2×2 columns");
    for p in &pieces {
        assert!(p[0] >= 0 && p[2] < bp.size.x && p[1] >= 0 && p[3] < bp.size.z, "{p:?} inside the box");
    }
}

#[test]
fn four_turns_come_back_and_each_turn_keeps_the_shape() {
    let bp = whole_box(&factory());
    assert_eq!(bp.turned(4), (bp.size, bp.entries.clone()));
    let (size, entries) = bp.turned(1);
    assert_eq!(size, IVec3::new(bp.size.z, bp.size.y, bp.size.x));
    for e in &entries {
        assert!((0..size.x).contains(&e.off.x) && (0..size.z).contains(&e.off.z), "{e:?} inside {size:?}");
    }
    // The belt line ran east; a quarter turn makes it run south, one cell per step.
    assert_eq!((entries[1].off - entries[0].off, entries[0].facing), (IVec3::new(0, 0, 1), 2));
}

#[test]
fn a_turned_multi_block_machine_covers_the_turned_cells() {
    let sim = factory();
    let bp = whole_box(&sim);
    let anchor = spot() + IVec3::new(4, 0, 0);
    let fp = footprint::of(ASSEMBLER).unwrap();
    let lo = anchor - bp.entries[3].off;
    let rel: Vec<IVec3> = fp.cells(anchor, 1).iter().map(|&c| c - lo).collect();
    let origin = IVec3::new(100, 50, 100);
    let ghost = bp.ghosts_at(origin, 1).into_iter().find(|g| g.block == ASSEMBLER).unwrap();
    let mut got: Vec<IVec3> = ghost.cells().iter().map(|&c| c - origin).collect();
    let mut want: Vec<IVec3> = rel.iter().map(|c| IVec3::new(bp.size.z - 1 - c.z, c.y, c.x)).collect();
    let key = |v: &IVec3| (v.x, v.y, v.z);
    got.sort_by_key(key);
    want.sort_by_key(key);
    assert_eq!(got, want);
}

#[test]
fn stamping_plants_ghosts_and_building_clears_them() {
    let mut sim = factory();
    let bp = whole_box(&sim);
    let origin = IVec3::new(520, 200, -520);
    for g in bp.ghosts_at(origin, 0) {
        sim.apply(P, Action::PlantGhost { pos: g.pos, block: g.block, facing: g.facing, tier: g.tier });
    }
    assert_eq!(sim.ghosts.len(), 4);
    let belt = origin + bp.entries[0].off;
    assert_eq!(sim.ghosts.covering(belt).map(|g| g.block), Some(BELT));
    build(&mut sim, BELT, belt, 0);
    assert_eq!(sim.ghosts.len(), 3, "the belt's ghost is built");
}

/// A bent belt's bend rides in its facing's upper bits through the copy, a turn, the bytes, a ghost and the build.
#[test]
fn a_bent_belt_is_copied_turned_and_built_bent() {
    use crate::factory::{belt_facing, BEND_LEFT};
    let mut sim = Sim::new(7, 2);
    build(&mut sim, BELT, spot(), belt_facing(1, BEND_LEFT));
    assert_eq!(sim.factory.bend_at(spot()), Some(BEND_LEFT), "placed bent");
    let bp = whole_box(&sim);
    assert_eq!(bp.entries[0].facing, belt_facing(1, BEND_LEFT));
    assert_eq!(bp.turned(1).1[0].facing, belt_facing(2, BEND_LEFT), "a turn keeps the bend");
    assert_eq!(Blueprint::from_text(&bp.to_text()), Ok(bp.clone()));
    let origin = IVec3::new(520, 200, -520);
    let planned = bp.ghosts_at(origin, 3)[0];
    sim.apply(P, Action::PlantGhost { pos: planned.pos, block: BELT, facing: planned.facing, tier: 0 });
    let ghost = *sim.ghosts.covering(planned.pos).expect("the belt's ghost");
    assert_eq!(ghost.facing, belt_facing(0, BEND_LEFT));
    let mut w = ByteWriter::default();
    sim.ghosts.write_state(&mut w);
    assert!(Ghosts::read_state(&mut ByteReader::new(&w.bytes)).is_some(), "a bent ghost reads back");
    build(&mut sim, BELT, ghost.pos, 1);
    assert_eq!(sim.factory.placed_as(ghost.pos).map(|p| p.0), Some(belt_facing(0, BEND_LEFT)), "built as the ghost");
}

/// What a world stored before 0.19 (`WorldMeta.blueprints`): one blueprint, a belt running east and a smelter.
#[test]
fn the_blueprints_of_older_worlds_are_taken_over() {
    let mut w = ByteWriter::default();
    w.u8(1);
    w.count(1);
    w.count(4);
    w.bytes.extend_from_slice(b"Line");
    w.ivec3(IVec3::new(4, 1, 1));
    w.count(2);
    for (x, block, facing) in [(0, BELT, 1), (2, crate::block::SMELTER, 0)] {
        w.ivec3(IVec3::new(x, 0, 0));
        w.block(block);
        w.u8(facing);
        w.u8(0);
    }
    let list = import(&w.bytes).expect("reads");
    assert_eq!((list.len(), list[0].name.as_str(), list[0].entries.len()), (1, "Line", 2));
    assert_eq!(import(&w.bytes[..w.bytes.len() - 1]), None, "short");
    assert_eq!(import(&[9, 0]), None, "unknown format");
    let n = w.bytes.len();
    w.bytes[n - 2] = 9;
    assert_eq!(import(&w.bytes), None, "facing out of range");
}

#[test]
fn rename_and_delete_keep_the_held_one_straight() {
    let bp = whole_box(&factory());
    let mut lib = Library { list: vec![bp.clone(), bp.clone(), bp], held: Some(2), ..Library::default() };
    lib.rename(1, "  Smelter\nrow  ");
    assert_eq!(lib.list[1].name, "Smelterrow");
    lib.rename(1, "   ");
    assert_eq!(lib.list[1].name, "Smelterrow", "an empty name is ignored");
    lib.delete(0);
    assert_eq!(lib.held, Some(1));
    lib.delete(1);
    assert_eq!(lib.held, None);
    lib.delete(9);
    assert_eq!(lib.list.len(), 1);
}

#[test]
fn the_hands_mark_copy_and_stamp_through_the_game() {
    use crate::raycast::RayHit;
    let mut g = crate::Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    let base = g.body().eye().floor() + IVec3::new(3, 3, 3);
    let aim = |g: &mut crate::Game, block: IVec3| g.target = Some(RayHit { block, normal: IVec3::new(0, 1, 0), id: 0 });
    for i in 0..3 {
        build(&mut g.sim, BELT, base + IVec3::new(i, 0, 0), 1);
    }

    tap_z(&mut g, false);
    assert!(g.library.corner.is_none(), "marking needs ghost mode");
    g.sim.factory.research.finish("Assembly");
    g.toggle_ghost_mode();
    aim(&mut g, base);
    tap_z(&mut g, false);
    aim(&mut g, base + IVec3::new(2, 0, 0));
    g.update_plans();
    assert_eq!(g.blueprint_label().unwrap(), "3 pieces · 3 × 1 × 1", "counted before the second Z");
    tap_z(&mut g, false);
    assert_eq!((g.library.list.len(), g.library.held, g.library.corner), (1, Some(0), None), "copied into the hand");
    assert_eq!(g.library.list[0].entries.len(), 3);

    aim(&mut g, base + IVec3::new(10, 0, 10)); // stamps against the face above this block
    g.using = true;
    g.update_ghosts();
    g.update_plans();
    g.run_ticks(1);
    assert_eq!(g.sim.ghosts.len(), 3);
    assert!(g.sim.ghosts.covering(base + IVec3::new(10, 1, 10)).is_some());
    assert!(g.blueprint_label().unwrap().ends_with("3 planned"));
    // The tick re-aims at whatever the eye sees (open sky, on this terrain): aim again for the preview boxes.
    aim(&mut g, base + IVec3::new(10, 0, 10));
    assert!(!g.blueprint_boxes().is_empty());

    tap_z(&mut g, false);
    assert_eq!(g.library.held, None, "Z puts it away");
}

#[test]
fn a_third_copy_of_a_machine_offers_a_blueprint_once() {
    use crate::block::{CONSTRUCTOR, SMELTER};
    let mut g = crate::Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    let base = g.body().eye().floor() + IVec3::new(3, 3, 3);
    let place = |g: &mut crate::Game, block: BlockId, at: IVec3| {
        build(&mut g.sim, block, base + at, 1);
        g.run_ticks(1);
    };
    g.sim.factory.research.finish("Assembly");
    place(&mut g, SMELTER, IVec3::ZERO);
    place(&mut g, SMELTER, IVec3::new(4, 0, 0));
    for i in 0..3 {
        place(&mut g, BELT, IVec3::new(i, 0, 2)); // logistics never count
    }
    assert_eq!(g.repeat_prompt(), "", "two copies are not a pattern yet");
    place(&mut g, SMELTER, IVec3::new(8, 0, 0));
    let tip = g.repeat_prompt();
    assert!(tip.starts_with("Building the same again") && tip.contains("third *Smelter*"), "{tip}");
    let (lo, hi) = g.library.selection.expect("a box is preset");
    let previous = base + IVec3::new(4, 0, 0);
    assert!(lo.x <= previous.x && previous.x <= hi.x && lo.z <= previous.z && previous.z <= hi.z);
    assert!(hi.x < base.x + 8, "the box holds the previous copy, not the new one");

    g.dismiss_repeat_prompt();
    assert_eq!(g.repeat_prompt(), "");
    place(&mut g, SMELTER, IVec3::new(12, 0, 0));
    assert_eq!(g.repeat_prompt(), "", "once per kind a session");

    // A world with a blueprint already knows the tool.
    g.library.selection = None;
    g.library.list.push(Blueprint::new("Line".into(), IVec3::new(1, 1, 1), Vec::new()));
    for i in 0..3 {
        place(&mut g, CONSTRUCTOR, IVec3::new(4 * i, 0, 6));
    }
    assert_eq!((g.repeat_prompt(), g.library.selection), (String::new(), None));
}

/// A game with three smelters in a row (4 apart), so the third brought the prompt and a preset box.
fn prompted_game() -> (crate::Game, IVec3) {
    use crate::block::SMELTER;
    let mut g = crate::Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    g.sim.factory.research.finish("Assembly");
    let base = g.body().eye().floor() + IVec3::new(3, 3, 3);
    for i in 0..3 {
        build(&mut g.sim, SMELTER, base + IVec3::new(4 * i, 0, 0), 1);
        g.run_ticks(1);
    }
    assert!(g.repeat_prompt().contains("[Z] marks new corners"));
    (g, base)
}

#[test]
fn the_preset_box_shows_only_in_ghost_mode() {
    // A play-test found a gold box left standing in the world after the prompt, until B twice or a reload.
    let (mut g, base) = prompted_game();
    assert!(g.library.selection.is_some(), "the prompt presets a box");
    aim_at(&mut g, base);
    assert!(g.blueprint_boxes().is_empty(), "not drawn outside ghost mode");
    g.toggle_ghost_mode();
    aim_at(&mut g, base);
    assert!(!g.blueprint_boxes().is_empty(), "B shows it");
}

#[test]
fn ghost_mode_and_the_prompt_wait_for_assembly() {
    use crate::block::SMELTER;
    let mut g = crate::Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    let base = g.body().eye().floor() + IVec3::new(3, 3, 3);
    for i in 0..3 {
        build(&mut g.sim, SMELTER, base + IVec3::new(4 * i, 0, 0), 1);
        g.run_ticks(1);
    }
    assert_eq!((g.repeat_prompt(), g.library.selection), (String::new(), None), "no prompt, no box");
    let why = g.toggle_ghost_mode();
    assert!(!g.ghost_mode && why.contains("Assembly"), "{why}");
    g.library.list.push(Blueprint::new("Line".into(), IVec3::new(1, 1, 1), Vec::new()));
    g.blueprint_hold(0);
    assert!(!g.ghost_mode && g.library.held.is_none(), "holding a blueprint is locked too");
    g.sim.factory.research.finish("Assembly");
    assert_eq!(g.toggle_ghost_mode(), "");
    assert!(g.ghost_mode);
    g.toggle_ghost_mode();
    assert!(!g.ghost_mode, "leaving is never locked");
}

/// Z pressed and let go.
pub(super) fn tap_z(g: &mut crate::Game, exact: bool) {
    g.mark_blueprint_corner(exact);
    g.hold_box(false);
}

pub(super) fn aim_at(g: &mut crate::Game, block: IVec3) {
    g.target = Some(crate::raycast::RayHit { block, normal: IVec3::new(0, 1, 0), id: 0 });
}

#[test]
fn following_the_prompt_word_for_word_copies_a_blueprint() {
    // "Press [B]: a box is already marked … and [Enter] copies it."
    let (mut g, _) = prompted_game();
    g.toggle_ghost_mode();
    g.copy_blueprint();
    assert_eq!((g.library.list.len(), g.library.held), (1, Some(0)), "B then Enter copies the preset box");

    // "([Z] marks new corners)": two presses mark a box of the player's own, whatever was preset.
    let (mut g, base) = prompted_game();
    g.toggle_ghost_mode();
    aim_at(&mut g, base);
    tap_z(&mut g, false);
    aim_at(&mut g, base + IVec3::new(8, 0, 0));
    tap_z(&mut g, false);
    assert_eq!(g.library.list.len(), 1, "Z, Z copies");
    assert_eq!(g.library.list[0].entries.len(), 3, "the new box holds all three smelters, not the preset one");
}

#[test]
fn leaving_ghost_mode_forgets_a_half_marked_box() {
    let (mut g, base) = prompted_game();
    g.library.selection = None; // no preset box: the first Z marks a corner
    g.toggle_ghost_mode();
    aim_at(&mut g, base + IVec3::new(20, 0, 20));
    tap_z(&mut g, false);
    assert!(g.library.corner.is_some());
    g.toggle_ghost_mode();
    assert_eq!((g.library.corner, g.library.selection), (None, None), "B forgets the corner and the box");
    g.toggle_ghost_mode();
    assert_eq!(g.blueprint_label(), None, "nothing is half done");
    aim_at(&mut g, base);
    tap_z(&mut g, false);
    aim_at(&mut g, base + IVec3::new(4, 0, 0));
    tap_z(&mut g, false);
    assert_eq!(g.library.list[0].entries.len(), 2, "the box is the two new corners, not a stale one");
}

#[test]
fn the_label_says_what_is_marked() {
    let (mut g, base) = prompted_game();
    g.toggle_ghost_mode();
    assert!(g.ghost_label().starts_with("Copy this group?"), "the preset box: {}", g.ghost_label());
    aim_at(&mut g, base);
    tap_z(&mut g, false);
    aim_at(&mut g, base + IVec3::new(4, 0, 0));
    g.update_plans();
    assert!(g.ghost_label().starts_with("2 pieces · 5 × "), "{}", g.ghost_label());
    g.target = None;
    tap_z(&mut g, false); // Z at the sky clears it
    assert_eq!((g.library.corner, g.library.selection), (None, None));
    assert_eq!((g.ghost_stage_now(), g.blueprint_label()), (0, None), "nothing marked");
    for corner in [base, base + IVec3::new(4, 0, 0)] {
        aim_at(&mut g, corner);
        tap_z(&mut g, false);
    }
    assert!(g.ghost_label().starts_with("Smelter ×2"), "named by what it is: {}", g.ghost_label());
}
#[test]
fn the_blueprint_prompt_ends_by_itself() {
    use crate::block::GENERATOR;
    let mut g = crate::Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    g.sim.factory.research.finish("Assembly");
    let base = g.body().eye().floor() + IVec3::new(3, 3, 3);
    for i in 0..3 {
        build(&mut g.sim, GENERATOR, base + IVec3::new(2 * i, 0, 0), 0);
        g.run_ticks(1);
    }
    assert!(!g.repeat_prompt().is_empty());
    g.sim.tick += super::repeat::SHOW_TICKS;
    assert_eq!(g.repeat_prompt(), "");
}

#[test]
fn the_controls_panel_stage_follows_the_keys() {
    // 0 nothing marked, 1 one corner, 2 a box preset, 3 a blueprint in hand (`web/src/ui/ghost-panel.ts`).
    let (mut g, base) = prompted_game();
    assert_eq!(g.ghost_stage_now(), 2);
    g.library.selection = None;
    assert_eq!(g.ghost_stage_now(), 0);
    g.toggle_ghost_mode();
    aim_at(&mut g, base);
    tap_z(&mut g, false);
    assert_eq!(g.ghost_stage_now(), 1);
    aim_at(&mut g, base + IVec3::new(8, 0, 0));
    tap_z(&mut g, false);
    assert_eq!(g.ghost_stage_now(), 3);
    tap_z(&mut g, false); // Z puts it away
    assert_eq!(g.ghost_stage_now(), 0);
}

#[test]
fn two_corners_on_the_floor_take_what_stands_between_them() {
    use crate::block::{CONCRETE, POLE, SMELTER};
    let mut g = crate::Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    g.sim.factory.research.finish("Assembly");
    let floor = g.body().eye().floor() + IVec3::new(3, 3, 3);
    for x in 0..8 {
        for z in 0..5 {
            g.sim.world.set_block_anywhere(floor + IVec3::new(x, 0, z), CONCRETE);
        }
    }
    let up = |x, y, z| floor + IVec3::new(x, y, z);
    build(&mut g.sim, SMELTER, up(2, 1, 2), 1);
    build(&mut g.sim, BELT, up(3, 1, 2), 1);
    build(&mut g.sim, CONCRETE, up(5, 1, 2), 0);
    build(&mut g.sim, POLE, up(5, 2, 2), 0);
    build(&mut g.sim, BELT, up(2, 4, 2), 1); // one empty layer up: still part of the group
    g.toggle_ghost_mode();
    let copy = |g: &mut crate::Game, exact| {
        aim_at(g, up(0, 0, 0));
        tap_z(g, exact);
        aim_at(g, up(7, 0, 4));
        tap_z(g, exact);
        let bp = g.library.held.map(|i| g.library.list[i].clone()).expect("copied");
        g.library.held = None;
        bp
    };
    let bp = copy(&mut g, false);
    assert_eq!((bp.entries.len(), bp.size), (5, IVec3::new(4, 4, 1)), "no floor, and trimmed to the pieces");
    let floor_only = copy(&mut g, true);
    assert_eq!(floor_only.entries.len(), 40, "Shift takes the aimed blocks themselves and nothing above");
    assert_eq!(copy(&mut g, false), bp);
    assert_eq!(g.library.list.len(), 2, "the same copy again is the same blueprint");
}

#[test]
fn a_stamp_plants_what_fits_and_is_taken_back_with_one_key() {
    let (mut g, base) = prompted_game();
    g.toggle_ghost_mode();
    for corner in [base, base + IVec3::new(8, 0, 0)] {
        aim_at(&mut g, corner);
        tap_z(&mut g, false);
    }
    let stamp = |g: &mut crate::Game, at: IVec3| {
        aim_at(g, at - IVec3::new(0, 1, 0));
        g.using = true;
        g.update_ghosts();
        g.update_plans();
        g.run_ticks(1);
    };
    stamp(&mut g, base + IVec3::new(4, 0, 0));
    assert!(g.ghost_label().ends_with("Already built here"), "{}", g.ghost_label());
    // Three smelters 4 apart, one cell of rock in the way of the middle one.
    let spot = base + IVec3::new(4, 0, 9);
    g.sim.world.set_block_anywhere(spot, crate::block::STONE);
    stamp(&mut g, spot);
    assert!(g.ghost_label().ends_with("2 planned, 1 blocked"), "{}", g.ghost_label());
    assert_eq!(g.sim.ghosts.len(), 2, "the note tells the truth");
    assert_eq!(g.stamp_blocks(&g.library.list[0].ghosts_at(base + IVec3::new(0, 0, 9), 0)), vec![spot]);
    // The preview follows the core's water rule (`factory::cell_free_for`): water stops a smelter, not a belt.
    let wet = base + IVec3::new(0, 0, 14);
    g.sim.world.set_block_anywhere(wet, crate::block::WATER);
    let at_wet = |block| crate::ghosts::Ghost { pos: wet, block, facing: 0, tier: 0 };
    assert_eq!(g.spot_for(&at_wet(crate::block::SMELTER)), crate::blueprint::stamp::Spot::Blocked);
    assert_eq!(g.stamp_blocks(&[at_wet(crate::block::SMELTER)]), vec![wet]);
    assert_eq!(g.spot_for(&at_wet(BELT)), crate::blueprint::stamp::Spot::Free);
    // One of the two is built before the undo: it stays.
    let first = base + IVec3::new(0, 0, 9);
    build(&mut g.sim, crate::block::SMELTER, first, 0);
    assert_eq!(g.undo_stamp(), "1 taken back");
    g.run_ticks(1);
    assert_eq!(g.sim.ghosts.len(), 0);
    assert_eq!(g.sim.world.block_anywhere(first), Some(crate::block::SMELTER));
    assert_eq!(g.undo_stamp(), "Nothing to undo");
}

#[test]
fn unnamed_copies_are_kept_until_newer_ones_push_them_out() {
    let mut lib = Library::default();
    let one = |x: i32, name: &str| {
        let e = Entry { off: IVec3::new(x, 0, 0), block: BELT, facing: 0, tier: 0, setup: Vec::new() };
        Blueprint::new(name.into(), IVec3::new(x + 1, 1, 1), vec![e])
    };
    lib.keep(one(40, "Mine")).unwrap();
    for x in 0..20 {
        lib.keep(one(x, "")).unwrap();
    }
    assert_eq!((lib.list.len(), lib.list[0].name.as_str()), (13, "Mine"), "twelve recent ones and the named one");
    assert_eq!(lib.list[12].size.x, 20, "the newest is kept");
}
#[test]
fn blueprints_keep_belt_lift_tiers_and_normalize_legacy_blocks() {
    use crate::block::{FAST_BELT, LIFT, MINER, MINER_MK2, UNDERPASS_IN, UNDERPASS_OUT};
    use crate::item::{BELT_MK4, LIFT_MK3, MINER_MK3, UNDERPASS_MK2};
    let mut sim = crate::sim::Sim::new(2024, 2);
    let base = IVec3::new(4, 120, 4);
    let p_lift = base;
    let p_belt = base + IVec3::new(1, 0, 0);
    let p_miner = base + IVec3::new(2, 0, 0);
    let p_pass = base + IVec3::new(3, 0, 0);
    // Belt Lift Mk3
    sim.world.set_block_anywhere(p_lift, LIFT);
    sim.factory.place(&mut sim.world, LIFT, p_lift, 1, p_lift, 2);
    // Legacy FAST_BELT upgraded to Mk4
    sim.world.set_block_anywhere(p_belt, FAST_BELT);
    sim.factory.place(&mut sim.world, FAST_BELT, p_belt, 1, p_belt, 3);
    // Legacy MINER_MK2 upgraded to Mk3
    sim.world.set_block_anywhere(p_miner, MINER_MK2);
    sim.factory.place(&mut sim.world, MINER_MK2, p_miner, 0, p_miner - IVec3::new(0, 1, 0), 2);
    // Legacy UNDERPASS_OUT upgraded to Mk2
    sim.world.set_block_anywhere(p_pass, UNDERPASS_OUT);
    sim.factory.place(&mut sim.world, UNDERPASS_OUT, p_pass, 1, p_pass, 1);

    let bp = Blueprint::copy(&sim, base, base + IVec3::new(3, 0, 0), "Tiered".into()).expect("copy");
    let got: Vec<(BlockId, u8)> = bp.entries.iter().map(|e| (e.block, e.tier)).collect();
    assert_eq!(got, [(LIFT, 2), (BELT, 3), (MINER, 2), (UNDERPASS_IN, 1)]);
    let needs = bp.needs(true);
    for item in [LIFT_MK3, BELT_MK4, MINER_MK3, UNDERPASS_MK2] {
        assert!(needs.contains(&(item, 1)), "blueprint needs {item:?}: {needs:?}");
    }
    // Stamping into empty space plants every ghost cleanly.
    let dst = base + IVec3::new(0, 4, 0);
    for g in bp.ghosts_at(dst, 0) {
        sim.plant_ghost(g.pos, g.block, g.facing, g.tier);
    }
    assert_eq!(sim.ghosts.len(), 4);
}
