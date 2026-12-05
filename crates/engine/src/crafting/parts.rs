//! What a whole list of things takes, as far as it can be had (read-only): what to bring from the boxes in reach, what
//! is then still missing, and what it all is from the ground up. The plan card and its "get the parts" key use it
//! (`plan_parts.rs`); a single order is `plan` or `fetches_for`, which fail when anything is missing.

use crate::inventory::Inventory;
use crate::item::ItemId;
use crate::recipes::content::content;
use crate::research::Research;

use super::planner::Planner;

pub struct Parts {
    /// To bring from the boxes in reach for as many as can be had in full.
    pub fetch: Vec<(ItemId, u32)>,
    /// What the rest lacks: neither here nor there and not made by hand.
    pub short: Vec<(ItemId, u32)>,
}

/// What getting all of `wants` takes: the pack serves first, then `stock` (how many of an item lie in reach), then hands.
pub fn parts_for(
    inv: &Inventory,
    research: &Research,
    half: bool,
    wants: &[(ItemId, u32)],
    stock: &dyn Fn(ItemId) -> u32,
) -> Parts {
    let mut p = Planner::new(inv, research, half, Some(stock));
    let mut rest = Vec::new();
    for &(item, n) in wants {
        // As many as can be had: anything up to `most` works, anything above does not.
        let mut most = 0;
        let mut too_many = n + 1;
        while most + 1 < too_many {
            let half_way = most + (too_many - most) / 2;
            match p.clone().need(item, half_way, 0) {
                Some(()) => most = half_way,
                None => too_many = half_way,
            }
        }
        p.need(item, most, 0);
        rest.push((item, n - most));
    }
    let fetch = p.fetched.clone();
    p.short = Some(Vec::new());
    for (item, n) in rest {
        p.need(item, n, 0);
    }
    Parts { fetch, short: p.short.unwrap_or_default() }
}

/// What making `list` from scratch takes out of the ground, the trees and the wells, most first.
pub fn raw_for(list: &[(ItemId, u32)]) -> Vec<(ItemId, u32)> {
    let mut raw: Vec<(ItemId, u64)> = Vec::new();
    for &(item, n) in list {
        // What nothing makes is its own raw material.
        let itself = vec![(item, 1000)];
        for &(i, millis) in content(item).unwrap_or(&itself) {
            match raw.iter_mut().find(|r| r.0 == i) {
                Some(row) => row.1 += millis * u64::from(n),
                None => raw.push((i, millis * u64::from(n))),
            }
        }
    }
    let mut out: Vec<(ItemId, u32)> = raw.into_iter().map(|(i, n)| (i, n.div_ceil(1000) as u32)).collect();
    out.retain(|r| r.1 > 0);
    crate::math::sort_small_by_key(&mut out, |&(i, n)| (u32::MAX - n, i.0));
    out
}

#[cfg(test)]
mod tests;
