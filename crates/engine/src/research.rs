//! Research: the tech tree ([`TECHS`], data) and the world's progress through it ([`Research`], core
//! state shared by every player; the factory owns it, saves and hashes it). Labs (`factory/lab.rs`)
//! do the work: each unit of a tech uses one of each of its science packs and `seconds` of lab time
//! at full power. A finished tech unlocks what it lists ([`Unlock`]: hand recipes, machine recipes);
//! anything no tech lists is available from the start.
//!
//! Invariants: progress never exceeds a tech's units; `current` is `None` or a tech that is available
//! (every prerequisite done) and not done; the queue of techs after it is in `queue.rs`.
//!
//! To add a tech: append a row to `TECHS` (saves store progress by index, so never reorder), naming
//! its prerequisites by index. A new science pack: an item, a hand recipe, and an entry in `PACKS`.
//! A new kind of unlock: an `Unlock` variant (features arrive with their first use), its arm in
//! `Unlock::item` and in the lint (`tests.rs`). A tier item's hand recipe is locked like its upgrade.

mod blue;
mod bonus;
mod gold_sky;
pub mod ids;
mod later;
pub(crate) mod migrate;
mod queue;
mod red_green;
mod rings;
mod techs;
mod violet;

pub use bonus::{is_bonus, Bonus};
pub use queue::MAX_QUEUE;
pub use rings::{
    is_deed, pack_part_techs, pack_recipe_ring, ring_required, Deed, Ring, Wedge, BELT_DEED_TARGET, RING_COUNT,
};
pub use techs::TECHS;

/// Whether `tech` can be researched only in an AI lab (compute-only endless techs).
pub fn needs_ai_lab(tech: u8) -> bool {
    is_bonus(tech)
}

use crate::block::BlockId;
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::tiers;
use crate::item::{ItemId, BLUE_PACK, GOLD_PACK, GREEN_PACK, RED_PACK, VIOLET_PACK};
use crate::perks::Stat;
use crate::recipes::{Category, MACHINE_RECIPES};
/// Something a finished tech makes possible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unlock {
    /// Crafting this item by hand.
    Recipe(ItemId),
    /// A machine recipe, by `MACHINE_RECIPES` index.
    MachineRecipe(u16),
    /// Upgrading a tiered family (its block) to a tier with kits, and crafting that tier's item.
    Upgrade(BlockId, u8),
    /// An endless bonus to one kind of work (`bonus.rs`): the tech is repeated, never done in play.
    Bonus(Bonus),
    /// A tool or view the player gets (`Feature`).
    Feature(Feature),
    /// One tier (1, 2, ...) of a player's own rate; `perks::player_bonus` adds up the finished tiers.
    #[allow(dead_code)]
    Perk(Stat, u8),
}

/// What a `Unlock::Feature` switches on; the code that offers it asks `Research::has`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feature {
    /// Belt lines route themselves to a machine and plan as ghosts in ghost mode (`belt_line/route.rs`).
    AutoRoute,
    /// The maps guess where ore lies from the stained soil seen (`survey.rs`).
    AiSurvey,
    /// Ghost mode (B) and blueprints: planning for construction drones (`ghost_mode.rs`).
    GhostMode,
    /// The fishing grounds on the map (`api/fish.rs`, `FISH-HAND`).
    FishingGrounds,
}

impl Unlock {
    /// The item the research screen shows for it.
    pub fn item(self) -> ItemId {
        match self {
            Unlock::Recipe(item) => item,
            Unlock::MachineRecipe(i) => MACHINE_RECIPES.get(i as usize).map_or(ItemId::NONE, |r| r.main().0),
            Unlock::Upgrade(block, tier) => tiers::item_of(block, tier).unwrap_or(ItemId::NONE),
            Unlock::Bonus(_) | Unlock::Feature(_) | Unlock::Perk(..) => ItemId::NONE,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Tech {
    pub name: &'static str,
    /// One line for the research screen.
    pub blurb: &'static str,
    /// Era ring (`docs/TECH_TREE.md` section 10).
    pub ring: Ring,
    /// Discipline wedge (`docs/TECH_TREE.md` section 10).
    pub wedge: Wedge,
    /// Present for red-ring deeds (completed by doing, not in labs).
    pub deed: Option<Deed>,
    /// Techs (by index) that must be done first.
    pub needs: &'static [u8],
    /// One of each is used per unit.
    pub packs: &'static [ItemId],
    pub units: u32,
    /// Lab time per unit at full power.
    pub seconds: f64,
    pub unlocks: &'static [Unlock],
}

/// Every science pack, in the order labs hold them (one buffer slot each).
pub const PACKS: [ItemId; 5] = [RED_PACK, GREEN_PACK, BLUE_PACK, VIOLET_PACK, GOLD_PACK];

/// Where a tech stands, as the research screen shows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TechState {
    /// A prerequisite isn't done.
    Locked,
    Available,
    Done,
}

/// The world's research: the chosen tech, units done per tech, opened rings and deed counters.
#[derive(Clone, PartialEq, Debug)]
pub struct Research {
    pub current: Option<u8>,
    /// The techs after `current`, next first (`queue.rs`).
    queue: Vec<u8>,
    /// Units done, by tech index.
    progress: [u32; TECHS.len()],
    /// Bitmask of opened rings (Red bit is always set; Green..Sky open on their milestone).
    open_rings: u8,
    /// Belts placed toward the `Belt Routing` deed (`BELT_DEED_TARGET`).
    pub(crate) belts_laid: u32,
    /// Which machine recipes are unlocked (derived from `progress` and `open_rings` by `refresh`, never saved).
    unlocked: [bool; MACHINE_RECIPES.len()],
    /// Which [`rings::FINDS`] rows were found (derived from the codex by `note_finds`, never saved).
    found: u64,
}

impl Default for Research {
    fn default() -> Self {
        let mut res = Research {
            current: None,
            queue: Vec::new(),
            progress: [0; TECHS.len()],
            open_rings: Ring::Red.bit(),
            belts_laid: 0,
            unlocked: [false; MACHINE_RECIPES.len()],
            found: 0,
        };
        res.refresh();
        res
    }
}

impl Research {
    pub fn progress(&self, tech: u8) -> u32 {
        self.progress.get(tech as usize).copied().unwrap_or(0)
    }

    pub fn state(&self, tech: u8) -> TechState {
        let Some(t) = TECHS.get(tech as usize) else { return TechState::Locked };
        if self.progress(tech) >= t.units {
            TechState::Done
        } else if self.ring_open(t.ring) && t.needs.iter().all(|&n| self.state(n) == TechState::Done) {
            TechState::Available
        } else {
            TechState::Locked
        }
    }

    /// Chooses what labs work on now; ignored unless the tech is available and not a deed. The tech it replaces waits
    /// at the front of the queue (an endless one is just dropped). `None` gives the current tech up and moves on to
    /// the next queued one.
    pub fn set_current(&mut self, tech: Option<u8>) {
        if tech.is_some_and(|t| self.state(t) != TechState::Available || is_deed(t) || self.hidden(t)) {
            return;
        }
        let old = self.current.filter(|&c| tech != Some(c) && !is_bonus(c));
        self.current = tech;
        if let Some(old) = old.filter(|_| tech.is_some()) {
            self.queue.insert(0, old);
        }
        self.queue.retain(|&q| Some(q) != tech);
        self.prune();
        self.advance();
    }

    /// The tech whose research unlocks `unlock`, while it isn't done.
    pub fn locked_by(&self, unlock: Unlock) -> Option<u8> {
        let unlock = match unlock {
            Unlock::Recipe(item) => {
                tiers::placed_by(item).filter(|t| t.1 > 0).map_or(unlock, |(b, t)| Unlock::Upgrade(b, t))
            }
            // An upgrader row is locked like the upgrade it does.
            Unlock::MachineRecipe(i) => match MACHINE_RECIPES.get(usize::from(i)) {
                Some(r) if r.category == Category::Refit => {
                    tiers::placed_by(r.main().0).map_or(unlock, |(b, t)| Unlock::Upgrade(b, t))
                }
                _ => unlock,
            },
            other => other,
        };
        let i = TECHS.iter().position(|t| t.unlocks.contains(&unlock))? as u8;
        (self.state(i) != TechState::Done).then_some(i)
    }

    /// Whether `unlock` is available: no tech or ring threshold locks it, or its gate is done.
    /// Retired dyed-concrete machine recipes are never unlocked in new play (`is_retired_recipe`).
    pub fn has(&self, unlock: Unlock) -> bool {
        if let Unlock::MachineRecipe(i) = unlock {
            if crate::recipes::is_retired_recipe(i) {
                return false;
            }
        }
        if let Some(ring) = pack_recipe_ring(unlock) {
            return self.ring_pack_unlocked(ring);
        }
        self.locked_by(unlock).is_none()
    }

    /// Marks every tech and ring milestone done (creative worlds), so labs have nothing left to work on.
    pub fn complete_all(&mut self) {
        self.open_rings = (1 << RING_COUNT) - 1;
        self.belts_laid = BELT_DEED_TARGET;
        for (p, t) in self.progress.iter_mut().zip(TECHS.iter()) {
            *p = t.units;
        }
        self.current = None;
        self.queue.clear();
        self.refresh();
    }

    /// Scene-building helper: unlock the tree except one non-deed, finite lab topic.
    /// Used only by the debug API to prepare an animated asset gallery in a normal world.
    pub(crate) fn prepare_scene(&mut self, tech: u8) -> bool {
        let Some(t) = TECHS.get(tech as usize) else { return false };
        if t.packs.is_empty() || is_deed(tech) || is_bonus(tech) {
            return false;
        }
        self.complete_all();
        self.progress[tech as usize] = 0;
        self.refresh();
        self.set_current(Some(tech));
        self.current == Some(tech)
    }

    /// Which machine recipes are unlocked, by `MACHINE_RECIPES` index (processors ask per item). Cached (it
    /// changes only when a tech finishes) and returned as a copy, so a tick works from one snapshot even
    /// while labs finish techs.
    pub fn machine_recipes_unlocked(&self) -> [bool; MACHINE_RECIPES.len()] {
        self.unlocked
    }

    /// Recomputes `unlocked` after `progress` changed.
    fn refresh(&mut self) {
        for i in 0..MACHINE_RECIPES.len() {
            self.unlocked[i] = self.has(Unlock::MachineRecipe(i as u16));
        }
    }

    /// Records a finished unit of `tech`; when that finishes the tech, labs move on to the next queued one.
    pub fn add_unit(&mut self, tech: u8) {
        let i = tech as usize;
        self.progress[i] = (self.progress[i] + 1).min(TECHS[i].units);
        if self.state(tech) == TechState::Done {
            self.refresh();
            if self.current == Some(tech) {
                self.current = None;
            }
            self.prune();
            self.advance();
        }
    }

    /// Tests: finishes the tech called `name` at once (opening its ring too).
    #[cfg(test)]
    pub fn finish(&mut self, name: &str) {
        let t = TECHS.iter().position(|t| t.name == name).expect("a tech of that name") as u8;
        self.open_ring(TECHS[t as usize].ring);
        (0..TECHS[t as usize].units).for_each(|_| self.add_unit(t));
    }

    /// Current tech (`u8::MAX` for none), units done for every tech, queue (since save 41), then open rings and
    /// `belts_laid` (since save 86).
    pub fn write_state(&self, w: &mut ByteWriter) {
        w.u8(self.current.unwrap_or(u8::MAX));
        w.count(TECHS.len());
        self.progress.iter().for_each(|&p| w.u32(p));
        self.write_queue(w);
        w.u8(self.open_rings);
        w.u32(self.belts_laid);
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Research> {
        if r.version < 86 {
            return migrate::read_legacy(r);
        }
        let current = r.u8()?;
        let n = r.count()?;
        if n > TECHS.len() {
            return None;
        }
        let mut res = Research::default();
        for (p, t) in res.progress.iter_mut().zip(&TECHS[..n]) {
            *p = r.u32()?.min(t.units);
        }
        let queue = Research::read_queue(r)?;
        res.open_rings = r.u8()? | Ring::Red.bit();
        res.belts_laid = r.u32()?.min(BELT_DEED_TARGET);
        res.refresh();
        res.restore_choices(std::iter::once(current).chain(queue));
        Some(res)
    }
}

/// The science pack a lab keeps in buffer slot `i` holds.
pub fn pack_slot(item: ItemId) -> Option<usize> {
    PACKS.iter().position(|&p| p == item)
}

/// The hand recipe of the item that is `block`, to keep the table short.
const fn r(block: BlockId) -> Unlock {
    Unlock::Recipe(ItemId::block(block))
}

#[cfg(test)]
mod tests;
