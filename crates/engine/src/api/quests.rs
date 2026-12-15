//! JS API for early-game quests and resource-processing pipelines (`quests/`): read-only queries for the HUD
//! quest tracker (`web/src/ui/quest-hud.ts`), resume card (`web/src/ui/home.ts`), and Quest Journal
//! (`web/src/ui/quest-journal.ts`).
//!
//! Owns: formatting evaluated `QuestSnap` records as compact tab-separated lines across the wasm boundary,
//! surfacing optional side-quest offers (dusk or underground descent), and detecting pit-trapped players.
//! Invariants: pure read-only queries except `set_tracked_quest` (presentation-only, never mutates `Sim`).
//! To extend: append fields to the line format in `quest_snapshot` and mirror the parser in `web/src/ui/quest-model.ts`.

use std::fmt::Write;

use wasm_bindgen::prelude::*;

use crate::block::{self, COPPER_ORE};
use crate::daytime::sun_time;
use crate::factory::DIRS;
use crate::math::IVec3;
use crate::prospect::READING_SCAN;
use crate::quests::{
    evaluate_quest, quest_completed_live, quest_goal_for, EvalContext, CHAPTERS, QUESTS, TORCH_QUEST_ID,
};
use crate::worldgen::compass;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// Total number of early-game quests.
    pub fn quest_count(&self) -> u32 {
        QUESTS.len() as u32
    }

    /// Number of quest chapters.
    pub fn quest_chapter_count(&self) -> u32 {
        CHAPTERS.len() as u32
    }

    /// Chapter `chapter` metadata as `"title\tsubtitle\taccent"`.
    pub fn quest_chapter_meta(&self, chapter: u32) -> String {
        let Some(c) = CHAPTERS.get(chapter as usize) else { return String::new() };
        format!("{}\t{}\t{}", c.title, c.subtitle, c.accent)
    }

    /// Sets which quest is currently tracked/pinned on the HUD (`-1` for none) so map markers, floating prompts,
    /// and build-menu highlights follow the same destination. Presentation only; never saved in `Sim`.
    pub fn set_tracked_quest(&mut self, id: i32) {
        self.tracked_quest = (id >= 0 && (id as usize) < QUESTS.len()).then_some(id as usize);
    }

    /// True if quest `id` is completed (saved in the world or satisfied live).
    pub fn quest_is_done(&self, id: u32) -> bool {
        let idx = id as usize;
        if idx >= QUESTS.len() {
            return false;
        }
        let ctx = self.quest_ctx();
        self.sim.quests.is_done(idx) || quest_completed_live(idx, &ctx)
    }

    /// Number of early-game quests completed so far.
    pub fn quest_completed_count(&self) -> u32 {
        (0..QUESTS.len() as u32).filter(|&i| self.quest_is_done(i)).count() as u32
    }

    /// First incomplete main quest index (`-1` when all main quests are done). Never silently overrides with a side
    /// quest so pinning or tracking a main destination stays consistent across dusk.
    pub fn quest_recommended(&self) -> i32 {
        (0..QUESTS.len() as u32)
            .filter(|&i| i as usize != TORCH_QUEST_ID)
            .find(|&i| !self.quest_is_done(i))
            .map_or(-1, |i| i as i32)
    }

    /// Optional side quest to offer as a non-intrusive banner (`TORCH_QUEST_ID` on first dusk/night OR first descent
    /// underground when torches are still unlearned, else `-1`).
    pub fn quest_side_offer(&self) -> i32 {
        if self.is_creative() || self.quest_is_done(TORCH_QUEST_ID as u32) {
            return -1;
        }
        let s = sun_time(self.sim.tick);
        if s >= 0.65 || s < 0.25 || self.is_underground() {
            return TORCH_QUEST_ID as i32;
        }
        -1
    }

    /// True if the player is currently near the starter workers' hut (within 18 blocks), used to keep optional
    /// home & food lessons local to the hut instead of competing with factory goals across the map.
    pub fn near_starter_hut(&self) -> bool {
        let Some(hut) = self.sim.opening.and_then(|o| o.hut) else { return false };
        let p = self.body().pos;
        let dx = p.x - (hut.bunk.x as f64 + 0.5);
        let dz = p.z - (hut.bunk.z as f64 + 0.5);
        dx * dx + dz * dz <= 18.0 * 18.0
    }

    /// Contextual rescue hint if the player dug into a steep/narrow pit and cannot jump out directly; empty otherwise.
    pub fn shaft_rescue_tip(&self) -> String {
        if self.is_creative() || self.body().flying {
            return String::new();
        }
        let p = self.body().pos.floor();
        let surface = self.sim.world.generator().height_at(p.x, p.z);
        if surface - p.y < 3 {
            return String::new();
        }
        let solid = |c: IVec3| self.sim.world.get_block(c).is_some_and(|b| block::SOLID[b as usize]);
        let walled_sides = DIRS
            .iter()
            .filter(|&&d| solid(p + d) && (solid(p + d + IVec3::new(0, 1, 0)) || solid(p + d + IVec3::new(0, 2, 0))))
            .count();
        if walled_sides < 3 {
            return String::new();
        }
        "Climbing out: look straight down, press [Space] to jump, and [Right-click] to place solid blocks \
         (dirt, stone, or planks — not leaves) underfoot, or dig a stepped staircase back up."
            .to_string()
    }

    /// Monotonic-ish change token so UI redraws only when inventory, factory layout, research, scans, pole selection,
    /// or half-second ticks advance.
    pub fn quest_version(&self) -> u32 {
        let inv = self.inventory().version;
        let lay = self.sim.factory.layout_gen as u32;
        let done = self.sim.quests.done as u32 ^ (self.sim.quests.done >> 32) as u32;
        let half_sec = (self.sim.tick / 30) as u32;
        let pole = self.selected_pole().map_or(0u32, |p| (p.x ^ (p.y << 4) ^ (p.z << 8)) as u32);
        inv.wrapping_mul(31)
            .wrapping_add(lay.wrapping_mul(17))
            .wrapping_add(self.prospect.seq.wrapping_mul(13))
            .wrapping_add(done.wrapping_mul(7))
            .wrapping_add(pole.wrapping_mul(3))
            .wrapping_add(half_sec)
    }

    /// Evaluated live snapshot of quest `id` as structured tab-separated lines (`M`, `A`, `P`, `O`).
    pub fn quest_snapshot(&self, id: u32) -> String {
        let idx = id as usize;
        let ctx = self.quest_ctx();
        let Some(snap) = evaluate_quest(idx, &ctx) else {
            return String::new();
        };
        let mut out = String::with_capacity(640);
        let unlocks: Vec<String> = snap.unlocks.iter().map(|u| u.0.to_string()).collect();
        let _ = writeln!(
            out,
            "M\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            snap.id,
            snap.chapter,
            snap.icon.0,
            u8::from(snap.done),
            snap.title,
            snap.subtitle,
            snap.blurb,
            unlocks.join(",")
        );
        let bearing = if !snap.done {
            quest_goal_for(idx, &ctx, &snap.pipelines).map_or_else(String::new, |(cell, block)| {
                let eye = self.body().eye();
                let (dx, dz) = (cell.x - eye.x.floor() as i32, cell.z - eye.z.floor() as i32);
                let far = ((dx * dx + dz * dz) as f64).sqrt().round() as i32;
                let dest = block::def(block).name;
                if far <= 4 {
                    format!("{dest} right here")
                } else {
                    format!("{dest} · {far}m {}", compass(dx, dz))
                }
            })
        } else {
            String::new()
        };
        let _ = writeln!(out, "A\t{}\t{}\t{}", snap.next_action, snap.context_hint, bearing);
        for p in &snap.pipelines {
            let parts: Vec<String> =
                p.parts.iter().map(|pt| format!("{}:{}:{}", pt.item.0, pt.have, pt.need)).collect();
            let targets: Vec<String> =
                p.targets.iter().map(|t| format!("{}:{}:{}", t.item.0, t.have, t.need)).collect();
            let _ = writeln!(
                out,
                "P\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                p.label,
                p.goal,
                p.built_units,
                p.parts_units,
                p.ingot_units,
                p.raw_units,
                p.raw_item.0,
                p.raw_have,
                p.ingot_item.0,
                p.ingot_have,
                parts.join(","),
                targets.join(","),
                p.action_hint,
                p.backpack_ready,
                p.remote_ready,
            );
        }
        for o in &snap.objectives {
            let _ = writeln!(out, "O\t{}\t{}\t{}\t{}\t{}", o.cur, o.target, u8::from(o.done), o.icon.0, o.label);
        }
        out
    }
}

impl Game {
    /// True if the local player has completed at least one ore scan with a scanner this session.
    fn did_scan(&self) -> bool {
        self.prospect.seq > 0 && self.prospect.kind == READING_SCAN
    }

    /// True if the player has descended at least 3 blocks below surface ground (triggers underground lighting offer).
    fn is_underground(&self) -> bool {
        let p = self.body().pos.floor();
        let surface = self.sim.world.generator().height_at(p.x, p.z);
        surface - p.y >= 3
    }

    /// Cached starter copper patch coordinate for quest guidance & map destinations.
    pub(crate) fn starter_copper_patch(&self) -> Option<IVec3> {
        *self.copper_patch.get_or_init(|| self.sim.world.generator().starter_patch(COPPER_ORE))
    }

    /// Builds a read-only `EvalContext` for the local player.
    pub(crate) fn quest_ctx(&self) -> EvalContext<'_> {
        EvalContext {
            inv: self.inventory(),
            factory: &self.sim.factory,
            codex: &self.sim.codex,
            opening: self.sim.opening,
            quests: self.sim.quests,
            gear_works: self.sim.settlements.gear_works(),
            scanned: self.did_scan(),
            player_pos: self.body().pos.floor(),
            selected_pole: self.selected_pole(),
            copper_patch: self.starter_copper_patch(),
        }
    }
}
