use super::*;
use crate::block::{DIRT, IRON_ORE, STONE as COBBLESTONE};

#[test]
fn a_list_is_kept_per_key_sorted_and_capped() {
    let mut f = PickupFilter::default();
    f.set(7, IRON_ORE.into(), true);
    f.set(7, DIRT.into(), true);
    f.set(7, DIRT.into(), true);
    f.set(9, COBBLESTONE.into(), true);
    assert_eq!(f.list(7).len(), 2, "no item twice");
    assert!(f.list(7).windows(2).all(|w| w[0] < w[1]), "sorted");
    assert_eq!(f.list(9), &[COBBLESTONE.into()]);
    assert_eq!(f.list(1), &[] as &[ItemId]);
    f.set(9, COBBLESTONE.into(), false);
    assert_eq!(f.lists.len(), 1, "an emptied list goes");
    f.set(3, ItemId::NONE, true);
    assert_eq!(f.list(3).len(), 0, "nothing for no item");
    for id in 1..200u16 {
        f.set(5, ItemId(id), true);
    }
    assert_eq!(f.list(5).len(), MAX_ITEMS);
}

#[test]
fn the_filter_round_trips() {
    let mut f = PickupFilter::default();
    f.set(7, IRON_ORE.into(), true);
    f.set(2, DIRT.into(), true);
    let mut w = ByteWriter::default();
    f.write_state(&mut w);
    let g = PickupFilter::read_state(&mut ByteReader::new(&w.bytes)).unwrap();
    assert_eq!(f, g);
}
