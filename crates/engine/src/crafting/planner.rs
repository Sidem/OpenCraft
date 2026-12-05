//! Works out how something is made by hand (read-only): what comes from the pack, what from boxes in the drone's reach
//! and which crafts make the rest, each supply claimed once. `crafting.rs` plans one order with it, `parts.rs` a list.

use crate::inventory::Inventory;
use crate::item::ItemId;
use crate::recipes::{Recipe, RECIPES};
use crate::research::{Research, Unlock};
use crate::settlements::{discounted, gear_cost};
use crate::wood;

use super::{Step, MAX_DEPTH};

#[derive(Clone)]
pub(super) struct Planner<'a> {
    inv: &'a Inventory,
    research: &'a Research,
    half: bool,
    /// What the plan takes from the inventory so far.
    pub used: Vec<(ItemId, u32)>,
    pub steps: Vec<Step>,
    /// What the drone can bring, and what the plan has it fetch so far (`fetches_for`; none for a plain plan).
    stock: Option<&'a dyn Fn(ItemId) -> u32>,
    pub fetched: Vec<(ItemId, u32)>,
    /// What is neither there nor made by hand: kept here when the plan may be incomplete (`parts.rs`), else it fails.
    pub short: Option<Vec<(ItemId, u32)>>,
}

impl<'a> Planner<'a> {
    pub fn new(
        inv: &'a Inventory,
        research: &'a Research,
        half: bool,
        stock: Option<&'a dyn Fn(ItemId) -> u32>,
    ) -> Planner<'a> {
        let (used, steps, fetched) = (Vec::new(), Vec::new(), Vec::new());
        Planner { inv, research, half, used, steps, stock, fetched, short: None }
    }

    /// Makes sure `n` of `item` will be there: from the inventory first, then from what the drone can fetch, else
    /// crafted by hand.
    pub fn need(&mut self, item: ItemId, n: u32, depth: u32) -> Option<()> {
        let mut take = 0;
        for like in wood::kinds(item) {
            take += claim(&mut self.used, like, n - take, self.inv.count(like));
        }
        if let Some(stock) = self.stock.filter(|_| take < n) {
            for like in wood::kinds(item) {
                take += claim(&mut self.fetched, like, n - take, stock(like));
            }
        }
        if take == n {
            return Some(());
        }
        let hand =
            RECIPES.iter().enumerate().find(|(_, r)| r.output == item && self.research.has(Unlock::Recipe(r.output)));
        let Some((index, r)) = hand.filter(|_| self.short.is_none() || depth < MAX_DEPTH) else {
            claim(self.short.as_mut()?, item, n - take, u32::MAX);
            return Some(());
        };
        self.craft(index as u16, r, (n - take).div_ceil(r.count), depth + 1, false)
    }

    /// Adds the crafts of `times` of `r`, after those of its inputs.
    pub fn craft(&mut self, index: u16, r: &Recipe, times: u32, depth: u32, deliver: bool) -> Option<()> {
        if depth > MAX_DEPTH {
            return None;
        }
        for (item, n) in gear_cost(r, self.half) {
            self.need(item, n.checked_mul(times)?, depth)?;
        }
        self.steps.push(Step { recipe: index, times, deliver, half: self.half && discounted(r.output) });
        Some(())
    }
}

/// Claims up to `n` of `item` from a supply of `have`, of which `claims` already holds some; how many it got.
fn claim(claims: &mut Vec<(ItemId, u32)>, item: ItemId, n: u32, have: u32) -> u32 {
    let taken = claims.iter_mut().find(|u| u.0 == item);
    let take = have.saturating_sub(taken.as_ref().map_or(0, |u| u.1)).min(n);
    if take > 0 {
        match taken {
            Some(u) => u.1 += take,
            None => claims.push((item, take)),
        }
    }
    take
}
