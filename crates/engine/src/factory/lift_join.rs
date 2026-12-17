//! Belt lifts joined straight to the belt routers (splitter, filter, merger), with no belt between them. Part of
//! `relink` (`links.rs`); nothing here is saved.
//!
//! - A lift's top hands items on one ahead and one up (where the next belt starts). With nothing taking them there, a
//!   router right in front of the top lift, at its own level, takes them instead ([`router_ahead`]).
//! - A router feeds the top of a drop column (a lift carrying items down) from where a belt would (one behind and one
//!   up) or from right behind the top piece at its level ([`drop_top`]). Such a router also turns a plain lift column
//!   into a drop, as a belt feeding over its top does ([`router_sends`], read by `belt_shape::column_drops`).
//!
//! Invariants: reads positions, headings and shapes only, so links stay a pure function of the machines. To join
//! another machine kind: its arm in these functions.

use rustc_hash::FxHashMap;

use crate::math::IVec3;

use super::belt::Belt;
use super::belt_shape::Shape;
use super::links::{Link, Slot};
use super::router::Router;
use super::DIRS;

const UP: IVec3 = IVec3::new(0, 1, 0);

/// The router a top lift at `ahead - heading` hands items to at its own level, if one stands at `ahead`.
pub(super) fn router_ahead(at: &FxHashMap<IVec3, Slot>, ahead: IVec3) -> Link {
    match at.get(&ahead) {
        Some(&s @ Slot::Router(_)) => Link::Machine(s),
        _ => Link::None,
    }
}

/// The drop column top a router at `pos` feeds on its side `s`: a drop heading `s` straight ahead with no drop above
/// it, or (with that cell free) one a level lower, whose top it then feeds over as a belt would.
pub(super) fn drop_top(belts: &[Belt], at: &FxHashMap<IVec3, Slot>, pos: IVec3, s: u8) -> Option<u32> {
    let drop_at = |q: IVec3| match at.get(&q) {
        Some(Slot::Belt(j)) if belts[*j as usize].shape == Shape::Drop && belts[*j as usize].dir == s => Some(*j),
        _ => None,
    };
    let top = |q: IVec3| drop_at(q).filter(|_| drop_at(q + UP).is_none());
    let ahead = pos + DIRS[s as usize];
    top(ahead).or_else(|| (!at.contains_key(&ahead)).then(|| top(ahead - UP)).flatten())
}

/// Whether a router at `pos` (if one stands there) puts items out heading `dir`: a merger only in front, the others
/// in front and to both sides.
pub(super) fn router_sends(routers: &[Router], at: &FxHashMap<IVec3, Slot>, pos: IVec3, dir: u8) -> bool {
    match at.get(&pos) {
        Some(Slot::Router(i)) => {
            let r = &routers[*i as usize];
            let sides = if r.kind == super::RouterKind::Merger { 1 } else { 3 };
            r.out_dirs()[..sides].contains(&dir)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
