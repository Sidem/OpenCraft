//! Early-game quests and resource-processing pipeline tracking (`quests/`).
//!
//! Owns: monotonic world completion bits (`Quests::done`, deterministic core state saved since `SAVE_VERSION` 126),
//! chapter metadata, rational resource-pipeline stage evaluation (raw ore -> smelted ingots -> optional parts ->
//! built machines/items) with backpack vs. remote stock distinction, and live quest snapshots (`api/quests.rs`).
//!
//! Invariants: bits `0..56` track completed quests and bits `56..64` track monotonic quest-milestone flags (e.g.
//! torch placed, torch held in left hand); bits only ever turn on (`Sim::step_quests` / `Quests::note_events`).
//! Pipeline math never overflows or regresses when smelting ore, crafting intermediate parts, or building targets,
//! never counts committed fuel slots as gatherable stock, and only reports "Ready in [E]" when the backpack passes
//! the actual craft check.
//! To extend: append a new `QuestDef` to `QUESTS` in `defs.rs` (append-only: saved bits index `QUESTS`).

mod defs;
mod eval;
mod guide;
#[cfg(test)]
mod tests;

pub use defs::{CHAPTERS, QUESTS, TORCH_QUEST_ID};
#[cfg(test)]
pub use defs::{FIRST_GRID_CRAFT_ID, FIRST_GRID_GATHER_ID};
pub use eval::{evaluate_quest, guide_craft_for_quest, quest_completed_live, quest_goal_for, EvalContext};

use crate::block::{TORCH, WALL_TORCH_E, WALL_TORCH_N, WALL_TORCH_S, WALL_TORCH_W};
use crate::bytes::{ByteReader, ByteWriter};
use crate::item::{self, ItemId};
use crate::math::IVec3;
use crate::sim::{Sim, SimEvent};

/// Monotonic progress flags packed into the top byte of `Quests::done` (zero extra save bytes).
pub const FLAG_TORCH_PLACED: u64 = 1u64 << 56;
pub const FLAG_TORCH_OFFHAND: u64 = 1u64 << 57;

/// World-wide completed quest bitset and progress flags (core state, saved from `SAVE_VERSION` 126).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Quests {
    /// Bits `0..56`: bit `i` is set once `QUESTS[i]` has been completed. Bits `56..64`: `FLAG_*` progress bits.
    pub done: u64,
}

impl Quests {
    pub fn is_done(&self, id: usize) -> bool {
        id < 56 && (self.done & (1u64 << id)) != 0
    }

    pub fn mark(&mut self, id: usize) {
        if id < 56 {
            self.done |= 1u64 << id;
        }
    }

    pub fn has_flag(&self, flag: u64) -> bool {
        (self.done & flag) != 0
    }

    /// Records quest-relevant core events (such as placing a floor or wall torch).
    pub fn note_events(&mut self, events: &[SimEvent]) {
        for e in events {
            if let SimEvent::BlockPlaced { block, .. } = *e {
                if matches!(block, TORCH | WALL_TORCH_N | WALL_TORCH_E | WALL_TORCH_S | WALL_TORCH_W) {
                    self.done |= FLAG_TORCH_PLACED;
                }
            }
        }
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.u64(self.done);
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Quests> {
        Some(Quests { done: r.u64()? })
    }
}

/// Chapter grouping for the Quest Journal tabs and HUD color stripe.
#[derive(Clone, Copy)]
pub struct ChapterInfo {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub accent: &'static str,
}

/// One intermediate part credited if already in stock (hand-crafting auto-makes these from ingots).
#[derive(Clone, Copy)]
pub struct PartSpec {
    pub item: ItemId,
    /// Maximum quantity of this part that can contribute across the pipeline's full goal.
    pub max_total: u32,
    /// Raw ore weight numerator per part item.
    pub ore_num: u32,
    /// Raw ore weight denominator per part item.
    pub ore_den: u32,
}

/// One final item or machine funded by a resource pipeline (rational `raw_num / raw_den` per unit, e.g. `1/2` copper
/// per Power Pole since 2 poles cost 1 copper ingot).
#[derive(Clone, Copy)]
pub struct TargetSpec {
    pub item: ItemId,
    pub need: u32,
    pub raw_num: u32,
    pub raw_den: u32,
}

/// Static description of a resource pipeline (`raw -> ingot -> optional parts -> built targets`).
#[derive(Clone, Copy)]
pub struct PipelineSpec {
    pub label: &'static str,
    pub raw_item: ItemId,
    /// `ItemId::NONE` for direct non-smelted materials (e.g. Stone, Sticks).
    pub ingot_item: ItemId,
    pub parts: &'static [PartSpec],
    pub targets: &'static [TargetSpec],
}

/// Evaluated live stage counts for one part or target inside a pipeline snapshot.
pub struct ItemCountSnap {
    pub item: ItemId,
    pub have: u32,
    pub need: u32,
}

/// Evaluated live breakdown of a resource pipeline for rendering segmented bars and stage flow strips.
pub struct PipelineSnap {
    pub label: &'static str,
    pub goal: u32,
    /// Raw-equivalent units already locked into built/crafted final items (emerald).
    pub built_units: u32,
    /// Raw-equivalent units already held as intermediate parts (cyan, credited if present).
    pub parts_units: u32,
    /// Raw-equivalent units currently smelted into ingots (gold).
    pub ingot_units: u32,
    /// Raw-equivalent units currently held as raw ore/material (warm orange).
    pub raw_units: u32,
    /// Ready-to-craft units available right now in the player's backpack + built targets (`<= ready_to_craft()`).
    pub backpack_ready: u32,
    /// Ready-to-craft units sitting remotely in storage boxes or machine outputs (`ready_to_craft() - backpack_ready`).
    pub remote_ready: u32,
    /// Nearest remote container holding the limiting ready input, if collection is needed before crafting.
    pub remote_pos: Option<IVec3>,
    pub remote_label: &'static str,
    pub raw_item: ItemId,
    pub raw_have: u32,
    pub ingot_item: ItemId,
    pub ingot_have: u32,
    pub parts: Vec<ItemCountSnap>,
    pub targets: Vec<ItemCountSnap>,
    pub action_hint: String,
}

impl PipelineSnap {
    /// Total acquired raw-equivalent units across every stage (`<= goal`).
    pub fn total(&self) -> u32 {
        self.built_units + self.parts_units + self.ingot_units + self.raw_units
    }

    /// Units ready for hand crafting globally (smelted ingots + any existing parts + already built targets), or for
    /// non-smelted materials (e.g. Stone, Sticks), stock + built targets.
    pub fn ready_to_craft(&self) -> u32 {
        if self.ingot_item == ItemId::NONE {
            self.total()
        } else {
            self.built_units + self.parts_units + self.ingot_units
        }
    }
}

/// One concrete checklist objective inside a quest.
pub struct ObjectiveSnap {
    pub label: &'static str,
    pub cur: u32,
    pub target: u32,
    pub done: bool,
    pub icon: ItemId,
}

/// Full evaluated snapshot of one quest for the HUD card, resume card, and Quest Journal.
pub struct QuestSnap {
    pub id: usize,
    pub chapter: u8,
    pub icon: ItemId,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub blurb: &'static str,
    /// Live single-line next action for the compact HUD card and resume screen.
    pub next_action: String,
    /// Optional concise contextual hint (bearing, fuel reminder, wiring count, or backup note).
    pub context_hint: String,
    pub done: bool,
    pub unlocks: &'static [ItemId],
    pub pipelines: Vec<PipelineSnap>,
    pub objectives: Vec<ObjectiveSnap>,
}

/// Inputs to `eval_pipeline`: backpack vs. remote stock, built target counts, remote container lookup, and live craft check.
pub(crate) struct PipeEval<'a> {
    pub backpack: &'a dyn Fn(ItemId) -> u32,
    pub remote: &'a dyn Fn(ItemId) -> u32,
    pub target_have: &'a dyn Fn(ItemId) -> u32,
    pub remote_source: &'a dyn Fn(ItemId) -> Option<(IVec3, &'static str)>,
    /// True only when the actual `[E]` craft check succeeds for at least one unbuilt target right now.
    pub can_craft_now: bool,
}

/// Evaluates `spec` against backpack stock, non-fuel remote stock, and built targets.
/// Guarantees `built + parts + ingots + raw <= goal`, smooth non-regressing transitions across smelting & building,
/// no double-counting when moving items, and "Ready in [E]" only when the backpack passes the real craft check.
pub(crate) fn eval_pipeline(spec: &PipelineSpec, ev: &PipeEval<'_>) -> PipelineSnap {
    let mut goal = 0u32;
    let mut built_units = 0u32;
    let mut targets = Vec::with_capacity(spec.targets.len());
    for t in spec.targets {
        let den = t.raw_den.max(1);
        goal = goal.saturating_add(t.need.saturating_mul(t.raw_num) / den);
        let have = (ev.target_have)(t.item);
        let built_n = have.min(t.need);
        built_units = built_units.saturating_add(built_n.saturating_mul(t.raw_num) / den);
        targets.push(ItemCountSnap { item: t.item, have, need: t.need });
    }
    let budget = goal.saturating_sub(built_units);

    let total_of = |it: ItemId| (ev.backpack)(it).saturating_add((ev.remote)(it));

    let mut parts_snaps = Vec::with_capacity(spec.parts.len());
    let mut parts_units = 0u32;
    let mut bp_parts = 0u32;
    for p in spec.parts {
        let have = total_of(p.item);
        let useful = have.min(p.max_total);
        let equiv = useful.saturating_mul(p.ore_num) / p.ore_den.max(1);
        parts_units = parts_units.saturating_add(equiv);
        let bp_useful = (ev.backpack)(p.item).min(p.max_total);
        bp_parts = bp_parts.saturating_add(bp_useful.saturating_mul(p.ore_num) / p.ore_den.max(1));
        parts_snaps.push(ItemCountSnap { item: p.item, have, need: p.max_total });
    }
    parts_units = parts_units.min(budget);
    bp_parts = bp_parts.min(budget);

    let after_parts = budget.saturating_sub(parts_units);
    let ingot_have = if spec.ingot_item != ItemId::NONE { total_of(spec.ingot_item) } else { 0 };
    let ingot_units = ingot_have.min(after_parts);

    let after_ingots = after_parts.saturating_sub(ingot_units);
    let raw_have = total_of(spec.raw_item);
    let raw_units = raw_have.min(after_ingots);

    let ready_item = if spec.ingot_item != ItemId::NONE { spec.ingot_item } else { spec.raw_item };
    let bp_ready_raw = if spec.ingot_item != ItemId::NONE {
        built_units.saturating_add(bp_parts).saturating_add((ev.backpack)(spec.ingot_item))
    } else {
        built_units.saturating_add((ev.backpack)(spec.raw_item))
    };
    let global_ready = if spec.ingot_item != ItemId::NONE {
        built_units + parts_units + ingot_units
    } else {
        built_units + parts_units + ingot_units + raw_units
    };
    let backpack_ready = bp_ready_raw.min(global_ready).min(goal);
    let remote_ready = global_ready.saturating_sub(backpack_ready);

    let (remote_pos, remote_label) = if remote_ready > 0 {
        (ev.remote_source)(ready_item)
            .or_else(|| spec.parts.iter().find_map(|p| (ev.remote_source)(p.item)))
            .map_or((None, ""), |(pos, lbl)| (Some(pos), lbl))
    } else {
        (None, "")
    };

    let total = built_units + parts_units + ingot_units + raw_units;
    let missing = goal.saturating_sub(total);
    let action_hint = if built_units >= goal {
        "Built".to_string()
    } else if missing > 0 {
        if spec.ingot_item != ItemId::NONE {
            format!("Mine {missing} ore")
        } else {
            format!("Gather {missing} more")
        }
    } else if raw_units > 0 && spec.ingot_item != ItemId::NONE {
        format!("Smelt {raw_units} ore")
    } else if remote_ready > 0 {
        let what = item::name(ready_item);
        if remote_label.is_empty() {
            format!("Collect {what}")
        } else {
            format!("Collect {what} from {remote_label}")
        }
    } else if ev.can_craft_now {
        "Ready in [E]".to_string()
    } else {
        "In backpack".to_string()
    };

    PipelineSnap {
        label: spec.label,
        goal,
        built_units,
        parts_units,
        ingot_units,
        raw_units,
        backpack_ready,
        remote_ready,
        remote_pos,
        remote_label,
        raw_item: spec.raw_item,
        raw_have,
        ingot_item: spec.ingot_item,
        ingot_have,
        parts: parts_snaps,
        targets,
        action_hint,
    }
}

impl Sim {
    /// Updates deterministic world quest completion bits and progress flags from every player and the factory.
    /// Called once a second from `Sim::step_tips`.
    pub(crate) fn step_quests(&mut self) {
        if self.players.iter().flatten().any(|p| p.inventory.offhand.item == ItemId::block(TORCH)) {
            self.quests.done |= FLAG_TORCH_OFFHAND;
        }
        let gear_works = self.settlements.gear_works();
        for id in 0..QUESTS.len() {
            if self.quests.is_done(id) {
                continue;
            }
            let met = self.players.iter().flatten().any(|p| {
                let ctx = EvalContext {
                    inv: &p.inventory,
                    factory: &self.factory,
                    codex: &self.codex,
                    opening: self.opening,
                    quests: self.quests,
                    gear_works,
                    scanned: false,
                    player_pos: IVec3::ZERO,
                    selected_pole: None,
                    copper_patch: None,
                };
                quest_completed_live(id, &ctx)
            });
            if met {
                self.quests.mark(id);
            }
        }
    }
}
