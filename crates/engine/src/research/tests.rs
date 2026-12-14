use super::*;
use crate::block::{BELT, SPLITTER};
use crate::bytes::{ByteReader, ByteWriter};
use crate::recipes::{MACHINE_RECIPES, RECIPES};

fn finish(r: &mut Research, tech: u8) {
    (0..TECHS[tech as usize].units).for_each(|_| r.add_unit(tech));
}

/// Returns whether following `needs` from `start` reaches a cycle.
fn has_cycle(techs: &[Tech], start: usize) -> bool {
    let mut state = vec![0u8; techs.len()]; // 0 unvisited, 1 on stack, 2 done
    fn dfs(techs: &[Tech], u: usize, state: &mut [u8]) -> bool {
        state[u] = 1;
        for &n in techs[u].needs {
            let v = n as usize;
            if v >= techs.len() {
                continue;
            }
            if state[v] == 1 || (state[v] == 0 && dfs(techs, v, state)) {
                return true;
            }
        }
        state[u] = 2;
        false
    }
    dfs(techs, start, &mut state)
}

/// Content lint for a tech table: prerequisites exist and form no cycles (so every tech is reachable), packs are in
/// `PACKS`, every unlock exists and is listed once, and there is work to do.
fn lint_techs(techs: &[Tech]) -> Vec<String> {
    let mut errors = Vec::new();
    for (i, t) in techs.iter().enumerate() {
        if !t.needs.iter().all(|&n| (n as usize) < techs.len()) {
            errors.push(format!("{} needs an unknown tech", t.name));
        } else if has_cycle(techs, i) {
            errors.push(format!("{} has a prerequisite cycle", t.name));
        }
        if !t.packs.iter().all(|&p| pack_slot(p).is_some()) {
            errors.push(format!("{} uses a pack labs don't hold", t.name));
        }
        for &u in t.unlocks {
            let exists = match u {
                Unlock::Recipe(item) => RECIPES.iter().any(|r| r.output == item),
                Unlock::MachineRecipe(r) => (r as usize) < MACHINE_RECIPES.len(),
                Unlock::Upgrade(block, tier) => tier > 0 && crate::factory::tiers::item_of(block, tier).is_some(),
                Unlock::Bonus(_) | Unlock::Feature(_) | Unlock::Perk(..) => true,
            };
            if !exists {
                errors.push(format!("{} unlocks {u:?}, which doesn't exist", t.name));
            }
            let earlier = techs[..i].iter().any(|o| o.unlocks.contains(&u));
            if earlier || t.unlocks.iter().filter(|&&x| x == u).count() > 1 {
                errors.push(format!("{} unlocks {u:?} again", t.name));
            }
        }
        if t.units == 0 || t.seconds <= 0.0 {
            errors.push(format!("{} has no work", t.name));
        }
    }
    if techs.len() >= u8::MAX as usize {
        errors.push("too many techs for a u8 index".to_string());
    }
    errors
}

#[test]
fn the_tech_table_passes_the_lint() {
    assert_eq!(lint_techs(TECHS), Vec::<String>::new());
}

#[test]
fn the_tech_lint_catches_a_planted_mistake_of_each_kind() {
    const fn tech(name: &'static str, needs: &'static [u8], unlocks: &'static [Unlock]) -> Tech {
        Tech {
            name,
            blurb: "",
            ring: Ring::Red,
            wedge: Wedge::Logistics,
            deed: None,
            needs,
            packs: &[RED_PACK],
            units: 1,
            seconds: 1.0,
            unlocks,
        }
    }
    const SPLITTERS: Unlock = Unlock::Recipe(ItemId::block(SPLITTER));
    const BAD: [Tech; 4] = [
        tech("Loop", &[0], &[]),
        tech("Twice", &[], &[SPLITTERS, SPLITTERS]),
        tech(
            "Ghost",
            &[],
            &[Unlock::Recipe(crate::item::IRON_INGOT), Unlock::MachineRecipe(999), Unlock::Upgrade(BELT, 7)],
        ),
        Tech { packs: &[crate::item::IRON_PLATE], units: 0, ..tech("Idle", &[], &[]) },
    ];
    let errors = lint_techs(&BAD);
    for e in [
        "Loop has a prerequisite cycle",
        "Twice unlocks Recipe(ItemId(17)) again",
        "Ghost unlocks Recipe(ItemId(256)), which doesn't exist",
        "Ghost unlocks MachineRecipe(999), which doesn't exist",
        "Ghost unlocks Upgrade(12, 7), which doesn't exist",
        "Idle uses a pack labs don't hold",
        "Idle has no work",
    ] {
        assert!(errors.iter().any(|x| x == e), "{e} not in {errors:#?}");
    }
}

#[test]
fn prerequisites_gate_what_can_be_chosen() {
    let mut r = Research::default();
    assert_eq!(
        (r.state(ids::BELT_ROUTING), r.state(ids::MECHANICS), r.state(ids::ASSEMBLY)),
        (TechState::Available, TechState::Locked, TechState::Locked)
    );
    // Deeds cannot be chosen for labs.
    r.set_current(Some(ids::BELT_ROUTING));
    assert_eq!(r.current, None, "a deed can't be chosen for labs");
    // Open the Green ring: Mechanics becomes available, Assembly still waits for Mechanics + Masonry.
    r.open_ring(Ring::Green);
    assert_eq!((r.state(ids::MECHANICS), r.state(ids::ASSEMBLY)), (TechState::Available, TechState::Locked));
    r.set_current(Some(ids::ASSEMBLY));
    assert_eq!(r.current, None, "a locked tech can't be chosen");
    r.set_current(Some(ids::MECHANICS));
    assert_eq!(r.current, Some(ids::MECHANICS));
    finish(&mut r, ids::MECHANICS);
    assert_eq!((r.state(ids::MECHANICS), r.current), (TechState::Done, None), "labs stop when it's done");
    finish(&mut r, ids::MASONRY);
    assert_eq!(r.state(ids::ASSEMBLY), TechState::Available);
    r.set_current(Some(ids::MECHANICS));
    assert_eq!(r.current, None, "a done tech can't be chosen again");
    r.add_unit(ids::MECHANICS);
    assert_eq!(r.progress(ids::MECHANICS), TECHS[ids::MECHANICS as usize].units, "progress never passes the units");
}

#[test]
fn techs_lock_the_recipes_they_unlock() {
    let mut r = Research::default();
    assert_eq!(r.locked_by(Unlock::Recipe(SPLITTER.into())), Some(ids::BELT_ROUTING));
    assert!(!r.has(Unlock::Recipe(GREEN_PACK)), "green pack waits for half of the red ring");
    assert_eq!(r.locked_by(Unlock::Recipe(BELT.into())), None, "not in the tree: available from the start");
    r.complete_deed(ids::BELT_ROUTING);
    assert_eq!(r.locked_by(Unlock::Recipe(SPLITTER.into())), None);
    finish(&mut r, ids::UNDERPASSES);
    finish(&mut r, ids::MASONRY);
    assert!(r.has(Unlock::Recipe(GREEN_PACK)), "half of the red ring (3 of 6) unlocks the green pack recipe");
}

/// The Site Grader is a blue-ring machine: not craftable at the start, open once Site Grading is researched.
#[test]
fn the_site_grader_waits_for_site_grading() {
    let grader = Unlock::Recipe(crate::item::SITE_GRADER_ITEM);
    let mut r = Research::default();
    assert_eq!(r.locked_by(grader), Some(ids::SITE_GRADING));
    let tech = &TECHS[usize::from(ids::SITE_GRADING)];
    assert_eq!((tech.ring, tech.needs), (Ring::Blue, &[ids::STEELMAKING, ids::ASSEMBLY][..]));
    finish(&mut r, ids::SITE_GRADING);
    assert!(r.has(grader));
}

/// The farming update waits for the towns that eat: a new world's crafting menu offers none of its machines, each food
/// source opens with one tech (its gatherer and its processor), and what hand farming needs is free.
#[test]
fn each_food_source_opens_with_one_tech_and_none_at_the_start() {
    use crate::item::*;
    let r = Research::default();
    let sources: [(u8, &[ItemId]); 5] = [
        (ids::FIELDS_AND_CROPS, &[FARM_DEPOT_ITEM, MILL_ITEM, SPRINKLER_ITEM, GRAIN_SILO_ITEM]),
        (ids::PASTURES, &[PASTURE_GATE_ITEM, DAIRY_ITEM, ABATTOIR_ITEM]),
        (ids::FISHING_GROUNDS, &[FISHING_PLATFORM_ITEM, FISH_HOUSE_ITEM]),
        (ids::GREENHOUSES, &[HEATER_ITEM, GROW_LIGHT_ITEM]),
        (ids::LOGIC, &[POWER_BREAKER_ITEM, LOGIC_BENCH_ITEM]),
    ];
    for (tech, items) in sources {
        for &item in items {
            assert_eq!(r.locked_by(Unlock::Recipe(item)), Some(tech), "{}", crate::item::name(item));
        }
    }
    for block in crate::block::FARMLAND + 1..=crate::block::FISH_HOUSE {
        let free = r.has(Unlock::Recipe(ItemId::block(block)));
        assert_eq!(free, block == crate::block::WOOD_FENCE, "{}", crate::item::name(ItemId::block(block)));
    }
    for item in [FISHING_ROD, WOOD_ASH] {
        assert!(r.has(Unlock::Recipe(item)), "{} is free from the start", crate::item::name(item));
    }
    // Fields & Crops needs Assembly + Fluid Handling (revealed by harvest or Settlements); Pastures waits for Settlements.
    let mut r = Research::default();
    r.open_ring(Ring::Violet);
    for t in [ids::MECHANICS, ids::MASONRY, ids::ASSEMBLY, ids::FLUID_HANDLING, ids::STEELMAKING] {
        finish(&mut r, t);
    }
    let states = |r: &Research| [ids::FIELDS_AND_CROPS, ids::PASTURES, ids::GREENHOUSES].map(|t| r.state(t));
    assert_eq!(states(&r), [TechState::Available, TechState::Locked, TechState::Locked]);
    assert!(r.hidden(ids::FIELDS_AND_CROPS), "hidden until first harvest or Settlements");
    finish(&mut r, ids::SETTLEMENTS);
    assert!(!r.hidden(ids::FIELDS_AND_CROPS), "Settlements reveals Fields & Crops for older saves too");
    assert_eq!(states(&r), [TechState::Available, TechState::Available, TechState::Locked]);
    finish(&mut r, ids::FIELDS_AND_CROPS);
    assert_eq!(r.state(ids::GREENHOUSES), TechState::Available);
}

/// Every tech that has been done by the time `tech` is: it and its prerequisites, all the way back.
fn closure(tech: usize) -> Vec<bool> {
    let mut done = vec![false; TECHS.len()];
    let mut todo = vec![tech];
    while let Some(t) = todo.pop() {
        if !std::mem::replace(&mut done[t], true) {
            todo.extend(TECHS[t].needs.iter().map(|&n| n as usize));
        }
    }
    done
}

/// What an unlock lets the player make: the items it gives and, per product, the ingredients.
fn unlock_recipes(u: Unlock) -> Vec<(ItemId, Vec<ItemId>)> {
    let hand = |item: ItemId| {
        RECIPES.iter().filter(|r| r.output == item).map(|r| (item, r.inputs.iter().map(|i| i.0).collect())).collect()
    };
    match u {
        Unlock::Recipe(item) => hand(item),
        Unlock::Upgrade(block, tier) => crate::factory::tiers::item_of(block, tier).map_or(vec![], hand),
        Unlock::MachineRecipe(i) => {
            let m = &MACHINE_RECIPES[usize::from(i)];
            m.outputs.iter().map(|o| (o.0, m.inputs.iter().map(|x| x.0).collect())).collect()
        }
        _ => vec![],
    }
}

/// Ingredients a tech may list before the tech that makes them, because what it unlocks is an upgrade or a recipe for
/// something not yet usable: (tech, ingredient). Mechanics lists every family's Mk2, whether or not the player has the
/// base machine yet; the Mk5 port is made from the Mk4 one (Swarm Logistics); washing bauxite needs crushed bauxite;
/// concrete takes sand, which lies about in the world and is only also a crusher product; the tints and bricks of
/// Architecture take whatever the player has found (slag, sulfur) whenever they get it; blue pigment takes a copper ingot,
/// smelted from ore from the start (Ore Crushing only adds a second way, from crushed ore).
const EARLY_INGREDIENTS: &[(&str, &str)] = &[
    ("Pigments", "Copper Ingot"),
    ("Glass", "Iron Ingot"),
    ("Glass", "Copper Ingot"),
    ("Glass", "Sand"),
    ("Chip Fab", "Sand"),
    ("Mechanics", "Belt Lift"),
    ("Mechanics", "Power Belt"),
    ("Mechanics", "Pump"),
    ("Mechanics", "Forester"),
    ("Mk5 Kits", "Drone Port Mk4"),
    ("Mk5 Kits", "Pumpjack"),
    ("Mk4 Kits", "Seismic Thumper"),
    ("Mk5 Kits", "Seismic Thumper Mk2"),
    ("Ore Washing", "Crushed Bauxite"),
    ("Assembly", "Sand"),
    ("Pigments", "Sand"),
];

/// Whether `item` has no tech that unlocks a way to make it: raw, found, or crafted by hand from the start.
fn made_from_the_start(item: ItemId) -> bool {
    let unlocked = TECHS.iter().any(|t| t.unlocks.iter().any(|&u| unlock_recipes(u).iter().any(|p| p.0 == item)));
    !unlocked
        || RECIPES.iter().any(|r| r.output == item && !TECHS.iter().any(|t| t.unlocks.contains(&Unlock::Recipe(item))))
}

#[test]
fn every_ingredient_comes_from_a_tech_before_the_tech_that_needs_it() {
    let mut errors = Vec::new();
    for (i, tech) in TECHS.iter().enumerate() {
        let before = closure(i);
        for &u in tech.unlocks {
            for (product, ingredients) in unlock_recipes(u) {
                for x in ingredients.into_iter().filter(|&x| !made_from_the_start(x)) {
                    let makers = |t: &Tech| t.unlocks.iter().any(|&v| unlock_recipes(v).iter().any(|p| p.0 == x));
                    let ready = TECHS.iter().enumerate().any(|(j, t)| before[j] && makers(t));
                    let name = crate::item::name(x);
                    if !ready && !EARLY_INGREDIENTS.contains(&(tech.name, name)) {
                        errors.push(format!(
                            "{}: {} needs {name}, which no earlier tech unlocks",
                            tech.name,
                            crate::item::name(product)
                        ));
                    }
                }
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn every_declared_need_is_real() {
    // Physical infrastructure dependencies that aren't item ingredients (e.g. piped water, compute grid, ghost mode).
    const INFRA: &[(&str, &str)] = &[
        ("Steam Power", "Fluid Handling"),
        ("Ore Washing", "Fluid Handling"),
        ("Oil Refining", "Fluid Handling"),
        ("Oil Refining", "Bauxite Processing"),
        ("Bauxite Processing", "Fluid Handling"),
        ("Bauxite Processing", "Glass"),
        ("Electrolysis", "Fluid Handling"),
        ("Nuclear Power", "Fluid Handling"),
        ("Datacenters", "Fluid Handling"),
        ("Datacenters", "Data Network"),
        ("AI Labs", "Datacenters"),
        ("Optimizer", "Datacenters"),
        ("Drone Swarms", "Datacenters"),
        ("Photonics", "Data Network"),
        ("Orbital Comms", "Data Network"),
        ("Orbital Science", "Data Network"),
        ("Drop Pods", "Orbital Comms"),
        ("Earthworks", "Construction Drones"),
        ("Auto-Routing", "Construction Drones"),
        ("AI Survey", "Advanced Scanning"),
        ("AI Survey", "Processors"),
        ("Diesel Power", "Oil Refining"),
        ("Flamethrower", "Oil Refining"),
        ("Natural Gas", "Acids, Lye and Lubricants"),
        // A harbour trades the first animals; a greenhouse warms a field.
        ("Pastures", "Settlements"),
        ("Greenhouses", "Fields & Crops"),
    ];
    let mut errors = Vec::new();
    for (i, tech) in TECHS.iter().enumerate() {
        for &need in tech.needs {
            let b = &TECHS[need as usize];
            if is_bonus(i as u8) && need == ids::AI_LABS {
                continue;
            }
            if INFRA.contains(&(tech.name, b.name)) {
                continue;
            }
            // 1. Does `tech` unlock a recipe/upgrade whose ingredient (or base block / kit) is unlocked by `b`?
            let uses_item = tech.unlocks.iter().any(|&u| {
                if let Unlock::Upgrade(block, tier) = u {
                    if b.unlocks.contains(&Unlock::Recipe(ItemId::block(block)))
                        || (tier > 1 && b.unlocks.contains(&Unlock::Upgrade(block, tier - 1)))
                    {
                        return true;
                    }
                    if let Some(kit) = crate::factory::upgrades::kit(tier) {
                        if b.unlocks.iter().any(|&v| unlock_recipes(v).iter().any(|p| p.0 == kit)) {
                            return true;
                        }
                    }
                }
                unlock_recipes(u).iter().any(|(_, ings)| {
                    ings.iter().any(|&x| {
                        !made_from_the_start(x) && b.unlocks.iter().any(|&v| unlock_recipes(v).iter().any(|p| p.0 == x))
                    })
                })
            });
            // 2. Does `tech` unlock a machine recipe whose category runs in a machine unlocked by `b`?
            let uses_machine = tech.unlocks.iter().any(|&u| match u {
                Unlock::MachineRecipe(r) => {
                    let cat = MACHINE_RECIPES[usize::from(r)].category;
                    b.unlocks.iter().any(|&v| match v {
                        Unlock::Recipe(item) => {
                            let blk = crate::item::def(item).map_or(crate::block::AIR, |d| d.places);
                            blk != crate::block::AIR && crate::factory::makes(blk, cat)
                        }
                        _ => false,
                    })
                }
                _ => false,
            });
            if !uses_item && !uses_machine {
                errors.push(format!("{} declares need {} without using its items or machines", tech.name, b.name));
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn research_reads_back_what_it_wrote() {
    let mut r = Research::default();
    r.complete_deed(ids::BELT_ROUTING);
    r.open_ring(Ring::Green);
    (0..7).for_each(|_| r.add_unit(ids::MECHANICS));
    r.set_current(Some(ids::MECHANICS));
    let mut w = ByteWriter::default();
    r.write_state(&mut w);
    let mut reader = ByteReader::new(&w.bytes);
    reader.version = crate::save::SAVE_VERSION;
    assert_eq!(Research::read_state(&mut reader), Some(r));
}

#[test]
fn forestry_is_a_green_tech() {
    let forestry = &TECHS[ids::FORESTRY as usize];
    assert_eq!(forestry.ring, Ring::Green);
    assert_eq!(forestry.packs, &[RED_PACK, GREEN_PACK]);
}

#[test]
fn the_drone_is_the_end_of_a_violet_ladder() {
    let (processors, robotics, drones) = (ids::PROCESSORS, ids::ROBOTICS, ids::CONSTRUCTION_DRONES);
    let mut r = Research::default();
    r.open_ring(Ring::Violet);
    let mut steps = 0;
    while r.state(drones) != TechState::Available {
        let next =
            (0..TECHS.len() as u8).find(|&t| r.state(t) == TechState::Available && t != drones && !is_deed(t)).unwrap();
        finish(&mut r, next);
        steps += 1;
    }
    assert!(steps >= 6, "only {steps} techs stand in front of the drone");
    for t in [processors, robotics, drones] {
        assert_eq!(r.state(t), if t == drones { TechState::Available } else { TechState::Done });
        assert!(TECHS[t as usize].packs.contains(&VIOLET_PACK), "{} needs violet packs", TECHS[t as usize].name);
    }
    assert!(TECHS[drones as usize].units >= 200, "the last rung is the dearest");
    assert_eq!(
        r.locked_by(Unlock::MachineRecipe(crate::recipes::DRONE_RECIPES[5])).is_some(),
        r.state(drones) != TechState::Done
    );
}

#[test]
fn scanning_progression_spans_red_blue_violet_and_gold_tiers() {
    let t_scan = &TECHS[ids::ORE_SCANNING as usize];
    let t_adv = &TECHS[ids::ADVANCED_SCANNING as usize];
    let t_seis = &TECHS[ids::SEISMIC_PROSPECTING as usize];
    assert_eq!((t_scan.ring, t_scan.packs), (Ring::Red, &[RED_PACK][..]));
    assert!(t_scan.unlocks.contains(&Unlock::Recipe(crate::item::SCANNER)));
    assert_eq!(t_adv.packs, &[RED_PACK, GREEN_PACK, BLUE_PACK]);
    assert!(t_adv.needs.contains(&ids::ORE_SCANNING));
    assert!(t_adv.unlocks.contains(&Unlock::Recipe(crate::item::SCANNER_MK2)));
    assert_eq!(t_seis.packs, &[RED_PACK, GREEN_PACK, BLUE_PACK, VIOLET_PACK]);
    assert!(TECHS[ids::MK4_KITS as usize].unlocks.contains(&Unlock::Upgrade(crate::block::THUMPER, 1)));
    assert!(TECHS[ids::MK5_KITS as usize].unlocks.contains(&Unlock::Upgrade(crate::block::THUMPER, 2)));
}

#[test]
fn ring_pack_unlocks_at_half_the_previous_ring_and_opens_on_first_pack() {
    let mut r = Research::default();
    assert!(!r.ring_open(Ring::Green));
    assert!(!r.ring_pack_unlocked(Ring::Green));
    // Red has 6 entries (2 deeds + 4 Red-pack lab techs): finishing any 3 unlocks the Green Pack recipe.
    r.complete_deed(ids::BELT_ROUTING);
    finish(&mut r, ids::UNDERPASSES);
    assert!(!r.ring_pack_unlocked(Ring::Green), "2 of 6 is below half");
    finish(&mut r, ids::MASONRY);
    assert!(r.ring_pack_unlocked(Ring::Green), "3 of 6 unlocks the Green Pack recipe");
    assert!(!r.ring_open(Ring::Green));
    // Crafting the first Green Pack opens the Green ring!
    r.note(&[crate::sim::SimEvent::Crafted { player: crate::sim::PlayerId(0), item: GREEN_PACK, count: 1 }], &[]);
    assert!(r.ring_open(Ring::Green));
    assert_eq!(r.state(ids::MECHANICS), TechState::Available);
}

#[test]
fn red_deeds_complete_by_laying_belts_and_climbing_steps() {
    use crate::math::IVec3;
    use crate::sim::{PlayerId, SimEvent};
    let mut r = Research::default();
    // Lay 40 belts -> completes Belt Routing.
    for i in 0..BELT_DEED_TARGET {
        r.note(&[SimEvent::BlockPlaced { player: PlayerId(0), pos: IVec3::new(i as i32, 0, 0), block: BELT }], &[]);
    }
    assert_eq!(r.state(ids::BELT_ROUTING), TechState::Done);
    assert_eq!(r.state(ids::BELT_LIFTS), TechState::Available);
    // Run a connected belt line up 3 vertical steps -> completes Belt Lifts.
    let chain = [IVec3::new(0, 0, 0), IVec3::new(1, 1, 0), IVec3::new(2, 2, 0), IVec3::new(3, 3, 0)];
    r.note(&[SimEvent::BlockPlaced { player: PlayerId(0), pos: chain[3], block: BELT }], &chain);
    assert_eq!(r.state(ids::BELT_LIFTS), TechState::Done);
}

#[test]
fn pre_86_research_migrates_old_progress_science_gates_merges_and_splits() {
    let mut w = ByteWriter::default();
    w.u8(85); // old current = Architecture
    w.count(migrate::OLD_TECH_COUNT);
    let mut old = vec![0u32; migrate::OLD_TECH_COUNT];
    old[2] = 30; // Green Science done -> opens Green ring
    old[10] = 50; // Blue Science done -> opens Blue ring
    old[85] = 40; // Architecture done -> Stone Styles, Glass, Metalwork, Paint
    old[74] = 40; // Handcrafting I done -> Work Gloves
    old[63] = 7; // Mining Productivity level 7 -> index 65 level 7
    for p in old {
        w.u32(p);
    }
    w.count(0); // empty queue
    let mut reader = ByteReader::new(&w.bytes);
    reader.version = 85;
    let r = Research::read_state(&mut reader).expect("migrates cleanly");
    assert!(r.ring_open(Ring::Blue));
    for t in [ids::STONE_STYLES, ids::GLASS, ids::METALWORK, ids::PAINT, ids::WORK_GLOVES] {
        assert_eq!(r.state(t), TechState::Done, "{}", TECHS[t as usize].name);
    }
    assert_eq!(r.level(Bonus::Mining), 7);
}

#[test]
fn fixed_ring_targets_ignore_fishing_discovery_and_completion() {
    assert_eq!(
        [Ring::Red, Ring::Green, Ring::Blue, Ring::Violet].map(ring_required),
        [3, 6, 10, 14],
        "stable ring targets"
    );
    let mut r = Research::default();
    r.open_ring(Ring::Blue);
    // Finish ingredient techs for Violet pack + 9 Blue techs total.
    for t in [ids::MECHANICS, ids::MASONRY, ids::ASSEMBLY, ids::STEELMAKING] {
        finish(&mut r, t);
    }
    let blue_nine = [
        ids::ELECTRONICS,
        ids::STEEL_TOOLS,
        ids::STEAM_POWER,
        ids::ORE_CRUSHING,
        ids::BULK_STORAGE,
        ids::SOLAR_POWER,
        ids::ADVANCED_SCANNING,
        ids::LOGIC,
        ids::FIELD_GEAR,
    ];
    for t in blue_nine {
        finish(&mut r, t);
    }
    assert!(r.hidden(ids::FISHING_GROUNDS));
    assert!(!r.ring_pack_unlocked(Ring::Violet), "9 of 10 Blue techs is still one short");

    // Discovering Fishing Grounds does not change the target.
    let mut codex = crate::codex::Codex::default();
    codex.record(crate::item::WHITE_FISH);
    r.note_finds(&codex);
    assert!(!r.hidden(ids::FISHING_GROUNDS));
    assert!(!r.ring_pack_unlocked(Ring::Violet), "discovering Fishing Grounds keeps target at 10");

    // Completing Fishing Grounds counts as one ordinary Blue tech (reaching 10).
    finish(&mut r, ids::FISHING_GROUNDS);
    assert!(r.ring_pack_unlocked(Ring::Violet), "10 Blue techs unlocks Violet packs");
}

#[test]
fn fields_and_crops_reveals_on_first_harvest_and_preserves_existing_progress() {
    let mut r = Research::default();
    r.open_ring(Ring::Blue);
    assert!(r.hidden(ids::FIELDS_AND_CROPS));
    let mut codex = crate::codex::Codex::default();
    codex.record(crate::item::POTATO);
    r.note_finds(&codex);
    assert!(!r.hidden(ids::FIELDS_AND_CROPS), "first harvest reveals Fields & Crops");

    // Existing progress or queued choice stays visible even before codex note.
    let mut saved = Research::default();
    saved.open_ring(Ring::Blue);
    saved.add_unit(ids::FIELDS_AND_CROPS);
    assert!(!saved.hidden(ids::FIELDS_AND_CROPS));
}

#[test]
fn earthworks_purple_closure_is_at_most_740_and_petroleum_free() {
    let done = closure(usize::from(ids::EARTHWORKS));
    assert!(!done[usize::from(ids::OIL_REFINING)], "Earthworks needs no Oil Refining");
    assert!(!done[usize::from(ids::PLASTICS)], "Earthworks needs no Plastics");
    assert!(!done[usize::from(ids::ACIDS_LYE_AND_LUBRICANTS)], "Earthworks needs no Acids/Lubricants");
    let purple_units: u32 =
        TECHS.iter().enumerate().filter(|&(i, t)| done[i] && t.ring == Ring::Violet).map(|(_, t)| t.units).sum();
    assert!(purple_units <= 740, "Purple Earthworks closure is {purple_units} units, target <= 740");
}

#[test]
fn a_construction_drone_is_buildable_with_zero_petroleum_techs() {
    use crate::block::{ASSEMBLER, CHEMICAL_PLANT, GENERATOR, PIPE, POLE, PUMP, WATER};
    use crate::math::IVec3;
    use crate::recipes::{BAUXITE_RECIPES, DRONE_RECIPES, LYE_ROW};
    use crate::sim::Sim;
    let mut sim = Sim::new(7, 2);
    sim.factory.research.open_ring(Ring::Violet);
    // Research only the closure of Construction Drones (no Oil Refining, Plastics, or Acids).
    let needed = closure(usize::from(ids::CONSTRUCTION_DRONES));
    for (i, &req) in needed.iter().enumerate() {
        if req {
            finish(&mut sim.factory.research, i as u8);
        }
    }
    assert_eq!(sim.factory.research.state(ids::OIL_REFINING), TechState::Available);
    assert_eq!(sim.factory.research.state(ids::PLASTICS), TechState::Locked);
    assert!(sim.factory.research.has(Unlock::Recipe(crate::item::EMPTY_BARREL)), "empty barrels unlocked via Bauxite");
    assert!(sim.factory.research.has(Unlock::Recipe(CHEMICAL_PLANT.into())), "chemical plant unlocked via Bauxite");
    assert!(sim.factory.research.has(Unlock::MachineRecipe(LYE_ROW)), "wood-ash lye unlocked via Bauxite");
    assert!(
        sim.factory.research.has(Unlock::MachineRecipe(BAUXITE_RECIPES[3])),
        "alkaline battery unlocked via Bauxite"
    );
    for &rec in &DRONE_RECIPES {
        assert!(sim.factory.research.has(Unlock::MachineRecipe(rec)), "drone recipe {rec} unlocked");
    }
    assert!(sim.factory.research.has(Unlock::Recipe(crate::block::DRONE_PORT.into())));

    // Build a real powered chemical plant + water pump + assembler and manufacture an actual Drone.
    let y = 120;
    let place = |sim: &mut Sim, b: crate::block::BlockId, pos: IVec3| {
        sim.world.set_block_anywhere(pos, b);
        sim.factory.place(&mut sim.world, b, pos, 0, pos, 0);
    };
    let take_all = |sim: &mut Sim, pos: IVec3| -> Vec<crate::inventory::Stack> {
        let mut got = Vec::new();
        sim.factory.take_contents(pos, |item, count| {
            got.push(crate::inventory::Stack { item, count });
            count
        });
        got
    };
    let pole = IVec3::new(0, y, 0);
    place(&mut sim, POLE, pole);
    let pole2 = IVec3::new(-4, y, 0);
    place(&mut sim, POLE, pole2);
    let pole3 = IVec3::new(0, y, -4);
    place(&mut sim, POLE, pole3);
    for k in 0..6 {
        let gen = IVec3::new(-3 - (k % 3), y, 2 - (k / 3) * 4);
        place(&mut sim, GENERATOR, gen);
        sim.factory.insert(gen, crate::block::COAL_ORE.into(), 64);
    }
    // Pond + pump + pipe into chemical plant's water inlet (left face: x - 1).
    let chem = IVec3::new(2, y, 0);
    place(&mut sim, CHEMICAL_PLANT, chem);
    for dx in -2..=0 {
        for dz in 2..=4 {
            sim.world.set_block_anywhere(IVec3::new(dx, y - 1, dz), WATER);
        }
    }
    let pump = IVec3::new(0, y, 3);
    place(&mut sim, PUMP, pump);
    for p in [IVec3::new(0, y, 2), IVec3::new(0, y, 1), IVec3::new(1, y, 1), IVec3::new(1, y, 0)] {
        place(&mut sim, PIPE, p);
    }
    let asm = IVec3::new(2, y, -5);
    place(&mut sim, ASSEMBLER, asm);
    sim.factory.hook_by_reach();

    sim.factory.set_recipe(chem, Some(LYE_ROW));
    sim.factory.insert(chem, crate::item::WOOD_ASH, 2);
    sim.factory.insert(chem, crate::item::EMPTY_BARREL, 1);
    for _ in 0..400 {
        sim.step();
    }
    let lye: u32 =
        take_all(&mut sim, chem).into_iter().filter(|s| s.item == crate::item::LYE_BARREL).map(|s| s.count).sum();
    assert_eq!(lye, 1, "chemical plant produces lye barrel from wood ash + water");

    let run_asm =
        |sim: &mut Sim, recipe: u16, inputs: &[(ItemId, u32)], ticks: usize| -> Vec<crate::inventory::Stack> {
            sim.factory.set_recipe(asm, Some(recipe));
            for &(item, n) in inputs {
                assert_eq!(sim.factory.insert(asm, item, n), n, "insert {}", crate::item::name(item));
            }
            for _ in 0..ticks {
                sim.step();
            }
            take_all(sim, asm)
        };
    let out = run_asm(
        &mut sim,
        BAUXITE_RECIPES[3],
        &[(crate::item::ALUMINIUM_PLATE, 2), (crate::item::COPPER_WIRE, 8), (crate::item::LYE_BARREL, 1)],
        600,
    );
    assert!(out.iter().any(|s| s.item == crate::item::BATTERY && s.count == 2), "alkaline batteries: {out:?}");
    let out = run_asm(
        &mut sim,
        DRONE_RECIPES[3],
        &[(crate::item::BATTERY, 1), (crate::item::CIRCUIT, 2), (crate::item::ALUMINIUM_PLATE, 2)],
        1200,
    );
    assert!(out.iter().any(|s| s.item == crate::item::DRONE_CELL && s.count == 1), "drone cell: {out:?}");
    let out = run_asm(
        &mut sim,
        DRONE_RECIPES[5],
        &[(crate::item::ACTUATOR, 2), (crate::item::DRONE_CELL, 1), (crate::item::GUIDANCE_MODULE, 1)],
        2400,
    );
    assert!(out.iter().any(|s| s.item == crate::item::DRONE && s.count == 1), "actual drone built: {out:?}");
}

#[test]
fn migrated_green_pack_assembler_flags_missing_iron_plate() {
    use crate::block::{ASSEMBLER, GENERATOR, POLE};
    use crate::math::IVec3;
    use crate::sim::Sim;
    let green_row = MACHINE_RECIPES.iter().position(|r| r.main().0 == GREEN_PACK).expect("green pack row") as u16;
    let mut sim = Sim::new(7, 2);
    sim.factory.research.complete_all();
    let y = 120;
    let (pole, gen, asm) = (IVec3::new(0, y, 0), IVec3::new(-2, y, 0), IVec3::new(2, y, 0));
    for (b, p) in [(POLE, pole), (GENERATOR, gen), (ASSEMBLER, asm)] {
        sim.world.set_block_anywhere(p, b);
        sim.factory.place(&mut sim.world, b, p, 0, p, 0);
    }
    sim.factory.insert(gen, crate::block::COAL_ORE.into(), 8);
    sim.factory.connect(pole, gen);
    sim.factory.connect(pole, asm);
    sim.factory.set_recipe(asm, Some(green_row));
    sim.factory.insert(asm, BELT.into(), 3);
    sim.factory.insert(asm, crate::item::SCREW, 4);
    sim.step();
    let (lacking, _) = sim.factory.stuck_on(asm);
    assert_eq!(lacking, vec![crate::item::IRON_PLATE]);
    let desc = sim.factory.describe(asm).unwrap();
    assert!(desc.contains("Iron Plate"), "expected missing Iron Plate on migrated Green line: {desc}");
}
