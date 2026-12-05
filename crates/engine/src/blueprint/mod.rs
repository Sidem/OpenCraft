//! Blueprints: a copied arrangement of machines and building blocks that can be stamped down again as ghosts
//! (`ghosts.rs`). The data lives here; `capture.rs` reads it off the world, `code.rs` is its text (what players share and
//! the browser stores), `old.rs` reads the notes worlds kept before 0.19. The player's hands: `hands.rs` (marking a box and
//! copying), `sizing.rs` (resizing it first), `line.rs` (a whole line with one key), `stamp.rs` (planting the one in hand,
//! undo). The wasm methods the panels call are `api/blueprint.rs`.
//!
//! Blueprints are the player's own notes: not core state, not in the world save, one library for all worlds. The host
//! keeps each one's text (`web/src/save/blueprint-store.ts`).
//!
//! A piece carries how it was set up (`factory::Setup`: recipe, filter, wires, shape), so what is built runs as the
//! original does. Turning a blueprint turns each piece's facing and setups too.
//!
//! Invariants: at most [`MAX_ENTRIES`] pieces in a box of at most [`MAX_SPAN`] across, every piece's anchor inside it and
//! one to a cell; at most [`MAX_BLUEPRINTS`]; names of at most [`MAX_NAME`] characters without control characters.

pub(crate) mod capture;
mod code;
mod hands;
mod line;
mod old;
mod plan;
mod repeat;
mod sizing;
pub(crate) mod stamp;

pub use old::import;
pub use plan::PLAN_FIELDS;
/// How near earlier copies count, which the walk-through (`blueprint_lesson.rs`) also uses to know it was left.
pub(crate) use repeat::RANGE as GROUP_RANGE;
#[cfg(test)]
mod tests;

use crate::block::BlockId;
use crate::factory::Setup;
use crate::ghosts::Ghost;
use crate::math::IVec3;

pub const MAX_ENTRIES: usize = 2048;
pub const MAX_BLUEPRINTS: usize = 500;
pub const MAX_NAME: usize = 32;
/// The most cells a copied box spans along an axis.
pub const MAX_SPAN: i32 = 48;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    /// From the box's lowest corner.
    pub off: IVec3,
    pub block: BlockId,
    pub facing: u8,
    pub tier: u8,
    /// How it was set up, in the order to apply it.
    pub setup: Vec<Setup>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Blueprint {
    /// Names the layout, whatever it is called: the same copy twice is one blueprint (`code.rs` `layout_id`).
    pub id: u64,
    pub name: String,
    /// The box's size in cells.
    pub size: IVec3,
    pub entries: Vec<Entry>,
}

/// The player's blueprints and what the hands are doing with them (`hands.rs`, `stamp.rs`).
#[derive(Default)]
pub struct Library {
    pub list: Vec<Blueprint>,
    /// The blueprint in hand (stamped by the use button in ghost mode) and its quarter turns.
    pub held: Option<usize>,
    pub turns: u8,
    /// The first corner marked, and the selected box (lowest and highest cell) once there is one.
    pub corner: Option<hands::Corner>,
    pub selection: Option<(IVec3, IVec3)>,
    /// Z is down at the second corner, and from this tick on the box shows it can be resized (at once after a wheel step):
    /// the selection is copied when Z is let go, the wheel resizes it (`sizing.rs`).
    pub(crate) sizing: Option<u64>,
    /// What the last mark, copy or stamp did, for the label, and the tick it goes (`say`).
    pub note: String,
    pub(crate) note_until: u64,
    /// Changes whenever the list does, so the host knows to save and redraw.
    pub version: u32,
    /// The line being taken, the box being marked, and the ghosts on their way out.
    pub(crate) line: line::Line,
    pub(crate) marked: hands::Marked,
    pub(crate) stamps: stamp::Stamps,
    /// The prompt offering a blueprint when a machine is built again (`repeat.rs`).
    pub repeat: repeat::Repeat,
}

impl Entry {
    pub fn ghost_at(&self, origin: IVec3) -> Ghost {
        Ghost { pos: origin + self.off, block: self.block, facing: self.facing, tier: self.tier }
    }
}

impl Blueprint {
    pub(crate) fn new(name: String, size: IVec3, entries: Vec<Entry>) -> Blueprint {
        let mut bp = Blueprint { id: 0, name, size, entries };
        bp.id = bp.layout_id();
        bp
    }

    /// A blueprint of `pieces` (their `off` still the world's cells), its box trimmed to them. `Err` says why not.
    fn of(mut pieces: Vec<Entry>, name: String) -> Result<Blueprint, &'static str> {
        let cells = pieces.iter().flat_map(|e| e.ghost_at(IVec3::ZERO).cells());
        let Some((lo, hi)) = bounds(cells) else { return Err("Nothing to copy there") };
        let size = hi - lo + IVec3::new(1, 1, 1);
        if size.x.max(size.y).max(size.z) > MAX_SPAN {
            return Err("That is too wide for one blueprint");
        }
        if pieces.len() > MAX_ENTRIES {
            return Err("That is too many pieces for one blueprint");
        }
        pieces.iter_mut().for_each(|e| e.off = e.off - lo);
        Ok(Blueprint::new(name, size, pieces))
    }

    /// The box's size after `turns` quarter turns.
    pub fn turned_size(&self, turns: u8) -> IVec3 {
        let IVec3 { x, y, z } = self.size;
        if turns.is_multiple_of(2) {
            self.size
        } else {
            IVec3::new(z, y, x)
        }
    }

    /// The box size and entries after `turns` quarter turns (clockwise seen from above is facing + 1).
    pub fn turned(&self, turns: u8) -> (IVec3, Vec<Entry>) {
        let mut size = self.size;
        let mut entries = self.entries.clone();
        for _ in 0..turns % 4 {
            for e in &mut entries {
                e.off = IVec3::new(size.z - 1 - e.off.z, e.off.y, e.off.x);
                // A belt's bend rides in the upper bits and is relative to its heading, so it stays.
                if capture::turns(e.block) {
                    e.facing = (e.facing & !3) | ((e.facing + 1) & 3);
                }
                e.setup.iter_mut().for_each(|s| *s = s.turned());
            }
            size = IVec3::new(size.z, size.y, size.x);
        }
        (size, entries)
    }

    /// The ghosts that stamping it with its lowest corner at `origin` plants.
    pub fn ghosts_at(&self, origin: IVec3, turns: u8) -> Vec<Ghost> {
        self.turned(turns).1.iter().map(|e| e.ghost_at(origin)).collect()
    }
}

/// The lowest and highest of `cells`.
fn bounds(cells: impl Iterator<Item = IVec3>) -> Option<(IVec3, IVec3)> {
    cells.fold(None, |b, c| {
        let (lo, hi) = b.unwrap_or((c, c));
        Some((
            IVec3::new(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(c.z)),
            IVec3::new(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(c.z)),
        ))
    })
}

/// A name the panel and label can show: no control characters, at most [`MAX_NAME`] characters.
pub fn clean_name(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect::<String>().trim().to_string()
}
