//! Live single-line next action, contextual hint, map destination, and build-menu recipe highlight for any quest
//! (`quests/`). Keeps HUD, minimap/world map, and Home resume card pointing at the exact same next action.

use crate::block::{BlockId, COAL_ORE, COPPER_ORE, GENERATOR, IRON_ORE, LAB, MINER, POLE, QUARRY, SMELTER, TORCH};
use crate::factory::Kind;
use crate::item::{self, ItemId, RED_PACK, SCANNER};
use crate::math::IVec3;
use crate::opening::miners_on;

use super::defs::{FIRST_GRID_CRAFT_ID, FIRST_GRID_GATHER_ID, TORCH_QUEST_ID};
use super::eval::{can_craft_item, EvalContext};
use super::{ObjectiveSnap, PipelineSnap};

/// Where the map and floating marker should point for quest `id`: `(world_cell, marker_ore_or_block)`.
pub fn quest_goal_for(id: usize, ctx: &EvalContext<'_>, pipes: &[PipelineSnap]) -> Option<(IVec3, BlockId)> {
    let f = ctx.factory;
    let o = ctx.opening;
    // 1. If a smelter has ore waiting with no fuel, point to coal stock (or smelter if carrying coal).
    if id == FIRST_GRID_GATHER_ID {
        if let Some(sm) = f.smelter_needing_fuel() {
            if ctx.inv.count(COAL_ORE.into()) > 0 {
                return Some((sm, SMELTER));
            }
            if let Some(coal_src) = f.coal_stock_pos() {
                return Some((coal_src, COAL_ORE));
            }
            return Some((sm, SMELTER));
        }
        // 2. When all materials are ready globally but a limiting input sits in a remote box/smelter/miner, mark it!
        let all_ready = !pipes.is_empty() && pipes.iter().all(|p| p.ready_to_craft() >= p.goal);
        if all_ready {
            if let Some(p) = pipes.iter().find(|p| p.remote_ready > 0 && p.remote_pos.is_some()) {
                if let Some(pos) = p.remote_pos {
                    let mark = if p.raw_item == ItemId::block(COPPER_ORE) {
                        COPPER_ORE
                    } else if p.raw_item == ItemId::block(IRON_ORE) {
                        IRON_ORE
                    } else {
                        SMELTER
                    };
                    return Some((pos, mark));
                }
            }
        }
        // 3. If iron still needed and iron miner has ore waiting, point to iron miner!
        if pipes.first().is_some_and(|p| p.total() < p.goal) {
            if let Some(im) = f.iron_miner_with_ore() {
                return Some((im, IRON_ORE));
            }
        }
        // 4. If copper still needed and no miner is digging copper yet, point to starter copper patch!
        if pipes.get(1).is_some_and(|p| p.total() < p.goal)
            && miners_on(f, COPPER_ORE).is_none()
            && !f.has_electric_miner_on(COPPER_ORE)
        {
            if let Some(cu) = ctx.copper_patch {
                return Some((cu, COPPER_ORE));
            }
        }
    }
    match id {
        FIRST_GRID_GATHER_ID => None,
        FIRST_GRID_CRAFT_ID => {
            if f.count(Kind::Generator) == 0 {
                // Point to copper patch as recommended first powered site if ready to place.
                if ctx.inv.count(GENERATOR.into()) > 0 || ctx.inv.count(MINER.into()) > 0 {
                    return ctx.copper_patch.map(|c| (c, COPPER_ORE));
                }
            }
            if let Some(sel) = ctx.selected_pole {
                if let Some((pos, _)) = f.unwired_power_machine_near(sel) {
                    return Some((pos, GENERATOR));
                }
            }
            if !f.any_electric_miner_powered() {
                if let Some(cu) = ctx.copper_patch {
                    return Some((cu, COPPER_ORE));
                }
            }
            None
        }
        4 => o.and_then(|o| o.coal).map(|p| (p, COAL_ORE)),
        5 => o.and_then(|o| o.iron).map(|p| (p, IRON_ORE)),
        6 => ctx.copper_patch.map(|p| (p, COPPER_ORE)),
        _ => {
            // For any other pipeline quest whose materials are all ready globally, mark the limiting remote container.
            let all_ready = !pipes.is_empty() && pipes.iter().all(|p| p.ready_to_craft() >= p.goal);
            all_ready.then(|| pipes.iter().find_map(|p| p.remote_pos.map(|pos| (pos, SMELTER)))).flatten()
        }
    }
}

/// Which item the Build menu (`[E]`) should glow for quest `id` (extending the opening's glowing-tab guidance to
/// the first generator, poles, and Miner Mk1).
pub fn guide_craft_for_quest(id: usize, ctx: &EvalContext<'_>) -> Option<ItemId> {
    let f = ctx.factory;
    let inv = ctx.inv;
    match id {
        FIRST_GRID_GATHER_ID | FIRST_GRID_CRAFT_ID => {
            let need_gen = f.count(Kind::Generator) == 0 && inv.count(GENERATOR.into()) == 0;
            let need_pole = f.count(Kind::Pole) == 0 && inv.count(POLE.into()) == 0;
            let need_miner = f.electric_miners() == 0 && inv.count(MINER.into()) == 0;
            if need_gen && can_craft_item(ctx, GENERATOR.into()) {
                return Some(GENERATOR.into());
            }
            if need_pole && can_craft_item(ctx, POLE.into()) {
                return Some(POLE.into());
            }
            if need_miner && can_craft_item(ctx, MINER.into()) {
                return Some(MINER.into());
            }
            None
        }
        10 if f.count(Kind::Lab) == 0 && inv.count(LAB.into()) == 0 && can_craft_item(ctx, LAB.into()) => {
            Some(LAB.into())
        }
        11 if can_craft_item(ctx, RED_PACK) => Some(RED_PACK),
        14 if inv.count(SCANNER) == 0 && can_craft_item(ctx, SCANNER) => Some(SCANNER),
        15 if f.count(Kind::Quarry) == 0 && inv.count(QUARRY.into()) == 0 && can_craft_item(ctx, QUARRY.into()) => {
            Some(QUARRY.into())
        }
        TORCH_QUEST_ID if inv.count(TORCH.into()) == 0 && can_craft_item(ctx, TORCH.into()) => Some(TORCH.into()),
        _ => None,
    }
}

/// Computes `(next_action, context_hint)` for quest `id` so the HUD, resume card, and Journal give one clear action.
pub fn quest_guidance(
    id: usize,
    ctx: &EvalContext<'_>,
    pipes: &[PipelineSnap],
    objs: &[ObjectiveSnap],
    done: bool,
) -> (String, String) {
    if done {
        return ("Completed".to_string(), String::new());
    }
    let f = ctx.factory;
    let inv = ctx.inv;
    let mut hint = String::new();
    if f.backed_up_electric_miner().is_some() {
        hint = "Your electric miner's output is filling up — set a box or belt beside it.".to_string();
    }

    match id {
        FIRST_GRID_GATHER_ID => {
            // 1. Out-of-fuel smelter with ore waiting.
            if f.smelter_needing_fuel().is_some() {
                let act = if inv.count(COAL_ORE.into()) > 0 {
                    "Refuel the smelter with coal so your ore keeps smelting".to_string()
                } else {
                    "Smelter is out of fuel — grab coal from your coal box to relight it".to_string()
                };
                return (act, hint);
            }
            // 2. Iron missing & iron miner has ore waiting -> "Bring iron home".
            if let Some(p_iron) = pipes.first() {
                if p_iron.total() < p_iron.goal && f.iron_miner_with_ore().is_some() {
                    return (
                        "Take iron ore from your iron miner and put it in the lit smelter".to_string(),
                        "Watch ingots flow into the output box; press [Shift+H] for full counts.".to_string(),
                    );
                }
            }
            // 3. When all materials are ready globally but a limiting input is remote, point to that container!
            let all_ready = !pipes.is_empty() && pipes.iter().all(|p| p.ready_to_craft() >= p.goal);
            if all_ready {
                if let Some(p) = pipes.iter().find(|p| p.remote_ready > 0 && p.backpack_ready < p.goal) {
                    let what = item::name(if p.ingot_item != ItemId::NONE { p.ingot_item } else { p.raw_item });
                    let where_txt = if p.remote_label.is_empty() { "storage" } else { p.remote_label };
                    return (format!("Collect {what} from the {where_txt}"), hint);
                }
            }
            // 4. Raw ore waiting to smelt.
            if let Some(p) = pipes.iter().find(|p| p.ingot_item != ItemId::NONE && p.raw_units > 0) {
                return (format!("Smelt {} {} in a Stone Furnace", p.raw_units, item::name(p.raw_item)), hint);
            }
            // 5. Missing copper -> explain burner miner move / recovery tradeoff.
            if let Some(p_cu) = pipes.get(1) {
                if p_cu.total() < p_cu.goal {
                    let miss = p_cu.goal - p_cu.total();
                    let note = if miners_on(f, COPPER_ORE).is_none() {
                        "Tip: move a Burner Miner to Copper (or craft a 3rd) — hand-mining wastes most of each block."
                    } else {
                        "Your Burner Miner on Copper is digging ore for the grid."
                    };
                    return (format!("Gather {miss} more Copper Ore (smelt into ingots)"), note.to_string());
                }
            }
            // 6. Missing iron / stone / wood.
            if let Some(p_iron) = pipes.first() {
                if p_iron.total() < p_iron.goal {
                    let miss = p_iron.goal - p_iron.total();
                    return (format!("Mine & smelt {miss} more Iron Ore"), hint);
                }
            }
            if let Some(p_stone) = pipes.get(2) {
                if p_stone.total() < p_stone.goal {
                    let miss = p_stone.goal - p_stone.total();
                    return (
                        format!("Mine {miss} Stone for the Coal Generator"),
                        "Use the shallow stone near the line or dig a stepped trench.".to_string(),
                    );
                }
            }
            if let Some(p_wood) = pipes.get(3) {
                if p_wood.total() < p_wood.goal {
                    return ("Chop a tree for wood (makes sticks for 2 Power Poles)".to_string(), hint);
                }
            }
            ("Materials ready in backpack — press [E] to craft your first grid".to_string(), hint)
        }
        FIRST_GRID_CRAFT_ID => {
            if f.count(Kind::Generator) == 0 {
                if inv.count(GENERATOR.into()) > 0 {
                    return (
                        "Place your Coal Generator near Copper (or Coal)".to_string(),
                        "A nearby pole reaches both the generator and your first electric miner.".to_string(),
                    );
                }
                if can_craft_item(ctx, GENERATOR.into()) {
                    return ("Press [E] and craft a Coal Generator (glowing in Production)".to_string(), hint);
                }
                return ("Collect ingots and stone to craft a Coal Generator in [E]".to_string(), hint);
            }
            if !f.any_generator_fueled() {
                return (
                    "[Right-click] your Coal Generator and add coal ore (or logs)".to_string(),
                    "Coal from your first mine powers 60 kW.".to_string(),
                );
            }
            if f.count(Kind::Pole) == 0 {
                if inv.count(POLE.into()) > 0 {
                    return (
                        "Place a Power Pole within 5 blocks of the Coal Generator".to_string(),
                        "Placing a pole selects it automatically for wiring.".to_string(),
                    );
                }
                if can_craft_item(ctx, POLE.into()) {
                    return ("Press [E] and craft 2 Power Poles".to_string(), hint);
                }
                return ("Gather 1 Copper Ingot + 2 Sticks to craft 2 Power Poles in [E]".to_string(), hint);
            }
            if !f.any_generator_wired() {
                if let Some(sel) = ctx.selected_pole {
                    let used = f.slots_used(sel);
                    let cap = f.pole_slots(sel).unwrap_or(4);
                    return (
                        "Aim at the Coal Generator and [Right-click] to connect".to_string(),
                        format!("Pole already selected ({used}/{cap} wired) — no need to click the pole again."),
                    );
                }
                return ("[Right-click] your Power Pole, then [Right-click] the Coal Generator".to_string(), hint);
            }
            if f.electric_miners() == 0 {
                if inv.count(MINER.into()) > 0 {
                    return (
                        "Place your Miner Mk1 on Copper (or any ore) within 5 blocks of a pole".to_string(),
                        "Putting your first electric miner on Copper pays for expanding the grid.".to_string(),
                    );
                }
                if can_craft_item(ctx, MINER.into()) {
                    return ("Press [E] and craft a Miner Mk1 (glowing in Production)".to_string(), hint);
                }
                return ("Gather 14 Iron + 3 Copper Ingots to craft a Miner Mk1 in [E]".to_string(), hint);
            }
            if !f.any_electric_miner_powered() {
                if let Some(sel) = ctx.selected_pole {
                    let used = f.slots_used(sel);
                    let cap = f.pole_slots(sel).unwrap_or(4);
                    return (
                        "Aim at your Miner Mk1 and [Right-click] to connect it to power".to_string(),
                        format!("Pole selected ({used}/{cap} wired) — draws 5 kW once connected."),
                    );
                }
                return ("[Right-click] a nearby Power Pole, then [Right-click] your Miner Mk1".to_string(), hint);
            }
            ("First powered grid is running!".to_string(), hint)
        }
        4 => {
            if !f.has_electric_miner_on(COAL_ORE) {
                return (
                    "Place a Miner Mk1 on Coal (your generator uses coal)".to_string(),
                    "Move the generator, extend poles, or run a belt — full kit breakdown is in [Shift+H].".to_string(),
                );
            }
            let act = if ctx.selected_pole.is_some() {
                "Aim at your Coal Miner Mk1 and [Right-click] to wire it to power".to_string()
            } else {
                "Extend Power Poles and connect your Coal Miner Mk1 to power".to_string()
            };
            (act, hint)
        }
        5 | 6 => {
            let ore_name = if id == 5 { "Iron" } else { "Copper" };
            let ore_id = if id == 5 { IRON_ORE } else { COPPER_ORE };
            if !f.has_electric_miner_on(ore_id) {
                return (format!("Place a Miner Mk1 on the {ore_name} deposit"), hint);
            }
            let act = if ctx.selected_pole.is_some() {
                format!("Aim at your {ore_name} Miner Mk1 and [Right-click] to connect it")
            } else {
                format!("Connect your {ore_name} Miner Mk1 to a powered Power Pole")
            };
            (act, hint)
        }
        _ => {
            // Default: first incomplete objective (or remote collection prompt if pipeline requires collecting).
            if let Some(p) = pipes.iter().find(|p| p.remote_ready > 0 && p.backpack_ready < p.goal) {
                let what = item::name(if p.ingot_item != ItemId::NONE { p.ingot_item } else { p.raw_item });
                let where_txt = if p.remote_label.is_empty() { "storage" } else { p.remote_label };
                return (format!("Collect {what} from the {where_txt}"), hint);
            }
            let act = objs.iter().find(|o| !o.done).map_or_else(|| "Completed".to_string(), |o| o.label.to_string());
            (act, hint)
        }
    }
}
