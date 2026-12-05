//! Copying a production line with one key (the local player's hands, presentation only): held on a machine, Z takes it
//! and what is joined to it (`factory/joined.rs`), further along the belts the longer it is held, as the gold boxes show;
//! letting go copies that. A tap of Z stays the corner it marks (`hands.rs`).
//!
//! Invariant: what is taken always makes one blueprint: whatever would make it too wide or too many is left out.

use super::hands::SELECT_GOLD;
use super::{bounds, Blueprint, MAX_ENTRIES, MAX_SPAN};
use crate::math::{IVec3, Vec3};
use crate::{sound, Game};

/// Ticks Z is held before it is no tap.
const HOLD: u64 = 20;
/// A box colour with this bit is filled too (`web/src/render/outlines.ts`).
const FILLED: i32 = 0x100_0000;

#[derive(Default)]
pub struct Line {
    /// The machine Z went down on and the tick it did, until Z is let go.
    from: Option<(IVec3, u64)>,
    /// Everything joined to it, nearest first, with how many pieces the way there takes; filled once it is no tap.
    joined: Vec<(u32, IVec3)>,
    /// How many of those are taken by now, and the boxes drawn round them.
    pub taken: usize,
    boxes: Vec<(IVec3, IVec3)>,
}

/// How far along the belts Z takes after `t` ticks: slowly at first, so a small group can be let go in time.
fn reach(t: u64) -> u32 {
    (1 + t / 9 + t * t / 1200) as u32
}

impl Game {
    /// Z went down on the machine at `cell` (and marked it as a corner).
    pub(super) fn grip_line(&mut self, cell: IVec3) {
        self.library.line = Line { from: Some((cell, self.sim.tick)), ..Default::default() };
    }

    /// Whether Z is down, told each frame: the line grows, and is copied once it is let go.
    pub(crate) fn hold_line(&mut self, on: bool) {
        let line = &self.library.line;
        let Some((from, since)) = line.from else { return };
        if !on || !self.ghost_mode {
            let line = std::mem::take(&mut self.library.line);
            let anchors: Vec<IVec3> = line.joined[..line.taken].iter().map(|l| l.1).collect();
            if !anchors.is_empty() && self.ghost_mode {
                self.take_copy(Blueprint::copy_of(&self.sim, &anchors));
            }
            return;
        }
        let Some(held) = (self.sim.tick - since).checked_sub(HOLD) else { return };
        if line.joined.is_empty() {
            self.library.corner = None;
            self.library.line.joined = self.line_from(from);
        }
        let line = &mut self.library.line;
        let mut machines = 0;
        while let Some(&(_, at)) = line.joined.get(line.taken).filter(|l| l.0 <= reach(held)) {
            line.taken += 1;
            let cells = self.sim.factory.machine_cells(at);
            line.boxes_add(bounds(cells.into_iter()).unwrap_or((at, at)));
            machines += u32::from(self.sim.factory.works_at(at));
        }
        if machines > 0 {
            self.sounds.push(sound::PICKUP, 0, Vec3::new(0.0, -0.4, 0.0), 0.35);
        }
    }

    /// What is joined to the machine at `from` and fits one blueprint with it.
    fn line_from(&self, from: IVec3) -> Vec<(u32, IVec3)> {
        let (mut lo, mut hi, mut n) = (from, from, 0);
        self.sim.factory.joined_to(from, |at| {
            let cells = self.sim.factory.machine_cells(at);
            let (a, b) = bounds(cells.into_iter().chain([lo, hi])).unwrap_or((lo, hi));
            let fits = n < MAX_ENTRIES && (b.x - a.x).max(b.y - a.y).max(b.z - a.z) < MAX_SPAN;
            if fits {
                (lo, hi, n) = (a, b, n + 1);
            }
            fits
        })
    }
}

impl Line {
    /// Outlines what `(lo, hi)` covers: a belt lengthens the box of the belts before it.
    fn boxes_add(&mut self, (lo, hi): (IVec3, IVec3)) {
        let along = |&(a, b): &(IVec3, IVec3)| {
            let (a, b) = bounds([a, b, lo, hi].into_iter()).unwrap_or((lo, hi));
            let d = b - a;
            // One row of cells, with no gap in it.
            (d.x.min(1) + d.y.min(1) + d.z.min(1) == 1).then_some((a, b, d.x + d.y + d.z))
        };
        let longer = self.boxes.iter_mut().find_map(|old| {
            let len = |(a, b): (IVec3, IVec3)| (b.x - a.x) + (b.y - a.y) + (b.z - a.z) + 1;
            let whole = along(old).filter(|w| w.2 + 1 == len(*old) + len((lo, hi)))?;
            *old = (whole.0, whole.1);
            Some(())
        });
        if longer.is_none() {
            self.boxes.push((lo, hi));
        }
    }

    /// The boxes round what is taken, 7 numbers each.
    pub(super) fn boxes(&self) -> Vec<i32> {
        self.boxes.iter().flat_map(|(a, b)| [a.x, a.y, a.z, b.x, b.y, b.z, SELECT_GOLD | FILLED]).collect()
    }
}

#[cfg(test)]
mod tests;
