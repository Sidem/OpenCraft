//! Planting the blueprint in hand (the local player's hands, presentation only): the use button stamps its ghosts where
//! the crosshair points, R turns it a quarter, Ctrl+Z takes the last stamp back. The ghosts go out a few a frame
//! ([`WAVE`]), nearest first, so a big stamp neither stalls a frame nor floods a co-op message and is seen to spread.
//!
//! A stamp plants what fits: pieces already standing are left alone, cells in the way are shown red and their pieces
//! skipped ([`Spot`]), and the note says how many. Whether a ghost is planted stays the core's call (`Sim::plant_ghost`).
//! Undo clears only ghosts the stamp added that are still ghosts; what was built stays.

use super::Entry;
use crate::action::Action;
use crate::block::BlockId;
use crate::ghost_models::StampKey;
use crate::ghosts::Ghost;
use crate::math::IVec3;
use crate::Game;

/// The stamp preview's box (green; its machines are models: `ghost_models.rs`).
const PREVIEW_GREEN: i32 = 0x80ed99;
/// Ghosts sent a frame.
const WAVE: usize = 24;
/// Stamps that can be taken back.
const UNDO: usize = 20;
/// Distances (in blocks) told apart when a stamp spreads.
const RINGS: usize = 80;

/// What a planned piece would meet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Spot {
    Free,
    /// The same piece already stands there.
    Standing,
    Blocked,
}

#[derive(Default)]
pub struct Stamps {
    /// Pieces on their way out, the next last.
    pub(crate) queue: Vec<(Ghost, Entry)>,
    /// The anchors and blocks each stamp added, the newest last.
    done: Vec<Vec<(IVec3, BlockId)>>,
}

impl Game {
    /// The cell a stamp's lowest corner takes: its box stands on the aimed face, centred on the crosshair.
    fn stamp_origin(&self) -> Option<IVec3> {
        let hit = self.target.filter(|h| h.normal != IVec3::ZERO && self.ghost_mode)?;
        let lib = &self.library;
        let bp = lib.list.get(lib.held?)?;
        let size = bp.turned_size(lib.turns);
        let back = |n: i32, size: i32| match n {
            0 => (size - 1) / 2,
            n if n < 0 => size - 1,
            _ => 0,
        };
        let (at, n) = (hit.block + hit.normal, hit.normal);
        Some(at - IVec3::new(back(n.x, size.x), if n.y < 0 { size.y - 1 } else { 0 }, back(n.z, size.z)))
    }

    /// What the stamp preview shows now, as `ghost_models.rs` keys it: the blueprint in hand, its turns, the cell its
    /// lowest corner would take and the library's version. `None` unless one is held in ghost mode, aimed at a face.
    pub(crate) fn stamp_key(&self) -> Option<StampKey> {
        let lib = &self.library;
        Some((lib.held?, lib.turns, self.stamp_origin()?, lib.version))
    }

    /// The held blueprint's box where it would stand.
    pub(super) fn stamp_box(&self) -> Vec<i32> {
        let (Some((i, turns, at, _)), lib) = (self.stamp_key(), &self.library) else { return Vec::new() };
        let Some(bp) = lib.list.get(i) else { return Vec::new() };
        let hi = at + bp.turned_size(turns) - IVec3::new(1, 1, 1);
        vec![at.x, at.y, at.z, hi.x, hi.y, hi.z, PREVIEW_GREEN]
    }

    /// What planting `g` would meet, as far as the loaded world knows.
    pub(crate) fn spot_for(&self, g: &Ghost) -> Spot {
        if g.cells().into_iter().all(|c| self.takes(g, c)) {
            return Spot::Free;
        }
        let there = self.sim.piece_at(g.pos).is_some_and(|e| (e.block, e.facing) == (g.block, g.facing));
        if there {
            Spot::Standing
        } else {
            Spot::Blocked
        }
    }

    /// The cells in the way of the stamp preview.
    pub(crate) fn stamp_blocks(&self, ghosts: &[Ghost]) -> Vec<IVec3> {
        let blocked = ghosts.iter().filter(|g| self.spot_for(g) == Spot::Blocked);
        blocked.flat_map(|g| g.cells().into_iter().filter(move |&c| !self.takes(g, c))).collect()
    }

    /// Whether cell `c` takes `g`'s block, as far as the loaded world knows: the core's rule (`factory::cell_free_for`,
    /// so a dry machine is refused underwater), which `Sim::ghost_fits` applies when the ghost is planted.
    fn takes(&self, g: &Ghost, c: IVec3) -> bool {
        self.sim.world.get_block(c).is_some_and(|old| crate::factory::cell_free_for(g.block, old))
    }

    /// The use button with a blueprint in hand: plant what fits of it. False when none is in hand.
    pub(crate) fn stamp_held(&mut self) -> bool {
        let Some(bp) = self.library.held.and_then(|i| self.library.list.get(i)) else { return false };
        let Some(origin) = self.stamp_origin() else { return true };
        let (me, mut added, mut blocked, mut planned) = (self.body().pos, Vec::new(), 0, 0);
        // By distance, so the plan spreads from the player.
        let mut rings: Vec<Vec<(Ghost, Entry)>> = vec![Vec::new(); RINGS];
        for e in bp.turned(self.library.turns).1 {
            let g = e.ghost_at(origin);
            match self.spot_for(&g) {
                Spot::Standing => continue,
                Spot::Blocked => {
                    blocked += 1;
                    continue;
                }
                Spot::Free => planned += 1,
            }
            if self.sim.ghosts.at(g.pos, g.block).is_none() {
                added.push((g.pos, g.block));
            }
            rings[((g.pos.as_vec3() - me).length() as usize).min(RINGS - 1)].push((g, e));
        }
        let note = match (planned, blocked) {
            (0, 0) => "Already built here".into(),
            (n, 0) => format!("{n} planned"),
            (0, _) => "No room here".into(),
            (n, b) => format!("{n} planned, {b} blocked"),
        };
        self.library.say(note, self.sim.tick);
        let stamps = &mut self.library.stamps;
        stamps.queue.splice(0..0, rings.into_iter().rev().flatten());
        if !added.is_empty() {
            if stamps.done.len() == UNDO {
                stamps.done.remove(0);
            }
            stamps.done.push(added);
        }
        true
    }

    /// Sends the next wave of a stamp (every frame: `Game::update`).
    pub(crate) fn flow_stamps(&mut self) {
        for _ in 0..WAVE {
            let Some((g, e)) = self.library.stamps.queue.pop() else { return };
            self.act(Action::PlantGhost { pos: g.pos, block: g.block, facing: g.facing, tier: g.tier });
            for setup in e.setup {
                self.act(Action::SetGhost { pos: g.pos, setup });
            }
        }
    }

    /// Ctrl+Z in ghost mode: take the last stamp back. Returns a line for the player.
    pub(crate) fn undo_stamp(&mut self) -> String {
        let stamps = &mut self.library.stamps;
        let Some(last) = stamps.done.pop().filter(|_| self.ghost_mode) else { return "Nothing to undo".into() };
        stamps.queue.retain(|p| !last.contains(&(p.0.pos, p.0.block)));
        let mut cleared = 0;
        for &(pos, block) in &last {
            if self.sim.ghosts.at(pos, block).is_some() {
                self.act(Action::RemoveGhost { pos });
                cleared += 1;
            }
        }
        format!("{cleared} taken back")
    }

    /// R in ghost mode with a blueprint in hand: turn it a quarter. False when none is in hand.
    pub(crate) fn turn_held_blueprint(&mut self) -> bool {
        let lib = &mut self.library;
        let held = lib.held.is_some();
        if held {
            lib.turns = (lib.turns + 1) % 4;
            lib.note.clear();
        }
        held
    }
}
