use super::{AnimalView, ANIMAL_FLOATS};
use crate::math::Vec3;
use crate::stock::genetics::Genome;
use crate::stock::{Animal, AnimalAction, Pen, Species, Stock};
use crate::world::World;

const FRAME: f64 = 1.0 / 60.0;

/// A stock of one enclosed 16×16 pen holding `n` adult cows in a row along z, all facing +X.
fn herd(n: u32) -> Stock {
    let mut pen = Pen::new(1, crate::math::IVec3::new(0, 64, 0), 7, 0);
    (pen.enclosed, pen.min_x, pen.min_z, pen.width, pen.depth) = (true, 0, 0, 16, 16);
    let g = Genome::founder(Species::Cattle, &mut 0xC0FFEEu64);
    for id in 1..=n {
        let z = 2_000 + id as i32 * 1_500;
        pen.animals.push(Animal::new(id, Species::Cattle, false, 2_000, 64_000, z, 0, 50_000_000, 0, g));
    }
    let mut stock = Stock::default();
    stock.pens.push(pen);
    stock
}

fn world() -> World {
    World::new(7, 2)
}

fn eye() -> Vec3 {
    Vec3::new(8.0, 66.0, 8.0)
}

/// Pose weights (walk, graze, rest, court), `0..1`, of the first packed animal.
fn pose(packed: &[f32]) -> [f32; 4] {
    let p = packed[5] as u32;
    [p & 63, (p >> 6) & 63, (p >> 12) & 63, (p >> 18) & 63].map(|w| w as f32 / 63.0)
}

/// Leg cycle phase (`0..1`) of the first packed animal.
fn phase(packed: &[f32]) -> f64 {
    f64::from(packed[7]).fract()
}

#[test]
fn packs_every_visible_animal_and_forgets_the_rest() {
    let (mut stock, mut world, mut view) = (herd(3), world(), AnimalView::default());
    let packed = view.pack(&stock, &mut world, eye(), 0.0);
    assert_eq!(packed.len(), 3 * ANIMAL_FLOATS);
    assert_eq!(packed[7].floor(), 110.0, "carries the cattle stride (cm) for the leg swing");
    stock.pens[0].animals.truncate(1);
    let packed = view.pack(&stock, &mut world, eye(), FRAME);
    assert_eq!(packed.len(), ANIMAL_FLOATS);
    assert_eq!(view.drawn.len(), 1, "a gone animal's drawn state is dropped");
}

#[test]
fn position_eases_toward_the_core_and_jumps_on_teleport() {
    let (mut stock, mut world, mut view) = (herd(1), world(), AnimalView::default());
    view.pack(&stock, &mut world, eye(), 0.0);
    stock.pens[0].animals[0].x_mm += 40; // two ticks' walk landed in one frame
    let x = view.pack(&stock, &mut world, eye(), FRAME)[0];
    assert!(x > 2.0 && x < 2.03, "eases part way, hiding the tick step: {x}");
    let mut t = FRAME;
    for _ in 0..60 {
        t += FRAME;
        view.pack(&stock, &mut world, eye(), t);
    }
    let x = view.pack(&stock, &mut world, eye(), t + FRAME)[0];
    assert!((x - 2.04).abs() < 1e-3, "settles on the core position: {x}");

    stock.pens[0].animals[0].x_mm = 9_000;
    let x = view.pack(&stock, &mut world, eye(), t + 2.0 * FRAME)[0];
    assert_eq!(x, 9.0, "a jump of blocks is drawn as a jump");
}

/// Walks the one cow of `stock` at `mm_per_tick` for 3 s (one frame a tick) and returns, over the last second:
/// the legs' cycles advanced, the drawn distance (m) and the last packed pose.
fn walk(stock: &mut Stock, view: &mut AnimalView, mm_per_tick: i32) -> (f64, f64, [f32; 4]) {
    let mut world = world();
    let (mut t, mut cycles, mut from_x) = (0.0, 0.0, 0.0);
    let mut last = view.pack(stock, &mut world, eye(), t);
    for i in 0..180 {
        stock.pens[0].animals[0].action = AnimalAction::Walk;
        stock.pens[0].animals[0].x_mm += mm_per_tick;
        t += FRAME;
        let packed = view.pack(stock, &mut world, eye(), t);
        if i == 120 {
            from_x = f64::from(packed[0]);
        } else if i > 120 {
            cycles += (phase(&packed) - phase(&last)).rem_euclid(1.0);
        }
        last = packed;
    }
    (cycles, f64::from(last[0]) - from_x, pose(&last))
}

#[test]
fn legs_cycle_once_per_step_walked() {
    let stride = |s: &Stock| 1.10 * f64::from(crate::stock::collide::size_permille(&s.pens[0].animals[0])) * 0.001;

    // Walking pace (1.2 m/s): full strides, full swing.
    let (mut stock, mut view) = (herd(1), AnimalView::default());
    let (cycles, dist, pose_now) = walk(&mut stock, &mut view, 20);
    let full = stride(&stock);
    assert!((cycles - dist / full).abs() < 0.01, "{cycles} cycles over {dist} m, stride {full} m");
    assert!(pose_now[0] > 0.95, "full swing at walking pace: {pose_now:?}");

    // Ambling (0.12 m/s): short steps (`MIN_STEP` of a stride) at a slow cadence, a small swing.
    let (mut stock, mut view) = (herd(1), AnimalView::default());
    let (cycles, dist, pose_now) = walk(&mut stock, &mut view, 2);
    let short = full * super::MIN_STEP;
    assert!((cycles - dist / short).abs() < 0.01, "{cycles} cycles over {dist} m, step {short} m");
    assert!((pose_now[0] - 0.4).abs() < 0.03, "small swing when ambling: {pose_now:?}");

    // Stopping: the legs settle to standing.
    let mut world = world();
    let mut t = 3.0;
    for _ in 0..90 {
        stock.pens[0].animals[0].action = AnimalAction::Idle;
        t += FRAME;
        view.pack(&stock, &mut world, eye(), t);
    }
    let settled = pose(&view.pack(&stock, &mut world, eye(), t + FRAME));
    assert!(settled[0] < 0.02, "legs settle when standing: {settled:?}");
}

#[test]
fn pose_blends_between_behaviours() {
    let (mut stock, mut world, mut view) = (herd(1), world(), AnimalView::default());
    view.pack(&stock, &mut world, eye(), 0.0);
    stock.pens[0].animals[0].action = AnimalAction::Graze;
    let first = pose(&view.pack(&stock, &mut world, eye(), FRAME));
    assert!(first[1] > 0.0 && first[1] < 0.1, "the head starts down gradually: {first:?}");
    let mut t = FRAME;
    for _ in 0..120 {
        t += FRAME;
        view.pack(&stock, &mut world, eye(), t);
    }
    let settled = pose(&view.pack(&stock, &mut world, eye(), t + FRAME));
    assert!(settled[1] > 0.95, "grazing pose reached: {settled:?}");
}
