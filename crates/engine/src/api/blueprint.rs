//! The blueprint library for the host (`web/src/ui/blueprints.ts`): the names to list, picking one up, renaming and
//! deleting, the keys' marking and copying, each one's text (to share, and what the host stores), the prompt offering a
//! blueprint when a machine is built again (`blueprint/`), and building plans and getting their parts.

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::blueprint;
use crate::plan_parts::PART_FIELDS;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// Z in ghost mode: mark a corner, copy the box to the other one into the hand, clear it when aimed at nothing, or
    /// put a held blueprint away. `exact` (Shift): just the blocks between the two aimed at.
    pub fn blueprint_mark(&mut self, exact: bool) {
        self.mark_blueprint_corner(exact);
    }

    /// Z, told each frame: held on a machine, it takes the line it is part of (`blueprint/line.rs`); let go after the
    /// second corner, it copies the box (`blueprint/sizing.rs`).
    pub fn set_marking(&mut self, on: bool) {
        self.hold_box(on);
        self.hold_line(on);
    }

    /// Ctrl+Z in ghost mode: clear a marked corner or box, else take the last stamp back. Returns what happened, for the
    /// player.
    pub fn blueprint_undo(&mut self) -> String {
        self.undo_blueprint()
    }

    /// Enter in ghost mode: copy the preset box.
    pub fn blueprint_copy_selection(&mut self) {
        self.copy_blueprint();
    }

    /// Where ghost mode's blueprint keys stand, for the controls panel: 0 nothing marked, 1 one corner marked, 2 a box
    /// selected (Enter copies), 3 a blueprint in hand, 4 a line being taken (Z let go copies it), 5 a box Z holds (the
    /// wheel resizes it, letting go copies it).
    pub fn ghost_stage(&self) -> u8 {
        self.ghost_stage_now()
    }

    /// Changes whenever the list does.
    pub fn blueprint_version(&self) -> u32 {
        self.library.version
    }

    /// One line per blueprint, tabs between: its id, how many pieces it holds, 1 when the player named it (an unnamed one
    /// is a recent copy, kept until newer ones push it out), and its name or what it is.
    pub fn blueprint_list(&self) -> String {
        let row = |b: &blueprint::Blueprint| {
            format!("{:x}\t{}\t{}\t{}", b.id, b.entries.len(), u8::from(!b.name.is_empty()), b.title())
        };
        self.library.list.iter().map(row).collect::<Vec<_>>().join("\n")
    }

    /// Blueprint `i` as text, to share and to store.
    pub fn blueprint_code(&self, i: u32) -> String {
        self.library.list.get(i as usize).map_or_else(String::new, |b| b.to_text())
    }

    /// Adds every blueprint in `text` (`wanted`: the player pasted it, so it is kept for good). Returns the first one's
    /// place in the list, or what is wrong with it in words.
    pub fn blueprint_paste(&mut self, text: &str, wanted: bool) -> String {
        self.library.paste(text, wanted).map_or_else(Into::into, |i| i.to_string())
    }

    /// Blueprint `i` seen from above for the library's picture: its box size (x, y, z), then
    /// `blueprint_plan_fields()` numbers per piece (`blueprint/plan.rs`). Empty when there is no such blueprint.
    pub fn blueprint_plan(&self, i: u32) -> Vec<i32> {
        self.library.list.get(i as usize).map_or_else(Vec::new, |b| b.plan())
    }

    pub fn blueprint_plan_fields(&self) -> u32 {
        blueprint::PLAN_FIELDS as u32
    }

    /// What building blueprint `i` takes, most needed first: `[item, count, carried]` per item (any
    /// Mk counts, unless plans are exact).
    pub fn blueprint_needs(&self, i: u32) -> Vec<u32> {
        let Some(bp) = self.library.list.get(i as usize) else { return Vec::new() };
        let carried = |it| self.carried_for(it);
        bp.needs(self.sim.ghosts.exact).iter().flat_map(|&(it, n)| [u32::from(it.0), n, carried(it)]).collect()
    }

    /// The blueprint in hand, or -1.
    pub fn blueprint_held(&self) -> i32 {
        self.library.held.map_or(-1, |i| i as i32)
    }

    /// Takes blueprint `i` in hand (turns ghost mode on); -1 or out of range puts it away. Nothing while
    /// research locks ghost mode.
    pub fn blueprint_hold(&mut self, i: i32) {
        let held = usize::try_from(i).ok().filter(|&i| i < self.library.list.len());
        if held.is_some() && !self.ghost_lock_note().is_empty() {
            return;
        }
        match held {
            Some(i) => {
                self.library.hold(i);
                self.ghost_mode = true;
            }
            None => self.library.held = None,
        }
    }

    pub fn blueprint_rename(&mut self, i: u32, name: &str) {
        self.library.rename(i as usize, name);
    }

    pub fn blueprint_delete(&mut self, i: u32) {
        self.library.delete(i as usize);
    }

    /// X, told each frame: held, it builds every ghost in reach (`ghost_build.rs`).
    pub fn set_building(&mut self, on: bool) {
        self.hold_build(on);
    }

    /// Whether the plan card shows.
    pub fn planning(&self) -> bool {
        self.planning_now()
    }

    /// The plan card's rows (`plan_parts.rs`), `plan_part_fields` numbers each: item, needed, carried, in boxes the
    /// personal drone reaches, on their way. `raw`: what the missing pieces take from the ground up.
    pub fn plan_parts(&self, raw: bool) -> Vec<u32> {
        self.part_rows(raw)
    }

    pub fn plan_part_fields(&self) -> u32 {
        PART_FIELDS as u32
    }

    /// What neither boxes in reach nor hands can give now, four numbers each: item, how many, then 1 and the machine that
    /// makes it, 2 and the tech to research, or 0 and 0 (the world has it).
    pub fn plan_short(&self) -> Vec<u32> {
        self.short_rows()
    }

    /// Y in ghost mode: fetch and craft the parts until there is nothing left to do, or stop.
    pub fn plan_gather(&mut self) {
        self.toggle_gather();
    }

    pub fn plan_gathering(&self) -> bool {
        self.gather.on
    }

    /// Whether plans are built with exactly the Mk they name (else any Mk will do): one switch for the world.
    pub fn plans_exact(&self) -> bool {
        self.sim.ghosts.exact
    }

    pub fn set_plans_exact(&mut self, on: bool) {
        self.act(Action::ExactPlans { on });
    }

    /// The tip offering a blueprint after the same machine was built a third time nearby (hint markup), or
    /// empty while there is none (`blueprint/repeat.rs`).
    pub fn blueprint_prompt(&self) -> String {
        self.repeat_prompt()
    }

    /// H on that tip: hides it.
    pub fn blueprint_prompt_dismiss(&mut self) {
        self.dismiss_repeat_prompt();
    }

    /// Takes over the blueprints a world kept before 0.19; false when the bytes are damaged.
    pub fn blueprint_import(&mut self, bytes: &[u8]) -> bool {
        let Some(list) = blueprint::import(bytes) else { return false };
        list.into_iter().all(|bp| self.library.keep(bp).is_ok())
    }
}
