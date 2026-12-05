//! Marking a group and copying it (the local player's hands, presentation only): in ghost mode Z marks one corner, Z at
//! the opposite corner copies what stands between them into the hand. The box is what is meant, not what was clicked: a
//! corner aimed at the floor is the cell standing on it, and the box grows up over what stands in it ([`GAP`]). Shift+Z
//! takes the aimed block itself and no growth (to copy a floor, or one storey). Enter copies a box the blueprint prompt
//! preset (`repeat.rs`). Held on a machine, Z copies its line instead (`line.rs`); the second Z copies once let go, and
//! held, the wheel resizes the box first (`sizing.rs`). Planting the copy is `stamp.rs`; outlines are appended to
//! `placement_box` (`api/hud.rs`).
//!
//! Copies arrive unnamed: the library shows them by what they are (`plan.rs` `title`) and keeps the newest [`RECENT`];
//! naming one keeps it for good.
//!
//! Invariant: two Z presses aimed at blocks always copy a box (once let go), whatever was marked before (a preset box is replaced by
//! the new first corner; Z at nothing clears it), and leaving ghost mode forgets a half-marked box. Play-tests found
//! players stuck when the same key cleared a box they could not see was there.

use super::code::{Bad, PREFIX};
use super::{bounds, clean_name, Blueprint, Library, MAX_BLUEPRINTS, MAX_SPAN};
use crate::math::{IVec3, Vec3};
use crate::{sound, Game};

/// Selection box outline colour (gold).
pub(super) const SELECT_GOLD: i32 = 0xffd166;
/// Box colour flags (`web/src/render/outlines.ts`): filled see-through; filled faintly; flat across an axis (1 x, 2 y,
/// 3 z, shifted by [`FLAT_SHIFT`]): a side of a box rather than a box.
pub(super) const FILLED: i32 = 0x100_0000;
pub(super) const FAINT: i32 = 0x200_0000;
pub(super) const FLAT_SHIFT: i32 = 26;
/// A box being marked: gold, faintly filled so its size reads among the machines.
pub(super) const SELECT_BOX: i32 = SELECT_GOLD | FAINT;
/// Empty layers the growing box steps over (a machine, air, then the belt above it).
const GAP: i32 = 1;
/// Unnamed copies kept.
const RECENT: usize = 12;

/// A marked corner: its cell, and whether it was taken exactly (Shift).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Corner {
    pub cell: IVec3,
    pub exact: bool,
}

/// The box marked so far and how many pieces it holds, kept while the aim does not move.
#[derive(Clone, Copy, Default)]
pub struct Marked {
    of: Option<(Corner, Corner)>,
    /// Counted again after this tick (a machine may have been built meanwhile).
    until: u64,
    lo: IVec3,
    hi: IVec3,
    pub pieces: usize,
}

/// Ticks a count is kept.
const RECOUNT: u64 = 60;
/// Ticks a note stands.
const NOTE_TICKS: u64 = 300;

impl Game {
    /// The corner Z would mark now.
    fn aimed_corner(&self, exact: bool) -> Option<Corner> {
        let h = self.target.filter(|_| self.ghost_mode)?;
        let on_top = h.normal == IVec3::new(0, 1, 0) && !exact && !self.sim.factory.occupies(h.block);
        Some(Corner { cell: if on_top { h.block + h.normal } else { h.block }, exact })
    }

    /// The box two corners mean.
    fn box_of(&self, a: Corner, b: Corner) -> (IVec3, IVec3) {
        let (lo, mut hi) = bounds([a.cell, b.cell].into_iter()).unwrap_or((a.cell, b.cell));
        let wide = (hi.x - lo.x).max(hi.z - lo.z) >= MAX_SPAN;
        if !a.exact && !b.exact && !wide {
            let mut empty = 0;
            for y in hi.y + 1..lo.y + MAX_SPAN {
                let full = (lo.x..=hi.x).any(|x| (lo.z..=hi.z).any(|z| self.sim.copyable(IVec3::new(x, y, z))));
                empty = if full { 0 } else { empty + 1 };
                if full {
                    hi.y = y;
                } else if empty > GAP {
                    break;
                }
            }
        }
        (lo, hi)
    }

    /// Counts what the box being marked holds, once a frame (`Game::update`).
    pub(crate) fn watch_marking(&mut self) {
        if self.sim.tick > self.library.note_until {
            self.library.note.clear();
        }
        let ends = self.library.corner.and_then(|a| Some((a, self.aimed_corner(a.exact)?)));
        let (now, was) = (self.sim.tick, &self.library.marked);
        let fresh = now < was.until;
        let (lo, hi) = match (ends, self.library.selection.filter(|_| self.library.sizing.is_some())) {
            (Some(ends), _) if fresh && was.of == Some(ends) => return,
            (Some(ends), _) => self.box_of(ends.0, ends.1),
            // The box Z holds, counted again as the wheel resizes it.
            (None, Some(span)) if fresh && was.of.is_none() && (was.lo, was.hi) == span => return,
            (None, Some(span)) => span,
            (None, None) => {
                self.library.marked = Marked::default();
                return;
            }
        };
        let wide = (hi.x - lo.x).max(hi.z - lo.z).max(hi.y - lo.y) >= MAX_SPAN;
        let pieces = if wide { 0 } else { self.sim.pieces_in(lo, hi).len() };
        self.library.marked = Marked { of: ends, until: now + RECOUNT, lo, hi, pieces };
    }

    /// Z: mark a corner, or copy the box to the other one; at nothing, drop what is marked; with a blueprint in hand, put
    /// it away. `exact` is Shift.
    pub(crate) fn mark_blueprint_corner(&mut self, exact: bool) {
        if !self.ghost_mode {
            return;
        }
        let aimed = self.aimed_corner(exact);
        let lib = &mut self.library;
        lib.note.clear();
        if lib.held.take().is_some() {
            return;
        }
        match (lib.corner.take(), aimed) {
            (Some(a), Some(b)) => {
                let (lo, hi) = self.box_of(a, b);
                self.hold_corners(lo, hi);
            }
            (None, Some(b)) => {
                lib.selection = None;
                lib.corner = Some(b);
                if !exact && self.sim.factory.occupies(b.cell) {
                    self.grip_line(b.cell);
                }
            }
            _ => lib.selection = None,
        }
    }

    /// Leaving ghost mode: forget a half-marked or preset box, so the next Z starts afresh.
    pub(crate) fn forget_blueprint_box(&mut self) {
        let lib = &mut self.library;
        (lib.corner, lib.selection, lib.sizing) = (None, None, None);
        lib.note.clear();
    }

    /// Ctrl+Z: clears a marked corner or box if there is one, else takes the last stamp back (`stamp.rs`). Returns what
    /// happened, for the player (nothing to say when the gold box just goes).
    pub(crate) fn undo_blueprint(&mut self) -> String {
        let lib = &self.library;
        let marked = (lib.corner.is_some() || lib.selection.is_some()) && lib.sizing.is_none();
        if self.ghost_mode && marked {
            self.forget_blueprint_box();
            return String::new();
        }
        self.undo_stamp()
    }

    /// Enter: copy the preset box and take the copy in hand.
    pub(crate) fn copy_blueprint(&mut self) {
        if let Some((lo, hi)) = self.library.selection.filter(|_| self.ghost_mode) {
            self.copy_box(lo, hi);
        }
    }

    pub(super) fn copy_box(&mut self, lo: IVec3, hi: IVec3) {
        self.take_copy(Blueprint::copy(&self.sim, lo, hi, String::new()));
    }

    /// Keeps a copy and takes it in hand, or says why there is none.
    pub(super) fn take_copy(&mut self, copy: Result<Blueprint, &'static str>) {
        match copy.and_then(|bp| self.library.keep(bp)) {
            Ok(i) => {
                self.library.hold(i);
                self.sounds.push(sound::PICKUP, 0, Vec3::new(0.0, -0.4, 0.0), 1.0);
            }
            Err(why) => self.library.say(why.into(), self.sim.tick),
        }
    }

    /// Outlines (7 numbers each), in ghost mode only: the box being marked or the preset one. Outside it a box can still
    /// be selected (the blueprint prompt presets one: `repeat.rs`), but drawing it left a gold box in the world that only
    /// B twice or a reload cleared.
    pub(crate) fn blueprint_boxes(&self) -> Vec<i32> {
        let lib = &self.library;
        let span = match (lib.selection, lib.corner, lib.marked.of) {
            _ if !self.ghost_mode => return Vec::new(),
            _ if lib.line.taken > 0 => return lib.line.boxes(),
            (Some(span), _, _) => return self.selected_boxes(span),
            (_, Some(_), Some(_)) => (lib.marked.lo, lib.marked.hi),
            (_, Some(a), _) => (a.cell, a.cell),
            _ => return self.stamp_box(),
        };
        let (lo, hi) = span;
        vec![lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, SELECT_BOX]
    }

    /// What the next Z or Enter does, for the host's controls panel (`web/src/ui/ghost-panel.ts`): 0 nothing marked, 1
    /// one corner marked, 2 a box preset, 3 a blueprint in hand, 4 a line being taken, 5 a box held to resize.
    pub(crate) fn ghost_stage_now(&self) -> u8 {
        let lib = &self.library;
        match (lib.held.is_some(), lib.selection.is_some(), lib.corner.is_some()) {
            _ if lib.line.taken > 0 => 4,
            _ if self.sizing_shown() => 5,
            _ if lib.sizing.is_some() => 1,
            (true, _, _) => 3,
            (_, true, _) => 2,
            (_, _, true) => 1,
            _ => 0,
        }
    }

    /// The ghost mode label while a blueprint is being marked or held (a title line, then what just happened); `None`
    /// otherwise. What it needs is the plan card's (`web/src/ui/plan-card.ts`).
    pub(crate) fn blueprint_label(&self) -> Option<String> {
        let lib = &self.library;
        let m = &lib.marked;
        let size = m.hi - m.lo + IVec3::new(1, 1, 1);
        let counted = format!("{} pieces · {} × {} × {}", m.pieces, size.x, size.y, size.z);
        let title = match (lib.held.and_then(|i| lib.list.get(i)), lib.selection, lib.corner) {
            _ if lib.line.taken > 0 => format!("{} pieces", lib.line.taken),
            _ if lib.sizing.is_some() => counted,
            (Some(bp), _, _) => bp.title(),
            (_, Some(_), _) => "Copy this group?".into(),
            (_, _, Some(_)) if m.pieces == 0 => "Aim at the opposite corner".into(),
            (_, _, Some(_)) => counted,
            _ if !lib.note.is_empty() => "Ghost mode".into(),
            _ => return None,
        };
        Some(if lib.note.is_empty() { title } else { format!("{title}\n{}", lib.note) })
    }
}

impl Library {
    /// Puts `note` under the label for a few seconds from tick `now`.
    pub(super) fn say(&mut self, note: String, now: u64) {
        self.note = note;
        self.note_until = now + NOTE_TICKS;
    }

    /// Adds `bp` (the same layout again is the one already here, named if it was not) and says where it is in the list.
    pub fn keep(&mut self, bp: Blueprint) -> Result<usize, &'static str> {
        if let Some(i) = self.list.iter().position(|b| b.id == bp.id) {
            if self.list[i].name.is_empty() && !bp.name.is_empty() {
                self.list[i].name = bp.name;
                self.version += 1;
            }
            return Ok(i);
        }
        let mut recent = self.list.iter().filter(|b| b.name.is_empty()).count();
        while bp.name.is_empty() && recent >= RECENT {
            let Some(oldest) = self.list.iter().position(|b| b.name.is_empty()) else { break };
            self.delete(oldest);
            recent -= 1;
        }
        if self.list.len() >= MAX_BLUEPRINTS {
            return Err("The blueprint library is full: delete one first");
        }
        self.list.push(bp);
        self.version += 1;
        Ok(self.list.len() - 1)
    }

    /// Adds every blueprint in `text` (pasted, with whatever stands around them) and says where the first one is in the
    /// list, or what is wrong in words for the player. `wanted`: the player asked for them, so an unnamed one gets a name
    /// and is kept.
    pub fn paste(&mut self, text: &str, wanted: bool) -> Result<usize, &'static str> {
        let mut first = Err(Bad::NotOne.words());
        for (at, _) in text.match_indices(PREFIX) {
            let mut one = Blueprint::from_text(&text[at..]).map_err(Bad::words);
            if let Some(bp) = one.as_mut().ok().filter(|bp| wanted && bp.name.is_empty()) {
                bp.name = clean_name(&bp.title());
            }
            let one = one.and_then(|bp| self.keep(bp));
            first = first.or(one);
        }
        first
    }

    /// Takes blueprint `i` in hand.
    pub fn hold(&mut self, i: usize) {
        self.held = (i < self.list.len()).then_some(i);
        self.turns = 0;
        (self.corner, self.selection, self.sizing) = (None, None, None);
        self.note.clear();
    }

    /// Renames blueprint `i` (an empty name is ignored).
    pub fn rename(&mut self, i: usize, name: &str) {
        let name = super::clean_name(name);
        if let Some(bp) = self.list.get_mut(i).filter(|_| !name.is_empty()) {
            bp.name = name;
            self.version += 1;
        }
    }

    /// Deletes blueprint `i`, keeping the one in hand if it was another.
    pub fn delete(&mut self, i: usize) {
        if i >= self.list.len() {
            return;
        }
        self.list.remove(i);
        self.held = match self.held {
            Some(h) if h == i => None,
            Some(h) if h > i => Some(h - 1),
            other => other,
        };
        self.version += 1;
    }
}
