//! What the blueprint library shows of a blueprint (presentation only): what it is called, a top-down plan of its pieces
//! and the items building it takes. `api/blueprint.rs` hands them to `web/src/ui/blueprint-plan.ts`, which draws
//! the plan. To show more of a piece: append a number to [`PLAN_FIELDS`] and push it in [`Blueprint::plan`].

use super::Blueprint;
use crate::factory::{self, Kind, Setup};
use crate::ghosts::{needs_of, Ghost};
use crate::item::{self, ItemId};
use crate::math::IVec3;
use crate::recipes::MACHINE_RECIPES;

/// Numbers per piece in [`Blueprint::plan`].
pub const PLAN_FIELDS: usize = 8;

impl Blueprint {
    /// Its name, or what it is while it has none: what most of its machines make, else its most common machine, else its
    /// most common piece.
    pub fn title(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        let made = self.entries.iter().flat_map(|e| &e.setup).filter_map(|s| match s {
            Setup::Recipe(r) => MACHINE_RECIPES.get(*r as usize).and_then(|r| r.outputs.first()).map(|o| o.0),
            _ => None,
        });
        let ghosts = self.ghosts_at(IVec3::ZERO, 0);
        let works =
            |g: &&Ghost| factory::machine(g.block).is_some_and(|m| matches!(m.kind, Kind::Process | Kind::Miner));
        let top = most(made).or_else(|| most(ghosts.iter().filter(works).map(Ghost::item)));
        let (what, n) = top.or_else(|| most(ghosts.iter().map(Ghost::item))).unwrap_or((ItemId::NONE, 0));
        format!("{} ×{n}", item::name(what))
    }

    /// The items building it takes, most needed first; a family's Mks as one row unless plans are `exact`.
    pub fn needs(&self, exact: bool) -> Vec<(ItemId, u32)> {
        needs_of(&self.ghosts_at(IVec3::ZERO, 0), exact)
    }

    /// The box size (x, y, z), then each piece, lowest first: `[x0, z0, x1, z1, top, item, facing, flow]`, the
    /// columns its footprint covers (inclusive, from the box's corner), its highest cell, the item it is built from,
    /// its facing (0 north, 1 east, 2 south, 3 west) and 1 for belts and routers, whose facing is the way items go.
    pub fn plan(&self) -> Vec<i32> {
        let mut pieces: Vec<[i32; PLAN_FIELDS]> = self
            .ghosts_at(IVec3::ZERO, 0)
            .iter()
            .map(|g| {
                let cells = g.cells();
                let lo = |f: fn(&IVec3) -> i32| cells.iter().map(f).min().unwrap_or(0);
                let hi = |f: fn(&IVec3) -> i32| cells.iter().map(f).max().unwrap_or(0);
                let flow = factory::machine(g.block).is_some_and(|m| matches!(m.kind, Kind::Belt | Kind::Router));
                let item = i32::from(g.item().0);
                [
                    lo(|c| c.x),
                    lo(|c| c.z),
                    hi(|c| c.x),
                    hi(|c| c.z),
                    hi(|c| c.y),
                    item,
                    i32::from(g.facing & 3),
                    i32::from(flow),
                ]
            })
            .collect();
        // Lowest first, so a piece drawn later covers what lies under it.
        crate::math::sort_small_by_key(&mut pieces, |p| p[4]);
        let mut out = vec![self.size.x, self.size.y, self.size.z];
        out.extend(pieces.iter().flatten());
        out
    }
}

/// The item that comes up most, and how often.
fn most(items: impl Iterator<Item = ItemId>) -> Option<(ItemId, u32)> {
    let mut counts: Vec<(ItemId, u32)> = Vec::new();
    for i in items {
        match counts.iter_mut().find(|c| c.0 == i) {
            Some(c) => c.1 += 1,
            None => counts.push((i, 1)),
        }
    }
    counts.into_iter().rev().max_by_key(|c| c.1)
}
