use super::*;
use crate::block::{GENERATOR, IRON_ORE, MINER, TOWN_DEPOT};
use crate::item::{BLUE_PACK, GREEN_PACK, IRON_INGOT, RED_PACK};
use crate::math::IVec3;
use crate::sim::{PlayerId, SimEvent};

const P: PlayerId = PlayerId(0);

#[test]
fn milestone_ids_are_unique_and_icons_valid() {
    let mut seen = std::collections::HashSet::new();
    for m in MILESTONES {
        assert!(seen.insert(m.id), "duplicate milestone id {}", m.id);
        assert!(!m.name.is_empty());
        assert!(m.icon.is_valid(), "invalid icon for {}", m.id);
    }
}

#[test]
fn records_first_tick_monotonically_and_never_overwrites() {
    let mut m = Milestones::default();
    assert_eq!(m.reached_count(), 0);

    m.note(120, &[SimEvent::Gained { player: P, item: IRON_ORE.into(), count: 1 }], false);
    m.note(600, &[SimEvent::Produced { item: IRON_INGOT, count: 1 }], false);
    m.note(900, &[SimEvent::BlockPlaced { player: P, pos: IVec3::ZERO, block: MINER }], false);
    m.note(1200, &[SimEvent::BlockPlaced { player: P, pos: IVec3::ZERO, block: GENERATOR }], false);
    m.note(1800, &[SimEvent::Crafted { player: P, item: RED_PACK, count: 1 }], false);
    m.note(3600, &[SimEvent::Crafted { player: P, item: GREEN_PACK, count: 1 }], false);
    m.note(7200, &[SimEvent::Produced { item: BLUE_PACK, count: 1 }], false);
    m.note(9000, &[SimEvent::BlockPlaced { player: P, pos: IVec3::ZERO, block: TOWN_DEPOT }], false);
    m.note(12000, &[SimEvent::Launched { pos: IVec3::ZERO, item: BLUE_PACK }], false);
    m.note(15000, &[], true);

    // Repeating earlier events later must NEVER overwrite the first timestamp.
    m.note(99999, &[SimEvent::Crafted { player: P, item: GREEN_PACK, count: 5 }], true);

    let tick_by_id = |id: &str| {
        let idx = MILESTONES.iter().position(|d| d.id == id).unwrap();
        m.tick_of(idx)
    };
    assert_eq!(tick_by_id("first_ore"), Some(120));
    assert_eq!(tick_by_id("iron_ingot"), Some(600));
    assert_eq!(tick_by_id("first_miner"), Some(900));
    assert_eq!(tick_by_id("first_power"), Some(1200));
    assert_eq!(tick_by_id("white_science"), Some(1800));
    assert_eq!(tick_by_id("green_science"), Some(3600));
    assert_eq!(tick_by_id("blue_science"), Some(7200));
    assert_eq!(tick_by_id("first_town"), Some(9000));
    assert_eq!(tick_by_id("first_rocket"), Some(12000));
    assert_eq!(tick_by_id("elevator_complete"), Some(15000));
    assert_eq!(tick_by_id("gold_science"), None);
}

#[test]
fn state_round_trips_and_rejects_corrupt_order() {
    let mut m = Milestones::default();
    let mut w = ByteWriter::default();
    m.write_state(&mut w);
    assert_eq!(w.bytes, vec![0], "empty milestones writes 1 byte");
    assert_eq!(Milestones::read_state(&mut ByteReader::new(&w.bytes)), Some(m.clone()));

    m.note(42, &[SimEvent::Crafted { player: P, item: GREEN_PACK, count: 1 }], false);
    m.note(300, &[SimEvent::Crafted { player: P, item: BLUE_PACK, count: 1 }], false);
    let mut w = ByteWriter::default();
    m.write_state(&mut w);
    assert_eq!(Milestones::read_state(&mut ByteReader::new(&w.bytes)), Some(m));

    // Duplicate or out-of-order indices are rejected cleanly.
    let mut bad = ByteWriter::default();
    bad.u8(2);
    bad.u8(5);
    bad.u64(10);
    bad.u8(5);
    bad.u64(20);
    assert_eq!(Milestones::read_state(&mut ByteReader::new(&bad.bytes)), None);
}
