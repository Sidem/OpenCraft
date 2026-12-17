use super::*;
use crate::block::{COAL_ORE, GENERATOR, POLE};
use crate::factory::tests::{place_block, run};

#[test]
fn the_order_must_be_a_permutation_and_round_trips() {
    let mut d = Dispatch::default();
    assert_eq!(d.order, KINDS, "a world starts in the old fixed order");
    assert_eq!(order_of([0, 0, 1, 2, 3]), None);
    assert_eq!(order_of([0, 1, 2, 3, 9]), None);
    d.order = order_of([4, 3, 2, 1, 0]).unwrap();
    d.set_level(IVec3::new(1, 2, 3), FIRST);
    d.set_level(IVec3::new(-5, 0, 0), LAST);
    d.set_level(IVec3::new(9, 9, 9), NORMAL);
    assert_eq!(d.levels.len(), 2, "a normal priority is not stored");
    let mut w = ByteWriter::default();
    d.write_state(&mut w);
    let e = Dispatch::read_state(&mut ByteReader::new(&w.bytes)).unwrap();
    assert_eq!(d, e);
    assert_eq!(e.order_indices(), [4, 3, 2, 1, 0]);
    d.moved(IVec3::new(1, 2, 3), Some(IVec3::new(0, 0, 0)));
    assert_eq!((d.level(IVec3::new(1, 2, 3)), d.level(IVec3::ZERO)), (NORMAL, FIRST), "a turned machine keeps it");
}

/// Two coal generators on one pole, a machine wanting less than one gives, and the fuel each has left after a while.
fn two_generators(first: Option<IVec3>) -> (u32, u32) {
    let mut f = Factory::default();
    let (a, b) = (IVec3::new(0, 0, 0), IVec3::new(2, 0, 0));
    for g in [a, b] {
        place_block(&mut f, GENERATOR, g);
        f.insert(g, COAL_ORE.into(), 20);
    }
    place_block(&mut f, POLE, IVec3::new(1, 0, 2));
    super::super::tests::rod_maker(&mut f, IVec3::new(1, 0, 4), 64);
    if let Some(p) = first {
        f.change_dispatch(DispatchChange::Priority { pos: p, level: FIRST });
    }
    run(&mut f, 60.0, |_| {});
    let left = |p: IVec3| f.generators.iter().find(|g| g.pos == p).map_or(0, |g| g.fuel.total());
    (left(a), left(b))
}

#[test]
fn a_first_generator_burns_before_the_others() {
    let (a, b) = two_generators(None);
    assert!(a < b, "in list order the first placed burns: {a} vs {b}");
    let (a, b) = two_generators(Some(IVec3::new(2, 0, 0)));
    assert!(b < a, "the one set first burns instead: {a} vs {b}");
}

#[test]
fn only_fuelled_sources_take_a_priority() {
    let mut f = Factory::default();
    place_block(&mut f, GENERATOR, IVec3::ZERO);
    place_block(&mut f, POLE, IVec3::new(4, 0, 0));
    assert_eq!(f.power_priority(IVec3::ZERO), Some(NORMAL));
    assert_eq!(f.power_priority(IVec3::new(4, 0, 0)), None);
    f.change_dispatch(DispatchChange::Priority { pos: IVec3::new(4, 0, 0), level: FIRST });
    f.change_dispatch(DispatchChange::Priority { pos: IVec3::ZERO, level: 9 });
    assert_eq!(f.dispatch.levels.len(), 0);
    f.change_dispatch(DispatchChange::Priority { pos: IVec3::ZERO, level: LAST });
    assert_eq!(f.power_priority(IVec3::ZERO), Some(LAST));
    f.remove(IVec3::ZERO);
    assert_eq!(f.dispatch.levels.len(), 0, "a removed machine forgets its priority");
}
