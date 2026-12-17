//! Underpasses: one item (and block) in tiers Mk1 to Mk4. Pass pieces standing in a line facing the same
//! way pair up by themselves: the first piece takes items under whatever lies between it and the next piece
//! within its reach, which comes out as an exit. A piece with nothing in reach stays a dangling entry, and
//! the next piece starts a new pair. The tier sets the reach (`UNDERPASS_SPAN`) and, as for belts, the speed.
//! A bent piece (Shift+R, `belt_curve.rs`) is turned: as an exit it pairs along the line items come in on
//! (`Belt::line_dir`) and puts them out a quarter turn left or right; as an entry it takes them in from its left
//! or right and sends them under straight ahead. It is an exit when an open piece on that line reaches it, else
//! an entry (`derive_passes`).
//!
//! Invariants: roles are derived at every relink (`derive_passes`, before `derive_slopes`) from positions,
//! directions, bends and tiers alone, so the order of the belts doesn't matter and nothing about them is saved but
//! "this belt is a pass piece" (`Shape::Entry` or `Shape::Exit`; both old blocks place the same piece).
//! To change the reach or the price: `UNDERPASS_SPAN`; a craft makes a pair (two pieces) for `span` belts of
//! its own Mk, i.e. half as many per piece (`recipes/tiers.rs`, checked by a test).

use crate::math::sort_small_by_key;

use super::belt::Belt;
use super::belt_curve::BEND_STRAIGHT;
use super::belt_shape::Shape;
use super::DIRS;

/// How many blocks a pair of Mk1..Mk4 underpasses can pass under (the cells between entry and exit).
pub const UNDERPASS_SPAN: [i32; 4] = [4, 6, 8, 10];

/// Blocks an underpass of `tier` can pass under.
pub fn span(tier: u8) -> i32 {
    UNDERPASS_SPAN[usize::from(tier).min(UNDERPASS_SPAN.len() - 1)]
}

/// What a piece may do on one line in a pairing pass.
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

/// Gives every pass piece its role and returns, per belt, the exit its entry hands items to.
pub(super) fn derive_passes(belts: &mut [Belt]) -> Vec<Option<u32>> {
    let pieces: Vec<u32> = (0..belts.len() as u32).filter(|&i| belts[i as usize].shape.is_pass()).collect();
    // Turned pieces start as entries; one an open piece reaches on its exit line becomes an exit, which may let
    // others be reached in turn. Only ever entry to exit, so this ends within one pass per turned piece.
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
    // The open entry and where it stands on its line.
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

#[cfg(test)]
mod tests;
