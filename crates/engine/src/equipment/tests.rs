use super::*;
use crate::action::Action;
use crate::block::{AIR, STONE};
use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::MAX_SLOTS;
use crate::math::Vec3;
use crate::player::Player;
use crate::save::SAVE_VERSION;
use crate::sim::{PlayerId, Sim};

const P: PlayerId = PlayerId(0);

fn inv(sim: &Sim) -> &Inventory {
    &sim.player(P).unwrap().inventory
}

fn fill(inv: &mut Inventory, upto: usize) {
    for s in inv.slots[..upto].iter_mut() {
        *s = Stack { item: STONE.into(), count: 1 };
    }
}

#[test]
fn every_piece_of_gear_is_a_single_item_for_one_slot() {
    for g in &GEAR {
        assert_eq!(crate::item::stack_size(g.item), 1, "{}", crate::item::name(g.item));
        assert!(g.slot < SLOTS && !g.blurb.is_empty());
        assert_eq!(GEAR.iter().filter(|o| o.item == g.item).count(), 1);
    }
    assert_eq!(GEAR.iter().map(|g| g.effect.pack).max(), Some(crate::inventory::MAX_SLOTS - INVENTORY_SLOTS));
}

#[test]
fn a_hauler_pack_opens_rows_and_stays_on_while_they_hold_things() {
    let mut inv = Inventory::default();
    assert_eq!(inv.capacity(), INVENTORY_SLOTS);
    inv.slots[0] = Stack { item: HAULER_PACK, count: 1 };
    assert!(inv.wear_from(0));
    assert_eq!((inv.worn[0], inv.capacity(), inv.slots[0].is_empty()), (HAULER_PACK, INVENTORY_SLOTS + 45, true));

    // The new rows take items, so the pack cannot come off.
    fill(&mut inv, INVENTORY_SLOTS + 1);
    assert_eq!(inv.add(STONE.into(), 64), 0, "room in the new row");
    inv.click_gear(0, true);
    assert_eq!(inv.worn[0], HAULER_PACK, "stays on while a stack sits in the rows it opens");
    // Emptying the rows lets it come off, into the first free slot.
    inv.slots[INVENTORY_SLOTS..].iter_mut().for_each(|s| *s = Stack::default());
    inv.slots[0] = Stack::default();
    inv.click_gear(0, true);
    assert_eq!((inv.worn[0], inv.slots[0].item, inv.capacity()), (ItemId::NONE, HAULER_PACK, INVENTORY_SLOTS));
}

#[test]
fn replacing_a_pack_puts_the_old_one_in_the_inventory() {
    let mut inv = Inventory::default();
    inv.worn[0] = HAULER_PACK;
    inv.slots[3] = Stack { item: HAULER_PACK_MK2, count: 1 };
    assert!(inv.wear_from(3));
    assert_eq!((inv.worn[0], inv.count(HAULER_PACK), inv.capacity()), (HAULER_PACK_MK2, 1, INVENTORY_SLOTS + 90));
    inv.slots.iter_mut().for_each(|s| *s = Stack::default());

    // Back to the smaller pack is refused while the big one's rows are in use, and nothing changes.
    inv.slots[INVENTORY_SLOTS + 50] = Stack { item: STONE.into(), count: 5 };
    inv.slots[3] = Stack { item: HAULER_PACK, count: 1 };
    assert!(!inv.wear_from(3));
    assert_eq!((inv.worn[0], inv.slots[3].item), (HAULER_PACK_MK2, HAULER_PACK));
    assert_eq!(inv.slots[INVENTORY_SLOTS + 50].count, 5);
}

#[test]
fn every_pack_tier_opens_one_full_page_of_forty_five_more_slots() {
    let slots = |pack: ItemId| gear(pack).unwrap().effect.pack;
    assert_eq!(PACKS.map(slots), [45, 90, 135, 180, 225]);
    assert_eq!(MAX_SLOTS, INVENTORY_SLOTS + slots(PACKS[4]));
    for w in PACKS.windows(2) {
        assert_eq!(slots(w[1]) - slots(w[0]), 45);
    }
}

#[test]
fn a_full_pack_is_raised_in_place_with_kits_and_only_when_unlocked() {
    use crate::item::{BLUE_KIT, GREEN_KIT};
    let mut inv = Inventory::default();
    inv.worn[0] = HAULER_PACK;
    fill(&mut inv, INVENTORY_SLOTS + 45);
    // Not even a free slot for the kits: take stacks out first, as a player would.
    inv.slots[0] = Stack { item: GREEN_KIT, count: PACK_KITS };
    assert!(!inv.upgrade_worn(0, |_| false), "the tech has not unlocked it");
    assert_eq!(inv.worn[0], HAULER_PACK);
    assert!(inv.upgrade_worn(0, |_| true));
    assert_eq!((inv.worn[0], inv.capacity(), inv.slots[0].is_empty()), (HAULER_PACK_MK2, INVENTORY_SLOTS + 90, true));
    assert!(inv.slots[INVENTORY_SLOTS..INVENTORY_SLOTS + 45].iter().all(|s| !s.is_empty()), "nothing moved");

    // The next step wants kits of the next colour, and as many as the recipe says.
    inv.slots[0] = Stack { item: GREEN_KIT, count: PACK_KITS };
    assert!(!inv.upgrade_worn(0, |_| true), "green kits do not make a Mk3");
    inv.slots[0] = Stack { item: BLUE_KIT, count: PACK_KITS - 1 };
    assert!(!inv.upgrade_worn(0, |_| true), "one kit short");
    inv.slots[0].count = PACK_KITS;
    assert!(inv.upgrade_worn(0, |_| true));
    assert_eq!(inv.worn[0], HAULER_PACK_MK3);

    // The last tier, and no pack at all, have nothing to raise.
    inv.worn[0] = HAULER_PACK_MK5;
    assert!(!inv.upgrade_worn(0, |_| true));
    inv.worn[0] = ItemId::NONE;
    assert!(!inv.upgrade_worn(0, |_| true));
}

#[test]
fn every_ladders_recipes_are_the_tier_below_plus_its_upgrade_step() {
    let belts = crate::tool_belt::BELTS.map(|t| t.item);
    for w in PACKS.windows(2).chain(GLOVES_TIERS.windows(2)).chain(belts.windows(2)) {
        let (next, kit, kits) = next_tier(w[0]).unwrap();
        assert_eq!(next, w[1]);
        let recipe = crate::recipes::RECIPES.iter().find(|r| r.output == next).expect("every tier is craftable");
        assert_eq!((recipe.count, recipe.inputs), (1, &[(w[0], 1), (kit, kits)][..]), "{}", crate::item::name(next));
    }
    assert_eq!((next_tier(PACKS[4]), next_tier(GLOVES_TIERS[4]), next_tier(belts[4])), (None, None, None));
}

#[test]
fn saves_from_before_the_bigger_packs_read_their_eighteen_rows() {
    use crate::inventory::LEGACY_INVENTORY_SLOTS;
    let mut w = ByteWriter::default();
    let none = Stack::default();
    let stone = Stack { item: STONE.into(), count: 9 };
    (0..LEGACY_INVENTORY_SLOTS).for_each(|i| if i == 5 { stone } else { none }.write_state(&mut w));
    none.write_state(&mut w);
    w.u8(0);
    (0..18).for_each(|i| if i == 17 { stone } else { none }.write_state(&mut w));
    (0..LEGACY_SLOTS).for_each(|i| w.item(if i == 0 { HAULER_PACK_MK2 } else { ItemId::NONE }));
    let mut r = ByteReader::new(&w.bytes);
    r.version = 41;
    let back = Inventory::read_state(&mut r).expect("reads");
    assert_eq!((back.slots[5].count, back.slots[LEGACY_INVENTORY_SLOTS + 17].count), (9, 9));
    assert_eq!((back.worn[0], r.u8().is_none()), (HAULER_PACK_MK2, true), "all of it was read, and no more");
}

#[test]
fn the_jetpack_works_only_while_worn_and_an_old_pack_jetpack_goes_on_when_a_save_loads() {
    use crate::inventory::LEGACY_INVENTORY_SLOTS;
    let mut inv = Inventory::default();
    inv.add(JETPACK, 1);
    assert!(!inv.has_jetpack(), "in the pack it does nothing");
    assert!(inv.wear_from(0) && inv.has_jetpack() && inv.count(JETPACK) == 0);
    inv.click_gear(4, true);
    assert!(!inv.has_jetpack() && inv.count(JETPACK) == 1, "Shift takes it off into the pack");

    let mut w = ByteWriter::default();
    let none = Stack::default();
    (0..LEGACY_INVENTORY_SLOTS)
        .for_each(|i| if i == 2 { Stack { item: JETPACK, count: 1 } } else { none }.write_state(&mut w));
    none.write_state(&mut w);
    w.u8(0);
    (0..18).for_each(|_| none.write_state(&mut w));
    (0..LEGACY_SLOTS).for_each(|_| w.item(ItemId::NONE));
    let mut r = ByteReader::new(&w.bytes);
    r.version = 41;
    let back = Inventory::read_state(&mut r).expect("reads");
    assert!(back.has_jetpack() && back.count(JETPACK) == 0, "worn after loading an older save");
}

#[test]
fn saves_from_before_the_gloves_slot_read_five_slots() {
    let mut w = ByteWriter::default();
    let none = Stack::default();
    (0..crate::inventory::LEGACY_INVENTORY_SLOTS).for_each(|_| none.write_state(&mut w));
    none.write_state(&mut w);
    w.u8(0);
    (0..crate::inventory::LEGACY_MAX_SLOTS - crate::inventory::LEGACY_INVENTORY_SLOTS)
        .for_each(|_| none.write_state(&mut w));
    (0..JETPACK_SLOTS).for_each(|i| w.item(if i == 4 { JETPACK } else { ItemId::NONE }));
    let mut r = ByteReader::new(&w.bytes);
    r.version = 43;
    let back = Inventory::read_state(&mut r).expect("reads");
    assert_eq!((back.worn[4], back.worn[5], r.u8().is_none()), (JETPACK, ItemId::NONE, true), "no more than five");
}

#[test]
fn the_hover_pack_shares_the_jetpacks_slot_and_works_only_while_worn() {
    let mut inv = Inventory::default();
    inv.add(HOVER_PACK, 1);
    assert!(!inv.has_hover_pack(), "in the backpack it does nothing");
    assert!(inv.wear_from(0) && inv.has_hover_pack() && !inv.has_jetpack() && inv.count(HOVER_PACK) == 0);
    inv.add(JETPACK, 1);
    let slot = inv.slots.iter().position(|s| s.item == JETPACK).unwrap();
    assert!(inv.wear_from(slot) && inv.has_jetpack() && !inv.has_hover_pack(), "the jetpack replaces it");
    assert_eq!(inv.count(HOVER_PACK), 1, "the hover pack went back to the backpack");
    inv.click_gear(4, true);
    assert!(!inv.has_jetpack() && !inv.has_hover_pack());
}

#[test]
fn gloves_fit_only_the_gloves_slot() {
    let mut inv = Inventory { cursor: Stack { item: CRAFT_GLOVES, count: 1 }, ..Default::default() };
    inv.click_gear(3, false);
    assert_eq!((inv.worn[3], inv.cursor.item), (ItemId::NONE, CRAFT_GLOVES), "not a tool belt");
    inv.click_gear(5, false);
    assert_eq!((inv.worn[5], inv.cursor.is_empty()), (CRAFT_GLOVES, true));
}

#[test]
fn goggles_fit_only_the_head_slot_and_do_not_displace_the_flight_pack() {
    let mut inv = Inventory { cursor: Stack { item: XRAY_GOGGLES, count: 1 }, ..Default::default() };
    for slot in 0..SLOTS - 1 {
        inv.click_gear(slot, false);
        assert_eq!((inv.worn[slot], inv.cursor.item), (ItemId::NONE, XRAY_GOGGLES), "not {}", SLOT_NAMES[slot]);
    }
    inv.worn[JET] = JETPACK;
    inv.click_gear(HEAD, false);
    assert!(inv.has_xray_goggles() && inv.cursor.is_empty() && inv.has_jetpack(), "both worn at once");

    // Shift-click in the pack puts them on, and Shift on the slot takes them off into the pack.
    let mut inv = Inventory::default();
    inv.add(XRAY_GOGGLES, 1);
    assert!(!inv.has_xray_goggles(), "in the pack they do nothing");
    assert!(inv.wear_from(0) && inv.has_xray_goggles() && inv.count(XRAY_GOGGLES) == 0);
    inv.click_gear(HEAD, true);
    assert!(!inv.has_xray_goggles() && inv.count(XRAY_GOGGLES) == 1);
}

#[test]
fn a_version_77_inventory_has_six_slots_and_loads_with_the_head_slot_empty() {
    let mut inv = Inventory::default();
    inv.worn[GLOVES] = CRAFT_GLOVES;
    let mut w = ByteWriter::default();
    inv.write_state_v104(&mut w);
    // Version 77 wrote six worn items and then the left-hand stack: take the seventh item out before the stack.
    let hand = {
        let mut h = ByteWriter::default();
        inv.offhand.write_state(&mut h);
        h.bytes.len()
    };
    let at = w.bytes.len() - hand - 2;
    w.bytes.drain(at..at + 2);
    let mut r = ByteReader::new(&w.bytes);
    r.version = 77;
    let back = Inventory::read_state(&mut r).expect("a version 77 inventory reads");
    assert_eq!((back.worn[GLOVES], back.worn[HEAD]), (CRAFT_GLOVES, ItemId::NONE));
    assert!(r.bytes(1).is_none(), "and the whole stream was used");
}

#[test]
fn the_cursor_swaps_gear_and_only_the_right_gear_fits() {
    let mut inv = Inventory { cursor: Stack { item: TOOL_BELT, count: 1 }, ..Default::default() };
    inv.click_gear(1, false);
    assert_eq!((inv.worn[1], inv.cursor.item), (ItemId::NONE, TOOL_BELT), "a tool belt is not boots");
    inv.click_gear(3, false);
    assert_eq!((inv.worn[3], inv.cursor.is_empty()), (TOOL_BELT, true));
    inv.click_gear(3, false);
    assert_eq!((inv.worn[3], inv.cursor.item), (ItemId::NONE, TOOL_BELT), "an empty cursor takes it off");

    inv.cursor = Stack { item: SPRING_BOOTS, count: 1 };
    inv.click_gear(1, false);
    inv.cursor = Stack { item: SERVO_BOOTS, count: 1 };
    inv.click_gear(1, false);
    assert_eq!((inv.worn[1], inv.cursor.item), (SERVO_BOOTS, SPRING_BOOTS), "boots swap");
    inv.cursor = Stack { item: STONE.into(), count: 1 };
    inv.click_gear(1, false);
    assert_eq!(inv.worn[1], SERVO_BOOTS, "stone is no gear");
}

#[test]
fn gear_rides_the_actions_and_the_save() {
    let mut sim = Sim::new(7, 2);
    sim.apply(P, Action::Give { item: HAULER_PACK, count: 1 });
    sim.apply(P, Action::Give { item: SPRING_BOOTS, count: 1 });
    for slot in 0..2 {
        sim.apply(P, Action::ClickSlot { slot, shift: true });
    }
    assert_eq!((inv(&sim).worn[0], inv(&sim).worn[1]), (HAULER_PACK, SPRING_BOOTS));
    assert_eq!(inv(&sim).count(HAULER_PACK), 0, "worn gear is not in the pack");
    sim.apply(P, Action::Give { item: STONE.into(), count: 64 * (INVENTORY_SLOTS as u32 + 4) });
    assert!(inv(&sim).slots[INVENTORY_SLOTS..].iter().any(|s| !s.is_empty()), "the pack's rows fill up");

    let mut w = ByteWriter::default();
    inv(&sim).write_state(&mut w);
    let back = Inventory::read_state(&mut ByteReader::new(&w.bytes)).expect("reads back");
    assert_eq!(back.worn, inv(&sim).worn);
    assert_eq!(back.slots, inv(&sim).slots);
    const {
        assert!(
            SAVE_VERSION >= 87,
            "the layout above is unchanged since version 29 (87 only turned old tools into a worn belt on reading)"
        )
    };

    // A save with a pack's rows full but no pack on is refused.
    let mut bad = inv(&sim).clone();
    bad.worn = [ItemId::NONE; SLOTS];
    let mut w = ByteWriter::default();
    bad.write_state(&mut w);
    assert!(Inventory::read_state(&mut ByteReader::new(&w.bytes)).is_none());
}

#[test]
fn old_saves_read_without_gear() {
    let mut inv = Inventory::default();
    inv.slots[2] = Stack { item: STONE.into(), count: 7 };
    let mut w = ByteWriter::default();
    inv.write_state(&mut w);
    // Version 28 wrote the 36 slots, the cursor and the selection, and nothing more.
    let old_len = w.bytes.len() - (MAX_SLOTS - INVENTORY_SLOTS) * 5 - SLOTS * 2;
    let mut r = ByteReader::new(&w.bytes[..old_len]);
    r.version = 28;
    let back = Inventory::read_state(&mut r).expect("reads");
    assert_eq!((back.slots[2].count, back.worn), (7, [ItemId::NONE; SLOTS]));
}

#[test]
fn boots_and_frames_scale_the_body() {
    let mut inv = Inventory::default();
    assert_eq!(inv.boost(), Default::default());
    inv.worn = [ItemId::NONE, SERVO_BOOTS, EXO_FRAME, TOOL_BELT, ItemId::NONE, ItemId::NONE, ItemId::NONE];
    let b = inv.boost();
    assert!((b.walk - 1.15).abs() < 1e-9 && (b.sprint - 1.15).abs() < 1e-9 && b.jump == 1.0 && b.step > 1.0);
    assert_eq!((inv.reach(), Inventory::default().reach()), (EXO_REACH, crate::interaction::REACH));
}

/// GEAR-SLOTS: servo boots walk up a whole block that bare feet stop at.
#[test]
fn servo_boots_step_up_a_whole_block() {
    // Ground at y < 10, and a one-block wall at z = -2 (the body walks towards -z).
    let world = |_x: i32, y: i32, z: i32| y < 10 || (y == 10 && z <= -2);
    let walk = |boost| {
        let mut p = Player::new(Vec3::new(0.5, 10.0, 0.5));
        p.boost = boost;
        p.input.forward = 1.0;
        (0..240).for_each(|_| p.step(1.0 / 120.0, &mut |x, y, z| world(x, y, z), &mut |_, _, _| AIR));
        p.pos
    };
    let mut inv = Inventory::default();
    let bare = walk(inv.boost());
    inv.worn[1] = SERVO_BOOTS;
    let servo = walk(inv.boost());
    assert!(bare.y < 10.5 && bare.z > -1.5, "bare feet stop at the wall: {bare:?}");
    assert!(servo.y > 10.9 && servo.z < -2.5, "servo boots walk up onto it: {servo:?}");
}

/// GEAR-SLOTS: a flight pack with nothing to burn glides while jump is held; let go and it falls.
#[test]
fn an_empty_flight_pack_glides_while_jump_is_held() {
    let fall = |boost, jump| {
        let mut p = Player::new(Vec3::new(0.5, 100.0, 0.5));
        p.boost = boost;
        p.input.jump = jump;
        (0..240).for_each(|_| p.step(1.0 / 120.0, &mut |_, y, _| y < 10, &mut |_, _, _| AIR));
        (100.0 - p.pos.y, -p.vel.y)
    };
    let mut inv = Inventory::default();
    inv.worn[JET] = JETPACK;
    let (glided, speed) = fall(inv.boost(), true);
    let (dropped, _) = fall(inv.boost(), false);
    let (bare, _) = fall(Default::default(), true);
    assert!(speed <= crate::player::GLIDE_FALL + 1e-9 && glided < 6.0, "glides: {glided} at {speed}");
    assert!(dropped > 15.0 && bare > 15.0, "falls without jump ({dropped}) or a pack ({bare})");
}

/// GEAR-SLOTS: the headlamp and the X-ray goggles light like a lamp in hand; nothing else on the head does.
#[test]
fn a_headlamp_or_goggles_light_the_way() {
    let mut inv = Inventory::default();
    assert_eq!(crate::held_light::reach_of(&inv), 0.0);
    for item in [HEADLAMP, XRAY_GOGGLES] {
        inv.worn[HEAD] = item;
        assert_eq!(crate::held_light::reach_of(&inv), crate::held_light::reach(crate::block::LAMP.into()));
    }
    assert_eq!(gear(HEADLAMP).map(|g| g.slot), Some(HEAD));
}

#[test]
fn spring_boots_jump_two_blocks_and_servo_boots_walk_faster() {
    let flat = |_x: i32, y: i32, _z: i32| y < 10;
    let jump_height = |boost| {
        let mut p = Player::new(Vec3::new(0.5, 10.0, 0.5));
        p.boost = boost;
        (0..24).for_each(|_| p.step(1.0 / 120.0, &mut |x, y, z| flat(x, y, z), &mut |_, _, _| AIR));
        p.input.jump = true;
        let mut apex: f64 = 0.0;
        for _ in 0..120 {
            p.step(1.0 / 120.0, &mut |x, y, z| flat(x, y, z), &mut |_, _, _| AIR);
            apex = apex.max(p.pos.y - 10.0);
        }
        apex
    };
    let mut inv = Inventory::default();
    let bare = jump_height(inv.boost());
    inv.worn[1] = SPRING_BOOTS;
    let sprung = jump_height(inv.boost());
    assert!(bare < 1.45 && sprung > 1.9 && sprung < 2.2, "bare {bare}, sprung {sprung}");

    let walked = |boost| {
        let mut p = Player::new(Vec3::new(0.5, 10.0, 0.5));
        p.boost = boost;
        p.input.forward = 1.0;
        (0..240).for_each(|_| p.step(1.0 / 120.0, &mut |x, y, z| flat(x, y, z), &mut |_, _, _| AIR));
        -(p.pos.z - 0.5)
    };
    inv.worn[1] = SERVO_BOOTS;
    let (slow, fast) = (walked(Default::default()), walked(inv.boost()));
    assert!(fast > slow * 1.1 && fast < slow * 1.2, "{slow} vs {fast}");
}

#[test]
fn worn_gear_reaches_the_body_in_a_running_game() {
    let mut g = crate::Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    g.act(Action::Give { item: SERVO_BOOTS, count: 1 });
    g.act(Action::Give { item: TOOL_BELT, count: 1 });
    for slot in 0..2 {
        g.act(Action::ClickSlot { slot, shift: true });
    }
    for _ in 0..30 {
        g.update(1.0 / 60.0);
    }
    assert_eq!(g.inventory().worn[1], SERVO_BOOTS);
    assert!((g.body().boost.walk - 1.15).abs() < 1e-9, "the body walks faster");
    assert_eq!(g.inventory().belt(), TOOL_BELT);
}

#[test]
fn gear_ladders_give_each_tier_a_chip_and_a_colour_and_the_left_hand_devices_a_mark() {
    let g = crate::Game::new(7, 2);
    assert_eq!(g.item_tier(TOOL_BELT_MK3.0), 2);
    assert_eq!(g.item_tier(WORK_GLOVES.0), 0);
    assert_eq!(g.item_tier(SCANNER_MK2.0), 1);
    assert_eq!(g.item_tier(JETPACK.0), -1, "one of a kind: no chip");
    assert_eq!(g.item_tier_colour(HAULER_PACK_MK4.0), upgrades::TIER_COLOURS[3]);
    let ladders = g.tier_ladders();
    let (mut i, mut count) = (0, 0);
    while i < ladders.len() {
        let n = usize::from(ladders[i]);
        assert!(n >= 2, "a ladder has at least two tiers");
        for (t, &item) in ladders[i + 1..=i + n].iter().enumerate() {
            assert_eq!(g.item_tier(item), t as i32, "{}", crate::item::name(ItemId(item)));
        }
        (i, count) = (i + n + 1, count + 1);
    }
    assert_eq!(count, crate::factory::tiers::FAMILIES.len() + LADDERS.len());
    assert!(g.item_left_hand(SCANNER.0) && g.item_left_hand(crate::item::TELESCOPE.0));
    assert!(!g.item_left_hand(TOOL_BELT.0));
}

#[test]
fn mk5_hauler_pack_page_six_slots_round_trip_through_actions_and_saves() {
    let mut g = crate::Game::new(42, 2);
    crate::tests::run_until_ready(&mut g);
    g.act(Action::Give { item: HAULER_PACK_MK5, count: 1 });
    g.act(Action::ClickSlot { slot: 0, shift: true });
    g.act(Action::Give { item: STONE.into(), count: 10 });
    g.act(Action::ClickSlot { slot: 0, shift: false });
    g.act(Action::ClickSlot { slot: 270, shift: false });
    g.run_ticks(2);
    assert_eq!(g.inventory_size(), MAX_SLOTS as u32);
    assert_eq!((g.slot_item(270), g.slot_count(270)), (ItemId::from(STONE).0, 10));
    assert_eq!(g.item_inventory_count(ItemId::from(STONE).0), 10);

    // Tools report 1 item per occupied slot instead of summing durability.
    g.act(Action::Give { item: crate::item::IRON_PICKAXE, count: 1 });
    g.run_ticks(1);
    assert_eq!(g.item_inventory_count(crate::item::IRON_PICKAXE.0), 1);

    let saved = g.save();
    let back = crate::Game::load(&saved, 2).expect("v105 save with page-6 slot loads");
    assert_eq!((back.slot_item(270), back.slot_count(270)), (ItemId::from(STONE).0, 10));
}
