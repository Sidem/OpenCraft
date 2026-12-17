//! Determinism (DEV_PLAN section 3.4): cores fed the same actions keep equal state hashes, whatever
//! chunks happen to be loaded, and a core read back from its bytes carries on identically.

use super::*;
use crate::block::{
    AIR, BELT, COAL_ORE, CONSTRUCTOR, COPPER_ORE, FILTER, GENERATOR, IRON_ORE, LAB, MINER, POLE, RAMP_UP, SMELTER,
    SPENT_ROCK, STONE, STORAGE,
};
use crate::deposits::{owner_of, Deposit, DepositKey, Tier};
use crate::item::{IRON_INGOT, IRON_PLATE, IRON_ROD, RED_PACK};
use crate::math::IVec3;
use crate::recipes::{MACHINE_RECIPES, RECIPES};

pub(crate) use super::water::tests::{build_pond_above_a_pit, DAM};

pub(crate) const SEED: u32 = 1337;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
/// Where the scripted 6,300-tick run below ends. Re-recorded in step 6.5: processors save their facing,
/// and research lists the Assembly tech; in step 6.6 for the Steelmaking tech, in 6.7 for the blue techs and the labs' third pack slot,
/// in 6.7b for the machine tiers every list now saves, in 6.8 and 6.9 for the steam, crushing and silo techs,
/// in 7.1 for the Electronics tech, and for the power wires the factory saves (save version 24; tests wire
/// by range unless `Factory::by_hand`), in 9.2 for the Bauxite Processing tech, and in 9.4a for the Rails tech and
/// the rail list the factory saves (save version 30), and in 9.4a again for the node headings and the track list
/// (save version 31), and in 9.4b for the Trains tech and the train list (save version 32), and in 9.5a for the
/// Hover Pack tech and the hover, charge and pole each player's helpers save (save version 36), and in 9.5b for the
/// Cargo Drones tech and the cargo routes and drones saved after the construction drones (save version 37), in 10.1
/// for generator version 6, in 10.2 for the Oil Processing tech, in 10.3 for the Refining tech, and in 10.4
/// for the Plastics and Acids and Lubricants techs, in 10.5 for the Diesel Power and Electrolysis techs, in 10.6 for the Ore Washing tech, in 10.7 for the Research Center tech, for the game mode byte (save version 38), in 11.0 for the Recycling tech, and in 11.1 for the Wafers and Accelerators techs, and on 2026-10-09 for the research queue (save version 41) and for the bigger hauler packs (three techs, 99 pack rows;
/// save version 42), and for the Long-Distance Power tech 82 (2026-10-14), and in 13.1 for the Settlements tech and the
/// town list (save version 48), and on 2026-10-22 (U3, save version 55) for the empty count of cleared ground cover the
/// world now writes after its edited chunks: the old hash, 0x018f_cf55_a36a_19a3, is what these bytes give without those 4. On 2026-10-24 (save version 56) the belt items' and routers' tags (16 bytes each) came in: the
/// previous hash was 0xc43e_fd0a_5b2b_73e3. On 2026-10-25 (save version 60) each player's inventory began to write the
/// left-hand stack after the worn gear: the previous hash was 0x3ef4_9b04_e930_3ec1. On 2026-10-31 (save version 62) each belt
/// began to write its bend after its tier; without that byte the run still hashes to the previous 0xbdfb_8546_261a_a991.
/// On 2026-10-31 (save version 63) the core began to end with the note signs (an empty list here): the previous hash was
/// 0xcc54_60f0_52c9_69fd. On 2026-11-05 generator version 11 lowered the ground around spawn, where this script mines:
/// the previous hash was 0x0e1f_7e20_bd4b_d44d. On 2026-11-07 the quarry tip moved up to sixth, so this run's furthest main
/// tip is 10, not 9; with 9 the run still hashes to the previous 0xca51_6c7e_ec96_d2ee. On 2026-11-07 the Forestry tech
/// added a research entry to the state bytes; without it the run still hashes to the previous 0x36e7_1721_57fb_dcdb.
/// On 2026-11-12 every storage box saves its label (`factory/box_label.rs`); the previous hash was 0x2f92_e7fa_95f3_0250.
/// On 2026-11-13 each player's personal drone saves its home, jobs and trip (`helpers/drone/`, save 71; the script gives
/// no drone orders); the previous hash was 0x7952_43fa_9222_820c. On 2026-11-13 a filter saves its rules instead of one
/// item (`factory/filter_rules.rs`, save 72; the script now picks its plate straight on and sends the rest left); the
/// previous hash was 0x1950_c0db_8418_86c0.
/// On 2026-11-18 the Pigments tech (index 89) added one research entry to the state bytes and nothing else; the previous
/// hash was 0x7da4_9ec8_a301_3e01.
/// On 2026-11-19 manually switched-off machines (`factory/switch.rs`, save 80) added their count (4 zero bytes) at the
/// end of the core and nothing else; the previous hash was 0x22fd_80b0_5699_aac0.
/// On 2026-11-21 generator layers (`worldgen/layers.rs`, save 81) were folded into `state_hash` (16 bytes `[12; 4]` at
/// the end of the hash input) so co-op checksums cover `Action::UpgradeDeposits`; `write_state` itself is unchanged
/// and still hashes to the previous 0xd0b7_46a6_c02e_b6c0.
/// On 2026-11-21 CHEM-GAS added two research entries (Gas Wells 90, Gas Processing 91) and generator version 13
/// (`[13; 4]` in `Layers`); the previous hash was 0x4dd6_71a5_86c3_8440.
/// On 2026-11-21 FIRE added one research entry (Flamethrower 92) and active fires (`sim/fire/`, save 82, 12 zero
/// bytes when empty) at the end of the core; the previous hash was 0xee53_5ac3_e737_f7e2.
/// On 2026-11-21 F-SEIS added two research entries (Seismic Prospecting 93, Ore Scanning 94); the previous hash was
/// 0xbf81_021e_48c3_41cd.
/// On 2026-11-22 L-SLAB added per-chunk block shapes (`world/shapes.rs`, save 84: 4 zero bytes when empty at
/// the end of the core); the previous hash was 0x5a33_29a4_b3fb_51f6.
/// On 2026-11-22 L-COLOUR added per-chunk surface paint and paint charges (`world/colours.rs`, `colour/`, save 85:
/// 20 zero bytes when empty at the end of the core); the previous hash was 0x1897_870a_4573_aa56.
// Save 86 (TREE-CORE): 76-tech frontier map, open_rings bitmask and belts_laid counter (6_850_157_767_433_831_835).
// MAT-CLAY: the research table has 78 techs and new worlds record generator 14 (clay); nothing else moved.
// v0.16.0: Underpasses moved to the Red ring (Red packs only), so the lab leaves its 6 Green packs untouched
// (11_647_145_183_151_009_783).
// Save 89 (M14A): the core ends with the space elevator (none here) and the research table has the Space Elevator tech
// (17_479_648_060_806_993_320).
// Save 90 (sod): the core ends with the bare turf faces (`world/sod.rs`, 10_372_337_773_946_103_848).
// Save 91 (WATER-LOG): the core ends with waterlogged cells (`world/waterlog.rs`, 4_611_326_991_443_829_416).
// Save 92 (ATMOS): the core ends with the atmosphere (`weather/air.rs`), and growth follows its rain
// (9_328_715_617_160_390_380); the research table has the Meteorology tech 79.
// Save 94 (finite water + springs): new worlds record generator 15 (`[15; 4]` in `Layers`) with tributary-scaled
// headwater brooks and natural springs (previous v14 hash: 13_864_879_926_007_902_903).
// The research table has the Site Grading tech 80 (previous: 12_678_842_370_411_301_778).
// Save 98: each storage box writes its lock count (`factory/box_locks.rs`; previous: 9_972_406_781_514_805_803).
// Save 100: the core ends with placed lifters (`lifters/`, 8 zero bytes when empty; previous: 5_178_293_873_967_749_287).
// Save 102: the core ends with speedrunning milestone timestamps (`milestones/`; previous: 10_986_123_921_580_445_575).
// Save 106: backpack pages grew to 5x9 (54 base, 279 max slots; previous: 14_294_493_087_470_520_230).
// Save 107 (FARM-FIELD): the core ends with agricultural fields (`farm/`, 8 zero bytes when empty; previous: 3_271_612_048_584_698_022).
// Worldgen 16 (FARM-WILD): new worlds record `[16; 4]` in `Layers` for v16 wild volunteer ruin plots (previous: 16_097_885_451_331_030_374).
// Save 111 (FARM-STOCK): the core ends with livestock pens (`stock/`, 8 zero bytes when empty) and `ITEM_COUNT` crossed 512 (previous: 16_204_506_251_521_513_478).
// Save 113 (FISH-GROUND): the core ends with the fished grounds (`fish/`, 4 zero bytes when none; previous: 1_149_683_785_252_226_131).
// FISH-HAND: the fish section adds the lines in the water (4 more zero bytes) and the research table has the Fishing
// Grounds tech 81 (previous: 14_421_916_758_059_605_891).
// The research table has the farming techs 82 to 84 (previous: 14_773_449_088_364_637_334).
// Save 115 (LOGIC-WIRE): the core ends with the signal wires and the solved puzzles, 24 bytes when there are none
// (previous: 6_738_546_570_426_149_935, which leaving them out still gives).
// Saves 116 and 117: each belt saves its pulse, and the core ends with whether a sensor was at work (previous:
// 14_264_959_243_276_015_167, which leaving both out still gives).
// Updated for saves 119–121 (town food credit, starter bed/forage/starter grants, PlayerCore::hunger, and FARM-PACE research unlocks).
// FOOD-RETUNE: a full stomach is 72,000 ticks, not 108,000 (previous: 16_028_729_023_735_455_569, which setting every
// player's satiety back to 108,000 still gives).
// Save 126: early-game quests bitmask (`Sim::quests`, 8 bytes; updated for playtest quest progression: opening Q0–Q1 + small-grid Q2–Q3).
// Save 127: power dispatch order and priorities, per-player pickup skip lists, appended (dropping both writes gives
// the previous 10_173_364_153_492_105_621).
const GOLDEN_HASH: u64 = 939_980_191_726_407_519;

/// Generates the chunks around `p` (no meshing), as streaming around a player would.
fn load_around(sim: &mut Sim, p: IVec3) {
    sim.world.update_streaming(p.as_vec3(), &[]);
    while sim.world.work_step() {}
}

/// The coal, iron or copper outcrop nearest the origin (a smelter takes their ore): its top ore block,
/// another of its ore blocks, and its key.
pub(crate) fn outcrop() -> (IVec3, IVec3, DepositKey) {
    let mut sim = Sim::new(SEED, 2);
    let near = sim.world.generator_mut().deposits_touching(IVec3::new(-256, 0, -256), IVec3::new(256, 255, 256));
    let smeltable = |d: &&Deposit| d.tier() == Tier::Outcrop && matches!(d.ore(), COAL_ORE | IRON_ORE | COPPER_ORE);
    let d = *near.iter().filter(smeltable).min_by_key(|d| d.center.x.abs() + d.center.z.abs()).expect("an outcrop");
    load_around(&mut sim, d.center);
    let (lo, hi) = d.bounds();
    let mut ore = Vec::new();
    for y in (lo.y..=hi.y).rev() {
        for z in lo.z..=hi.z {
            for x in lo.x..=hi.x {
                let p = IVec3::new(x, y, z);
                if owner_of(&mut sim.world, p).is_some_and(|o| o.key == d.key) {
                    ore.push(p);
                }
            }
        }
    }
    assert!(ore.len() >= 2, "{} ore blocks", ore.len());
    (ore[0], ore[ore.len() - 1], d.key)
}

/// The action log: A builds a miner on the outcrop's top block feeding two belts into a box, queues a
/// craft of belts (done 150 ticks in) and hand-mines another ore block; B joins, puts stone on the box and a smelter on the miner
/// (it buffers its share of the ore, as fuel or to smelt), then a constructor making plates from five
/// ingots it puts in by hand, a filter set to plates, an old ramp block the box feeds (flat now: no belt one up ahead), and a pole and a
/// generator (fuelled by hand) that power the miner, the constructor, the filter and a lab researching the
/// first tech.
pub(crate) fn script(top: IVec3, other: IVec3) -> Vec<(u64, PlayerId, Action)> {
    let cell = |dx| top + IVec3::new(dx, 1, 0);
    let above_box = cell(3) + IVec3::new(0, 1, 0);
    let above_miner = cell(0) + IVec3::new(0, 1, 0);
    let press = cell(2) + IVec3::new(0, 1, 0);
    let sieve = cell(1) + IVec3::new(0, 1, 0);
    let post = press + IVec3::new(0, 1, 0);
    let dynamo = above_box + IVec3::new(0, 1, 0);
    let lab = sieve + IVec3::new(0, 1, 0);
    let plates = MACHINE_RECIPES.iter().position(|r| r.main().0 == IRON_PLATE).unwrap() as u16;
    let belts = RECIPES.iter().position(|r| r.output == BELT.into()).unwrap() as u16;
    let give = |item, count| Action::Give { item, count };
    let place = |pos, slot, facing, against| Action::PlaceBlock { pos, slot, facing, against };
    // A's slots: 0 miner, 1 belts, 2 box.
    let mut log = vec![
        (0, A, give(MINER.into(), 1)),
        (0, A, give(BELT.into(), 2)),
        (0, A, give(STORAGE.into(), 1)),
        (0, A, give(IRON_ORE.into(), 1)),
        (0, A, give(STONE.into(), 2)),
        (0, A, give(IRON_PLATE, 1)),
        (0, A, give(IRON_ROD, 1)),
        (0, A, Action::Craft { recipe: belts, times: 1 }),
        (0, B, Action::Join { key: 0 }),
        (0, B, give(STONE.into(), 3)),
        (0, B, give(SMELTER.into(), 1)),
        (0, B, give(CONSTRUCTOR.into(), 1)),
        (0, B, give(IRON_INGOT, 5)),
        (0, B, give(FILTER.into(), 1)),
        (0, B, give(RAMP_UP.into(), 1)),
        (0, B, give(GENERATOR.into(), 1)),
        (0, B, give(POLE.into(), 1)),
        (0, B, give(COAL_ORE.into(), 8)),
        (0, B, give(LAB.into(), 1)),
        (0, B, give(RED_PACK, 6)),
        (0, B, give(crate::item::GREEN_PACK, 6)),
        (1, B, Action::BreakBlock { pos: above_box }),
        (1, B, Action::BreakBlock { pos: above_miner }),
        (1, B, Action::BreakBlock { pos: press }),
        (1, B, Action::BreakBlock { pos: sieve }),
        (1, B, Action::BreakBlock { pos: post }),
        (1, B, Action::BreakBlock { pos: dynamo }),
        (1, B, Action::BreakBlock { pos: lab }),
    ];
    // Clear the cells first (breaking air does nothing).
    log.extend((0..5).map(|dx| (1, A, Action::BreakBlock { pos: cell(dx) })));
    log.extend([
        (2, A, place(cell(0), 0, 0, top)),
        (2, A, place(cell(1), 1, 1, cell(1))),
        (2, A, place(cell(2), 1, 1, cell(2))),
        (2, A, place(cell(3), 2, 0, cell(3))),
        (3, B, place(above_box, 0, 0, cell(3))),
        (3, B, place(above_miner, 1, 0, cell(0))),
        (3, B, place(press, 2, 0, cell(2))),
        (4, B, Action::SetRecipe { pos: press, recipe: plates }),
        (5, B, Action::Insert { pos: press, item: IRON_INGOT }),
        (6, B, place(sieve, 4, 1, cell(1))),
        (7, B, Action::FilterRest { pos: sieve, out: 1 }),
        (7, B, Action::FilterPick { pos: sieve, item: IRON_PLATE, out: 0 }),
        (8, B, place(cell(4), 5, 1, cell(4))),
        (9, B, place(post, 7, 0, press)),
        (9, B, place(dynamo, 6, 0, above_box)),
        (10, B, Action::Insert { pos: dynamo, item: COAL_ORE.into() }),
        (11, B, place(lab, 9, 0, sieve)),
        (11, B, Action::SetResearch { tech: crate::research::ids::UNDERPASSES }),
        (12, B, Action::Insert { pos: lab, item: RED_PACK }),
        (12, B, Action::Insert { pos: lab, item: crate::item::GREEN_PACK }),
        (5, A, Action::BreakBlock { pos: other }),
    ]);
    log
}

/// A fresh core with the whole log queued.
fn scripted(log: &[(u64, PlayerId, Action)]) -> Sim {
    let mut sim = Sim::new(SEED, 2);
    sim.factory.research.open_ring(crate::research::Ring::Green);
    for &(tick, player, action) in log {
        sim.queue(tick, player, action);
    }
    sim
}

fn step(sim: &mut Sim) {
    sim.step();
    sim.events.clear();
}

#[test]
fn same_actions_give_the_same_state_every_tick() {
    let (top, other, key) = outcrop();
    let log = script(top, other);
    let (mut a, mut b) = (scripted(&log), scripted(&log));
    let start = a.state_hash();
    assert_eq!(start, b.state_hash());
    // 105 s: past the 100 units that turn the drilled block into spent rock.
    for t in 0..6300 {
        step(&mut a);
        step(&mut b);
        assert_eq!(a.state_hash(), b.state_hash(), "tick {t}");
    }
    assert_ne!(a.state_hash(), start);
    // Save version 104 ends the core with the ghosts' setups (leaving those bytes out gives 13_068_970_641_466_994_402 again).
    // Recorded with generator version 11 (versions 6 and 11 moved the outcrop this script mines) and save version 79
    // (the core ends with the LED colours' count, and the research table has the LED Lamps tech 88; nothing else in
    // the script's bytes changed); before that 78 (0x6ef4_3108_63ef_1756: the inventory writes seven worn slots, with
    // Head's, and the research table has the X-ray Goggles tech 87: hiding both from the bytes gives the value
    // recorded at 73 again); before that 73 (the core ends with the trees being felled, none here); before that 58 (the core ends with the main tips' progress byte and the lessons taught); before that 53 (the research table has the Architecture tech 85; before thatthe towns write what the machines have made after the towns); before that 47 (the core writes where the opening scene is after the game mode); before that 46 (the research table has the Drop Pods tech 83 and the factory writes the pods in flight after the satellites); before that 45 (the research table has the Orbital Comms and Orbital Power techs 79 and 80; before that the factory writes the satellites in orbit after the research); before that 44 (the inventory writes six worn slots, with the gloves'; the research table has the Rocketry tech 78 after the Fabricator Gloves tech 77); before that 43 (five worn slots, with the jetpack's; the Handcrafting techs 74–76); before that 40 (the factory writes its fibre nodes; the research table has the three endless bonus techs and the Optimizer); before that 39 (belts write each item's count), 37 and 4 and 32 (the inventory writes its pack rows and worn gear). Only a deliberate
    // change to the rules or the state bytes may update it.
    assert_eq!(a.state_hash(), GOLDEN_HASH, "the scripted run ended somewhere new");

    // The scenario really ran.
    assert_eq!(a.world.block_anywhere_or_generate(top), SPENT_ROCK);
    assert_eq!(a.world.block_anywhere_or_generate(other), AIR);
    let st = a.factory.deposits.get(&key).unwrap();
    assert_eq!(st.remaining_blocks, st.initial_blocks - 2, "one hand-mined, one drilled");
    let boxed = a.factory.storage_count_at(top + IVec3::new(3, 1, 0), key.ore.into());
    let smelter = a.factory.smelter_at(top + IVec3::new(0, 2, 0));
    assert!(smelter.input.total() + smelter.fuel.total() > 20 && boxed > 20, "{boxed} boxed");
    assert_eq!(a.player(B).unwrap().inventory.count(STONE.into()), 2, "B placed one");
    let press = a.factory.constructor_at(top + IVec3::new(2, 2, 0));
    assert_eq!((press.out.total(), press.input.total()), (2, 1), "two plates from four ingots, one left");
    assert_eq!(a.player(B).unwrap().inventory.count(IRON_INGOT), 0);
    let rules = a.factory.panel(top + IVec3::new(1, 2, 0)).and_then(|p| p.filter).unwrap();
    assert_eq!((rules.picks[0].clone(), rules.rest), (vec![IRON_PLATE], 1 << 1));
    let ramp = a.factory.belt_at(top + IVec3::new(4, 1, 0));
    assert!(ramp.item_at(1.0).1 == 0.0 && !ramp.items.is_empty(), "the box feeds the old ramp, which lies flat");
    let fuel = a.factory.panel(top + IVec3::new(3, 3, 0)).unwrap().slots[0].1.count;
    let research = &a.factory.research;
    // The miner (5 kW for about 105 s), the lab (10 kW for 60 s) and the constructor use about 1,200 kJ:
    // five coal of eight, since generators give only what is drawn.
    assert_eq!(fuel, 3);
    assert_eq!(
        (research.current, research.progress(crate::research::ids::UNDERPASSES)),
        (Some(crate::research::ids::UNDERPASSES), 6),
        "six packs: six 10 s units"
    );
}

#[test]
fn a_reloaded_core_carries_on_identically() {
    let (top, other, key) = outcrop();
    let mut a = scripted(&script(top, other));
    for _ in 0..3000 {
        step(&mut a);
    }
    let mut w = ByteWriter::default();
    a.write_state(&mut w);
    let mut b = Sim::new(SEED, 2);
    b.read_state(&mut ByteReader::new(&w.bytes)).expect("reads back");
    let mut again = ByteWriter::default();
    b.write_state(&mut again);
    assert!(again.bytes == w.bytes, "the same bytes after a round trip");

    // Past the first spent rock, which happens after the reload.
    for t in 3000..6300 {
        step(&mut a);
        step(&mut b);
        assert_eq!(a.state_hash(), b.state_hash(), "tick {t}");
    }
    assert_eq!(b.world.block_anywhere_or_generate(top), SPENT_ROCK);
    assert_eq!(
        b.factory.deposits.get(&key).unwrap().remaining_blocks,
        a.factory.deposits.get(&key).unwrap().remaining_blocks
    );
}

#[test]
fn loaded_chunks_do_not_change_the_state() {
    let (top, other, _) = outcrop();
    let log = script(top, other);
    let (mut bare, mut loaded) = (scripted(&log), scripted(&log));
    load_around(&mut loaded, top);
    assert_eq!(bare.state_hash(), loaded.state_hash(), "loading chunks is not an edit");
    // The loaded core edits loaded chunks, streams them out (they move to storage) and back in.
    for t in 0..900 {
        match t {
            300 => load_around(&mut loaded, top + IVec3::new(4000, 0, 0)),
            600 => load_around(&mut loaded, top),
            _ => {}
        }
        step(&mut bare);
        step(&mut loaded);
        assert_eq!(bare.state_hash(), loaded.state_hash(), "tick {t}");
    }
    assert_eq!(loaded.world.get_block(top + IVec3::new(0, 1, 0)), Some(MINER), "the edits came back");
}

#[test]
fn the_hash_covers_inventories_players_and_time() {
    let hash = |change: &dyn Fn(&mut Sim)| {
        let mut sim = Sim::new(SEED, 2);
        change(&mut sim);
        sim.state_hash()
    };
    let fresh = hash(&|_| {});
    assert_eq!(fresh, Sim::new(SEED, 2).state_hash());
    assert_ne!(hash(&|s| s.apply(A, Action::Give { item: STONE.into(), count: 1 })), fresh);
    assert_ne!(hash(&|s| s.apply(A, Action::SelectSlot { slot: 3 })), fresh);
    assert_ne!(hash(&|s| s.apply(B, Action::Join { key: 0 })), fresh);
    assert_ne!(hash(&|s| s.step()), fresh);
    assert_ne!(Sim::new(SEED + 1, 2).state_hash(), fresh, "the rng follows the seed");
    // A player who left leaves no trace.
    assert_eq!(
        hash(&|s| {
            s.apply(B, Action::Join { key: 0 });
            s.apply(B, Action::Leave { pos: Vec3::ZERO });
        }),
        fresh
    );
}
