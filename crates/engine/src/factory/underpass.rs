//! Underpasses: one item (and block) in tiers Mk1 to Mk4, which places a pair. The entry takes items under whatever
//! lies ahead and they come back up at its exit, up to `span` blocks further along its line at the same level. Both
//! ends go down together (`Action::PlacePass`, `action/passes.rs`), each names the other (`Belt::partner`, saved), they
//! only ever work with each other, and they are broken, upgraded and copied together. Either end can turn (Shift+R,
//! `belt_curve.rs`): a turned entry takes items in from its side, a turned exit puts them out to its side, and both
//! keep the line under (`Belt::pass_line`). The tier sets the reach (`UNDERPASS_SPAN`) and, as for belts, the speed.
//!
//! Invariants: an entry's partner is an exit naming it back, ahead in its line ([`pass_fits`]); `relink` hands an
//! entry's items only to its own exit ([`exits`]). Saves before 128 paired pieces by position (`legacy.rs`).
//! To change the reach or the price: `UNDERPASS_SPAN`; one craft makes one pair for `span` belts of its own Mk
//! (`recipes/tiers.rs`, checked by a test).

use rustc_hash::FxHashMap;

use crate::math::IVec3;

use super::belt::Belt;
use super::belt_curve::{bend_of, BENDS};
use super::belt_shape::Shape;
use super::links::Slot;
use super::{Factory, DIRS};

mod legacy;

/// How many blocks a pair of Mk1..Mk4 underpasses can pass under (the cells between entry and exit).
pub const UNDERPASS_SPAN: [i32; 4] = [4, 6, 8, 10];

/// Blocks an underpass of `tier` can pass under.
pub fn span(tier: u8) -> i32 {
    UNDERPASS_SPAN[usize::from(tier).min(UNDERPASS_SPAN.len() - 1)]
}

/// An underpass pair to place with the item in `slot`: the entry at `entry` heading `facing` and the exit at `exit`
/// heading `exit_facing` (each with its turn in the upper bits, `belt_facing`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PassPlan {
    pub entry: IVec3,
    pub exit: IVec3,
    pub slot: u8,
    pub facing: u8,
    pub exit_facing: u8,
}

impl PassPlan {
    /// How far ahead of the entry the exit stands, along the entry's heading (0 when it is off that line or level).
    pub fn along(&self) -> i32 {
        let d = DIRS[(self.facing % 4) as usize];
        let (x, z) =
            (i64::from(self.exit.x) - i64::from(self.entry.x), i64::from(self.exit.z) - i64::from(self.entry.z));
        let k = x * i64::from(d.x) + z * i64::from(d.z);
        if self.exit.y == self.entry.y && x == i64::from(d.x) * k && z == i64::from(d.z) * k {
            i32::try_from(k).unwrap_or(0)
        } else {
            0
        }
    }
}

/// Whether a pair of `tier` can stand as `p` plans: real turns, the exit ahead of the entry on its heading, at the same
/// level and in reach, taking items in along that line.
pub fn pass_fits(p: &PassPlan, tier: u8) -> bool {
    let turns_ok = p.facing >> 2 < BENDS && p.exit_facing >> 2 < BENDS;
    let mut exit = Belt::new(p.exit, p.exit_facing, Shape::Exit, tier);
    exit.bend = bend_of(p.exit_facing);
    turns_ok && (1..=span(tier) + 1).contains(&p.along()) && exit.line_dir() == p.facing % 4
}

impl Factory {
    /// Adds the pair `p` plans, each end naming the other (the caller has checked `pass_fits` and the cells).
    pub fn add_pass(&mut self, p: &PassPlan, tier: u8) {
        let ends = [(p.entry, p.facing, Shape::Entry, p.exit), (p.exit, p.exit_facing, Shape::Exit, p.entry)];
        for (pos, facing, shape, other) in ends {
            self.add_shaped_belt(pos, facing, shape, tier);
            if let Some(&Slot::Belt(i)) = self.at.get(&pos) {
                let b = &mut self.belts[i as usize];
                (b.shape, b.partner) = (shape, Some(other));
            }
        }
    }

    /// The other end of the underpass piece at `pos`.
    pub fn pass_partner(&self, pos: IVec3) -> Option<IVec3> {
        match self.at.get(&pos) {
            Some(&Slot::Belt(i)) => {
                let b = &self.belts[i as usize];
                let p = b.partner?;
                let Slot::Belt(j) = *self.at.get(&p)? else { return None };
                let other = &self.belts[j as usize];
                (b.shape.is_pass() && other.shape.is_pass() && b.shape != other.shape && other.partner == Some(pos))
                    .then_some(p)
            }
            _ => None,
        }
    }
}

/// Per belt, the exit an entry hands its items to: its partner, when that is an exit naming it back.
pub(super) fn exits(belts: &[Belt], at: &FxHashMap<IVec3, Slot>) -> Vec<Option<u32>> {
    let exit_of = |b: &Belt| match at.get(&b.partner?) {
        Some(&Slot::Belt(j)) => {
            let e = &belts[j as usize];
            (b.shape == Shape::Entry && e.shape == Shape::Exit && e.partner == Some(b.pos)).then_some(j)
        }
        _ => None,
    };
    belts.iter().map(exit_of).collect()
}

#[cfg(test)]
mod tests;
