use super::*;
use crate::block::{AIR, BEDROCK, BELT, DIRT, STONE, STORAGE, WATER};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::Kind;
use crate::helpers::drone::{DroneOrder, Job as DroneJob};
use crate::inventory::{Stack, HOTBAR_SLOTS, INVENTORY_SLOTS};
use crate::item::{IRON_PLATE, IRON_ROD, MAX_STACK};
use crate::recipes::RECIPES;
use crate::sim::{PlayerId, Sim, SimEvent};

const P: PlayerId = PlayerId(0);
/// The box as an item, for matching events.
const BOX_ITEM: ItemId = ItemId::block(STORAGE);

fn inv(sim: &Sim) -> &crate::inventory::Inventory {
    &sim.player(P).unwrap().inventory
}

#[test]
fn actions_apply_at_their_tick_in_queue_order() {
    let mut sim = Sim::new(7, 2);
    sim.queue(2, P, Action::Give { item: STONE.into(), count: 5 });
    sim.queue(0, P, Action::Give { item: STONE.into(), count: 10 });
    // Pick the stack up with the cursor, then put it down in slot 5: only right in this order.
    sim.queue(0, P, Action::ClickSlot { slot: 0, shift: false });
    sim.queue(0, P, Action::ClickSlot { slot: 5, shift: false });
    sim.step();
    assert_eq!((inv(&sim).slots[0].count, inv(&sim).slots[5].count), (0, 10));
    sim.step();
    assert_eq!(inv(&sim).count(STONE.into()), 10, "the tick 2 action waits");
    sim.step();
    assert_eq!(inv(&sim).count(STONE.into()), 15);

    // An action for a tick already run goes into the next one.
    sim.queue(0, P, Action::SelectSlot { slot: 4 });
    sim.step();
    assert_eq!(inv(&sim).selected, 4);
}

#[test]
fn stale_actions_do_nothing() {
    let mut sim = Sim::new(7, 2);
    let air = IVec3::new(0, 200, 0);
    sim.apply(P, Action::BreakBlock { pos: air });
    sim.apply(P, Action::BreakBlock { pos: IVec3::new(0, 0, 0) });
    assert_eq!(sim.world.block_anywhere_or_generate(IVec3::new(0, 0, 0)), BEDROCK, "unbreakable");
    sim.apply(P, Action::PlaceBlock { pos: air, slot: 0, facing: 0, against: air });
    sim.apply(P, Action::DropSelected { count: 1 });
    sim.apply(P, Action::Craft { recipe: 0, times: 3 });
    assert!(sim.events.is_empty(), "{:?}", sim.events);
    assert_eq!(sim.world.block_anywhere_or_generate(air), AIR);
}

#[test]
fn place_and_break_work_where_no_chunk_is_loaded() {
    let mut sim = Sim::new(7, 2);
    let pos = IVec3::new(500, 200, -500);
    sim.apply(P, Action::Give { item: STORAGE.into(), count: 1 });
    sim.apply(P, Action::PlaceBlock { pos, slot: 0, facing: 0, against: pos - IVec3::new(0, 1, 0) });
    assert_eq!(sim.world.block_anywhere(pos), Some(STORAGE));
    assert_eq!(sim.factory.count(Kind::Storage), 1);
    assert_eq!(inv(&sim).count(STORAGE.into()), 0);
    assert_eq!(sim.events, vec![SimEvent::BlockPlaced { player: P, pos, block: STORAGE }]);

    sim.events.clear();
    sim.apply(P, Action::BreakBlock { pos });
    assert_eq!(sim.world.block_anywhere(pos), Some(AIR));
    assert_eq!(sim.factory.count(Kind::Storage), 0);
    assert!(matches!(
        sim.events[..],
        [SimEvent::BlockBroken { block: STORAGE, .. }, SimEvent::Dropped { item: BOX_ITEM, count: 1, .. }]
    ));
}

#[test]
fn a_mk2_places_its_family_block_and_breaks_back_into_a_mk2() {
    use crate::block::{FAST_BELT, MINER, MINER_MK2};
    for (item, block) in [(FAST_BELT, BELT), (MINER_MK2, MINER), (BELT, BELT)] {
        let mut sim = Sim::new(7, 2);
        let pos = IVec3::new(500, 200, -500);
        sim.apply(P, Action::Give { item: item.into(), count: 1 });
        sim.apply(P, Action::PlaceBlock { pos, slot: 0, facing: 0, against: pos - IVec3::new(0, 1, 0) });
        assert_eq!(sim.world.block_anywhere(pos), Some(block));
        assert_eq!(sim.factory.tiered_at(pos), Some((block, (item != BELT) as u8)));
        sim.events.clear();
        sim.apply(P, Action::BreakBlock { pos });
        let dropped = sim.events.iter().find_map(|e| match e {
            SimEvent::Dropped { item, .. } => Some(*item),
            _ => None,
        });
        assert_eq!(dropped, Some(ItemId::block(item)));
    }
}

#[test]
fn kits_upgrade_belts_until_they_run_out_once_research_allows() {
    use crate::item::GREEN_KIT;
    let mut sim = Sim::new(7, 2);
    let at = |x: i32| IVec3::new(500 + x, 200, -500);
    (0..12).for_each(|x| sim.factory.add_belt(at(x), 1));
    sim.apply(P, Action::Give { item: GREEN_KIT, count: 9 });
    let upgrade_all = |sim: &mut Sim| (0..12).for_each(|x| sim.apply(P, Action::Upgrade { pos: at(x), tier: 1 }));
    upgrade_all(&mut sim);
    assert_eq!(inv(&sim).count(GREEN_KIT), 9, "Mechanics isn't researched yet");
    sim.factory.research.finish("Mechanics");
    upgrade_all(&mut sim);
    let tiers: Vec<u8> = (0..12).map(|x| sim.factory.tiered_at(at(x)).unwrap().1).collect();
    assert_eq!(tiers, [1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0], "9 kits upgrade 9 of 12");
    assert_eq!(inv(&sim).count(GREEN_KIT), 0);
    // An upgrade names its tier: sent again, it doesn't climb on with other kits.
    sim.apply(P, Action::Give { item: crate::item::BLUE_KIT, count: 9 });
    sim.apply(P, Action::Upgrade { pos: at(0), tier: 1 });
    assert_eq!((sim.factory.tiered_at(at(0)).unwrap().1, inv(&sim).count(crate::item::BLUE_KIT)), (1, 9));
    // Breaking an upgraded belt gives the Mk2 item back, never the kit.
    sim.events.clear();
    sim.apply(P, Action::BreakBlock { pos: at(0) });
    assert!(!sim.events.iter().any(|e| matches!(e, SimEvent::Dropped { item: GREEN_KIT, .. })));
}

#[test]
fn solid_blocks_and_waterloggable_utilities_place_in_water_while_dry_machines_are_refused() {
    use crate::block::{CABLE, COAL_MINER, LIFT, MINER, OUTLET, PIPE, POLE, POWER_BELT, PUMP, SMELTER, WET_SOURCE};
    let mut sim = Sim::new(7, 3);
    let base = IVec3::new(500, 200, -500);
    // Solid floor under the test row so poles have ground support.
    for x in 0..16 {
        sim.world.set_block_anywhere(base + IVec3::new(x, -1, 0), STONE);
        sim.world.set_block_anywhere(base + IVec3::new(x, 0, 0), WATER);
    }

    // Solid building block displaces water cleanly.
    let a = base;
    sim.apply(P, Action::Give { item: STONE.into(), count: 1 });
    sim.apply(P, Action::PlaceBlock { pos: a, slot: 0, facing: 0, against: a - IVec3::new(0, 1, 0) });
    assert_eq!(sim.world.block_anywhere(a), Some(STONE));
    assert_eq!(sim.world.wet_anywhere(a), 0);

    // Dry machines (miner, coal miner, storage, smelter) are refused in water and keep their item.
    for (i, dry) in [STORAGE, MINER, COAL_MINER, SMELTER].into_iter().enumerate() {
        let p = base + IVec3::new(1 + i as i32, 0, 0);
        sim.apply(P, Action::Give { item: dry.into(), count: 1 });
        let slot = (0..9).find(|&s| inv(&sim).slots[s].item == dry.into()).unwrap() as u8;
        sim.apply(P, Action::PlaceBlock { pos: p, slot, facing: 0, against: p - IVec3::new(0, 1, 0) });
        assert_eq!(sim.world.block_anywhere(p), Some(WATER), "dry machine {dry} refused underwater");
        assert_eq!(inv(&sim).count(dry.into()), 1, "refused dry machine {dry} stays in inventory");
    }
    assert_eq!(sim.factory.count(Kind::Storage), 0);
    assert_eq!(sim.factory.count(Kind::Miner), 0);

    // Underwater logistics, power utilities, pipes and pumps place in water and remain waterlogged.
    for (i, wet_ok) in [BELT, LIFT, POWER_BELT, POLE, CABLE, PIPE, PUMP].into_iter().enumerate() {
        let p = base + IVec3::new(6 + i as i32, 0, 0);
        sim.apply(P, Action::Give { item: wet_ok.into(), count: 1 });
        let slot = (0..9).find(|&s| inv(&sim).slots[s].item == wet_ok.into()).unwrap() as u8;
        sim.apply(P, Action::PlaceBlock { pos: p, slot, facing: 0, against: p - IVec3::new(0, 1, 0) });
        assert_eq!(sim.world.block_anywhere(p), Some(wet_ok), "utility {wet_ok} placed underwater");
        assert_eq!(sim.world.wet_anywhere(p), WET_SOURCE, "utility {wet_ok} is waterlogged");
    }

    // Outlets place in water without waterlogging so basin walls stay sealed.
    let p = base + IVec3::new(13, 0, 0);
    sim.apply(P, Action::Give { item: OUTLET.into(), count: 1 });
    let slot = (0..9).find(|&s| inv(&sim).slots[s].item == OUTLET.into()).unwrap() as u8;
    sim.apply(P, Action::PlaceBlock { pos: p, slot, facing: 0, against: p - IVec3::new(0, 1, 0) });
    assert_eq!(sim.world.block_anywhere(p), Some(OUTLET), "outlet placed underwater");
    assert_eq!(sim.world.wet_anywhere(p), 0, "outlet is not waterlogged");
}

#[test]
fn two_players_build_and_craft_with_their_own_inventories() {
    let mut sim = Sim::new(7, 2);
    let b = PlayerId(1);
    let belt = RECIPES.iter().position(|r| r.output == BELT.into()).unwrap() as u16;
    sim.queue(0, b, Action::Join { key: 0 });
    sim.queue(0, b, Action::Give { item: IRON_PLATE, count: 1 });
    sim.queue(0, b, Action::Give { item: IRON_ROD, count: 1 });
    sim.queue(0, b, Action::Craft { recipe: belt, times: 1 });
    sim.queue(0, P, Action::Give { item: STORAGE.into(), count: 1 });
    sim.queue(0, P, Action::Craft { recipe: belt, times: 1 });
    sim.step();
    assert!(sim.events.is_empty(), "a belt takes a moment by hand");
    for _ in 0..RECIPES[belt as usize].hand_ticks() {
        sim.step();
    }
    assert_eq!(sim.events, vec![SimEvent::Crafted { player: b, item: BELT.into(), count: 4 }], "only B can pay");
    let inv_b = &sim.player(b).unwrap().inventory;
    assert_eq!((inv_b.count(BELT.into()), inv_b.count(IRON_PLATE), inv_b.count(IRON_ROD)), (4, 0, 0));
    assert_eq!((inv(&sim).count(BELT.into()), inv(&sim).count(STORAGE.into())), (0, 1));

    // Same tick: A places a box, B places a belt and breaks A's box. The player order decides.
    sim.events.clear();
    let (box_at, belt_at) = (IVec3::new(100, 200, 0), IVec3::new(104, 200, 0));
    sim.queue(1, b, Action::PlaceBlock { pos: belt_at, slot: 0, facing: 1, against: belt_at });
    sim.queue(1, b, Action::BreakBlock { pos: box_at });
    sim.queue(1, P, Action::PlaceBlock { pos: box_at, slot: 0, facing: 0, against: box_at });
    sim.step();
    assert!(
        matches!(
            sim.events[..],
            [
                SimEvent::BlockPlaced { player: P, block: STORAGE, .. },
                SimEvent::BlockPlaced { player: PlayerId(1), block: BELT, .. },
                SimEvent::BlockBroken { player: PlayerId(1), block: STORAGE, .. },
                SimEvent::Dropped { item: BOX_ITEM, count: 1, .. },
            ]
        ),
        "{:?}",
        sim.events
    );
    assert_eq!((sim.world.block_anywhere(box_at), sim.world.block_anywhere(belt_at)), (Some(AIR), Some(BELT)));
    assert_eq!((sim.factory.count(Kind::Storage), sim.factory.count(Kind::Belt)), (0, 1));
    assert_eq!((inv(&sim).count(STORAGE.into()), sim.player(b).unwrap().inventory.count(BELT.into())), (0, 3));

    // After leaving (without a key), B's actions do nothing; joining again starts empty.
    sim.queue(2, b, Action::Leave { pos: Vec3::ZERO });
    sim.queue(2, b, Action::Give { item: STONE.into(), count: 1 });
    sim.step();
    assert!(sim.player(b).is_none());
    sim.queue(3, b, Action::Join { key: 0 });
    sim.step();
    assert_eq!(sim.player(b).unwrap().inventory.count(BELT.into()), 0);
    assert_eq!(inv(&sim).selected, 0, "A is untouched");
}

#[test]
fn a_player_who_leaves_with_a_key_gets_their_things_back() {
    let (b, c, key) = (PlayerId(1), PlayerId(2), 0xfeed_beef);
    let mut sim = Sim::new(7, 2);
    let fresh = sim.state_hash();
    sim.apply(b, Action::Join { key });
    sim.apply(b, Action::Give { item: STONE.into(), count: 9 });
    sim.apply(b, Action::SelectSlot { slot: 4 });
    let at = Vec3::new(10.5, 70.0, -3.25);
    sim.apply(b, Action::Leave { pos: at });
    assert!(sim.player(b).is_none());
    assert_eq!((sim.away.len(), sim.away[0].key, sim.away[0].pos), (1, key, at));
    assert_ne!(sim.state_hash(), fresh, "the away player is core state");

    // Another key starts empty; the same key gets it all back, under any id, once.
    sim.apply(c, Action::Join { key: 7 });
    assert_eq!(sim.player(c).unwrap().inventory.count(STONE.into()), 0);
    sim.apply(c, Action::Leave { pos: at });
    sim.apply(c, Action::Join { key });
    let back = &sim.player(c).unwrap().inventory;
    assert_eq!((back.count(STONE.into()), back.selected), (9, 4));
    assert_eq!(sim.away.iter().map(|a| a.key).collect::<Vec<_>>(), vec![7], "a returned key is no longer away");

    // Joining while here changes nothing. Two players sharing a key leave one record: the last.
    sim.apply(c, Action::Join { key: 99 });
    assert_eq!(sim.player(c).unwrap().key, key);
    sim.apply(b, Action::Join { key });
    sim.apply(b, Action::Leave { pos: Vec3::ZERO });
    sim.apply(c, Action::Leave { pos: at });
    assert_eq!(sim.away.iter().map(|a| (a.key, a.pos)).collect::<Vec<_>>(), vec![(7, at), (key, at)]);
    assert_eq!(sim.away[1].inventory.count(STONE.into()), 9);
}
#[test]
fn pickup_that_no_longer_fits_is_thrown_back() {
    let mut sim = Sim::new(7, 2);
    sim.apply(P, Action::Give { item: STONE.into(), count: INVENTORY_SLOTS as u32 * MAX_STACK });
    sim.apply(P, Action::PickUp { item: DIRT.into(), count: 3 });
    assert_eq!(inv(&sim).count(DIRT.into()), 0);
    assert_eq!(sim.events, vec![SimEvent::Thrown { player: P, item: DIRT.into(), count: 3 }]);
}

#[test]
fn a_box_screen_moves_stacks_both_ways() {
    let mut sim = Sim::new(7, 2);
    let pos = IVec3::new(0, 200, 0);
    sim.factory.add_storage(pos);
    let slots = |sim: &Sim| sim.factory.box_slots(pos).unwrap().to_vec();
    sim.apply(P, Action::Give { item: STONE.into(), count: 30 });
    sim.apply(P, Action::Give { item: DIRT.into(), count: 5 });
    // Shift-click stores the stone; a click picks the dirt up and puts it in box slot 3.
    sim.apply(P, Action::StoreSlot { pos, slot: 0 });
    sim.apply(P, Action::ClickSlot { slot: 1, shift: false });
    sim.apply(P, Action::ClickBox { pos, slot: 3, shift: false });
    assert_eq!((slots(&sim)[0].count, slots(&sim)[3].count, slots(&sim)[3].item), (30, 5, DIRT.into()));
    assert!(inv(&sim).cursor.is_empty() && inv(&sim).count(STONE.into()) == 0);
    // Shift-click on a box slot takes it back.
    sim.apply(P, Action::ClickBox { pos, slot: 0, shift: true });
    assert_eq!((slots(&sim)[0].count, inv(&sim).count(STONE.into())), (0, 30));
    // No box there: nothing happens.
    sim.apply(P, Action::StoreSlot { pos: pos + IVec3::new(1, 0, 0), slot: 0 });
    assert_eq!(inv(&sim).count(STONE.into()), 30);
}

#[test]
fn ctrl_click_takes_one_and_ctrl_right_click_puts_one_back() {
    let mut sim = Sim::new(7, 2);
    let pos = IVec3::new(0, 200, 0);
    sim.factory.add_storage(pos);
    let (stone, dirt) = (ItemId::from(STONE), ItemId::from(DIRT));
    let cursor = |sim: &Sim| (inv(sim).cursor.item, inv(sim).cursor.count);
    sim.apply(P, Action::Give { item: stone, count: 3 });
    sim.apply(P, Action::Give { item: dirt, count: 2 });
    sim.apply(P, Action::Give { item: crate::item::STONE_PICKAXE, count: 40 });

    // One at a time, from the same stack; another item is left alone; the last one empties the slot.
    sim.apply(P, Action::TakeOneSlot { slot: 0 });
    sim.apply(P, Action::TakeOneSlot { slot: 0 });
    assert_eq!((cursor(&sim), inv(&sim).slots[0].count), ((stone, 2), 1));
    sim.apply(P, Action::TakeOneSlot { slot: 1 });
    assert_eq!((cursor(&sim), inv(&sim).slots[1].count), ((stone, 2), 2));
    sim.apply(P, Action::TakeOneSlot { slot: 0 });
    assert_eq!((cursor(&sim), inv(&sim).slots[0].is_empty()), ((stone, 3), true));
    sim.apply(P, Action::TakeOneSlot { slot: 0 }); // an empty slot does nothing
    assert_eq!(cursor(&sim).1, 3);

    // Ctrl-right-click is the put-one: it goes back to a slot, or into a box.
    sim.apply(P, Action::RightClickSlot { slot: 0, shift: true });
    sim.apply(P, Action::RightClickBox { pos, slot: 0, shift: true });
    assert_eq!((cursor(&sim).1, inv(&sim).slots[0].count, sim.factory.box_slots(pos).unwrap()[0].count), (1, 1, 1));
    // From a box, one at a time.
    sim.apply(P, Action::TakeOneBox { pos, slot: 0 });
    assert_eq!((cursor(&sim).1, sim.factory.box_slots(pos).unwrap()[0].is_empty()), (2, true));

    // A tool is its wear, so it comes whole, and only onto an empty cursor.
    sim.apply(P, Action::TakeOneSlot { slot: 2 });
    assert_eq!(cursor(&sim), (stone, 2), "the cursor holds stone, so the tool stays");
    sim.apply(P, Action::CloseInventory);
    sim.apply(P, Action::TakeOneSlot { slot: 2 });
    assert_eq!((cursor(&sim), inv(&sim).slots[2].is_empty()), ((crate::item::STONE_PICKAXE, 40), true));
}

#[test]
fn right_click_splits_a_stack_and_shift_right_click_places_or_throws_one() {
    let mut sim = Sim::new(7, 2);
    let pos = IVec3::new(0, 200, 0);
    sim.factory.add_storage(pos);
    let (stone, dirt) = (ItemId::from(STONE), ItemId::from(DIRT));
    let cursor = |sim: &Sim| (inv(sim).cursor.item, inv(sim).cursor.count);
    sim.apply(P, Action::Give { item: stone, count: 11 });
    sim.apply(P, Action::Give { item: dirt, count: 4 });

    // Half, rounded up, onto the cursor; the second right-click adds half of what is left.
    sim.apply(P, Action::RightClickSlot { slot: 0, shift: false });
    assert_eq!((cursor(&sim), inv(&sim).slots[0].count), ((stone, 6), 5));
    sim.apply(P, Action::RightClickSlot { slot: 0, shift: false });
    assert_eq!((cursor(&sim), inv(&sim).slots[0].count), ((stone, 9), 2));
    sim.apply(P, Action::RightClickSlot { slot: 1, shift: false });
    assert_eq!((cursor(&sim), inv(&sim).slots[1].count), ((stone, 9), 4), "another item is left alone");

    // Shift-right-click puts one into an empty slot, then into a matching one; a different item refuses.
    sim.apply(P, Action::RightClickSlot { slot: 5, shift: true });
    sim.apply(P, Action::RightClickSlot { slot: 5, shift: true });
    sim.apply(P, Action::RightClickSlot { slot: 1, shift: true });
    assert_eq!((cursor(&sim), inv(&sim).slots[5]), ((stone, 7), Stack { item: stone, count: 2 }));
    // The same into a box, and half of a box slot.
    sim.apply(P, Action::RightClickBox { pos, slot: 2, shift: true });
    assert_eq!((cursor(&sim).1, sim.factory.box_slots(pos).unwrap()[2].count), (6, 1));
    sim.apply(P, Action::ClickBox { pos, slot: 3, shift: false });
    sim.apply(P, Action::RightClickBox { pos, slot: 2, shift: false });
    assert_eq!((cursor(&sim), sim.factory.box_slots(pos).unwrap()[2].count), ((stone, 1), 0), "a lone item goes whole");

    // Outside the screen, one item is thrown out; an empty cursor throws nothing.
    sim.events.clear();
    sim.apply(P, Action::ThrowCursor);
    assert!(inv(&sim).cursor.is_empty());
    assert_eq!(sim.events, vec![SimEvent::Thrown { player: P, item: stone, count: 1 }]);
    sim.events.clear();
    sim.apply(P, Action::ThrowCursor);
    assert!(sim.events.is_empty());
}

#[test]
fn a_stack_dragged_out_of_the_screen_is_thrown_whole_a_tool_too() {
    let mut sim = Sim::new(7, 2);
    let stone = ItemId::from(STONE);
    sim.apply(P, Action::Give { item: stone, count: 40 });
    sim.apply(P, Action::ClickSlot { slot: 0, shift: false });
    sim.events.clear();
    sim.apply(P, Action::ThrowCursorAll);
    assert!(inv(&sim).cursor.is_empty() && inv(&sim).slots[0].is_empty());
    assert_eq!(sim.events, vec![SimEvent::Thrown { player: P, item: stone, count: 40 }]);
    sim.events.clear();
    sim.apply(P, Action::ThrowCursorAll);
    assert!(sim.events.is_empty(), "an empty hand throws nothing");

    sim.apply(P, Action::Give { item: crate::item::IRON_PICKAXE, count: 1 });
    sim.apply(P, Action::ClickSlot { slot: 0, shift: false });
    sim.apply(P, Action::ThrowCursorAll);
    assert!(matches!(sim.events[..], [SimEvent::Thrown { item: crate::item::IRON_PICKAXE, .. }]));
}

#[test]
fn shift_right_click_moves_every_stack_of_an_item_until_the_target_is_full() {
    let mut sim = Sim::new(7, 2);
    let pos = IVec3::new(0, 200, 0);
    sim.factory.add_storage(pos);
    let box_count = |sim: &Sim, item: ItemId| {
        sim.factory.box_slots(pos).unwrap().iter().filter(|s| s.item == item).map(|s| s.count).sum::<u32>()
    };
    let stone = ItemId::from(STONE);
    sim.apply(P, Action::Give { item: stone, count: 3 * MAX_STACK });
    sim.apply(P, Action::Give { item: DIRT.into(), count: 5 });

    // All three stacks move to the backpack, and the dirt stays where it was.
    sim.apply(P, Action::QuickMoveAll { slot: 1 });
    assert_eq!(inv(&sim).slots[..4].iter().map(|s| s.count).collect::<Vec<_>>(), [0, 0, 0, 5]);
    assert_eq!(inv(&sim).slots[HOTBAR_SLOTS..HOTBAR_SLOTS + 3].iter().map(|s| s.count).sum::<u32>(), 3 * MAX_STACK);
    sim.apply(P, Action::QuickMoveAll { slot: HOTBAR_SLOTS as u16 + 2 });
    assert_eq!(inv(&sim).slots[..3].iter().map(|s| s.count).sum::<u32>(), 3 * MAX_STACK, "and back again");

    // Into the box and out again, all stacks at once.
    sim.apply(P, Action::StoreAll { pos, slot: 0 });
    assert_eq!((inv(&sim).count(stone), box_count(&sim, stone), inv(&sim).count(DIRT.into())), (0, 3 * MAX_STACK, 5));
    sim.apply(P, Action::TakeAll { pos, slot: 0 });
    assert_eq!((inv(&sim).count(stone), box_count(&sim, stone)), (3 * MAX_STACK, 0));

    // A box with room for two stacks takes two; the third stays.
    for s in sim.factory.box_slots_mut(pos).unwrap().iter_mut().skip(2) {
        *s = Stack { item: IRON_PLATE, count: 1 };
    }
    sim.apply(P, Action::StoreAll { pos, slot: 0 });
    assert_eq!((inv(&sim).count(stone), box_count(&sim, stone)), (MAX_STACK, 2 * MAX_STACK));
    // No box, no stack: nothing happens.
    sim.apply(P, Action::StoreAll { pos: pos + IVec3::new(1, 0, 0), slot: 0 });
    sim.apply(P, Action::TakeAll { pos, slot: 30 });
    sim.apply(P, Action::QuickMoveAll { slot: 200 });
    assert_eq!((inv(&sim).count(stone), box_count(&sim, stone)), (MAX_STACK, 2 * MAX_STACK));
}

#[test]
fn sorting_merges_and_orders_a_box_and_the_backpack() {
    let mut sim = Sim::new(7, 2);
    let pos = IVec3::new(0, 200, 0);
    sim.factory.add_storage(pos);
    let box_slots = sim.factory.box_slots_mut(pos).unwrap();
    box_slots[2] = Stack { item: STONE.into(), count: 20 };
    box_slots[5] = Stack { item: DIRT.into(), count: 3 };
    box_slots[9] = Stack { item: STONE.into(), count: 60 };
    sim.apply(P, Action::SortBox { pos });
    let slots = sim.factory.box_slots(pos).unwrap().to_vec();
    let want = [(STONE, 64), (STONE, 16), (DIRT, 3)].map(|(b, count)| Stack { item: b.into(), count });
    assert_eq!(&slots[..3], &want, "a stack of 64, its rest, then the next item");
    assert!(slots[3..].iter().all(Stack::is_empty));
    sim.apply(P, Action::SortBox { pos: pos + IVec3::new(1, 0, 0) }); // no box: nothing happens

    // The backpack sorts; the hotbar keeps its layout.
    sim.apply(P, Action::Give { item: STONE.into(), count: 9 });
    sim.apply(P, Action::Give { item: IRON_PLATE, count: 2 });
    sim.apply(P, Action::Give { item: DIRT.into(), count: 3 });
    for (from, to) in [(1, 20), (2, 30)] {
        sim.apply(P, Action::ClickSlot { slot: from, shift: false });
        sim.apply(P, Action::ClickSlot { slot: to, shift: false });
    }
    sim.apply(P, Action::SortInventory);
    let stacks = &inv(&sim).slots;
    assert_eq!(stacks[0], Stack { item: STONE.into(), count: 9 }, "the hotbar stays");
    assert_eq!(stacks[HOTBAR_SLOTS], Stack { item: IRON_PLATE, count: 2 }, "ingredients come before natural blocks");
    assert_eq!(stacks[HOTBAR_SLOTS + 1], Stack { item: DIRT.into(), count: 3 });
    assert!(stacks[HOTBAR_SLOTS + 2..].iter().all(Stack::is_empty));
}

#[test]
fn a_powered_line_works_where_no_chunk_is_loaded() {
    use crate::block::{COAL_ORE, CONSTRUCTOR, GENERATOR, POLE};
    use crate::item::{IRON_INGOT, IRON_ROD};
    let mut sim = Sim::new(7, 2);
    let at = |dx| IVec3::new(900 + dx, 200, -900);
    // Each block lands in slot 0, which the previous placement emptied.
    for (i, block) in [GENERATOR, POLE, CONSTRUCTOR].into_iter().enumerate() {
        sim.apply(P, Action::Give { item: block.into(), count: 1 });
        let pos = at(i as i32 * 4);
        sim.world.set_block_anywhere(pos - IVec3::new(0, 1, 0), STONE); // a pole needs something to stand on
        sim.apply(P, Action::PlaceBlock { pos, slot: 0, facing: 0, against: pos });
    }
    let rods = crate::recipes::MACHINE_RECIPES.iter().position(|r| r.main().0 == IRON_ROD).unwrap() as u16;
    sim.apply(P, Action::SetRecipe { pos: at(8), recipe: rods });
    sim.apply(P, Action::Give { item: COAL_ORE.into(), count: 1 });
    sim.apply(P, Action::Give { item: IRON_INGOT, count: 3 });
    sim.apply(P, Action::Insert { pos: at(0), item: COAL_ORE.into() });
    sim.apply(P, Action::Insert { pos: at(8), item: IRON_INGOT });
    for _ in 0..crate::TICK_RATE * 7 {
        sim.step();
    }
    assert!(!sim.world.is_loaded(at(0).as_vec3()), "nothing was streamed in");
    let out = sim.factory.panel(at(8)).unwrap().slots[1].1;
    assert_eq!((out.item, out.count), (IRON_ROD, 3), "the pole 4 blocks away powered it");
}

#[test]
fn a_held_stack_goes_into_a_machine_as_far_as_it_takes() {
    use crate::block::{COAL_ORE, SMELTER};
    let mut sim = Sim::new(7, 2);
    let pos = IVec3::new(900, 200, -900);
    sim.apply(P, Action::Give { item: SMELTER.into(), count: 1 });
    sim.apply(P, Action::PlaceBlock { pos, slot: 0, facing: 0, against: pos });
    sim.apply(P, Action::Give { item: COAL_ORE.into(), count: 5 });
    sim.apply(P, Action::ClickSlot { slot: 0, shift: false });
    sim.apply(P, Action::InsertCursor { pos });
    let inv = &sim.players[0].as_ref().unwrap().inventory;
    assert!(inv.cursor.is_empty(), "the smelter took the coal: {:?}", inv.cursor);
    let held: u32 = sim.factory.panel(pos).unwrap().slots.iter().map(|s| s.1.count).sum();
    assert_eq!(held, 5);
    sim.apply(P, Action::Give { item: crate::item::IRON_PLATE, count: 3 });
    sim.apply(P, Action::ClickSlot { slot: 0, shift: false });
    sim.apply(P, Action::InsertCursor { pos });
    let inv = &sim.players[0].as_ref().unwrap().inventory;
    assert_eq!(inv.cursor.count, 3, "a smelter takes no plates, so they stay held");
}

#[test]
fn crafting_a_recipe_research_locks_does_nothing() {
    use crate::block::SPLITTER;
    let mut sim = Sim::new(7, 2);
    sim.apply(P, Action::Join { key: 0 });
    sim.apply(P, Action::Give { item: IRON_PLATE, count: 4 });
    sim.apply(P, Action::Give { item: BELT.into(), count: 4 });
    let splitter = RECIPES.iter().position(|r| r.output == SPLITTER.into()).unwrap() as u16;
    sim.apply(P, Action::Craft { recipe: splitter, times: 1 });
    assert_eq!((inv(&sim).count(SPLITTER.into()), inv(&sim).count(IRON_PLATE)), (0, 4), "Belt Routing isn't done");
    sim.factory.research.complete_deed(crate::research::ids::BELT_ROUTING);
    sim.apply(P, Action::Craft { recipe: splitter, times: 1 });
    for _ in 0..RECIPES[splitter as usize].hand_ticks() {
        sim.step();
    }
    assert_eq!(inv(&sim).count(SPLITTER.into()), 1);
}

#[test]
fn red_deeds_finish_from_belts_placed_in_play_up_a_staircase_and_along_the_ground() {
    use crate::research::{ids, TechState, BELT_DEED_TARGET};
    let mut sim = Sim::new(7, 2);
    sim.apply(P, Action::Join { key: 0 });
    sim.apply(P, Action::Give { item: BELT.into(), count: 64 });
    let place = |sim: &mut Sim, pos: IVec3| {
        let below = pos - IVec3::new(0, 1, 0);
        sim.world.set_block_anywhere(below, STONE);
        let slot = inv(sim).slots.iter().position(|s| s.item == BELT.into()).unwrap() as u8;
        sim.queue(sim.tick, P, Action::PlaceBlock { pos, slot, facing: 1, against: below });
        sim.step();
        assert_eq!(sim.world.block_anywhere_or_generate(pos), BELT, "placed at {pos:?}");
    };
    // Four belts up three blocks, as a line laid up a slope places them.
    for i in 0..4 {
        place(&mut sim, IVec3::new(i, 140 + i, 0));
    }
    assert_eq!(sim.factory.research.state(ids::BELT_LIFTS), TechState::Done);
    assert_eq!(sim.factory.research.deed_progress(ids::BELT_ROUTING), 4);
    for i in 0..BELT_DEED_TARGET as i32 - 4 {
        place(&mut sim, IVec3::new(i, 140, 10));
    }
    assert_eq!(sim.factory.research.state(ids::BELT_ROUTING), TechState::Done);
}

/// One of every action, with values that show up if a field is dropped or swapped.
fn samples() -> Vec<Action> {
    let (pos, against) = (IVec3::new(-3, 70, 123_456), IVec3::new(i32::MIN, -1, i32::MAX));
    vec![
        Action::BreakBlock { pos },
        Action::PlaceBlock { pos, slot: 7, facing: 3, against },
        Action::TakeContents { pos },
        Action::SetRecipe { pos, recipe: u16::MAX },
        Action::SetResearch { tech: 2 },
        Action::Insert { pos, item: STONE.into() },
        Action::Craft { recipe: 4, times: 70_000 },
        Action::ClickSlot { slot: 35, shift: true },
        Action::ClickBox { pos, slot: 23, shift: false },
        Action::StoreSlot { pos, slot: 9 },
        Action::CloseInventory,
        Action::SelectSlot { slot: 8 },
        Action::ScrollSlot { delta: -1 },
        Action::DropSelected { count: 64 },
        Action::PickUp { item: IRON_PLATE, count: 3 },
        Action::Give { item: ItemId::NONE, count: u32::MAX },
        Action::Join { key: u64::MAX - 5 },
        Action::Leave { pos: Vec3::new(-0.5, 1e9, f64::MIN_POSITIVE) },
        Action::Rotate { pos: IVec3::new(-7, 255, 1 << 20) },
        Action::MarkSite { a: (i32::MIN, 5), b: (-9, i32::MAX), level: 70, job: Job::Flatten },
        Action::RemoveSite { id: u32::MAX - 1 },
        Action::Upgrade { pos, tier: 2 },
        Action::SortInventory,
        Action::SortBox { pos },
        Action::CancelCraft { order: 513 },
        Action::Connect { pole: pos, to: against },
        Action::Disconnect { pole: against, to: pos },
        Action::QuickMoveAll { slot: 20 },
        Action::StoreAll { pos, slot: 3 },
        Action::TakeAll { pos, slot: 11 },
        Action::SetSensor { pos, rule: 3 },
        Action::PlaceGhost { pos, slot: 4, facing: 2 },
        Action::RemoveGhost { pos },
        Action::PlantGhost { pos, block: STORAGE, facing: 1, tier: 2 },
        Action::MarkRemoval { pos },
        Action::Jetpack { on: true },
        Action::ClickGear { slot: 1, shift: true },
        Action::MarkTunnel { from: pos, to: against, size: 2 },
        Action::PlaceTrain { pos, slot: 3 },
        Action::TakeTrain { pos },
        Action::TrainStop { node: pos, dock: pos, clear: true },
        Action::ToggleSignal { pos, slot: 2 },
        Action::Hover { on: true },
        Action::Charge { pole: pos, on: true },
        Action::SetRoute { from: pos, to: against, clear: true },
        Action::RightClickSlot { slot: 30, shift: true },
        Action::RightClickBox { pos, slot: 17, shift: true },
        Action::ThrowCursor,
        Action::QueueResearch { tech: 9 },
        Action::UnqueueResearch { tech: 9 },
        Action::TakeOneSlot { slot: 12 },
        Action::TakeOneBox { pos, slot: 5 },
        Action::TakeMachineSlot { pos, slot: 6 },
        Action::InsertCursor { pos },
        Action::SetHarbourProduct { pos, item: IRON_PLATE },
        Action::OpenVault { pos, dials: 7 },
        Action::SetChannel { pos, channel: 4 },
        Action::ClearCover { pos },
        Action::TakeBeltItem { pos, item: IRON_PLATE, at: 200 },
        Action::LessonTaught { bit: 3 },
        Action::TakeApart { recipe: 0, times: 2 },
        Action::Offhand { swap: true },
        Action::ToggleDoor { pos: IVec3::new(4, 70, -2) },
        Action::ThrowCursorAll,
        Action::BendBelt { pos, bend: 2 },
        Action::EditSign { pos, line: 3, text: crate::signs::line_bytes("Kiln → north"), back: 0xabcdef, ink: 7 },
        Action::DropStop { train: 7, index: 2 },
        Action::LabelBox { pos, label: 9 },
        Action::Drone { order: DroneOrder::Job(DroneJob::Craft { recipe: 7, times: 3 }), at: pos },
        Action::FilterPick { pos, item: IRON_PLATE, out: 2 },
        Action::FilterRest { pos, out: 1 },
        Action::ChopTree { pos, at: crate::math::Vec3::new(0.25, -2.5, 1.75), from: 3 },
        Action::BuildGhost { pos },
        Action::SetLed { pos, step: 2, rgb: 0x3366cc },
        Action::SetMachineEnabled { pos, on: false },
        Action::UpgradeDeposits,
        Action::Ignite { pos, heat: 3 },
        Action::Flame { origin: crate::math::Vec3::new(1.5, 65.0, -2.25), dir: crate::math::Vec3::new(0.0, 0.0, 1.0) },
        Action::PlaceShaped { pos, slot: 2, shape: crate::shape::SLAB_B2 },
        Action::PaintFace { pos, face: 1, colour: 2 },
        Action::UpgradeGear { slot: 3 },
        Action::MineWide { pos: IVec3::new(-4, 70, 9), face: 5 },
        Action::GrowGrass { pos: IVec3::new(-4, 70, 9) },
        Action::HangRope { pos, slot: 6 },
        Action::FreezeWater { pos },
        Action::CheckIceMelt { pos },
        Action::MeltInventoryIce { pos },
        Action::LockBoxSlot { pos, slot: 47, on: true },
        Action::PlaceLifter { pos, slot: 2, facing: 1 },
        Action::TakeLifter { id: 3 },
        Action::BoardLifter { id: 4 },
        Action::ParkLifter { pos, facing: 2 },
        Action::LiftBox { box_pos: pos, from: IVec3::new(0, 70, 0) },
        Action::DropBox { target: pos, from: IVec3::new(0, 70, 0) },
        Action::SetGhost { pos, setup: crate::factory::Setup::Recipe(7) },
        Action::ExactPlans { on: true },
        Action::SetGrader {
            pos,
            spare_ores: true,
            floors: crate::factory::FloorStack::from_pairs(&[(crate::block::STONE, 1), (crate::block::DIRT, 5)]),
            width: 25,
            depth: 20,
            offset: -3,
        },
        Action::Till { pos },
        Action::Sow { pos, slot: 1 },
        Action::Harvest { pos },
        Action::ConfigureSensor {
            pos,
            config: crate::factory::SensorConfig {
                stat: crate::factory::StatKind::SoilMoisture,
                op: crate::factory::LogicOp::Threshold,
                on_at: 55,
                off_at: 80,
                out_ch: 4,
                in_a: 1,
                in_b: 2,
            },
        },
        Action::SetBreaker { pos, channel: 4, closed: false },
        Action::Fertilize { pos, slot: 2 },
        Action::CastRod { pos, slot: 3 },
        Action::ReelRod,
        Action::ConnectSignal { from: pos, to: pos + IVec3::new(0, 1, 4) },
        Action::CutSignal { from: pos, to: pos },
        Action::FlipSwitch { pos },
        Action::BenchPick { pos, puzzle: 7 },
        Action::BenchRun { pos },
        Action::BenchPost { pos, post: 2 },
        Action::Rest(crate::rest::Lying { at: pos, pace: 6 }),
        Action::Gather { pos },
        Action::ClaimStarter,
        Action::Eat { slot: 0, allow_waste: false },
        Action::PackMeal { slot: 1, count: 3 },
        Action::ToggleAutoEat { on: true },
        Action::SetHome { bed: pos, meal_box: Some(pos + IVec3::new(1, 0, 0)) },
        Action::RefillReserve { bed: pos, box_pos: pos + IVec3::new(1, 0, 0) },
        Action::SetWake { target: 1 },
        Action::Untill { pos: IVec3::new(3, 64, -2) },
        Action::SetQuarry { pos, width: 3, depth: 2, paused: true, mode: 2 },
        Action::InsertCount { pos, item: crate::block::COAL_ORE.into(), count: 1 },
        Action::Dispatch(crate::factory::dispatch::DispatchChange::Priority { pos, level: 2 }),
        Action::Pickup(crate::pickup::PickupChange::Skip { item: IRON_PLATE, skip: true }),
        Action::PlacePass(crate::factory::PassPlan {
            entry: pos,
            exit: pos + IVec3::new(0, 0, 1),
            slot: 1,
            facing: 0,
            exit_facing: 0,
        }),
    ]
}

fn encode(a: &Action) -> Vec<u8> {
    let mut w = ByteWriter::default();
    a.write(&mut w);
    w.bytes
}

#[test]
fn every_action_round_trips_through_bytes() {
    let all = samples();
    let tags: Vec<u8> = all.iter().map(|a| encode(a)[0]).collect();
    let written = (0..codec::TAG_COUNT).filter(|t| !codec::READ_ONLY.contains(t));
    assert_eq!(tags, written.collect::<Vec<_>>(), "one sample per tag, in tag order");

    let mut w = ByteWriter::default();
    for a in &all {
        a.write(&mut w);
    }
    let mut r = ByteReader::new(&w.bytes);
    for a in &all {
        assert_eq!(Action::read(&mut r), Some(*a));
    }
    assert!(r.is_done());
}

#[test]
fn damaged_action_bytes_fail_cleanly() {
    for a in samples() {
        let bytes = encode(&a);
        for cut in 0..bytes.len() {
            assert_eq!(Action::read(&mut ByteReader::new(&bytes[..cut])), None, "{a:?} cut at {cut}");
        }
    }
    for tag in codec::TAG_COUNT..=u8::MAX {
        assert_eq!(Action::read(&mut ByteReader::new(&[tag, 0, 0, 0, 0, 0, 0, 0, 0])), None);
    }
    let mut bad_bool = encode(&Action::ClickSlot { slot: 1, shift: true });
    bad_bool[3] = 2;
    assert_eq!(Action::read(&mut ByteReader::new(&bad_bool)), None);
    let mut bad_item = encode(&Action::Give { item: STONE.into(), count: 1 });
    bad_item[1..3].copy_from_slice(&60_000u16.to_le_bytes());
    assert_eq!(Action::read(&mut ByteReader::new(&bad_item)), None);
    let mut bad_job = encode(&Action::MarkSite { a: (0, 0), b: (1, 1), level: 70, job: Job::Dig });
    bad_job[21] = 4;
    assert_eq!(Action::read(&mut ByteReader::new(&bad_job)), None);

    // Random bytes: whatever reads must be a real action, and nothing panics.
    let mut rng = crate::math::Rng::new(99);
    for _ in 0..2000 {
        let bytes: Vec<u8> = (0..rng.below(40)).map(|_| rng.next_u32() as u8).collect();
        let mut r = ByteReader::new(&bytes);
        while let Some(a) = Action::read(&mut r) {
            assert_eq!(Action::read(&mut ByteReader::new(&encode(&a))), Some(a));
        }
    }
}

#[test]
fn breaking_upgraded_belt_lifts_and_legacy_tiered_blocks_drops_their_true_tier() {
    use crate::block::{FAST_BELT, LIFT, MINER_MK2};
    use crate::item::{BELT_MK3, BELT_MK4, BLUE_KIT, GREEN_KIT, LIFT_MK2, LIFT_MK3, LIFT_MK4, MINER_MK3, VIOLET_KIT};
    let mut sim = Sim::new(7, 2);
    for tech in ["Mechanics", "Mk3 Kits", "Mk4 Kits"] {
        sim.factory.research.finish(tech);
    }
    let dropped_item = |sim: &mut Sim, pos: IVec3| {
        sim.events.clear();
        sim.apply(P, Action::BreakBlock { pos });
        sim.events.iter().find_map(|e| match *e {
            SimEvent::Dropped { item, .. } => Some(item),
            _ => None,
        })
    };

    // Upgrade a placed Mk1 Belt Lift step by step to Mk2, Mk3, Mk4 and check break drops each time.
    let cases = [(1u8, LIFT_MK2), (2, LIFT_MK3), (3, LIFT_MK4)];
    for (idx, &(target_tier, expected_item)) in cases.iter().enumerate() {
        let pos = IVec3::new(10 + idx as i32 * 2, 120, 10);
        sim.world.set_block_anywhere(pos, crate::block::AIR);
        sim.world.set_block_anywhere(pos - IVec3::new(0, 1, 0), STONE);
        sim.apply(P, Action::Give { item: LIFT.into(), count: 1 });
        let slot = inv(&sim).slots.iter().position(|s| s.item == ItemId::block(LIFT)).unwrap() as u8;
        sim.apply(P, Action::PlaceBlock { pos, slot, facing: 1, against: pos - IVec3::new(0, 1, 0) });
        for (kit, colour) in [(GREEN_KIT, 1u8), (BLUE_KIT, 2), (VIOLET_KIT, 3)].into_iter().take(target_tier as usize) {
            sim.apply(P, Action::Give { item: kit, count: 1 });
            sim.apply(P, Action::Upgrade { pos, tier: colour });
        }
        assert_eq!(sim.factory.tiered_at(pos), Some((LIFT, target_tier)));
        assert_eq!(dropped_item(&mut sim, pos), Some(expected_item), "upgraded Belt Lift Mk{}", target_tier + 1);
    }

    // Placing LIFT_MK2..4 directly sets the tier and breaking returns the same item.
    for (idx, &item) in [LIFT_MK2, LIFT_MK3, LIFT_MK4].iter().enumerate() {
        let pos = IVec3::new(20 + idx as i32 * 2, 120, 10);
        sim.world.set_block_anywhere(pos, crate::block::AIR);
        sim.apply(P, Action::Give { item, count: 1 });
        let slot = inv(&sim).slots.iter().position(|s| s.item == item).unwrap() as u8;
        sim.apply(P, Action::PlaceBlock { pos, slot, facing: 0, against: pos - IVec3::new(0, 1, 0) });
        assert_eq!(sim.factory.tiered_at(pos), Some((LIFT, idx as u8 + 1)));
        assert_eq!(dropped_item(&mut sim, pos), Some(item));
    }

    // Legacy FAST_BELT and MINER_MK2 blocks from old saves upgraded past Mk2 must not drop as Mk2.
    let fb = IVec3::new(30, 120, 10);
    sim.world.set_block_anywhere(fb, FAST_BELT);
    sim.factory.place(&mut sim.world, FAST_BELT, fb, 1, fb, 1);
    assert!(sim.factory.upgrade(fb)); // Mk3
    assert_eq!(dropped_item(&mut sim, fb), Some(BELT_MK3));
    sim.world.set_block_anywhere(fb, FAST_BELT);
    sim.factory.place(&mut sim.world, FAST_BELT, fb, 1, fb, 1);
    assert!(sim.factory.upgrade(fb) && sim.factory.upgrade(fb)); // Mk4
    assert_eq!(dropped_item(&mut sim, fb), Some(BELT_MK4));

    let mm = IVec3::new(34, 120, 10);
    sim.world.set_block_anywhere(mm, MINER_MK2);
    sim.factory.place(&mut sim.world, MINER_MK2, mm, 0, mm - IVec3::new(0, 1, 0), 1);
    assert!(sim.factory.upgrade(mm)); // Mk3
    assert_eq!(dropped_item(&mut sim, mm), Some(MINER_MK3));
}

#[test]
fn underpass_action_is_atomic_and_breaks_both_ends_for_one_item() {
    use crate::block::UNDERPASS_IN;
    use crate::factory::PassPlan;
    let mut sim = Sim::new(7, 2);
    let entry = IVec3::new(20, 200, 20);
    let exit = entry + IVec3::new(4, 0, 0);
    let plan = PassPlan { entry, exit, slot: 0, facing: 1, exit_facing: 1 };
    sim.apply(P, Action::Give { item: UNDERPASS_IN.into(), count: 2 });
    sim.apply(P, Action::PlaceBlock { pos: entry, slot: 0, facing: 1, against: entry });
    assert_eq!(sim.block(entry), AIR);
    sim.world.set_block_anywhere(exit, STONE);
    sim.apply(P, Action::PlacePass(plan));
    assert_eq!(sim.block(entry), AIR);
    assert_eq!(inv(&sim).count(UNDERPASS_IN.into()), 2);
    sim.world.set_block_anywhere(exit, WATER);
    sim.apply(P, Action::PlacePass(plan));
    assert_eq!(sim.factory.pass_partner(entry), Some(exit));
    assert_eq!(sim.factory.pass_partner(exit), Some(entry));
    assert_eq!(inv(&sim).count(UNDERPASS_IN.into()), 1);
    sim.events.clear();
    sim.apply(P, Action::BreakBlock { pos: exit });
    assert_eq!(sim.block(entry), AIR);
    assert_eq!(sim.block(exit), WATER);
    assert!(sim.factory.pass_partner(entry).is_none());
    assert_eq!(
        sim.events
            .iter()
            .filter_map(|e| match e {
                SimEvent::Dropped { item, count, .. } if *item == UNDERPASS_IN.into() => Some(*count),
                _ => None,
            })
            .sum::<u32>(),
        1
    );
}

#[test]
fn underpass_ghost_builds_from_either_end_with_one_item() {
    use crate::block::UNDERPASS_IN;
    use crate::factory::Setup;
    let mut sim = Sim::new(7, 2);
    let entry = IVec3::new(20, 200, 20);
    let exit = entry + IVec3::new(4, 0, 0);
    for pos in [entry, exit] {
        sim.plant_ghost(pos, UNDERPASS_IN, 1, 0);
    }
    sim.ghosts.add_setup(entry, Setup::PassTo(exit - entry));
    sim.apply(P, Action::Give { item: UNDERPASS_IN.into(), count: 1 });
    sim.apply(P, Action::BuildGhost { pos: exit });
    assert_eq!(sim.factory.pass_partner(entry), Some(exit));
    assert_eq!(sim.ghosts.len(), 0);
    assert_eq!(inv(&sim).count(UNDERPASS_IN.into()), 0);
}
