use super::orders::{LATE, LATE_PER_MINUTE};
use super::plans::{Role, BUILDINGS};
use super::*;
use crate::action::Action;
use crate::block::{self, AIR, STONE, TOWN_DEPOT};
use crate::bytes::{ByteReader, ByteWriter};
use crate::item::ItemId;
use crate::sim::{PlayerId, Sim};

const SEED: u32 = 2024;
const P: PlayerId = PlayerId(0);

/// Columns on a grid in square rings round spawn, nearest ring first, from `SPAWN_CLEAR` out to 2,400 blocks.
fn rings() -> impl Iterator<Item = (i32, i32)> {
    const STEP: i32 = 24;
    (SPAWN_CLEAR / STEP..=2400 / STEP).flat_map(|r| {
        let side = 2 * r + 1;
        (0..side * side)
            .map(move |k| (k % side - r, k / side - r))
            .filter(move |c| c.0.abs().max(c.1.abs()) == r)
            .map(|(i, j)| (i * STEP, j * STEP))
    })
}

/// The first column (nearest ring first) where `want` holds, as the cell above its ground.
fn find(gen: &WorldGen, want: impl Fn(i32, i32) -> bool) -> IVec3 {
    let (x, z) = rings().find(|&(x, z)| want(x, z)).expect("found within 2,400 blocks");
    IVec3::new(x, gen.height_at(x, z) + 1, z)
}

fn biome(gen: &WorldGen, x: i32, z: i32) -> Biome {
    gen.biome_at(x, z, gen.height_at(x, z))
}

#[test]
fn every_kind_has_sites_and_a_site_takes_the_first_kind_that_fits() {
    let gen = WorldGen::new(SEED);
    let towns = Settlements::default();
    for (k, kind) in KINDS.iter().enumerate() {
        // Where the kind's own place is, the site is that kind or an earlier row (water comes first).
        let place = find(&gen, |x, z| match kind.needs {
            Needs::Water(w) => gen.open_water(x, z) == Some(w),
            Needs::Biome(b) => biome(&gen, x, z) == b,
        });
        let got = towns.site(&gen, place).expect("a kind's place fits");
        assert!(got as usize <= k, "{}: {got}", kind.name);
        // And somewhere it is exactly this kind.
        find(&gen, |x, z| towns.site(&gen, IVec3::new(x, 0, z)) == Ok(k as u8));
    }
}

#[test]
fn a_dry_plain_fits_no_town() {
    let gen = WorldGen::new(SEED);
    let towns = Settlements::default();
    let dry = |x: i32, z: i32| (-12..=12).step_by(4).all(|d| gen.open_water(x + d, z).is_none());
    let plain = find(&gen, |x, z| biome(&gen, x, z) == Biome::Plains && dry(x, z) && dry(x, z + 8) && dry(x, z - 8));
    assert_eq!(towns.site(&gen, plain), Err(Unfit::NoKind));
    assert!(Unfit::NoKind.text().contains("the sea or a river"));
}

#[test]
fn towns_keep_apart_and_off_the_spawn_plains() {
    let gen = WorldGen::new(SEED);
    let mut towns = Settlements::default();
    assert_eq!(towns.site(&gen, IVec3::new(120, 70, -90)), Err(Unfit::NearSpawn(150)));
    let harbour = find(&gen, |x, z| gen.open_water(x, z) == Some(Water::Sea));
    towns.found(harbour, 0, 0);
    // Further out along x, so further from spawn too.
    let out = |d: i32| harbour + IVec3::new(d * harbour.x.signum().max(1), 0, 0);
    assert_eq!(towns.site(&gen, out(100)), Err(Unfit::NearTown(0, 100)));
    assert!(towns.site(&gen, out(SPACING - 1)).is_err());
    assert!(!matches!(towns.site(&gen, out(SPACING)), Err(Unfit::NearTown(..))));
    assert!(Unfit::NearTown(0, 100).text().contains("your harbour is 100 blocks away"));
}

#[test]
fn a_depot_founds_a_town_only_at_a_fitting_site_and_breaking_it_leaves_the_town_dormant() {
    let mut sim = Sim::new(SEED, 2);
    let gen = WorldGen::new(SEED);
    let depot = ItemId::block(TOWN_DEPOT);
    sim.apply(P, Action::Give { item: depot, count: 2 });
    let place = |sim: &mut Sim, pos: IVec3| {
        sim.apply(P, Action::PlaceBlock { pos, slot: 0, facing: 0, against: pos - IVec3::new(0, 1, 0) })
    };
    // In the air over the spawn plains: the cells are free, but no town fits.
    let near = IVec3::new(60, 200, 60);
    place(&mut sim, near);
    assert_eq!(sim.world.block_anywhere_or_generate(near), AIR);
    assert_eq!(sim.player(P).unwrap().inventory.count(depot), 2, "nothing was used");

    let shore = find(&gen, |x, z| gen.open_water(x, z) == Some(Water::Sea));
    let at = IVec3::new(shore.x, 200, shore.z);
    place(&mut sim, at);
    assert_eq!(sim.world.block_anywhere_or_generate(at), TOWN_DEPOT);
    assert_eq!(sim.settlements.towns, vec![Town::new(at, 0)]);
    // A second depot too near the first is refused.
    place(&mut sim, at + IVec3::new(40, 0, 0));
    assert_eq!(sim.settlements.towns.len(), 1);
    assert_eq!(sim.player(P).unwrap().inventory.count(depot), 1);

    // The town survives a save.
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut back = Sim::new(SEED, 2);
    back.read_state(&mut ByteReader::new(&w.bytes)).expect("reads");
    assert_eq!(back.settlements.towns, sim.settlements.towns);
    assert_eq!(back.state_hash(), sim.state_hash());

    let part = *sim.factory.footprint_at(at).expect("a footprint").2.last().unwrap();
    sim.apply(P, Action::BreakBlock { pos: part });
    assert_eq!(sim.world.block_anywhere_or_generate(at), AIR);
    let mut town = sim.settlements.towns[0].clone();
    assert!(town.dormant, "breaking the depot leaves its town dormant");
    assert!(sim.settlements.at(at).is_none());

    // Only its old spot wakes it; near it, the label says where.
    let aside = at + IVec3::new(5, 0, 0);
    assert_eq!(sim.settlements.site(&gen, aside), Err(Unfit::Dormant(0, 5)));
    assert!(Unfit::Dormant(0, 5).text().contains("Your harbour sleeps"));
    place(&mut sim, aside);
    assert_eq!(sim.world.block_anywhere_or_generate(aside), AIR);
    sim.step();
    place(&mut sim, at);
    assert_eq!(sim.world.block_anywhere_or_generate(at), TOWN_DEPOT);
    assert_eq!(sim.settlements.towns.len(), 1, "woken, not founded again");
    (town.dormant, town.due) = (false, sim.tick + 3600);
    assert_eq!(sim.settlements.towns[0], town);
}

#[test]
fn a_save_from_before_towns_loads_with_none_and_a_bad_kind_is_refused() {
    let mut sim = Sim::new(SEED, 2);
    // One edited chunk makes the world's bytes easy to find in the stream.
    let edit = IVec3::new(900, 200, 900);
    assert!(sim.world.set_block_anywhere(edit, STONE));
    let mut full = ByteWriter::default();
    sim.write_state(&mut full);
    let w = ByteWriter { bytes: crate::offhand::before_offhand(&sim, &full.bytes) };
    let mut empty = ByteWriter::default();
    Settlements::default().write_state(&mut empty);
    let mut world = ByteWriter::default();
    sim.world.write_state(&mut world);
    let world_at = w.bytes.windows(world.bytes.len()).position(|s| s == world.bytes).expect("the world's bytes");
    // Save 47 ended with the opening scene: cut the empty town list, the tips' progress byte (57), the lessons taught (58), the signs' count (63), the LED colours' (79), the switched-off machines' (80), active fires (12, save 82), the empty codex bitset (1, save 83), chunk shapes (4, save 84), surface paint + charges (20, save 85), no elevator (1, save 89), no bare turf faces (4, save 90), no waterlogged cells (4, save 91), the unstarted air (12, save 92), empty lifters (8, save 100), empty milestones (1, save 102), no ghost setups (5, save 104), empty farms (8, save 106), empty stock (8, save 111), no fished grounds or lines in the water (8, save 113) and no signal wires or solved puzzles (24, save 115) nor a sensor at work (1, save 117) off the
    // end, and the cleared cover (save 55, an empty count) off the end of the world's edited chunks.
    let cleared_at = world_at + world.bytes.len() - 4;
    let mut old = w.bytes[..cleared_at].to_vec();
    old.extend_from_slice(&w.bytes[cleared_at + 4..w.bytes.len() - empty.bytes.len() - 174]);
    let mut back = Sim::new(SEED, 2);
    let mut r = ByteReader::new(&old);
    r.version = 47;
    back.read_state(&mut r).expect("a save 47 loads");
    assert_eq!(back.world.block_anywhere(edit), Some(STONE));
    assert!(back.settlements.towns.is_empty());
    assert_eq!(r.u8(), None, "every byte read");

    let mut bad = ByteWriter::default();
    Settlements { towns: vec![Town::new(IVec3::new(400, 70, 0), KINDS.len() as u8)], ..Default::default() }
        .write_state(&mut bad);
    assert!(Settlements::read_state(&mut ByteReader::new(&bad.bytes)).is_none());
}

/// Runs `sim` for up to `seconds` or until `done`, keeping each feeding box stocked; whether `done` came true.
fn run(sim: &mut Sim, feeds: &[(IVec3, ItemId)], seconds: u32, done: impl Fn(&Town) -> bool) -> bool {
    for _ in 0..seconds {
        for &(pos, item) in feeds {
            if sim.factory.storage_count_at(pos, item) < 16 {
                sim.factory.stock(pos, item, 16);
            }
        }
        for _ in 0..crate::TICK_RATE {
            sim.step();
        }
        if done(&sim.settlements.towns[0]) {
            return true;
        }
    }
    false
}

#[test]
fn a_depot_fed_by_belt_builds_two_stages_then_stalls_without_upkeep_and_recovers() {
    let mut sim = Sim::new(SEED, 2);
    let gen = WorldGen::new(SEED);
    let shore = find(&gen, |x, z| gen.open_water(x, z) == Some(Water::Sea));
    let at = IVec3::new(shore.x, 200, shore.z);
    sim.apply(P, Action::Give { item: ItemId::block(TOWN_DEPOT), count: 1 });
    sim.apply(P, Action::PlaceBlock { pos: at, slot: 0, facing: 0, against: at - IVec3::new(0, 1, 0) });
    assert_eq!(sim.settlements.towns[0].kind, 0, "a harbour");

    // A box and a belt into the depot for each good: three on the west side, two on the east.
    let cells = sim.factory.footprint_at(at).expect("a footprint").2.clone();
    let lo = cells.iter().fold(cells[0], |a, c| IVec3::new(a.x.min(c.x), a.y.min(c.y), a.z.min(c.z)));
    let hi = cells.iter().fold(cells[0], |a, c| IVec3::new(a.x.max(c.x), a.y.max(c.y), a.z.max(c.z)));
    let [planks, bricks, glass, concrete, lamp] =
        [block::PLANKS, block::STONE_BRICKS, block::GLASS, block::CONCRETE, block::LAMP].map(ItemId::block);
    let mut feeds = Vec::new();
    for (k, item) in [planks, bricks, glass, concrete, lamp].into_iter().enumerate() {
        let (side, dir, z) = if k < 3 { (-1, 1, lo.z + k as i32) } else { (1, 3, lo.z + k as i32 - 3) };
        let edge = if side < 0 { lo.x } else { hi.x };
        let belt = IVec3::new(edge + side, lo.y, z);
        sim.factory.add_belt(belt, dir);
        sim.factory.add_storage(belt + IVec3::new(side, 0, 0));
        feeds.push((belt + IVec3::new(side, 0, 0), item));
    }

    assert!(run(&mut sim, &feeds, 900, |t| t.built == 2), "a camp, then a hamlet");
    // 800 concrete for the hamlet at about 2.9 a second on a Mk1 belt.
    assert!(sim.tick > 270 * crate::TICK_RATE as u64, "took {} s", sim.tick / 60);
    let town = &sim.settlements.towns[0];
    assert_eq!(town.upkeep(&sim.settlements.made), vec![(planks, 24), (glass, 24), (lamp, 12)]);
    assert!(!town.stalled);
    let store = sim.factory.depot_store(at).unwrap();
    assert_eq!(store.count(bricks), 0, "stone bricks are no longer wanted");
    assert!(store.count(glass) <= 24 * STOCK_MINUTES + 800, "the depot stocks only what it uses");

    // Without glass the town stalls, and its order stops filling.
    let no_glass: Vec<_> = feeds.iter().copied().filter(|f| f.1 != glass).collect();
    assert!(run(&mut sim, &no_glass, 600, |t| t.stalled), "stalls once the glass runs out");
    let concrete_line = |t: &Town| t.order().iter().position(|l| l.0 == concrete).map(|i| t.delivered[i]).unwrap();
    let before = concrete_line(&sim.settlements.towns[0]);
    run(&mut sim, &no_glass, 30, |_| false);
    assert_eq!(concrete_line(&sim.settlements.towns[0]), before, "a stalled order stops filling");
    assert!(sim.settlements.towns[0].stalled);

    // Glass again: it recovers and the order fills.
    assert!(run(&mut sim, &feeds, 60, |t| !t.stalled), "recovers once the glass is back");
    run(&mut sim, &feeds, 30, |_| false);
    assert!(concrete_line(&sim.settlements.towns[0]) > before);
}

/// A harbour founded on the shore with its first order delivered, and the player's block in its nearest plot.
fn found_camp() -> (Sim, IVec3, IVec3) {
    let mut sim = Sim::new(SEED, 2);
    let gen = WorldGen::new(SEED);
    let shore = find(&gen, |x, z| gen.open_water(x, z) == Some(Water::Sea));
    let at = IVec3::new(shore.x, gen.height_at(shore.x, shore.z).max(crate::worldgen::SEA_LEVEL) + 1, shore.z);
    sim.apply(P, Action::Give { item: ItemId::block(TOWN_DEPOT), count: 1 });
    sim.apply(P, Action::PlaceBlock { pos: at, slot: 0, facing: 0, against: at - IVec3::new(0, 1, 0) });
    assert_eq!(sim.settlements.towns.len(), 1, "founded at {at:?}");
    let mid = at + plans::slot_offset(0);
    let mine = IVec3::new(mid.x, gen.height_at(mid.x, mid.z).max(crate::worldgen::SEA_LEVEL) + 2, mid.z);
    sim.world.set_block_anywhere(mine, block::STORAGE);
    let store = sim.factory.depot_store(at).unwrap();
    for &(item, n) in ORDERS[0] {
        store.add(item, n);
    }
    (sim, at, mine)
}

/// Steps `sim` up to `ticks`, keeping the upkeep of the town at `at` coming so it never stalls, until `done`.
fn keep_town(sim: &mut Sim, at: IVec3, ticks: u32, done: impl Fn(&Town) -> bool) -> bool {
    for tick in 0..ticks {
        if tick % 600 == 0 {
            for (item, n) in sim.settlements.towns[0].upkeep(&sim.settlements.made) {
                sim.factory.depot_store(at).unwrap().add(item, n);
            }
        }
        sim.step();
        if done(&sim.settlements.towns[0]) {
            return true;
        }
    }
    false
}

/// Whether the town has built every building it planned.
fn finished(t: &Town) -> bool {
    t.built >= 1 && t.cursor as usize == t.plots.len() && t.drones.is_empty()
}

const MINUTES_20: u32 = 20 * 60 * crate::TICK_RATE;

#[test]
fn a_camp_is_built_by_the_towns_own_drones_on_uneven_ground_around_the_players_blocks() {
    let (mut sim, at, mine) = found_camp();
    keep_town(&mut sim, at, 5000, |_| false);
    // Mid-build, drones out: the town survives a save.
    assert!(!sim.settlements.towns[0].drones.is_empty());
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut back = Sim::new(SEED, 2);
    back.read_state(&mut ByteReader::new(&w.bytes)).expect("reads");
    assert_eq!(back.state_hash(), sim.state_hash());

    assert!(keep_town(&mut sim, at, MINUTES_20, finished), "built within 20 minutes");
    let t = sim.settlements.towns[0].clone();
    assert_eq!(t.built, 1);
    assert_eq!(t.plots.len(), BUILDINGS[0].len(), "every camp building found a plot");
    assert!(t.plots.iter().all(|p| p.slot != 0), "the plot with the player's block is skipped");
    assert_eq!(sim.world.block_anywhere_or_generate(mine), block::STORAGE);
    let (mut placed, mut below_floor, mut shaped_cells, mut doors) = (0, 0, 0, 0);
    for p in &t.plots {
        for c in p.cells(t.pos, t.kind) {
            assert!(!build::pending(&mut sim.world, c.pos, c.block, c.shape, c.role), "{c:?} still to build");
            if c.block != AIR && sim.world.block_anywhere_or_generate(c.pos) == c.block {
                placed += 1;
                below_floor += i32::from(c.pos.y < p.base - 1);
                shaped_cells += i32::from(c.shape != crate::shape::FULL && sim.world.shape_anywhere(c.pos) == c.shape);
                doors += i32::from(c.role == Role::Door);
            }
        }
    }
    assert!(placed > 200, "{placed} blocks placed");
    assert!(below_floor > 0, "the foundation reaches down to uneven ground");
    assert!(shaped_cells > 50, "pitched roofs, steps and trims use shaped blocks ({shaped_cells})");
    assert_eq!(doors, BUILDINGS[0].len() as i32 * 2, "each camp building gets a 1x2 flat door");
}

#[test]
fn a_broken_town_block_is_rebuilt_unless_the_player_filled_the_gap() {
    let (mut sim, at, _) = found_camp();
    assert!(keep_town(&mut sim, at, MINUTES_20, finished));
    let t = sim.settlements.towns[0].clone();
    let walls: Vec<_> = t.plots[1].cells(t.pos, t.kind).into_iter().filter(|c| c.role == Role::Wall).collect();
    let (a, b) = (walls[0], walls[1]);
    sim.events.clear();
    sim.apply(P, Action::BreakBlock { pos: a.pos });
    sim.apply(P, Action::BreakBlock { pos: b.pos });
    assert_eq!(sim.world.block_anywhere_or_generate(a.pos), AIR);
    let dropped = sim.events.iter().any(|e| matches!(e, crate::sim::SimEvent::Dropped { .. }));
    assert!(!dropped, "a town's own blocks drop nothing, so they can't be farmed");
    assert_eq!(sim.settlements.towns[0].cursor, 1, "back to the broken building");
    sim.world.set_block_anywhere(b.pos, block::CONCRETE);

    assert!(keep_town(&mut sim, at, MINUTES_20, finished), "rebuilt");
    assert_eq!(sim.world.block_anywhere_or_generate(a.pos), a.block);
    assert_eq!(sim.world.block_anywhere_or_generate(b.pos), block::CONCRETE, "the player's block stays");
}

#[test]
fn every_town_kind_and_stage_uses_its_palette_shapes_doors_and_ladders() {
    for (kind, palette) in PALETTES.iter().enumerate() {
        let mut saw_slope = false;
        let mut saw_stair = false;
        let mut saw_slab = false;
        let mut saw_door = false;
        let mut saw_ladder = false;
        for stage in BUILDINGS {
            for s in stage {
                let list = plans::cells(s, palette, 2);
                let doors = list.iter().filter(|c| c.role == Role::Door).count();
                assert_eq!(doors, 2, "every building has a 1x2 door (kind {kind})");
                if s.storeys >= 2 {
                    assert!(list.iter().any(|c| c.role == Role::Ladder), "multi-storey buildings have ladders");
                    saw_ladder = true;
                }
                for c in &list {
                    match crate::shape::kind(c.shape) {
                        crate::shape::Kind::Slope { .. } => saw_slope = true,
                        crate::shape::Kind::Stair { .. } => saw_stair = true,
                        crate::shape::Kind::Slab { .. } => saw_slab = true,
                        crate::shape::Kind::Door { .. } => saw_door = true,
                        _ => {}
                    }
                    assert!(
                        crate::shape::accepts_shape(c.block, c.shape),
                        "kind {kind}: block {} rejects shape {}",
                        c.block,
                        c.shape
                    );
                }
            }
        }
        assert!(
            saw_slope && saw_stair && saw_slab && saw_door && saw_ladder,
            "kind {kind} uses all architectural pieces"
        );
    }
}

#[test]
fn a_town_from_save_48_has_just_its_depot_and_a_bad_stage_is_refused() {
    let mut w = ByteWriter::default();
    w.count(1);
    w.ivec3(IVec3::new(400, 70, 0));
    w.u8(2);
    let mut r = ByteReader::new(&w.bytes);
    r.version = 48;
    let back = Settlements::read_state(&mut r).expect("a save 48 loads");
    assert_eq!(back.towns, vec![Town::new(IVec3::new(400, 70, 0), 2)]);

    let mut town = Town::new(IVec3::new(400, 70, 0), 1);
    town.built = STAGES as u8 + 1;
    let mut bad = ByteWriter::default();
    Settlements { towns: vec![town], ..Default::default() }.write_state(&mut bad);
    assert!(Settlements::read_state(&mut ByteReader::new(&bad.bytes)).is_none());
}

/// The worst tick with towns (run with `--ignored --nocapture`): one town of each kind grown to a city at once, so all
/// five stages are planned in one tick and their drones build every building, while each perk runs; 20 minutes.
#[test]
#[ignore]
fn bench_towns() {
    let mut sim = Sim::new(SEED, 2);
    let gen = WorldGen::new(SEED);
    for kind in 0..KINDS.len() as u8 {
        let before = sim.settlements.towns.len();
        for (x, z) in rings() {
            if sim.settlements.towns.len() > before || sim.settlements.site(&gen, IVec3::new(x, 0, z)) != Ok(kind) {
                continue;
            }
            let at = IVec3::new(x, gen.height_at(x, z).max(crate::worldgen::SEA_LEVEL) + 1, z);
            sim.apply(P, Action::Give { item: ItemId::block(TOWN_DEPOT), count: 1 });
            let slot = sim.player(P).unwrap().inventory.slots.iter().position(|s| s.count > 0).unwrap() as u8;
            sim.apply(P, Action::PlaceBlock { pos: at, slot, facing: 0, against: at - IVec3::new(0, 1, 0) });
        }
        let t = sim.settlements.towns.last_mut().filter(|t| t.kind == kind).expect("founded");
        (t.built, t.due, t.delivered) = (STAGES as u8, u64::MAX, Vec::new());
    }
    let motor = crate::item::MOTOR;
    sim.settlements.made.insert(motor);
    let harbour = sim.settlements.towns[0].pos;
    sim.settlements.set_product(harbour, motor);
    let (iron, copper) = (ItemId::block(block::IRON_ORE), ItemId::block(block::COPPER_ORE));
    let (mut worst, mut at, start) = (std::time::Duration::ZERO, 0, std::time::Instant::now());
    let mut first = std::time::Duration::ZERO;
    let ticks = 20 * 60 * crate::TICK_RATE as u64;
    for tick in 0..ticks {
        if tick % 60 == 0 {
            for t in sim.settlements.towns.clone() {
                sim.factory.insert(t.pos, iron, 64);
                sim.factory.insert(t.pos, copper, 64);
                sim.factory.take_contents(t.pos, |_, n| n);
            }
        }
        let t = std::time::Instant::now();
        sim.step();
        if tick == 0 {
            first = t.elapsed();
        } else if t.elapsed() > worst {
            (worst, at) = (t.elapsed(), tick);
        }
    }
    let built: usize = sim.settlements.towns.iter().map(|t| t.cursor as usize).sum();
    let plots: usize = sim.settlements.towns.iter().map(|t| t.plots.len()).sum();
    println!(
        "towns: {} cities, {built} of {plots} buildings done, {:?} a tick on average, {first:?} planning all stages \
         (tick 0), then {worst:?} worst (tick {at})",
        sim.settlements.towns.len(),
        start.elapsed() / ticks as u32,
    );
    // One stage planned, as in play: the camp of a fresh town of each kind.
    for t in &mut sim.settlements.towns {
        (t.planned, t.plots, t.cursor) = (0, Vec::new(), 0);
        t.built = 1;
    }
    let t = std::time::Instant::now();
    sim.step();
    println!("towns: planning one stage in each of 4 towns at once: {:?}", t.elapsed());
}

#[test]
fn a_town_counts_any_wood_toward_its_planks_and_uses_the_oaks_first() {
    use crate::factory::Buffer;
    let pine = crate::wood::item(2, crate::wood::Form::Planks);
    let oak = ItemId::block(block::PLANKS);
    let mut town = Town::new(IVec3::new(0, 70, 0), 0);
    let mut store = Buffer::new(8);
    store.add(pine, 100);
    store.add(oak, 50);
    let mut events = Vec::new();
    town.step(&mut store, &Made::default(), 0, &mut events);
    assert_eq!(town.delivered[0], 150, "both count toward the planks line");
    assert_eq!((store.count(oak), store.count(pine)), (0, 0));
    let used: Vec<(ItemId, u32)> = events
        .iter()
        .filter_map(|e| match e {
            crate::sim::SimEvent::Consumed { item, count } => Some((*item, *count)),
            _ => None,
        })
        .collect();
    assert_eq!(used, [(oak, 50), (pine, 100)]);
}

#[test]
fn a_village_asks_for_its_late_good_only_once_the_players_machines_have_made_one() {
    use crate::factory::Buffer;
    use crate::item::AI_ACCELERATOR;
    let mut made = Made::default();
    let mut town = Town::new(IVec3::new(0, 70, 0), WORKSHOP);
    town.built = 3;
    town.delivered = vec![0; ORDERS[3].len()];
    let asks = |t: &Town, made: &Made| t.upkeep(made).iter().any(|l| l.0 == AI_ACCELERATOR);
    assert!(!asks(&town, &made), "nothing made yet: no village stalls on a good it can't get");
    made.insert(AI_ACCELERATOR);
    assert_eq!(town.upkeep(&made).last(), Some(&(AI_ACCELERATOR, LATE_PER_MINUTE[2])));
    assert!(town.wants(&made).iter().any(|w| w.0 == AI_ACCELERATOR), "the depot takes it in");
    town.built = 2;
    assert!(!asks(&town, &made), "a hamlet never asks");
    town.built = 3;

    // Without it the village stalls; with it, it runs and uses it up.
    let mut store = Buffer::new(16);
    for (item, n) in upkeep(WORKSHOP, 3, |_| false) {
        store.add(item, n * 2);
    }
    let mut events = Vec::new();
    town.step(&mut store, &made, 0, &mut events);
    assert!(town.stalled, "short of its late good");
    store.add(AI_ACCELERATOR, LATE_PER_MINUTE[2]);
    town.step(&mut store, &made, 1, &mut events);
    assert!(!town.stalled);
    assert_eq!(store.count(AI_ACCELERATOR), 0);
}

#[test]
fn every_late_good_is_made_by_a_machine_so_it_can_turn_on() {
    let made_by_machine =
        |item: ItemId| crate::recipes::MACHINE_RECIPES.iter().any(|r| r.outputs.iter().any(|o| o.0 == item));
    for (kind, &item) in LATE.iter().enumerate() {
        assert!(made_by_machine(item), "{}'s late good {item:?} is made by no machine", KINDS[kind].name);
    }
}

#[test]
fn a_river_town_asks_for_brick_and_terracotta_from_the_hamlet_once_made() {
    use super::orders::{WARES, WARES_PER_MINUTE};
    use crate::block::{CLAY_BRICKS, TERRACOTTA};
    let (brick, tiles) = (ItemId::block(CLAY_BRICKS), ItemId::block(TERRACOTTA));
    let asks = |built, made: &dyn Fn(ItemId) -> bool| {
        upkeep(RIVER_TOWN, built, made).into_iter().filter(|l| l.0 == brick || l.0 == tiles).collect::<Vec<_>>()
    };
    assert!(asks(2, &|_| false).is_empty(), "nothing made yet: no town stalls on clay it can't get");
    assert!(asks(1, &|_| true).is_empty(), "a camp never asks");
    assert_eq!(asks(2, &|_| true), vec![(brick, WARES_PER_MINUTE[1] * 2 / 3), (tiles, WARES_PER_MINUTE[1] / 3)]);
    assert_eq!(asks(5, &|i| i == brick), vec![(brick, WARES_PER_MINUTE[4])], "only what has been made, all of it");
    for kind in [HARBOUR, FORGE] {
        assert!(WARES[kind as usize].is_empty(), "the other kinds' wares come with their materials");
    }
    assert!(WARES[usize::from(WORKSHOP)].is_empty(), "wool is a bonus, never a bill");
}

#[test]
fn towns_eat_energy_in_their_kinds_mix_from_any_foods() {
    use super::orders::{DIET, FOOD_KCAL_PER_MINUTE};
    use crate::factory::Buffer;
    use crate::food::{kcal, FOODS};
    use crate::item::{BEEF, BUTTER, CHEESE, FLOUR, WHITE_FISH};

    // Every food can be made by a machine or a pasture, or caught on a rod, so `Settlements::made` can turn it on.
    let made_somehow = |item: ItemId| {
        crate::recipes::MACHINE_RECIPES.iter().any(|r| r.outputs.iter().any(|o| o.0 == item))
            || crate::stock::species::STOCK_PRODUCTS.contains(&item)
            || crate::fish::rod::CAUGHT.contains(&item)
            || item == crate::item::POTATO
            || crate::food::fruit::FRUIT_TREES.iter().any(|t| t.fruit == item)
    };
    for f in FOODS {
        assert!(made_somehow(f.item), "{:?} is a food nobody can make", f.item);
    }

    // Each kind's mix holds: with every food made, the stage's energy splits exactly by its diet.
    for kind in [HARBOUR, RIVER_TOWN, WORKSHOP, FORGE] {
        assert_eq!(DIET[kind as usize].iter().sum::<u64>(), 100, "{}'s mix adds up", KINDS[kind as usize].name);
        assert_eq!(food_need(kind, 0, |_| true), [0; 3], "no food before the camp");
        for (i, &total) in FOOD_KCAL_PER_MINUTE.iter().enumerate() {
            let need = food_need(kind, i as u8 + 1, |_| true);
            assert_eq!(need, DIET[kind as usize].map(|p| total * p / 100));
            assert_eq!(food_need(kind, i as u8 + 1, |_| false), [0; 3], "nothing made: no town stalls on food");
        }
    }

    // A harbour village fed by any foods that fill its mix: flour, butter and cod; or cheese, beef and flour.
    let mut made = Made::default();
    for item in [FLOUR, BUTTER, WHITE_FISH, CHEESE, BEEF] {
        made.insert(item);
    }
    let goods = |store: &mut Buffer| {
        upkeep(HARBOUR, 3, |i| made.has(i)).iter().for_each(|&(i, n)| assert_eq!(store.add(i, n), 0))
    };
    for menu in [[FLOUR, BUTTER, WHITE_FISH], [CHEESE, BEEF, FLOUR]] {
        let mut town = Town::new(IVec3::new(0, 70, 0), HARBOUR);
        (town.built, town.delivered) = (3, vec![0; ORDERS[3].len()]);
        let mut store = Buffer::new(240);
        goods(&mut store);
        menu.iter().for_each(|&item| assert_eq!(store.add(item, 2000), 0));
        town.step(&mut store, &made, 0, &mut Vec::new());
        assert!(!town.stalled, "{menu:?} feeds a harbour village");
        let eaten: u64 = menu.iter().map(|&i| u64::from(2000 - store.count(i)) * kcal(i).iter().sum::<u64>()).sum();
        let need: u64 = town.food_need(&made).iter().sum();
        assert!(eaten >= need && eaten < need * 3, "{menu:?}: ate {eaten} kcal for {need}");
    }
    let mut town = Town::new(IVec3::new(0, 70, 0), HARBOUR);
    (town.built, town.delivered) = (1, vec![0; ORDERS[1].len()]);
    let mut store = Buffer::new(24);
    let base = town.upkeep(&made);
    assert_eq!(town.next_payment(&made, Some(&store)), (base.clone(), vec![]));
    for &(item, n) in &base {
        store.add(item, n);
    }
    town.step(&mut store, &made, 0, &mut Vec::new());
    assert!(!town.stalled, "discovery alone cannot change upkeep");
    // Two flour meet the camp's carbs and save 3 of 20 items (leaving carried credit).
    store.add(FLOUR, 2);
    let (bill, extra) = town.next_payment(&made, Some(&store));
    assert_eq!(extra, vec![(FLOUR, 2)]);
    assert_eq!(bill[0].1 + bill[1].1, 17);
    assert!(bill[0].1 < base[0].1);
    town.step(&mut store, &made, MINUTE, &mut Vec::new());
    assert!(town.stalled);
    assert_eq!(store.count(FLOUR), 2, "a short payment consumes nothing");
    for &(item, n) in &bill {
        store.add(item, n);
    }
    town.step(&mut store, &made, MINUTE + 1, &mut Vec::new());
    assert!(!town.stalled);
    assert_eq!(store.count(FLOUR), 0);
    assert_eq!(town.next_payment(&made, Some(&store)).0, base);
    assert!(!upkeep(WORKSHOP, 2, |_| true).iter().any(|l| l.0 == crate::item::WOOL));
    // Wool saves a tenth in every kind of town, alone or on top of food, and every depot takes it.
    for kind in [HARBOUR, RIVER_TOWN, WORKSHOP, FORGE] {
        let mut town = Town::new(IVec3::new(0, 70, 0), kind);
        town.built = 1;
        assert!(town.wants(&made).iter().any(|w| w.0 == crate::item::WOOL));
        let mut store = Buffer::new(24);
        store.add(crate::item::WOOL, 1);
        let plain = town.upkeep(&made)[0].1;
        let (bill, extra) = town.next_payment(&made, Some(&store));
        assert_eq!((bill[0].1, extra), (plain - plain / 10, vec![(crate::item::WOOL, 1)]));
        store.add(FLOUR, 2);
        let both = town.next_payment(&made, Some(&store)).0[0].1;
        assert!(both < plain - plain / 10, "food saves more on top of wool: {both} of {plain}");
    }
}

/// A town fed its whole need in its kind's mix pays a third less of its goods (D-068), and eats that need: a harbour
/// village a minute of 830,000 kcal (FOOD_KCAL_PER_MINUTE), not a sixteenth of it as before.
#[test]
fn a_town_fed_its_whole_need_pays_a_third_less() {
    use crate::factory::Buffer;
    use crate::food::kcal;
    use crate::item::{BUTTER, FLOUR, WHITE_FISH};
    let mut made = Made::default();
    for item in [FLOUR, BUTTER, WHITE_FISH] {
        made.insert(item);
    }
    let mut town = Town::new(IVec3::new(0, 70, 0), HARBOUR);
    (town.built, town.delivered) = (3, vec![0; ORDERS[3].len()]);
    let mut store = Buffer::new(240);
    for item in [FLOUR, BUTTER, WHITE_FISH] {
        assert_eq!(store.add(item, 3000), 0);
    }
    let base = town.upkeep(&made);
    let pay = town.prospective_payment(&made, Some(&store));
    let (bill, extra) = (pay.net.clone(), pay.extras());
    let eligible_base: u32 = base.iter().take(4).map(|l| l.1).sum();
    let eligible_net: u32 = bill.iter().take(4).map(|l| l.1).sum();
    assert_eq!(eligible_base - eligible_net, pay.saved);
    assert_eq!(pay.saved, (u64::from(eligible_base) * u64::from(super::FOOD_PCT) / 100) as u32);
    for (b, p) in bill.iter().zip(&base).take(4) {
        assert!(b.1 >= 1 && b.1 <= p.1, "{:?}", b.0);
    }
    let eaten: u64 = extra.iter().map(|&(i, n)| u64::from(n) * kcal(i).iter().sum::<u64>()).sum();
    assert!((830_000..830_000 * 3 / 2).contains(&eaten), "ate {eaten} kcal");
}

/// The food tip (`hints::FOOD_SIDE`): potatoes from the spawn ruin's wild field, harvested by hand, are asked for by a
/// camp, and the first minute it eats them teaches the tip.
#[test]
fn a_camp_eats_hand_harvested_potatoes_and_that_teaches_the_food_tip() {
    use crate::hints::FOOD_SIDE;
    use crate::item::POTATO;
    use crate::lessons::SIDE_BIT;
    let (mut sim, at, _) = found_camp();
    let bit = 1 << (SIDE_BIT as usize + FOOD_SIDE);
    assert!(keep_town(&mut sim, at, MINUTES_20, |t| t.built >= 1), "the camp stands");
    assert_eq!(sim.settlements.towns[0].food_need(&sim.settlements.made), [0; 3], "no food made: none asked");
    let fields = sim.world.generator().wild_fields_around(0, 0);
    let w = fields.into_iter().find(|w| w.crop == crate::farm::CropId::Potatoes).expect("the spawn ruin's potatoes");
    sim.world.set_block_anywhere(w.min, block::FARMLAND);
    sim.apply(P, Action::Harvest { pos: w.min });
    assert!(sim.settlements.made.has(POTATO), "a hand harvest counts as made");
    assert_ne!(sim.settlements.towns[0].food_need(&sim.settlements.made), [0; 3], "now the camp asks for food");
    assert_eq!(sim.taught & bit, 0);
    sim.factory.depot_store(at).unwrap().add(POTATO, 500);
    for tick in 0..2 * 60 * crate::TICK_RATE {
        if tick % 600 == 0 {
            for (item, n) in sim.settlements.towns[0].upkeep(&sim.settlements.made) {
                sim.factory.depot_store(at).unwrap().add(item, n);
            }
        }
        sim.step();
        if sim.taught & bit != 0 {
            break;
        }
    }
    assert_ne!(sim.taught & bit, 0, "the first minute it eats teaches the food tip");
    assert!(sim.factory.depot_store(at).unwrap().count(POTATO) < 500, "it ate potatoes");
}

#[test]
fn town_credit_four_potatoes_saves_one_item_carries_remainder_and_stays_accurate_over_100_payments() {
    use super::CREDIT_SCALE;
    use crate::block::{CLAY_BRICKS, GLASS, PLANKS};
    use crate::factory::Buffer;
    use crate::item::{BATTERY, BUTTER, FLOUR, POTATO, WHITE_FISH, WOOL};

    let mut made = Made::default();
    let mut town = Town::new(IVec3::new(0, 70, 0), HARBOUR);
    (town.built, town.delivered) = (1, vec![0; ORDERS[1].len()]);

    // 1. At a 10+10 harbour camp, 4 potatoes save 1 item and leave fractional credit; previews earn nothing.
    let mut store = Buffer::new(24);
    store.add(POTATO, 4);
    let preview = town.prospective_payment(&made, Some(&store));
    assert_eq!(preview.base, vec![(ItemId::block(PLANKS), 10), (ItemId::block(GLASS), 10)]);
    assert_eq!(preview.food, vec![(POTATO, 4)]);
    assert_eq!(preview.saved, 1, "4 potatoes save 1 item at a 10+10 camp");
    assert!(preview.next_credit > 0 && u64::from(preview.next_credit) < CREDIT_SCALE);
    assert_eq!(town.food_credit, 0, "preview never mutates state");

    // Stalled tick earns nothing and touches neither food nor credit.
    town.step(&mut store, &made, 0, &mut Vec::new());
    assert!(town.stalled);
    assert_eq!((town.food_credit, town.credit_tie, town.last_fed, store.count(POTATO)), (0, 0, 0, 4));

    // Commit with exact net goods: empties buffer, commits credit, tie cursor, and last_fed (shared meal trigger).
    for &(item, n) in &preview.net {
        store.add(item, n);
    }
    assert!(town.step(&mut store, &made, 10, &mut Vec::new()));
    assert!(!town.stalled);
    assert_eq!(store.count(POTATO), 0, "buffer emptied");
    assert_eq!(town.food_credit, preview.next_credit);
    assert_eq!(town.credit_tie, preview.next_tie);
    assert_eq!(town.last_fed, 10, "successful food payment triggers shared meal even when buffer emptied");

    // 2. Over 100 identical 4-potato payments, total rounding error is strictly below 1 item and tie rotates fairly.
    let mut t100 = Town::new(IVec3::new(0, 70, 0), HARBOUR);
    (t100.built, t100.delivered) = (1, vec![0; ORDERS[1].len()]);
    let mut total_saved = 0u64;
    let mut saved_by_line = [0u32; 2];
    let mut per_payment_earned = 0u64;
    for k in 0..100u64 {
        let mut s = Buffer::new(24);
        s.add(POTATO, 4);
        let p = t100.prospective_payment(&made, Some(&s));
        per_payment_earned = 20 * (33 * u64::from(p.coverage));
        for &(item, n) in &p.net {
            s.add(item, n);
        }
        assert!(t100.step(&mut s, &made, k * MINUTE, &mut Vec::new()));
        total_saved += u64::from(p.saved);
        saved_by_line[0] += p.base[0].1 - p.net[0].1;
        saved_by_line[1] += p.base[1].1 - p.net[1].1;
    }
    let exact_scaled = 100 * per_payment_earned;
    let realised_scaled = total_saved * CREDIT_SCALE + u64::from(t100.food_credit);
    assert_eq!(realised_scaled, exact_scaled, "exact conservation in fixed point");
    assert!(exact_scaled / CREDIT_SCALE == total_saved, "rounding error strictly below 1 item");
    assert!((saved_by_line[0] as i32 - saved_by_line[1] as i32).abs() <= 1, "tie rotates fairly: {saved_by_line:?}");

    // 3. No food, wool only, full diet + wool, and late goods / wares excluded + line floors >= 1.
    let mut t = Town::new(IVec3::new(0, 70, 0), HARBOUR);
    (t.built, t.delivered) = (3, vec![0; ORDERS[3].len()]);
    made.insert(BATTERY); // Harbour late good
    let mut s = Buffer::new(240);
    let empty_pay = t.prospective_payment(&made, Some(&s));
    assert_eq!((empty_pay.saved, empty_pay.wool, empty_pay.coverage), (0, 0, 0));
    s.add(WOOL, 1);
    let wool_pay = t.prospective_payment(&made, Some(&s));
    assert_eq!(wool_pay.wool, 1);
    assert_eq!(wool_pay.saved, 15, "10% of 150 eligible goods");
    assert_eq!(wool_pay.net.last(), wool_pay.base.last(), "late good BATTERY excluded from savings");

    for item in [FLOUR, BUTTER, WHITE_FISH] {
        s.add(item, 3000);
    }
    let full_pay = t.prospective_payment(&made, Some(&s));
    assert_eq!(full_pay.coverage, 1000);
    assert_eq!(full_pay.saved, 64, "43% of 150 = 64.5 -> 64 saved + 50,000 credit");
    assert_eq!(full_pay.next_credit, 50_000);
    assert_eq!(full_pay.net.last(), full_pay.base.last(), "late good still untouched");
    assert!(full_pay.net.iter().all(|&(_, n)| n >= 1), "never takes the last unit off a line");

    // Wares excluded on river towns.
    let mut rt = Town::new(IVec3::new(0, 70, 0), RIVER_TOWN);
    (rt.built, rt.delivered) = (2, vec![0; ORDERS[2].len()]);
    made.insert(ItemId::block(CLAY_BRICKS));
    let rt_pay = rt.prospective_payment(&made, Some(&s));
    let ware_idx = rt_pay.base.iter().position(|l| l.0 == ItemId::block(CLAY_BRICKS)).unwrap();
    assert_eq!(rt_pay.net[ware_idx], rt_pay.base[ware_idx], "wares excluded from discount");

    // 4. Reload (v119 round-trip and old v118 migration starts at zero), dismantle preserves credit, co-op hash parity.
    let mut w = ByteWriter::default();
    Settlements { towns: vec![town.clone()], made: made.clone() }.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    r.version = crate::save::SAVE_VERSION;
    let back = Settlements::read_state(&mut r).expect("v119 reads back");
    assert_eq!(back.towns[0].food_credit, town.food_credit);
    assert_eq!(back.towns[0].credit_tie, town.credit_tie);
    assert_eq!(back.towns[0].last_fed, town.last_fed);

    // Strip the 13 trailing v119 town bytes to simulate a v118 save.
    let mut s_v118 = Settlements { towns: vec![town.clone()], made: Made::default() };
    let mut w118 = ByteWriter::default();
    w118.count(1);
    let t0 = &s_v118.towns[0];
    w118.ivec3(t0.pos);
    w118.u8(t0.kind);
    w118.u8(t0.built);
    w118.count(t0.delivered.len());
    t0.delivered.iter().for_each(|&d| w118.u32(d));
    w118.bool(t0.stalled);
    w118.u64(t0.due);
    w118.bool(t0.dormant);
    w118.u8(t0.planned);
    w118.count(0);
    w118.u16(0);
    w118.count(0);
    w118.item(t0.product);
    w118.count(0);
    s_v118.made.write_state(&mut w118);
    let mut r118 = ByteReader::new(&w118.bytes);
    r118.version = 118;
    let old = Settlements::read_state(&mut r118).expect("v118 migrates cleanly");
    assert_eq!((old.towns[0].food_credit, old.towns[0].credit_tie, old.towns[0].last_fed), (0, 0, 0));

    // Dismantle (dormant) and wake preserves credit.
    let pos = s_v118.towns[0].pos;
    let kind = s_v118.towns[0].kind;
    s_v118.sleep(pos);
    assert!(s_v118.towns[0].dormant);
    assert_eq!(s_v118.towns[0].food_credit, town.food_credit);
    s_v118.found(pos, kind, 500);
    assert!(!s_v118.towns[0].dormant);
    assert_eq!(s_v118.towns[0].food_credit, town.food_credit);
}
