//! A pen's card (`FARM-FACE`, the shape is `food/card.rs`): the herd, one Condition bar (how well fed it is: full
//! while hunger costs no produce, empty when it stops it), what it gives (its produce a day, and the meat its grown animals would make at the
//! Abattoir), and grass, trough and head count as the detail. The animals' genetics stay visible as their looks.
//!
//! Invariants: reads only. To show another pen fact: a chip in `detail`.

use super::pen::{Pen, MAX_COVER_KG_HA, STARVING, WELL_FED};
use super::species::Species;
use crate::food::card::SourceCard;
use crate::item::ItemId;
use crate::recipes::{Category, MACHINE_RECIPES};

impl Pen {
    /// The card for the pen behind a targeted Pasture Gate (`STOCK-TRADE`: previews fence gaps, enclosure, grazing or
    /// feed requirement, first output timing, and teaches routing produce/manure before surplus processing).
    pub fn card(&self) -> SourceCard {
        let mut card = SourceCard {
            state: "Open · fence in grass around the gate".to_string(),
            tone: "err",
            health: "Condition",
            pct: None,
            yields: Vec::new(),
            detail: Vec::new(),
            action: None,
        };
        if !self.enclosed {
            if let Some(gap) = self.gap {
                let dx = gap.x - self.gate.x;
                let dz = gap.z - self.gate.z;
                card.state = format!("Fence gap · close opening at ({dx:+}, {dz:+}) from gate");
            }
            card.detail.push("Enclose grass with Wood Fence around the gate".to_string());
            return card;
        }
        let grass = u32::from(self.cover_kg_ha) * 100 / u32::from(MAX_COVER_KG_HA);
        card.detail = vec![
            format!("Grass {grass}%"),
            format!("Trough {} kg", self.trough_dm_tenths / 10),
            format!("{} grass cells", self.grass_cells),
        ];
        let Some(species) = self.species.filter(|_| !self.animals.is_empty()) else {
            card.state = "Empty pen · enclosed · order a breeding pair at a Harbour".to_string();
            card.tone = "off";
            card.detail.push("Cattle & Sheep graze grass · Pigs & Chickens need trough feed".to_string());
            return card;
        };
        let spec = species.spec();
        let adults = self.animals.iter().filter(|a| a.is_mature()).count() as u32;
        let young = self.animals.len() as u32 - adults;
        card.state = format!("{} · {adults} grown, {young} young", spec.name);
        card.tone = "ok";
        // An animal ready for its next meal is still well fed, so the bar stays still through a normal day.
        let range = u32::from(STARVING - WELL_FED);
        let fed: u32 = self.animals.iter().map(|a| u32::from(STARVING.saturating_sub(a.hunger)).min(range)).sum();
        card.pct = Some(fed * 100 / (range * self.animals.len() as u32));
        // Produce a day: what each grown producer gives (females; every sheep is shorn).
        let producers =
            self.animals.iter().filter(|a| a.is_mature() && (!a.male || species == Species::Sheep)).count() as u32;
        let produce = producers * u32::from(spec.product_milli_day) * super::pen::YIELD / 1000;
        let feed_note = if spec.grazes_grass { "Grazes grass" } else { "Needs trough feed" };
        if spec.product_milli_day > 0 {
            let prod_name = crate::item::name(spec.product_item);
            card.detail.push(format!("{feed_note} · Route {prod_name} out front & Manure out side"));
            card.yields.push((spec.product_item, produce));
            if self.product_milli == 0 && producers > 0 {
                card.detail.push(format!("First {prod_name} by next collection (~2 min)"));
            }
        } else {
            card.detail.push(format!("{feed_note} · Route Manure out side; surplus crates out front"));
        }
        if !spec.grazes_grass && self.trough_dm_tenths == 0 {
            card.tone = "warn";
            card.state.push_str(" · Add wheat, bran, straw, potatoes or whey");
        }
        // Only surface surplus processing once the pen actually has surplus or for meat-only species (Pigs).
        if self.has_surplus_adults() || spec.product_milli_day == 0 {
            if let Some((meat, per_head)) = meat_of(spec.crate_item) {
                card.yields.push((meat, per_head));
                card.detail.push("Surplus crate: relocate to a new gate or route to Abattoir".to_string());
            }
        }
        card
    }
}

/// The meat the Abattoir makes from one crate of `crate_item`, and how much.
fn meat_of(crate_item: ItemId) -> Option<(ItemId, u32)> {
    let r = MACHINE_RECIPES.iter().find(|r| r.category == Category::Abattoir && r.inputs[0].0 == crate_item)?;
    r.outputs.first().copied()
}
