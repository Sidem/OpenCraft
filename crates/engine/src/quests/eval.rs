//! Live evaluation of quest pipelines and objectives against player inventory, factory, codex, and research state.
//!
//! Owns: static `PipelineSpec` tables (matching `recipes/first.rs` and `recipes/materials.rs`), `quest_completed_live`,
//! and `evaluate_quest`.
//! Invariants: pure read-only queries; monotonic saved completion flags always lock all objectives to done.
//! Committed fuel slots never count toward gathering pipelines, and "Ready in [E]" requires the real craft check.
//! To extend: add a `PipelineSpec` (if needed) and an arm in `eval_body` matching a new `QUESTS` index.

use crate::block::{
    BELT, COAL_MINER, COAL_ORE, CONSTRUCTOR, COPPER_ORE, GENERATOR, IRON_ORE, LAB, LIFT, LOG, MINER, PLANKS, POLE,
    QUARRY, SMELTER, SPLITTER, STONE, STORAGE, TORCH,
};
use crate::codex::Codex;
use crate::crafting::max_times;
use crate::factory::{Factory, Kind};
use crate::inventory::Inventory;
use crate::item::{
    ItemId, COPPER_INGOT, COPPER_WIRE, GEAR, GREEN_KIT, GREEN_PACK, IRON_INGOT, IRON_PLATE, IRON_ROD, RED_PACK,
    SCANNER, SCANNER_MK2, SCREW, STICK,
};
use crate::math::IVec3;
use crate::opening::{miners_on, Opening, Progress};
use crate::recipes::RECIPES;
use crate::research::{ids, is_deed, Ring, TechState, BELT_DEED_TARGET, TECHS};
use crate::wood;

use super::defs::{b, QUESTS};
use super::guide::quest_guidance;
pub use super::guide::{guide_craft_for_quest, quest_goal_for};
use super::{
    eval_pipeline, ObjectiveSnap, PartSpec, PipeEval, PipelineSnap, PipelineSpec, QuestSnap, Quests, TargetSpec,
    FLAG_TORCH_OFFHAND, FLAG_TORCH_PLACED,
};

/// Read-only world and player context passed to quest evaluation.
pub struct EvalContext<'a> {
    pub inv: &'a Inventory,
    pub factory: &'a Factory,
    pub codex: &'a Codex,
    pub opening: Option<Opening>,
    pub quests: Quests,
    pub gear_works: bool,
    pub scanned: bool,
    pub player_pos: IVec3,
    pub selected_pole: Option<IVec3>,
    pub copper_patch: Option<IVec3>,
}

const fn pipe(
    label: &'static str,
    raw_item: ItemId,
    ingot_item: ItemId,
    parts: &'static [PartSpec],
    targets: &'static [TargetSpec],
) -> PipelineSpec {
    PipelineSpec { label, raw_item, ingot_item, parts, targets }
}

const fn pt(item: ItemId, max_total: u32, ore_num: u32, ore_den: u32) -> PartSpec {
    PartSpec { item, max_total, ore_num, ore_den }
}

const fn tgt(item: ItemId, need: u32, raw_num: u32, raw_den: u32) -> TargetSpec {
    TargetSpec { item, need, raw_num, raw_den }
}

/// First working grid: 1× Miner Mk1 (14 iron, 3 copper) + 1× Coal Generator (8 iron, 4 copper, 12 stone) +
/// 2× Power Poles (1 copper, 2 sticks) = 22 iron, 8 copper, 12 stone, 2 sticks.
const FIRST_POLES: u32 = 2;
const PIPE_FIRST_IRON: PipelineSpec = pipe(
    "Iron (14 miner + 8 gen)",
    b(IRON_ORE),
    IRON_INGOT,
    &[pt(IRON_PLATE, 9, 2, 1), pt(IRON_ROD, 4, 1, 1)],
    &[tgt(b(MINER), 1, 14, 1), tgt(b(GENERATOR), 1, 8, 1)],
);
const PIPE_FIRST_COPPER: PipelineSpec = pipe(
    "Copper (3 miner + 4 gen + 1 poles)",
    b(COPPER_ORE),
    COPPER_INGOT,
    &[pt(COPPER_WIRE, 16, 1, 2)],
    &[tgt(b(MINER), 1, 3, 1), tgt(b(GENERATOR), 1, 4, 1), tgt(b(POLE), FIRST_POLES, 1, 2)],
);
const PIPE_FIRST_STONE: PipelineSpec =
    pipe("Stone (Coal Generator)", b(STONE), ItemId::NONE, &[], &[tgt(b(GENERATOR), 1, 12, 1)]);
const PIPE_FIRST_WOOD: PipelineSpec =
    pipe("Sticks (2× Power Poles)", STICK, ItemId::NONE, &[], &[tgt(b(POLE), FIRST_POLES, 1, 1)]);

/// Optional full 3-miner expansion planning kit: 3× Miner Mk1 + 1× Coal Generator + 12× Power Poles
/// = 50 iron, 19 copper, 12 stone, 12 sticks.
const FULL_POLES: u32 = 12;
const PIPE_FULL_IRON: PipelineSpec = pipe(
    "Full kit Iron (3× miners + gen)",
    b(IRON_ORE),
    IRON_INGOT,
    &[pt(IRON_PLATE, 19, 2, 1), pt(IRON_ROD, 12, 1, 1)],
    &[tgt(b(MINER), 3, 14, 1), tgt(b(GENERATOR), 1, 8, 1)],
);
const PIPE_FULL_COPPER: PipelineSpec = pipe(
    "Full kit Copper (3× miners + gen + 12 poles)",
    b(COPPER_ORE),
    COPPER_INGOT,
    &[pt(COPPER_WIRE, 38, 1, 2)],
    &[tgt(b(MINER), 3, 3, 1), tgt(b(GENERATOR), 1, 4, 1), tgt(b(POLE), FULL_POLES, 1, 2)],
);
const PIPE_FULL_STONE: PipelineSpec =
    pipe("Full kit Stone (Coal Generator)", b(STONE), ItemId::NONE, &[], &[tgt(b(GENERATOR), 1, 12, 1)]);
const PIPE_FULL_WOOD: PipelineSpec =
    pipe("Full kit Sticks (12× Power Poles)", STICK, ItemId::NONE, &[], &[tgt(b(POLE), FULL_POLES, 1, 1)]);

const PIPE_CONSTRUCTOR_IRON: PipelineSpec =
    pipe("Iron for Constructor", b(IRON_ORE), IRON_INGOT, &[], &[tgt(b(CONSTRUCTOR), 1, 10, 1)]);
const PIPE_CONSTRUCTOR_COPPER: PipelineSpec =
    pipe("Copper for Constructor", b(COPPER_ORE), COPPER_INGOT, &[], &[tgt(b(CONSTRUCTOR), 1, 4, 1)]);
const PIPE_LAB_IRON: PipelineSpec = pipe(
    "Iron for Research Lab",
    b(IRON_ORE),
    IRON_INGOT,
    &[pt(IRON_PLATE, 6, 2, 1), pt(b(BELT), 4, 3, 4)],
    &[tgt(b(LAB), 1, 15, 1)],
);
const PIPE_LAB_COPPER: PipelineSpec =
    pipe("Copper for Research Lab", b(COPPER_ORE), COPPER_INGOT, &[pt(COPPER_WIRE, 8, 1, 2)], &[tgt(b(LAB), 1, 4, 1)]);
const PIPE_PACKS_IRON: PipelineSpec =
    pipe("Iron for 15 White Packs", b(IRON_ORE), IRON_INGOT, &[pt(IRON_PLATE, 15, 2, 1)], &[tgt(RED_PACK, 15, 2, 1)]);
const PIPE_PACKS_COPPER: PipelineSpec = pipe(
    "Copper for 15 White Packs",
    b(COPPER_ORE),
    COPPER_INGOT,
    &[pt(COPPER_WIRE, 30, 1, 2)],
    &[tgt(RED_PACK, 15, 1, 1)],
);
const PIPE_SCANNER_IRON: PipelineSpec = pipe(
    "Iron for Scanner",
    b(IRON_ORE),
    IRON_INGOT,
    &[pt(IRON_PLATE, 4, 2, 1), pt(SCREW, 4, 1, 4)],
    &[tgt(SCANNER, 1, 9, 1)],
);
const PIPE_SCANNER_COPPER: PipelineSpec =
    pipe("Copper for Scanner", b(COPPER_ORE), COPPER_INGOT, &[pt(COPPER_WIRE, 6, 1, 2)], &[tgt(SCANNER, 1, 3, 1)]);
const PIPE_QUARRY_IRON: PipelineSpec = pipe(
    "Iron for Quarry",
    b(IRON_ORE),
    IRON_INGOT,
    &[pt(IRON_PLATE, 12, 2, 1), pt(IRON_ROD, 8, 1, 1), pt(SCREW, 16, 1, 4)],
    &[tgt(b(QUARRY), 1, 36, 1)],
);
const PIPE_QUARRY_COPPER: PipelineSpec =
    pipe("Copper for Quarry", b(COPPER_ORE), COPPER_INGOT, &[pt(COPPER_WIRE, 8, 1, 2)], &[tgt(b(QUARRY), 1, 4, 1)]);

fn obj(label: &'static str, cur: u32, target: u32, icon: ItemId) -> ObjectiveSnap {
    let clamped = cur.min(target);
    ObjectiveSnap { label, cur: clamped, target, done: clamped >= target, icon }
}

fn flag(label: &'static str, done: bool, icon: ItemId) -> ObjectiveSnap {
    ObjectiveSnap { label, cur: u32::from(done), target: 1, done, icon }
}

fn open_smelter_of(opening: Option<Opening>) -> Option<IVec3> {
    opening.map(|o| o.gap + crate::factory::DIRS[o.run() as usize] * 2)
}

fn any_lab_tech_done(f: &Factory) -> bool {
    (0..TECHS.len()).any(|t| !is_deed(t as u8) && f.research.state(t as u8) == TechState::Done)
}

/// True if the player's backpack right now passes the real `[E]` craft check for at least one craft of `output`.
pub(super) fn can_craft_item(ctx: &EvalContext<'_>, output: ItemId) -> bool {
    RECIPES
        .iter()
        .position(|r| r.output == output)
        .is_some_and(|idx| max_times(ctx.inv, &ctx.factory.research, ctx.gear_works, idx as u16) > 0)
}

fn eval_body(id: usize, ctx: &EvalContext<'_>) -> (Vec<PipelineSnap>, Vec<ObjectiveSnap>) {
    let (inv, f, codex, opening, quests) = (ctx.inv, ctx.factory, ctx.codex, ctx.opening, ctx.quests);
    let bp_exact = |item: ItemId| inv.count(item);
    let rem_exact = |item: ItemId| f.available_item_count(item);
    let bp_sticks = || {
        inv.count(STICK)
            .saturating_add(inv.count_like(b(PLANKS)).saturating_mul(2))
            .saturating_add(inv.count_like(b(LOG)).saturating_mul(8))
    };
    let rem_sticks = || {
        let rem_like = |it: ItemId| wood::kinds(it).map(|k| f.available_item_count(k)).sum::<u32>();
        f.available_item_count(STICK)
            .saturating_add(rem_like(b(PLANKS)).saturating_mul(2))
            .saturating_add(rem_like(b(LOG)).saturating_mul(8))
    };
    let backpack = |item: ItemId| if item == STICK { bp_sticks() } else { bp_exact(item) };
    let remote = |item: ItemId| if item == STICK { rem_sticks() } else { rem_exact(item) };
    let stock_exact = |item: ItemId| bp_exact(item).saturating_add(rem_exact(item));
    let out_box = opening.map(|o| o.out);
    let remote_source = |item: ItemId| f.remote_source_for(item, ctx.player_pos, out_box);

    let target_have = |item: ItemId| -> u32 {
        if item == b(MINER) {
            inv.count(b(MINER)).saturating_add(f.electric_miners() as u32)
        } else if item == b(GENERATOR) {
            inv.count(b(GENERATOR)).saturating_add(f.count(Kind::Generator) as u32)
        } else if item == b(POLE) {
            inv.count(b(POLE)).saturating_add(f.count(Kind::Pole) as u32)
        } else if item == b(CONSTRUCTOR) {
            inv.count(b(CONSTRUCTOR)).saturating_add(f.processors_of(CONSTRUCTOR) as u32)
        } else if item == b(LAB) {
            inv.count(b(LAB)).saturating_add(f.count(Kind::Lab) as u32)
        } else if item == RED_PACK {
            stock_exact(RED_PACK).saturating_add(f.white_packs_spent())
        } else if item == SCANNER {
            u32::from(
                stock_exact(SCANNER) > 0
                    || codex.has(SCANNER)
                    || stock_exact(SCANNER_MK2) > 0
                    || codex.has(SCANNER_MK2),
            )
        } else if item == b(QUARRY) {
            inv.count(b(QUARRY)).saturating_add(f.count(Kind::Quarry) as u32)
        } else {
            stock_exact(item)
        }
    };
    let eval_p = |spec: &PipelineSpec| {
        let can_craft_now = spec.targets.iter().any(|t| target_have(t.item) < t.need && can_craft_item(ctx, t.item));
        eval_pipeline(
            spec,
            &PipeEval {
                backpack: &backpack,
                remote: &remote,
                target_have: &target_have,
                remote_source: &remote_source,
                can_craft_now,
            },
        )
    };

    let open_smelter = open_smelter_of(opening);
    let working_grid = f.count(Kind::Generator) > 0 && f.any_electric_miner_powered();

    match id {
        0 => {
            let fixed = opening.is_none_or(|o| o.progress >= Progress::Fixed) || f.count(Kind::Miner) > 0;
            (vec![], vec![flag("Reconnect the loose belt and start the iron furnace", fixed, b(BELT))])
        }
        1 => {
            let coal_lit = miners_on(f, COAL_ORE).is_some_and(|m| m.lit);
            let iron_lit = miners_on(f, IRON_ORE).is_some_and(|m| m.lit);
            let over = opening.is_none_or(|o| o.progress == Progress::Over)
                || f.electric_miners() > 0
                || (coal_lit && iron_lit);
            (
                vec![],
                vec![
                    flag("Light a Burner Miner on Coal with a storage box", over || coal_lit, b(COAL_MINER)),
                    flag("Light a Burner Miner on Iron", over || iron_lit, b(COAL_MINER)),
                ],
            )
        }
        2 => {
            let p_iron = eval_p(&PIPE_FIRST_IRON);
            let p_cu = eval_p(&PIPE_FIRST_COPPER);
            let p_stone = eval_p(&PIPE_FIRST_STONE);
            let p_wood = eval_p(&PIPE_FIRST_WOOD);
            let objs = vec![
                obj(
                    "Smelt 22 Iron Ingots (14 miner + 8 generator)",
                    if working_grid { 22 } else { p_iron.ready_to_craft() },
                    22,
                    IRON_INGOT,
                ),
                obj(
                    "Smelt 8 Copper Ingots (3 miner + 4 gen + 1 poles)",
                    if working_grid { 8 } else { p_cu.ready_to_craft() },
                    8,
                    COPPER_INGOT,
                ),
                obj(
                    "Collect 12 Stone (Coal Generator)",
                    if working_grid { 12 } else { p_stone.ready_to_craft() },
                    12,
                    b(STONE),
                ),
                obj(
                    "Gather 2 Sticks (2× Power Poles)",
                    if working_grid { FIRST_POLES } else { p_wood.ready_to_craft() },
                    FIRST_POLES,
                    STICK,
                ),
            ];
            (vec![p_iron, p_cu, p_stone, p_wood], objs)
        }
        3 => (
            vec![],
            vec![
                flag(
                    "Place & fuel a Coal Generator",
                    f.count(Kind::Generator) > 0 && f.any_generator_fueled(),
                    b(GENERATOR),
                ),
                flag(
                    "Place a Power Pole and wire the generator",
                    f.count(Kind::Pole) > 0 && f.any_generator_wired(),
                    b(POLE),
                ),
                flag("Place & power an electric Miner Mk1 on any ore", f.any_electric_miner_powered(), b(MINER)),
            ],
        ),
        4 => {
            let pipes = vec![
                eval_p(&PIPE_FULL_IRON),
                eval_p(&PIPE_FULL_COPPER),
                eval_p(&PIPE_FULL_STONE),
                eval_p(&PIPE_FULL_WOOD),
            ];
            let objs = vec![
                flag("Place an electric Miner Mk1 on Coal", f.has_electric_miner_on(COAL_ORE), b(COAL_ORE)),
                flag("Connect it to a powered grid", f.has_powered_electric_miner_on(COAL_ORE), b(POLE)),
            ];
            (pipes, objs)
        }
        5 => (
            vec![],
            vec![
                flag("Place an electric Miner Mk1 on Iron", f.has_electric_miner_on(IRON_ORE), b(IRON_ORE)),
                flag("Connect it to a powered grid", f.has_powered_electric_miner_on(IRON_ORE), b(POLE)),
            ],
        ),
        6 => (
            vec![],
            vec![
                flag("Place an electric Miner Mk1 on Copper", f.has_electric_miner_on(COPPER_ORE), b(COPPER_ORE)),
                flag("Connect it to a powered grid", f.has_powered_electric_miner_on(COPPER_ORE), b(POLE)),
            ],
        ),
        7 => (
            vec![],
            vec![
                flag("Belt coal fuel into a Stone Furnace", f.coal_line_reaches_smelter(open_smelter), b(COAL_ORE)),
                flag("Feed ore by belt into a Stone Furnace", f.ore_line_reaches_smelter(open_smelter), b(SMELTER)),
                flag("Take smelted ingots away by belt or box", f.smelter_has_output(open_smelter), b(STORAGE)),
            ],
        ),
        8 => {
            let pipes = vec![eval_p(&PIPE_CONSTRUCTOR_IRON), eval_p(&PIPE_CONSTRUCTOR_COPPER)];
            let objs = vec![
                flag("Place a Constructor", f.processors_of(CONSTRUCTOR) > 0, b(CONSTRUCTOR)),
                flag("Wire the Constructor to a power line", f.any_constructor_wired(), b(POLE)),
                flag("Right-click the Constructor and set a recipe", f.any_constructor_with_recipe(), IRON_PLATE),
            ];
            (pipes, objs)
        }
        9 => {
            let belts = f.research.belts_laid.max(f.count(Kind::Belt) as u32);
            let deed_done = f.research.state(ids::BELT_ROUTING) == TechState::Done || belts >= BELT_DEED_TARGET;
            let objs = vec![
                obj(
                    "Lay 40 belts (completes Belt Routing deed)",
                    if deed_done { BELT_DEED_TARGET } else { belts },
                    BELT_DEED_TARGET,
                    b(BELT),
                ),
                flag("Place a Splitter, Merger, or Filter", f.count(Kind::Router) > 0, b(SPLITTER)),
            ];
            (vec![], objs)
        }
        10 => {
            let pipes = vec![eval_p(&PIPE_LAB_IRON), eval_p(&PIPE_LAB_COPPER)];
            let objs = vec![
                flag("Craft and place a Research Lab", f.count(Kind::Lab) > 0, b(LAB)),
                flag("Wire the Research Lab to your power grid", f.any_lab_wired(), b(POLE)),
            ];
            (pipes, objs)
        }
        11 => {
            let packs = target_have(RED_PACK);
            let pipes = vec![eval_p(&PIPE_PACKS_IRON), eval_p(&PIPE_PACKS_COPPER)];
            let loaded = f.any_lab_has_packs() || f.white_packs_spent() > 0;
            let objs = vec![
                obj("Craft 15 White Science Packs", packs, 15, RED_PACK),
                flag("Load White Science Packs into a Research Lab", loaded, b(LAB)),
            ];
            (pipes, objs)
        }
        12 => {
            let done_any = any_lab_tech_done(f);
            let picked = f.research.current.is_some() || done_any;
            (
                vec![],
                vec![
                    flag("Press [T] and pick a starter White tech", picked, b(LAB)),
                    flag("Complete your first lab research", done_any, SCANNER),
                ],
            )
        }
        13 => {
            let has_green = stock_exact(GREEN_PACK) > 0 || codex.has(GREEN_PACK) || f.research.ring_open(Ring::Green);
            let mech_done = f.research.state(ids::MECHANICS) == TechState::Done;
            let has_kits = stock_exact(GREEN_KIT) > 0 || codex.has(GREEN_KIT);
            let mk2 = f.any_mk2_machine();
            (
                vec![],
                vec![
                    flag("Craft a Green Science Pack to open the Green ring", has_green, GREEN_PACK),
                    flag("Research Mechanics in your lab", mech_done, GEAR),
                    flag("Craft Green Kits and upgrade a machine or belt to Mk2", (has_kits && mk2) || mk2, GREEN_KIT),
                ],
            )
        }
        14 => {
            let tech_done = f.research.state(ids::ORE_SCANNING) == TechState::Done;
            let has_scanner = target_have(SCANNER);
            let pipes = vec![eval_p(&PIPE_SCANNER_IRON), eval_p(&PIPE_SCANNER_COPPER)];
            let did_scan = ctx.scanned || f.any_quarry_found_deep() || f.has_miner_on_deep_deposit();
            let objs = vec![
                flag("Research Ore Scanning ([T])", tech_done, b(LAB)),
                flag("Craft a Scanner", has_scanner > 0, SCANNER),
                flag("Hold Scanner ([J] left hand) and press [G] to scan", did_scan, SCANNER),
            ];
            (pipes, objs)
        }
        15 => {
            let pipes = vec![eval_p(&PIPE_QUARRY_IRON), eval_p(&PIPE_QUARRY_COPPER)];
            let dug = f.total_quarry_dug();
            let found_deep = f.any_quarry_found_deep() || f.has_miner_on_deep_deposit();
            let objs = vec![
                flag("Place a Quarry and wire it to power", f.any_quarry_wired(), b(QUARRY)),
                obj("Excavate earth with the Quarry (20 blocks)", if found_deep { 20 } else { dug }, 20, b(STONE)),
                flag("Uncover a deep Vein or Lode with the Quarry", found_deep, b(IRON_ORE)),
            ];
            (pipes, objs)
        }
        16 => (
            vec![],
            vec![
                flag("Place an electric Miner on a deep Vein or Lode", f.has_miner_on_deep_deposit(), b(MINER)),
                flag("Wire it to power and run belts or Lifts out", f.has_powered_feeding_deep_miner(), b(LIFT)),
            ],
        ),
        17 => {
            let torches_held =
                stock_exact(b(TORCH)).saturating_add(u32::from(inv.offhand.item == b(TORCH)) * inv.offhand.count);
            let placed = quests.has_flag(FLAG_TORCH_PLACED);
            let crafted = torches_held >= 4 || placed || codex.has(b(TORCH));
            let offhand = inv.offhand.item == b(TORCH) || quests.has_flag(FLAG_TORCH_OFFHAND);
            (
                vec![],
                vec![
                    obj(
                        "Craft 4 Torches in [E] (1 stick + 1 coal)",
                        if crafted { 4 } else { torches_held },
                        4,
                        b(TORCH),
                    ),
                    flag("Place a Torch on a block or wall ([Right-click])", placed, b(TORCH)),
                    flag("Hold a Torch in your left hand ([J]) for light", offhand, b(TORCH)),
                ],
            )
        }
        _ => (vec![], vec![]),
    }
}

/// True if every objective of quest `id` is satisfied right now.
pub fn quest_completed_live(id: usize, ctx: &EvalContext<'_>) -> bool {
    if id >= QUESTS.len() {
        return false;
    }
    let (_, objs) = eval_body(id, ctx);
    !objs.is_empty() && objs.iter().all(|o| o.done)
}

/// Full live snapshot of quest `id`, respecting the monotonic `saved_done` flag.
pub fn evaluate_quest(id: usize, ctx: &EvalContext<'_>) -> Option<QuestSnap> {
    let def = QUESTS.get(id)?;
    let (pipelines, mut objectives) = eval_body(id, ctx);
    let live_done = !objectives.is_empty() && objectives.iter().all(|o| o.done);
    let done = ctx.quests.is_done(id) || live_done;
    if done {
        for o in &mut objectives {
            o.done = true;
            o.cur = o.target;
        }
    }
    let (next_action, context_hint) = quest_guidance(id, ctx, &pipelines, &objectives, done);
    Some(QuestSnap {
        id,
        chapter: def.chapter,
        icon: def.icon,
        title: def.title,
        subtitle: def.subtitle,
        blurb: def.blurb,
        next_action,
        context_hint,
        done,
        unlocks: def.unlocks,
        pipelines,
        objectives,
    })
}
