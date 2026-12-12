//! Content lint for the two tier ladders a player climbs by making things: the science packs (white to gold) and the
//! upgrade kits (green to gold). Each rung must be a clear step up from the one below (decision D-053): it costs at
//! least [`STEP_UP`] times as much in raw materials by the cheapest route (`recycling::raw_cost`), and shares at most
//! [`MAX_SHARED`] of its direct inputs with the rung below, so a new tier asks for new parts and not more of the same.
//! Across all assembly, no two rows that make different things take the very same set of inputs ([`lint_twins`]).
//!
//! Every lint takes what it judges as arguments (a cost function, an input function, the rows), so a planted mistake
//! in `ladder/tests.rs` shows it catches its kind. To tune the curve: [`STEP_UP`] and [`MAX_SHARED`].

use super::{Category, MachineRecipe};
use crate::item::{self, ItemId};

#[cfg(test)]
mod tests;

/// The least a rung may cost over the rung below, as a fraction (8/5: ×1.6).
pub const STEP_UP: (u64, u64) = (8, 5);
/// The most of a rung's direct inputs it may share with the rung below, as a fraction of both rungs' inputs together.
pub const MAX_SHARED: (u64, u64) = (1, 3);

/// Rungs that cost less than [`STEP_UP`] times the rung below.
pub fn lint_steps(ladder: &[ItemId], cost: impl Fn(ItemId) -> u64) -> Vec<String> {
    ladder
        .windows(2)
        .filter(|w| cost(w[1]) * STEP_UP.1 < cost(w[0]) * STEP_UP.0)
        .map(|w| {
            let (lo, hi) = (cost(w[0]), cost(w[1]));
            format!(
                "{} costs {}‰ of {} (raw {} vs {}): a step up is at least ×1.6",
                item::name(w[1]),
                hi * 1000 / lo.max(1),
                item::name(w[0]),
                hi,
                lo
            )
        })
        .collect()
}

/// Rungs that share more than [`MAX_SHARED`] of their direct inputs with the rung below.
pub fn lint_shared(ladder: &[ItemId], inputs: impl Fn(ItemId) -> Vec<ItemId>) -> Vec<String> {
    ladder
        .windows(2)
        .filter_map(|w| {
            let (a, b) = (inputs(w[0]), inputs(w[1]));
            let shared = b.iter().filter(|i| a.contains(i)).count() as u64;
            let all = (a.len() + b.iter().filter(|i| !a.contains(i)).count()) as u64;
            (shared * MAX_SHARED.1 > all * MAX_SHARED.0).then(|| {
                let names: Vec<&str> = b.iter().filter(|i| a.contains(i)).map(|&i| item::name(i)).collect();
                format!(
                    "{} shares {shared} of {all} inputs with {} ({})",
                    item::name(w[1]),
                    item::name(w[0]),
                    names.join(", ")
                )
            })
        })
        .collect()
}

/// Assembly rows of two inputs or more making a part (not a block: buildings are rightly made of the same stock) that
/// take the same set of inputs as another such row making something else.
pub fn lint_twins(rows: &[MachineRecipe]) -> Vec<String> {
    let set = |r: &MachineRecipe| {
        let mut ids: Vec<u16> = r.inputs.iter().map(|i| i.0 .0).collect();
        ids.sort_unstable();
        ids
    };
    let part =
        |r: &&MachineRecipe| r.category == Category::Assembly && r.inputs.len() > 1 && r.main().0.places().is_none();
    let assembly: Vec<&MachineRecipe> = rows.iter().filter(part).collect();
    let mut errors = Vec::new();
    for (i, a) in assembly.iter().enumerate() {
        for b in &assembly[i + 1..] {
            if a.main().0 != b.main().0 && set(a) == set(b) {
                errors.push(format!("{} and {} take the same inputs", item::name(a.main().0), item::name(b.main().0)));
            }
        }
    }
    errors
}
