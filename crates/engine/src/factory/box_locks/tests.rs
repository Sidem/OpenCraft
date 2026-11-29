use super::super::storage::Storage;
use super::super::tests::{run, stocked_box};
use super::super::Machine;
use super::*;
use crate::action::Action;
use crate::block::IRON_ORE;
use crate::bytes::ByteWriter;
use crate::item::{COPPER_WIRE, IRON_PLATE};
use crate::sim::{PlayerId, Sim};

const EAST: u8 = 1;
const BOX: IVec3 = IVec3::new(0, 0, 0);
const SINK: IVec3 = IVec3::new(4, 0, 0);

/// A Mk2 box at `BOX` with `slots` put straight into its first slots, a belt line east to an empty box at `SINK`.
fn line(f: &mut Factory, slots: &[Stack]) {
    f.add_storage(BOX);
    f.set_tier(BOX, 1);
    let Some(&Slot::Storage(i)) = f.at.get(&BOX) else { unreachable!() };
    f.storages[i as usize].buf.slots[..slots.len()].copy_from_slice(slots);
    for x in 1..SINK.x {
        f.add_belt(IVec3::new(x, 0, 0), EAST);
    }
    f.add_storage(SINK);
}

fn buf(f: &Factory, pos: IVec3) -> &Buffer {
    let Some(&Slot::Storage(i)) = f.at.get(&pos) else { panic!("no box at {pos:?}") };
    &f.storages[i as usize].buf
}

fn wire(count: u32) -> Stack {
    Stack { item: COPPER_WIRE, count }
}

#[test]
fn a_locked_slot_of_20_wire_keeps_20_and_lets_the_other_10_out() {
    let mut f = Factory::default();
    line(&mut f, &[wire(20), wire(10)]);
    f.lock_box_slot(BOX, 0, true);
    run(&mut f, 10.0, |_| {});
    assert_eq!(f.storage_count_at(SINK, COPPER_WIRE), 10, "exactly the unlocked 10 left");
    assert_eq!(f.storage_count_at(BOX, COPPER_WIRE), 20);
    assert_eq!(buf(&f, BOX).slots[0], wire(20));
}

#[test]
fn belts_refill_a_locked_slot_to_its_count_and_send_the_rest_on() {
    let mut f = Factory::default();
    line(&mut f, &[wire(20)]);
    f.lock_box_slot(BOX, 0, true);
    // The player took 15; 25 more arrive: 15 refill the lock, 10 go on.
    f.storages[0].buf.take(0, 15);
    assert_eq!(f.box_store(BOX, COPPER_WIRE, 25), 0);
    assert_eq!(buf(&f, BOX).slots[0], wire(20));
    run(&mut f, 10.0, |_| {});
    assert_eq!(f.storage_count_at(SINK, COPPER_WIRE), 10);
    assert_eq!(f.storage_count_at(BOX, COPPER_WIRE), 20);
}

#[test]
fn an_emptied_locked_slot_takes_only_its_own_item() {
    let mut f = Factory::default();
    line(&mut f, &[wire(5)]);
    f.lock_box_slot(BOX, 0, true);
    f.storages[0].buf.take(0, 5);
    assert_eq!(f.box_store(BOX, IRON_PLATE, 3), 0);
    let b = buf(&f, BOX);
    assert!(b.slots[0].is_empty(), "plates never land in the wire's slot");
    assert_eq!(b.slots[1], Stack { item: IRON_PLATE, count: 3 });
    assert_eq!(b.lock_of(0), wire(5));
    let free = b.slots.len() as u32 - 2;
    assert_eq!(b.space_for(COPPER_WIRE), 5 + free * stack_size(COPPER_WIRE), "its slot has room for 5 wire");
    assert_eq!(b.space_for(IRON_PLATE), (free + 1) * stack_size(IRON_PLATE) - 3, "and none for plates");
}

#[test]
fn locks_need_a_mk2_box_and_an_item() {
    let mut f = Factory::default();
    stocked_box(&mut f, BOX, IRON_ORE.into(), 10);
    f.lock_box_slot(BOX, 0, true);
    assert!(f.box_locks(BOX).is_none(), "a Mk1 box cannot lock");
    assert!(buf(&f, BOX).locks.is_empty());
    f.set_tier(BOX, 1);
    f.lock_box_slot(BOX, 1, true);
    assert!(f.box_locks(BOX).unwrap().iter().all(Stack::is_empty), "an empty slot cannot lock");
    f.lock_box_slot(BOX, 0, true);
    f.lock_box_slot(BOX, 99, true);
    let locks = f.box_locks(BOX).unwrap();
    assert_eq!(locks.len(), crate::factory::storage::BOX_SLOTS[1]);
    assert_eq!(locks[0], Stack { item: IRON_ORE.into(), count: 10 });
    f.set_tier(BOX, 2);
    assert_eq!(f.box_locks(BOX).unwrap().len(), crate::factory::storage::BOX_SLOTS[2], "an upgrade keeps the locks");
    f.lock_box_slot(BOX, 0, false);
    assert!(f.box_locks(BOX).unwrap()[0].is_empty());
}

#[test]
fn sort_leaves_locked_slots_in_place() {
    let mut f = Factory::default();
    let plate = |count| Stack { item: IRON_PLATE, count };
    line(&mut f, &[plate(3), wire(7), Stack::default(), plate(4)]);
    f.lock_box_slot(BOX, 1, true);
    f.sort_box(BOX);
    let b = buf(&f, BOX);
    assert_eq!(b.slots[1], wire(7), "the locked wire stays put");
    assert_eq!(b.slots[0], plate(7), "the unlocked plates merge around it");
    assert!(b.slots[2].is_empty() && b.slots[3].is_empty());
}

#[test]
fn the_players_hand_resets_what_a_lock_keeps() {
    let mut f = Factory::default();
    line(&mut f, &[wire(10)]);
    f.lock_box_slot(BOX, 0, true);
    f.storages[0].buf.slots[0] = wire(30);
    run(&mut f, 0.1, |_| {});
    assert_eq!(buf(&f, BOX).lock_of(0), wire(30), "more by hand raises it");
    f.storages[0].buf.slots[0] = Stack { item: IRON_PLATE, count: 2 };
    run(&mut f, 0.1, |_| {});
    assert_eq!(buf(&f, BOX).lock_of(0), Stack { item: IRON_PLATE, count: 2 }, "another item is kept instead");
    assert_eq!(f.storage_count_at(SINK, IRON_PLATE), 0);
}

#[test]
fn locks_go_through_an_action_and_survive_a_save() {
    let mut sim = Sim::new(7, 2);
    line(&mut sim.factory, &[wire(20), wire(10)]);
    sim.apply(PlayerId(0), Action::LockBoxSlot { pos: BOX, slot: 0, on: true });
    sim.factory.storages[0].buf.take(0, 20); // emptied: the lock alone remembers the wire
    let mut w = ByteWriter::default();
    sim.factory.storages[0].write_state(&mut w);
    let mut r = crate::bytes::ByteReader::new(&w.bytes);
    r.version = crate::save::SAVE_VERSION;
    let back = Storage::read_state(&mut r).unwrap();
    assert_eq!(back.buf.lock_of(0), wire(20));
    assert!(!back.buf.locked(1));
    let mut old = crate::bytes::ByteReader::new(&w.bytes);
    old.version = 97;
    let before = Storage::read_state(&mut old).unwrap();
    assert!(before.buf.locks.is_empty(), "saves before 98 have no locks");
}
