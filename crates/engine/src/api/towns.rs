//! Towns for the host (queries only): the town section of a depot's panel (`web/src/ui/town.ts`), and each town's state
//! with its news line, which the HUD toasts when a town stalls or is supplied again (`web/src/ui/hud.ts`), a harbour's
//! contract and the products it offers (`web/src/ui/harbour.ts`), and the
//! kinds for the world map's legend.

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::item::{ItemId, ITEM_COUNT};
use crate::math::IVec3;
use crate::settlements::harbour::price;
use crate::settlements::{upkeep, HARBOUR, KINDS, STAGES};
use crate::Game;

#[cfg(test)]
mod tests;

#[wasm_bindgen]
impl Game {
    /// The town depot as an item, for the icon of a town's news.
    pub fn town_depot_item(&self) -> u32 {
        u32::from(crate::item::ItemId::block(crate::block::TOWN_DEPOT).0)
    }

    /// Every item any town's order or upkeep asks for, in id order, every food included (`scripts/recipe-graph.mjs
    /// --pull`).
    pub fn town_goods(&self) -> Vec<u16> {
        let foods = crate::food::FOODS.iter().map(|f| f.item.0);
        let orders = crate::settlements::ORDERS.iter().flat_map(|o| o.iter().map(|l| l.0 .0)).chain(foods);
        let kinds = 0..KINDS.len() as u8;
        let upkeeps =
            kinds.flat_map(|k| (1..=STAGES as u8).flat_map(move |built| upkeep(k, built, |_| true))).map(|l| l.0 .0);
        let all: Vec<u16> = orders.chain(upkeeps).chain([crate::item::WOOL.0]).collect();
        (1..ITEM_COUNT as u16).filter(|i| all.contains(i)).collect()
    }

    /// The panel role of a town depot's store (`machine_panel`): its town's goods.
    pub fn panel_role_store(&self) -> u32 {
        crate::factory::ROLE_STORE as u32
    }

    /// The town whose depot has a cell at (x, y, z) as `[kind, stages built, stages in all, stalled, order lines, then
    /// (item, delivered, wanted) per line of the open order, upkeep lines, then (item, a minute, held) per upkeep good,
    /// then the count of optional local substitutions and (item, count) per substitution]. Empty for other blocks.
    pub fn town_panel(&self, x: i32, y: i32, z: i32) -> Vec<u32> {
        let Some(t) = self.town_at(IVec3::new(x, y, z)) else { return Vec::new() };
        let mut out = vec![u32::from(t.kind), u32::from(t.built), STAGES as u32, u32::from(t.stalled)];
        out.push(t.order().len() as u32);
        for (&(item, want), &got) in t.order().iter().zip(&t.delivered) {
            out.extend([u32::from(item.0), got, want]);
        }
        let held = self.sim.factory.depot_held(t.pos);
        let made = &self.sim.settlements.made;
        let (upkeep, extras) = t.next_payment(made, held);
        out.push(upkeep.len() as u32);
        for (item, n) in upkeep {
            out.extend([u32::from(item.0), n, held.map_or(0, |b| b.count_like(item))]);
        }
        out.push(extras.len() as u32);
        for (item, n) in extras {
            out.extend([u32::from(item.0), n]);
        }
        out
    }

    /// Prospective food/wool savings and carried fractional credit for the depot at `(x, y, z)`:
    /// `[saved_goods, carried_before, next_credit, credit_scale, coverage_milli, base_len, base_n...]`.
    /// Empty for non-depot blocks. Pure preview: earns nothing.
    pub fn town_payment_credit(&self, x: i32, y: i32, z: i32) -> Vec<u32> {
        let Some(t) = self.town_at(IVec3::new(x, y, z)) else { return Vec::new() };
        let held = self.sim.factory.depot_held(t.pos);
        let pay = t.prospective_payment(&self.sim.settlements.made, held);
        let mut out = vec![
            pay.saved,
            t.food_credit,
            pay.next_credit,
            crate::settlements::CREDIT_SCALE as u32,
            pay.coverage,
            pay.base.len() as u32,
        ];
        out.extend(pay.base.iter().map(|&(_, n)| n));
        out
    }

    /// A food's share of Carbs, Fat and Protein in its energy, per mille (`[0, 0, 0]` for anything not eaten), for the
    /// three-colour strip on its icon and tooltip.
    pub fn food_shares(&self, item: u16) -> Vec<u32> {
        crate::food::shares(ItemId(item)).map(|s| s as u32).to_vec()
    }

    /// The names of the three food macros, in the order every food figure uses.
    pub fn food_macro_names(&self) -> Vec<String> {
        crate::food::MACRO_NAMES.iter().map(|s| s.to_string()).collect()
    }

    /// How many kinds of town there are (for the world map's legend).
    pub fn town_kind_count(&self) -> u32 {
        KINDS.len() as u32
    }

    /// Town kind `k`'s name ("Basalt Forge"), or empty.
    pub fn town_kind_name(&self, k: u32) -> String {
        KINDS.get(k as usize).map_or_else(String::new, |d| d.name.to_string())
    }

    /// Town kind `k`'s colour on the maps (`0xRRGGBB`), or 0.
    pub fn town_kind_colour(&self, k: u32) -> i32 {
        KINDS.get(k as usize).map_or(0, |d| d.colour)
    }

    /// "Basalt Forge, a village, 474 blocks from spawn" for the depot with a cell at (x, y, z); empty for none.
    pub fn town_heading(&self, x: i32, y: i32, z: i32) -> String {
        self.town_at(IVec3::new(x, y, z)).map_or_else(String::new, |t| self.town_heading_of(t))
    }

    /// What its perk does ("Perk: …"), or empty.
    pub fn town_perk(&self, x: i32, y: i32, z: i32) -> String {
        self.town_at(IVec3::new(x, y, z)).and_then(|t| t.perk_text()).unwrap_or_default()
    }

    /// The harbour whose depot has a cell at (x, y, z): `[product (0 for none), then (raw material, price, paid) per
    /// line of its price]`; empty for any other depot.
    pub fn harbour_contract(&self, x: i32, y: i32, z: i32) -> Vec<u32> {
        let Some(t) = self.town_at(IVec3::new(x, y, z)).filter(|t| t.kind == HARBOUR) else { return Vec::new() };
        let mut out = vec![u32::from(t.product.0)];
        for (&(item, n), &paid) in price(t.product).into_iter().flatten().zip(&t.paid) {
            out.extend([u32::from(item.0), n, paid]);
        }
        out
    }

    /// What that harbour may take on: the products it offers that the players' machines have made, in item order.
    pub fn harbour_offers(&self, x: i32, y: i32, z: i32) -> Vec<u32> {
        let Some(t) = self.town_at(IVec3::new(x, y, z)).filter(|t| t.kind == HARBOUR) else { return Vec::new() };
        let s = &self.sim.settlements;
        (0..ITEM_COUNT as u16)
            .filter(|&i| {
                let item = ItemId(i);
                if !s.offers(item) {
                    return false;
                }
                match crate::stock::species_of_pair(item) {
                    Some(sp) => t.product == item || self.sim.starter_pair_eligible(sp, Some(t.pos)),
                    None => true,
                }
            })
            .map(u32::from)
            .collect()
    }

    /// How many times its raw materials a harbour asks for a product.
    pub fn harbour_price_factor(&self) -> u32 {
        crate::settlements::harbour::PRICE as u32
    }

    /// Chooses what that harbour sends out (0 for nothing; next tick).
    pub fn set_harbour_product(&mut self, x: i32, y: i32, z: i32, item: u16) {
        if let Some(pos) = self.town_at(IVec3::new(x, y, z)).map(|t| t.pos) {
            self.act(Action::SetHarbourProduct { pos, item: ItemId(item) });
        }
    }

    /// Each town's state in founding order: 0 growing or supplied, 1 stalled, 2 dormant (its depot broken).
    pub fn town_states(&self) -> Vec<u32> {
        self.sim.settlements.towns.iter().map(|t| u32::from(t.state())).collect()
    }

    /// Town `i`'s news in its state now: "Your basalt forge has stalled: short of Coal Ore and Quicklime" or "Your basalt
    /// forge is supplied again"; empty for a dormant town or none.
    pub fn town_news(&self, i: u32) -> String {
        let Some(t) = self.sim.settlements.towns.get(i as usize).filter(|t| !t.dormant) else { return String::new() };
        let kind = KINDS[t.kind as usize].name.to_lowercase();
        if !t.stalled {
            return format!("Your {kind} is supplied again");
        }
        let short = self.short_of(t);
        let list = match short.split_last() {
            Some((last, [])) => last.to_string(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => "its upkeep".to_string(),
        };
        format!("Your {kind} has stalled: short of {list}")
    }
}
