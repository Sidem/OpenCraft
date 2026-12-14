use super::{b, DECOR};
use crate::block;
use crate::factory::process_spec;
use crate::item;
use crate::recipes::{Category, DECOR_FIRST, DECOR_ROWS, MACHINE_RECIPES};
use crate::research::{Research, Unlock};

const FIRST_DECOR_BLOCK: block::BlockId = block::RED_CONCRETE;

fn decor_blocks() -> impl Iterator<Item = block::BlockId> {
    FIRST_DECOR_BLOCK..FIRST_DECOR_BLOCK + block::DECOR_COUNT as block::BlockId
}

#[test]
fn the_decor_rows_are_the_last_of_the_table_where_research_says() {
    assert_eq!(DECOR.len(), DECOR_ROWS as usize);
    let later = crate::recipes::refit::REFIT_LATER.len();
    let dye = crate::recipes::dye::DYE.len();
    let glass = crate::recipes::glass::STAINED_GLASS.len();
    let gas = crate::recipes::gas::GAS_MACHINES.len();
    let seis = crate::recipes::refit::REFIT_SEISMIC.len();
    let glass_raw = crate::recipes::glass::STAINED_GLASS_RAW.len();
    let clay = crate::recipes::clay::CLAY_RECIPES.len();
    let lift = crate::recipes::refit::REFIT_LIFT.len();
    let power_belt = crate::recipes::refit::REFIT_POWER_BELT.len();
    let food = crate::recipes::farm::FOOD_MACHINES.len()
        + crate::recipes::farm::FISH_MACHINES.len()
        + crate::recipes::cooking::COOKING_RECIPES.len();
    assert_eq!(
        MACHINE_RECIPES.len(),
        DECOR_FIRST as usize
            + DECOR.len()
            + later
            + dye
            + glass
            + gas
            + seis
            + glass_raw
            + clay
            + lift
            + power_belt
            + food
            + crate::recipes::machine_later::CELLS.len(),
        "only upgrader, dye, stained glass, gas, seismic refit, raw glass, clay, lift, power belt, food and cell rows \
         follow"
    );
    assert_eq!(MACHINE_RECIPES[DECOR_FIRST as usize - 1].inputs, &[(item::SCRAP_METAL, 3)][..], "the salvage row");
    assert_eq!(
        block::COAL_MINER as usize,
        FIRST_DECOR_BLOCK as usize + block::DECOR_COUNT,
        "the decor set ends the table"
    );
}

#[test]
fn every_decor_block_has_one_machine_row_and_no_hand_recipe() {
    for id in decor_blocks() {
        let def = block::def(id);
        let expected_drop = if crate::colour::is_legacy_concrete(id) { block::CONCRETE } else { id };
        assert!(def.placeable && def.drop == expected_drop && def.break_time > 0.0, "{} is a plain block", def.name);
        let rows = DECOR.iter().filter(|r| r.outputs[0].0 == b(id)).count();
        assert_eq!(rows, 1, "{} is made by exactly one machine row", def.name);
        assert!(!crate::recipes::RECIPES.iter().any(|r| r.output == b(id)), "{} is machine-made only", def.name);
    }
}

#[test]
fn rows_fit_a_stack_and_the_machine_that_takes_them() {
    for r in DECOR {
        assert!(r.inputs.iter().chain(r.outputs).all(|&(it, n)| n <= item::stack_size(it)), "{:?}", r.outputs);
        let machine = if r.category == Category::Smelting { block::SMELTER } else { block::ASSEMBLER };
        let spec = process_spec(machine).unwrap();
        assert!(spec.categories.contains(&r.category));
        assert!(r.inputs.len() <= 3, "an assembler holds three kinds");
    }
}

#[test]
fn colours_come_from_concrete_and_a_pigment() {
    let concrete = b(block::CONCRETE);
    let tinted: Vec<_> = DECOR.iter().filter(|r| r.inputs[0].0 == concrete).collect();
    assert_eq!(tinted.len(), 5, "red, green, black, white, yellow");
    for r in tinted {
        assert_eq!((r.inputs[0], r.inputs.len(), r.outputs[0].1), ((concrete, 4), 2, 4), "one pigment, four blocks");
    }
}

#[test]
fn the_shapes_behave() {
    let solid = |id| block::def(id).solid;
    assert!(solid(block::FRAMED_GLASS) && solid(block::CATWALK) && solid(block::METAL_PANEL));
    assert!(!solid(block::RAILING), "a railing is walked through");
    assert_eq!(block::def(block::PANEL_LIGHT).light, crate::light::TORCH_LIGHT);
    assert_eq!(block::def(block::FRAMED_GLASS).render, block::Render::Cutout);
    assert_eq!(block::def(block::RAILING).render, block::Render::Cutout);
    assert_eq!(block::def(block::RED_CONCRETE).render, block::Render::Opaque);
}

#[test]
fn decor_techs_unlock_every_row_and_nothing_earlier_does() {
    use crate::research::ids::{GLASS, METALWORK, STONE_STYLES};
    let mut research = Research::default();
    // The 5 legacy dyed-concrete rows are retired (`is_retired_recipe`).
    for row in DECOR_FIRST..DECOR_FIRST + 5 {
        assert!(!research.has(Unlock::MachineRecipe(row)));
    }
    for row in DECOR_FIRST + 5..DECOR_FIRST + 9 {
        assert_eq!(research.locked_by(Unlock::MachineRecipe(row)), Some(STONE_STYLES));
    }
    assert_eq!(research.locked_by(Unlock::MachineRecipe(DECOR_FIRST + 9)), Some(GLASS));
    for row in DECOR_FIRST + 10..DECOR_FIRST + DECOR_ROWS {
        assert_eq!(research.locked_by(Unlock::MachineRecipe(row)), Some(METALWORK));
    }
    for name in ["Stone Styles", "Glass", "Metalwork"] {
        research.finish(name);
    }
    for row in DECOR_FIRST..DECOR_FIRST + 5 {
        assert!(!research.has(Unlock::MachineRecipe(row)), "retired dyed concrete stays hidden");
    }
    for row in DECOR_FIRST + 5..DECOR_FIRST + DECOR_ROWS {
        assert_eq!(research.locked_by(Unlock::MachineRecipe(row)), None);
    }
}
