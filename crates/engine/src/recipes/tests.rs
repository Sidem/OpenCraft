//! Content lint for the recipe tables: every item has a source and a use (or is an end product), every
//! category has a machine, outputs fit their machines, every tier has a recipe. Each lint takes the
//! tables as arguments, so a planted mistake shows it catches its kind.

use super::*;
use crate::block::{self, BLOCK_COUNT};
use crate::factory::tiers::{Family, FAMILIES};
use crate::factory::{Kind, ProcessSpec, SPECS};
use crate::item;
use crate::item::{COPPER_INGOT, COPPER_WIRE, IRON_INGOT, IRON_PLATE, IRON_ROD};
use crate::research::{pack_slot, Research, Unlock};
use crate::tools;
use Category::{
    Abattoir, Arc, Assembly, Blasting, Chemistry, Cooking, Cracking, Crushing, Dairy, Distilling, Electrolysis,
    Enrichment, Fabrication, Filleting, Firing, GasProcessing, Glassmaking, Launch, Milling, Pressing, Refit,
    Reforming, Smelting, Splitting, Washing,
};

/// Every category (the match below stops compiling until a new one is listed).
const CATEGORIES: [Category; 25] = [
    Smelting,
    Pressing,
    Assembly,
    Blasting,
    Crushing,
    Arc,
    Electrolysis,
    Distilling,
    Cracking,
    Chemistry,
    Splitting,
    Washing,
    Enrichment,
    Fabrication,
    Launch,
    Refit,
    GasProcessing,
    Reforming,
    Glassmaking,
    Firing,
    Milling,
    Dairy,
    Abattoir,
    Filleting,
    Cooking,
];
const _: fn(Category) = |c| match c {
    Smelting | Pressing | Assembly | Blasting | Crushing | Arc | Electrolysis | Distilling | Cracking | Chemistry
    | Splitting | Washing | Enrichment | Fabrication | Launch | Refit | GasProcessing | Reforming | Glassmaking
    | Firing | Milling | Dairy | Abattoir | Filleting | Cooking => {}
};

/// Blocks the world has (generated, or left by worked-out deposits): breaking them is how their drops
/// are first had.
const WORLD_BLOCKS: &[BlockId] = &[
    SPENT_ROCK,
    STONE,
    DIRT,
    GRASS,
    SAND,
    LOG,
    LEAVES,
    block::CACTUS,
    COAL_ORE,
    IRON_ORE,
    COPPER_ORE,
    GRANITE,
    SANDSTONE,
    BASALT,
    LIMESTONE,
    QUARTZ_ORE,
    BAUXITE_ORE,
    OIL_SAND,
    GAS_SHALE,
    URANIUM_ORE,
    CLAY,
    KAOLIN,
    RUSTY_SOIL,
    DARK_SOIL,
    GREEN_SOIL,
    PALE_SOIL,
    RUSTY_SAND,
    DARK_SAND,
    GREEN_SAND,
    PALE_SAND,
    block::ICE,
];
/// Items the world gives other than block drops (leaves drop saplings: `action.rs`; pumpjacks fill crude barrels;
/// recyclers pay coins; the ruins' rusted blocks leave scrap metal: `sim/scrap.rs`).
const GATHERED: &[ItemId] = &[
    item::SCRAP_METAL,
    ItemId::block(SAPLING),
    ItemId::block(block::BIRCH_SAPLING),
    ItemId::block(block::PINE_SAPLING),
    ItemId::block(block::PALM_SAPLING),
    ItemId::block(block::CHERRY_SAPLING),
    ItemId::block(block::BAOBAB_SAPLING),
    ItemId::block(block::ACACIA_SAPLING),
    ItemId::block(block::REDWOOD_SAPLING),
    ItemId::block(block::EUCALYPTUS_SAPLING),
    ItemId::block(block::BAMBOO_SHOOT),
    item::CRUDE_BARREL,
    item::RAW_GAS_BARREL,
    item::COIN,
    item::WHEAT,
    item::SOYBEANS,
    item::POTATO,
    item::STRAW,
    item::MILK,
    item::EGGS,
    item::WOOL,
    item::MANURE,
    item::CATTLE_CRATE,
    item::SHEEP_CRATE,
    item::PIG_CRATE,
    item::CHICKEN_CRATE,
    item::CATTLE_PAIR,
    item::SHEEP_PAIR,
    item::PIG_PAIR,
    item::CHICKEN_PAIR,
    item::WHITE_FISH,
    item::OILY_FISH,
    item::CHERRIES,
    item::COCONUT,
];
/// Known exceptions: none.
const NO_USE_YET: &[ItemId] = &[];

/// Every item a player can hold: what breakable blocks drop, and the non-block items.
fn items() -> Vec<ItemId> {
    let dropped =
        |b: BlockId| (0..BLOCK_COUNT as BlockId).any(|o| block::def(o).drop == b && block::def(o).break_time >= 0.0);
    let blocks = (1..BLOCK_COUNT as BlockId).filter(|&b| dropped(b)).map(ItemId::block);
    let extra = (256..).map(ItemId).take_while(|&i| item::def(i).is_some());
    blocks.chain(extra).collect()
}

fn lint_items(hand: &[Recipe], machine: &[MachineRecipe]) -> Vec<String> {
    let mut errors = Vec::new();
    for each in items() {
        // Every wood serves where the oak's does (wood.rs): a pine floor is made and used as the oak floor is.
        let it = crate::wood::standard(each);
        if crate::tool_belt::RETIRED.contains(&it) {
            continue;
        }
        let made = hand.iter().any(|r| r.output == it) || machine.iter().any(|r| r.outputs.iter().any(|o| o.0 == it));
        let gathered = GATHERED.contains(&it) || WORLD_BLOCKS.iter().any(|&w| ItemId::block(block::def(w).drop) == it);
        if !made && !gathered {
            errors.push(format!("{} has no source", item::name(each)));
        }
        let input = |ins: &[(ItemId, u32)]| ins.iter().any(|i| i.0 == it);
        let town_used = it == item::WOOL
            || crate::food::food(it).is_some()
            || (0..crate::settlements::KINDS.len() as u8).any(|k| {
                (1..=crate::settlements::STAGES as u8)
                    .any(|s| crate::settlements::upkeep(k, s, |_| true).iter().any(|l| l.0 == it))
            });
        let used = hand.iter().any(|r| input(r.inputs))
            || machine.iter().any(|r| input(r.inputs))
            || burn_time(it).is_some()
            || pack_slot(it).is_some()
            || town_used;
        let end = it.places().is_some()
            || it == item::CARGO_DRONE
            || it == item::LOCOMOTIVE
            || it == item::WAGON
            || it == item::RAIL_SIGNAL
            || it == item::PALLET_JACK
            || it == item::FORKLIFT
            || it == item::DIESEL_BARREL // burned by the diesel generator
            || it == item::FUEL_CELL // burned by the reactor
            || it == item::COIN // spent on cosmetics, a later step
            || it == item::DROP_POD // spent by the pod launcher (`factory/process/pods.rs`)
            || it == item::FISHING_ROD // casts for fish (`fish/rod.rs`)
            || tools::tool(it).is_some()
            || tools::device(it).is_some()
            || crate::equipment::gear(it).is_some()
            || crate::farm::crop_of_item(it).is_some()
            || crate::farm::is_fertiliser(it)
            || crate::stock::is_feed_item(it)
            || crate::stock::is_livestock_crate(it)
            || crate::stock::is_breeding_pair(it)
            || crate::food::is_edible(it);
        if !used && !end && !NO_USE_YET.contains(&it) {
            errors.push(format!("{} has no use", item::name(each)));
        }
    }
    errors
}

fn lint_categories(specs: &[ProcessSpec]) -> Vec<String> {
    let mut errors: Vec<String> = CATEGORIES
        .iter()
        .filter(|&&c| !specs.iter().any(|s| s.categories.contains(&c)))
        .map(|c| format!("{c:?} has no machine"))
        .collect();
    let processor = |b: BlockId| crate::factory::machine(b).is_some_and(|m| m.kind == Kind::Process);
    for s in specs.iter().filter(|s| !processor(s.block)) {
        errors.push(format!("{} takes recipes but is no processor", block::def(s.block).name));
    }
    errors
}

/// A recipe's inputs and outputs fit the buffers of every machine that makes it.
fn lint_outputs(machine: &[MachineRecipe], specs: &[ProcessSpec]) -> Vec<String> {
    let mut errors = Vec::new();
    for (i, r) in machine.iter().enumerate() {
        for s in specs.iter().filter(|s| s.categories.contains(&r.category)) {
            let [ins, _, outs] = s.buffers;
            let outs = if s.side > 0 { outs + s.side } else { outs };
            if r.outputs.is_empty() || r.outputs.len() > outs || r.inputs.len() > ins {
                let name = block::def(s.block).name;
                errors.push(format!("machine recipe {i} has {} outputs; {name} holds {outs}", r.outputs.len()));
            }
        }
    }
    errors
}

/// Every tier of a family can be made: Mk1 has a recipe, and each higher tier has a kit and the recipe
/// "the tier below plus the family's kits" (the same step an upgrade in place takes).
fn lint_tiers(families: &[Family], hand: &[Recipe]) -> Vec<String> {
    let mut errors = Vec::new();
    for f in families {
        for (t, &it) in f.items.iter().enumerate() {
            let want = match (t, crate::factory::upgrades::kit(f.colour(t as u8))) {
                // Underpasses are made from belts of their Mk (`underpass_pieces_cost_belts_of_their_mk`).
                _ if f.block == block::UNDERPASS_IN => None,
                (0, _) => None,
                (_, Some(kit)) => Some([(f.items[t - 1], 1), (kit, f.kits)]),
                (_, None) => {
                    errors.push(format!("tier {t} of block {} has no kit", f.block));
                    continue;
                }
            };
            let fits = |r: &Recipe| r.output == it && want.is_none_or(|w| r.inputs == w && r.count == 1);
            if !hand.iter().any(fits) {
                errors.push(format!("tier item {} has no recipe", it.0));
            }
        }
    }
    errors
}

#[test]
fn underpasses_are_made_in_pairs_costing_belts_of_their_mk_half_their_span_a_piece() {
    let family = |block| FAMILIES.iter().find(|f| f.block == block).unwrap();
    let (underpasses, belts) = (family(block::UNDERPASS_IN), family(block::BELT));
    assert_eq!(underpasses.items.len(), crate::factory::underpass::UNDERPASS_SPAN.len());
    for (t, (&piece, &belt)) in underpasses.items.iter().zip(belts.items).enumerate() {
        let recipe = RECIPES.iter().find(|r| r.output == piece).expect("every underpass is craftable");
        let pair_cost = crate::factory::underpass::UNDERPASS_SPAN[t] as u32;
        assert_eq!((recipe.count, recipe.inputs), (2, &[(belt, pair_cost)][..]), "Mk{}", t + 1);
    }
    // A pair reaching 4 blocks costs 4 belts (2 a piece); two blocks more per Mk.
    assert_eq!(crate::factory::underpass::UNDERPASS_SPAN[0], 4);
}

#[test]
fn todays_content_passes_the_lint() {
    let mut errors = lint_items(RECIPES, MACHINE_RECIPES);
    errors.extend(lint_categories(SPECS));
    errors.extend(lint_outputs(MACHINE_RECIPES, SPECS));
    errors.extend(lint_tiers(FAMILIES, RECIPES));
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn the_lint_catches_a_planted_mistake_of_each_kind() {
    let has = |errors: Vec<String>, what: &str| errors.iter().any(|e| e == what);
    // An item nothing makes, and one nothing uses.
    let no_sticks: Vec<Recipe> = RECIPES.iter().filter(|r| r.output != item::STICK).map(copy).collect();
    // (The constructor saws sticks too, so that row goes as well.)
    let no_saw: Vec<MachineRecipe> = MACHINE_RECIPES.iter().copied().filter(|r| r.main().0 != item::STICK).collect();
    assert!(has(lint_items(&no_sticks, &no_saw), "Stick has no source"));
    let no_guidance_used: Vec<Recipe> =
        RECIPES.iter().filter(|r| !r.inputs.iter().any(|i| i.0 == item::GUIDANCE_MODULE)).map(copy).collect();
    let no_guidance_rows: Vec<MachineRecipe> =
        MACHINE_RECIPES.iter().copied().filter(|r| !r.inputs.iter().any(|i| i.0 == item::GUIDANCE_MODULE)).collect();
    assert!(has(lint_items(&no_guidance_used, &no_guidance_rows), "Guidance Module has no use"));
    // A category no machine takes, and a spec for a block that isn't a processor.
    assert!(has(lint_categories(&SPECS[..1]), "Pressing has no machine"));
    const STONY: [ProcessSpec; 1] = [ProcessSpec { block: STONE, ..SPECS[0] }];
    assert!(has(lint_categories(&STONY), "Stone takes recipes but is no processor"));
    // More outputs than the smelter holds.
    const TWO: [MachineRecipe; 1] = [MachineRecipe {
        category: Smelting,
        inputs: &[],
        outputs: &[(item::IRON_INGOT, 1), (b(GLASS), 1)],
        seconds: 1.0,
    }];
    assert!(has(lint_outputs(&TWO, SPECS), "machine recipe 0 has 2 outputs; Smelter holds 1"));
    // A tier nobody can make.
    const FAMILY: [Family; 1] = [Family { block: BELT, items: &[b(BELT), b(BEDROCK)], kits: 1, first_kit: 1 }];
    assert!(has(lint_tiers(&FAMILY, RECIPES), "tier item 10 has no recipe"));
    // A tier recipe that doesn't match the kit step (the belt family takes 1 kit, not 4).
    const COSTLY: [Family; 1] = [Family { block: BELT, items: &[b(BELT), b(FAST_BELT)], kits: 4, first_kit: 1 }];
    assert!(has(lint_tiers(&COSTLY, RECIPES), "tier item 28 has no recipe"));
    // A tier with no kit yet.
    const HIGH: [Family; 1] = [Family {
        block: BELT,
        items: &[b(BELT), b(FAST_BELT), item::BELT_MK3, item::BELT_MK4, b(STONE), b(BEDROCK)],
        kits: 1,
        first_kit: 1,
    }];
    assert!(has(lint_tiers(&HIGH, RECIPES), "tier 5 of block 12 has no kit"));
}

fn copy(r: &Recipe) -> Recipe {
    Recipe { output: r.output, group: r.group, count: r.count, inputs: r.inputs, blurb: r.blurb }
}

/// Metal ores and quartz become ingots in a furnace first: nothing built by hand is made of raw ore.
#[test]
fn no_hand_recipe_is_made_of_raw_ore() {
    let raw = [b(IRON_ORE), b(COPPER_ORE), b(QUARTZ_ORE)];
    for r in RECIPES {
        assert!(r.inputs.iter().all(|i| !raw.contains(&i.0)), "{} is made of raw ore", item::name(r.output));
    }
}

/// The way in: stone makes a furnace, the furnace makes ingots, ingots make plates, rods and wire, and those a miner.
#[test]
fn the_first_machines_come_from_stone_by_way_of_ingots() {
    let made = |o: ItemId| RECIPES.iter().find(|r| r.output == o).unwrap();
    assert!(made(b(SMELTER)).inputs.iter().all(|i| i.0 == b(STONE)));
    for part in [IRON_PLATE, IRON_ROD, COPPER_WIRE] {
        assert!(made(part).inputs.iter().all(|i| i.0 == IRON_INGOT || i.0 == COPPER_INGOT), "{}", item::name(part));
    }
    assert!(made(b(MINER)).inputs.iter().all(|i| [IRON_PLATE, IRON_ROD, COPPER_WIRE].contains(&i.0)));
    assert!(RECIPES.iter().all(|r| r.hand_ticks() >= BASE_TICKS && r.hand_ticks() <= MAX_TICKS));
}

/// Green packs need belts, so an assembler must be able to make them from parts a constructor makes.
#[test]
fn belts_are_machine_made_for_green_packs() {
    let belts = MACHINE_RECIPES.iter().position(|m| m.main() == (b(BELT), 4)).unwrap();
    assert_eq!(MACHINE_RECIPES[belts].category, Assembly);
    assert!(ASSEMBLY_RECIPES.contains(&(belts as u16)));
    let hand = RECIPES.iter().find(|r| r.output == b(BELT)).unwrap();
    assert_eq!(MACHINE_RECIPES[belts].inputs, hand.inputs);
}

/// Time by hand follows the formula, and a row in the override table (`timing.rs`) replaces it for one recipe.
#[test]
fn a_recipes_hand_time_is_the_formula_unless_overridden() {
    let plate = RECIPES.iter().find(|r| r.output == IRON_PLATE).unwrap();
    assert_eq!(plate.hand_ticks(), BASE_TICKS + 2 * timing::TICKS_PER_ITEM);
    assert_eq!(plate.ticks_with(&[(IRON_PLATE, 15)]), 90, "1.5 s");
    assert_eq!(plate.ticks_with(&[(IRON_ROD, 15)]), plate.hand_ticks(), "another recipe's row");
}

/// The buildings machines make (`automate.rs`) cost exactly what their hand recipes do, fit an assembler (three kinds, no
/// more of one than a stack), and the rows research unlocks are where `rows.rs` says.
#[test]
fn automated_buildings_cost_what_their_hand_recipes_cost() {
    let row = |i: u16| &MACHINE_RECIPES[i as usize];
    let at = [
        (LONG_POLE_ROW, b(LONG_POLE)),
        (SOLAR_PANEL_ROW, b(SOLAR_PANEL)),
        (ACCUMULATOR_ROW, b(ACCUMULATOR)),
        (UNDERPASS_ROW, b(UNDERPASS_IN)),
        (RAIL_ROW, b(RAIL)),
        (LONG_POLE_ROW - 1, b(POLE)),
        (UNDERPASS_ROW - 1, b(STORAGE)),
        (UNDERPASS_ROW - 2, b(LAMP)),
    ];
    for (i, out) in at {
        let (machine, hand) = (row(i), RECIPES.iter().find(|r| r.output == out).unwrap());
        assert_eq!(machine.category, Assembly, "{}", item::name(out));
        assert_eq!((machine.outputs, machine.inputs), (&[(out, hand.count)][..], hand.inputs), "{}", item::name(out));
        assert!(machine.inputs.iter().all(|&(it, n)| n <= item::stack_size(it)), "{} fits a slot", item::name(out));
    }
    // Planks and sticks from the constructor: the first two rows of the table.
    assert_eq!(row(LONG_POLE_ROW - 3).main(), (b(PLANKS), 4));
    assert_eq!(row(LONG_POLE_ROW - 2).main(), (item::STICK, 4));
    assert_eq!(row(LONG_POLE_ROW - 3).category, Pressing);
    assert_eq!(row(RAIL_ROW + 1).category, Category::Refit, "the upgrader's rows come right after");
}

/// Every tier of every family has a row of the upgrader: the Mk1 item and each step's kits, which is what upgrading in
/// place step by step costs, in as many seconds as steps take.
#[test]
fn the_upgrader_makes_every_tier_for_the_mk1_item_and_every_steps_kits() {
    let refit: Vec<&MachineRecipe> = MACHINE_RECIPES.iter().filter(|r| r.category == Category::Refit).collect();
    let tiers: usize = FAMILIES.iter().map(|f| f.items.len() - 1).sum();
    assert_eq!(refit.len(), tiers, "a row per tier above Mk1: add the family or tier to `refit.rs`");
    for f in FAMILIES {
        for t in 1..f.items.len() {
            let row =
                refit.iter().find(|r| r.main().0 == f.items[t]).unwrap_or_else(|| panic!("tier {t} of {}", f.block));
            let mut want = vec![(f.items[0], 1)];
            want.extend((1..=t).map(|s| (crate::factory::upgrades::KITS[f.colour(s as u8) as usize], f.kits)));
            assert_eq!(row.inputs, &want[..], "tier {t} of block {}", f.block);
            assert_eq!(row.seconds, 4.0 * t as f64);
        }
    }
}

/// An upgrader row is locked by the tech that unlocks the upgrade (the tier's hand recipe is too).
#[test]
fn upgrader_rows_are_locked_like_the_upgrade() {
    let research = Research::default();
    let mk3_pole = MACHINE_RECIPES.iter().position(|r| r.main().0 == item::POLE_MK3).unwrap() as u16;
    let tech = research.locked_by(Unlock::MachineRecipe(mk3_pole));
    assert!(tech.is_some());
    assert_eq!(tech, research.locked_by(Unlock::Upgrade(block::POLE, 2)));
}

#[test]
fn wood_and_coal_fuel_hierarchy_is_ordered_and_energy_conserving() {
    let (leaves, stick, planks, log, coal, charcoal) =
        (b(block::LEAVES), item::STICK, b(block::PLANKS), b(block::LOG), b(block::COAL_ORE), item::CHARCOAL);
    let e = |it| fuel_energy(it).unwrap_or_else(|| panic!("{} must burn as fuel", item::name(it)));
    let t = |it| burn_time(it).unwrap_or_else(|| panic!("{} must have burn time", item::name(it)));

    assert!(e(leaves) < e(stick) && e(stick) < e(planks) && e(planks) < e(log) && e(log) < e(coal));
    assert!(e(charcoal) > e(log) && e(charcoal) == e(coal));
    assert!(t(leaves) < t(stick) && t(stick) < t(planks) && t(planks) < t(log) && t(log) < t(coal));
    assert!(t(charcoal) > t(log) && t(charcoal) == t(coal));

    // Sawing logs into 4 planks or 2 planks into 4 sticks must never create free fuel energy or burn time.
    assert!(4 * e(planks) <= e(log), "4 planks ({}) > 1 log ({})", 4 * e(planks), e(log));
    assert!(2 * e(stick) <= e(planks), "2 sticks ({}) > 1 plank ({})", 2 * e(stick), e(planks));
    assert!(4.0 * t(planks) <= t(log) + 1e-9);
    assert!(2.0 * t(stick) <= t(planks) + 1e-9);

    // Bio-oils match real-world LHV ratios vs coal (~37–38.5 MJ/kg vs ~27 MJ/kg; fish oil is a 5 kg half-crate).
    let (veg, fat, fish) = (item::VEG_OIL, item::ANIMAL_FAT, item::FISH_OIL);
    assert!(e(veg) > e(coal) && e(fat) > e(veg));
    assert_eq!(e(fish) * 2, e(veg));
    assert!((t(fish) * 2.0 - t(veg)).abs() < 1e-9);
    assert!(MAX_FUEL_KJ >= e(fat));
}
