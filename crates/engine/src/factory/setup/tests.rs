use super::*;
use crate::factory::{LogicOp, SensorConfig};
use crate::item::IRON_PLATE;
use crate::shape::{is_valid, rotate_cw};

/// One of each, in tag order.
pub(crate) fn samples() -> Vec<Setup> {
    vec![
        Setup::Against(3),
        Setup::Recipe(17),
        Setup::Rest(5),
        Setup::Pick { item: IRON_PLATE, out: 2 },
        Setup::Sensor(4),
        Setup::Off,
        Setup::Label(9),
        Setup::Keep { slot: 47, item: IRON_PLATE, count: 800 },
        Setup::Channel(6),
        Setup::Led { step: 2, rgb: 0x3366cc },
        Setup::Quarry { width: 9, depth: 12, mode: 0 },
        Setup::Grader { spare: true, floor: crate::block::CONCRETE, width: 25, depth: 20, offset: -3 },
        Setup::Shape(crate::shape::SLAB_B2),
        Setup::Paint(crate::colour::set_face(0, 2, 5)),
        Setup::Wire(IVec3::new(-7, 2, 12)),
        Setup::Feed,
        Setup::GraderFloors(FloorStack::from_pairs(&[(crate::block::STONE, 1), (crate::block::DIRT, 5)])),
        Setup::Logic(SensorConfig { op: LogicOp::Delay, on_at: 3, in_b: 5, ..SensorConfig::from_legacy_rule(2) }),
        Setup::SignalTo(IVec3::new(5, 0, -9)),
        Setup::SignalFrom(IVec3::new(-1, 4, 0)),
        Setup::Quarry { width: 9, depth: 12, mode: 2 },
        Setup::PassTo(IVec3::new(4, 0, 0)),
    ]
}

#[test]
fn every_setup_round_trips_and_damage_is_refused() {
    for (tag, s) in samples().into_iter().enumerate() {
        let mut w = ByteWriter::default();
        s.write(&mut w);
        assert_eq!(w.bytes[0] as usize, tag, "one sample per tag, in order");
        let mut r = ByteReader::new(&w.bytes);
        assert_eq!((Setup::read(&mut r), r.is_done()), (Some(s), true));
        for cut in 0..w.bytes.len() {
            assert_eq!(Setup::read(&mut ByteReader::new(&w.bytes[..cut])), None, "{s:?} cut at {cut}");
        }
    }
    for tag in samples().len() as u8..=u8::MAX {
        assert_eq!(Setup::read(&mut ByteReader::new(&[tag; 16])), None);
    }
}

#[test]
fn four_quarter_turns_change_nothing() {
    let turned = |s: Setup, n: u8| (0..n).fold(s, |s, _| s.turned());
    for s in samples() {
        assert_eq!(turned(s, 4), s);
    }
    // North is -z and a quarter turn clockwise makes it east.
    assert_eq!(turned(Setup::Wire(IVec3::new(0, 0, -2)), 1), Setup::Wire(IVec3::new(2, 0, 0)));
    for s in (0..=u8::MAX).filter(|&s| is_valid(s)) {
        assert_eq!(turned(Setup::Shape(s), 1), Setup::Shape(rotate_cw(s)));
    }
}

/// Setups come from shared text and other players: any of them on any machine does nothing worse than nothing.
#[test]
fn any_setup_on_any_machine_is_safe() {
    let mut sim = crate::sim::Sim::new(7, 2);
    crate::research::TECHS.iter().for_each(|t| sim.factory.research.finish(t.name));
    let mut rng = crate::math::Rng::new(5);
    for block in 1..crate::block::BLOCK_COUNT as BlockId {
        let pos = IVec3::new(500, 200, 500);
        if crate::factory::machine(block).is_none() {
            continue;
        }
        sim.world.set_block_anywhere(pos, block);
        sim.factory.place(&mut sim.world, block, pos, 1, pos - IVec3::new(0, 1, 0), 0);
        for s in samples() {
            sim.factory.set_up(pos, s);
        }
        for _ in 0..40 {
            let bytes: Vec<u8> = (0..8).map(|_| rng.next_u32() as u8).collect();
            if let Some(s) = Setup::read(&mut ByteReader::new(&bytes)) {
                sim.factory.set_up(pos, s);
            }
        }
        sim.factory.setup_of(pos);
        sim.step();
        sim.factory.remove(pos);
        sim.world.set_block_anywhere(pos, crate::block::AIR);
    }
}
