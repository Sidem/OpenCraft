//! Underpasses in saves before 128, when a piece was one item and pieces paired by position alone: pieces in a line
//! facing the same way paired in order, the first within reach of the next. `Factory::pair_old_passes` links those
//! pairs for good once, as they were, and takes every piece left over out of the world, to be given back as an item
//! (`Factory::refunds`; one item is a whole pair now, so nobody loses by it). Inventories halve their old pieces,
//! rounding up (`inventory.rs`).

use crate::block;
use crate::inventory::Stack;
use crate::item::ItemId;
use crate::math::{sort_small_by_key, IVec3};
use crate::world::World;

use super::super::belt::Belt;
use super::super::belt_curve::BEND_STRAIGHT;
use super::super::belt_shape::Shape;
use super::super::{tiers, Factory, DIRS};
use super::span;

impl Factory {
    /// Links the pieces an old save paired by position, and takes the rest out (`refunds`).
    pub(crate) fn pair_old_passes(&mut self, world: &mut World) {
        let exit_of = derive_passes(&mut self.belts);
        for (i, exit) in exit_of.iter().enumerate() {
            if let Some(j) = *exit {
                let (a, b) = (self.belts[i].pos, self.belts[j as usize].pos);
                self.belts[i].partner = Some(b);
                self.belts[j as usize].partner = Some(a);
                let tier = self.belts[i].tier.max(self.belts[j as usize].tier);
                self.belts[i].tier = tier;
                self.belts[j as usize].tier = tier;
            }
        }
        let lone: Vec<(IVec3, u8)> =
            self.belts.iter().filter(|b| b.shape.is_pass() && b.partner.is_none()).map(|b| (b.pos, b.tier)).collect();
        for (pos, tier) in lone {
            let item = tiers::item_of(block::UNDERPASS_IN, tier).unwrap_or(ItemId::block(block::UNDERPASS_IN));
            self.refunds.push((pos, Stack { item, count: 1 }));
            for s in self.remove(pos) {
                self.refunds.push((pos, s));
            }
            world.set_block_anywhere(pos, block::block_of_wet(world.wet_anywhere(pos)));
        }
    }
}

/// What a piece could do on one line in a pairing pass.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// A straight piece: closes the open pair it is in reach of, else opens one.
    Both,
    /// A turned entry: only opens.
    Opens,
    /// A turned exit: only closes (dangling when nothing reaches it).
    Closes,
    /// A turned entry asking whether an open piece on its exit line reaches it; changes nothing.
    Probe,
}

/// Gives every pass piece its role as old saves did and returns, per belt, the exit its entry handed items to. A
/// turned piece was an exit when an open piece on the line it takes items in on reached it, else an entry.
fn derive_passes(belts: &mut [Belt]) -> Vec<Option<u32>> {
    let pieces: Vec<u32> = (0..belts.len() as u32).filter(|&i| belts[i as usize].shape.is_pass()).collect();
    let mut exits = vec![false; belts.len()];
    loop {
        let mut parts = Vec::with_capacity(pieces.len());
        for &i in &pieces {
            let b = &belts[i as usize];
            if b.bend == BEND_STRAIGHT {
                parts.push((i, b.dir, Part::Both));
            } else if exits[i as usize] {
                parts.push((i, b.line_dir(), Part::Closes));
            } else {
                parts.push((i, b.dir, Part::Opens));
                parts.push((i, b.line_dir(), Part::Probe));
            }
        }
        let (roles, exit_of, reached) = pair(belts, &mut parts);
        if reached.is_empty() {
            for (i, shape) in roles {
                belts[i as usize].shape = shape;
            }
            return exit_of;
        }
        for i in reached {
            exits[i as usize] = true;
        }
    }
}

/// One pairing pass along every line (`parts`: piece, line, what it may do), in the direction of travel: each
/// piece's role, the exit of every entry, and the probes an open piece reaches.
#[allow(clippy::type_complexity)]
fn pair(belts: &[Belt], parts: &mut [(u32, u8, Part)]) -> (Vec<(u32, Shape)>, Vec<Option<u32>>, Vec<u32>) {
    let key = |&(i, line, _): &(u32, u8, Part)| {
        let p = belts[i as usize].pos;
        let d = DIRS[line as usize];
        let (along, side) = (p.x * d.x + p.z * d.z, if d.x != 0 { p.z } else { p.x });
        (line, p.y, side, along)
    };
    sort_small_by_key(parts, key);
    let (mut roles, mut exit_of, mut reached) = (Vec::new(), vec![None; belts.len()], Vec::new());
    let mut open: Option<(u32, (u8, i32, i32, i32))> = None;
    for part in parts.iter() {
        let (i, _, what) = *part;
        let (line, y, side, along) = key(part);
        let reach = open.filter(|&(e, (l2, y2, s2, a2))| {
            (l2, y2, s2) == (line, y, side) && along - a2 <= span(belts[e as usize].tier) + 1
        });
        match (what, reach) {
            (Part::Probe, Some(_)) => reached.push(i),
            (Part::Probe, None) => {}
            (Part::Both | Part::Closes, Some((e, _))) => {
                exit_of[e as usize] = Some(i);
                roles.push((i, Shape::Exit));
                open = None;
            }
            (Part::Closes, None) => roles.push((i, Shape::Exit)),
            (Part::Both | Part::Opens, _) => {
                roles.push((i, Shape::Entry));
                open = Some((i, (line, y, side, along)));
            }
        }
    }
    (roles, exit_of, reached)
}
