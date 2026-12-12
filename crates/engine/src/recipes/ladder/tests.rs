use super::*;
use crate::factory::upgrades::KITS;
use crate::item::{BLUE_PACK, GOLD_PACK, GREEN_PACK, RED_PACK, VIOLET_PACK};
use crate::recipes::recycling::raw_cost;
use crate::recipes::MACHINE_RECIPES;
use crate::research::{is_bonus, PACKS, TECHS};

/// Millis of raw materials the whole research tree (every tech but the endless ones, its units times one of each of
/// its packs) cost when the ladder rule was set (D-053, 2026-12-11), and how far over it the tree may go (+30%).
const TREE_RAW_BEFORE: u64 = 141_993_400;
const TREE_BUDGET: (u64, u64) = (13, 10);

fn kits() -> Vec<ItemId> {
    KITS.iter().copied().filter(|&k| k != ItemId::NONE).collect()
}

/// The direct inputs of the machine row that makes `item` (every pack and kit has one).
fn inputs(item: ItemId) -> Vec<ItemId> {
    let row = MACHINE_RECIPES.iter().find(|r| r.main().0 == item).expect("a machine row makes every pack and kit");
    row.inputs.iter().map(|i| i.0).collect()
}

fn cost(item: ItemId) -> u64 {
    u64::from(raw_cost(item))
}

#[test]
fn every_pack_and_kit_is_a_step_up_from_the_one_below() {
    let mut errors = lint_steps(&PACKS, cost);
    errors.extend(lint_steps(&kits(), cost));
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn every_pack_and_kit_asks_for_new_parts() {
    let mut errors = lint_shared(&PACKS, inputs);
    errors.extend(lint_shared(&kits(), inputs));
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn the_whole_research_tree_stays_within_its_budget() {
    let tree: u64 = (0..TECHS.len())
        .filter(|&t| !is_bonus(t as u8))
        .map(|t| u64::from(TECHS[t].units) * TECHS[t].packs.iter().map(|&p| cost(p)).sum::<u64>())
        .sum();
    eprintln!("whole tree: {tree} millis of raw materials, {}‰ of before", tree * 1000 / TREE_RAW_BEFORE);
    assert!(tree * TREE_BUDGET.1 <= TREE_RAW_BEFORE * TREE_BUDGET.0, "{tree} is over the budget");
}

#[test]
fn no_two_assembly_rows_take_the_same_inputs() {
    let errors = lint_twins(MACHINE_RECIPES);
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn the_ladder_lints_catch_a_planted_mistake_of_each_kind() {
    use crate::item::{CIRCUIT, MOTOR, STEEL_PLATE};
    let (a, b, c) = (RED_PACK, GREEN_PACK, BLUE_PACK);
    let flat = |i: ItemId| {
        if i == a {
            10
        } else if i == b {
            15
        } else {
            30
        }
    };
    assert_eq!(lint_steps(&[a, b, c], flat).len(), 1, "×1.5 is too small a step, ×2 is enough");
    let same = |i: ItemId| if i == c { vec![MOTOR, CIRCUIT] } else { vec![MOTOR, STEEL_PLATE] };
    assert_eq!(lint_shared(&[a, b, c], same).len(), 1, "2 of 2 inputs shared is too many, 1 of 3 is fine");
    let row = |out, inputs| MachineRecipe { category: Category::Assembly, inputs, outputs: out, seconds: 1.0 };
    let rows = [
        row(&[(BLUE_PACK, 1)], &[(MOTOR, 1), (STEEL_PLATE, 1)]),
        row(&[(VIOLET_PACK, 1)], &[(STEEL_PLATE, 2), (MOTOR, 3)]),
        row(&[(GOLD_PACK, 1)], &[(MOTOR, 1), (CIRCUIT, 1)]),
    ];
    assert_eq!(lint_twins(&rows), ["Blue Science Pack and Purple Science Pack take the same inputs"]);
}
