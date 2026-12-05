use super::*;
use crate::block::{CONSTRUCTOR, POLE, STORAGE};
use crate::factory::tests::recipe_for;

/// Box → 4 belts → box → belt → box, all in a row from x 0, and beside it a lone box wired to nothing.
fn row() -> Factory {
    let mut f = Factory { by_hand: true, ..Default::default() };
    for x in 0..8 {
        match x {
            0 | 5 | 7 => f.add_storage(IVec3::new(x, 0, 0)),
            _ => f.add_belt(IVec3::new(x, 0, 0), 1),
        }
    }
    f.add_storage(IVec3::new(3, 0, 3));
    f.relink();
    f
}

#[test]
fn a_line_is_followed_both_ways_nearest_first_and_no_further() {
    let f = row();
    let line = f.joined_to(IVec3::new(5, 0, 0), |_| true);
    assert_eq!(line.len(), 8, "the row, not the box beside it: {line:?}");
    assert_eq!(line[0], (0, IVec3::new(5, 0, 0)));
    assert!(line.windows(2).all(|w| w[0].0 <= w[1].0), "nearest first: {line:?}");
    assert!(line.iter().all(|&(far, p)| far as i32 == (p.x - 5).abs()), "each belt is a step: {line:?}");
    let short = f.joined_to(IVec3::new(5, 0, 0), |p| p.x != 3);
    assert_eq!(short.len(), 4, "nothing beyond a piece that may not be taken: {short:?}");
    assert!(f.joined_to(IVec3::new(0, 5, 0), |_| true).is_empty(), "nothing stands there");
}

#[test]
fn a_pole_comes_with_its_machine_and_leads_no_further() {
    let mut f = Factory { by_hand: true, ..Default::default() };
    let (a, b) = (IVec3::new(0, 0, 0), IVec3::new(0, 0, 8));
    for at in [a, b] {
        f.place_preview(CONSTRUCTOR, at, 1, 0);
        f.set_recipe(at, Some(recipe_for(crate::item::IRON_PLATE)));
    }
    let pole = IVec3::new(-1, 0, 4);
    f.place_preview(POLE, pole, 0, 0);
    f.place_preview(STORAGE, IVec3::new(9, 0, 9), 0, 0);
    f.relink();
    f.connect(pole, a);
    f.connect(pole, b);
    f.relink();
    assert_eq!(f.wires_of(pole).len(), 2, "both machines hang on the pole");
    let line = f.joined_to(a, |_| true);
    assert_eq!(line, vec![(0, a), (1, pole)], "the machine and its pole, not the other machine on it");
    assert_eq!(f.joined_to(pole, |_| true).len(), 3, "aimed at, a pole takes what hangs on it");
}
