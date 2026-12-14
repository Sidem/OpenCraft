//! What an item is good for without any recipe: sown, eaten by a town, fed to animals, spread on a field or put behind a
//! gate. The host shows it in the item's tooltip and guide page (`Game::item_jobs`).
//!
//! Invariant: every line is read from the table of the system that takes the item, so a new feed or fertiliser gets its
//! line by itself. To add a job: a test on the item in [`jobs`], worded as a label of two or three words.

use crate::farm::{crop_of_item, fertiliser_of_item};
use crate::item::{ItemId, WOOL};

/// A nutrient is named when it is at least this share (one in so many) of the fertiliser's richest one.
const NAMED: f64 = 5.0;

/// What `item` does besides going into recipes, most telling first (empty for most items).
pub fn jobs(item: ItemId) -> Vec<String> {
    let mut out = Vec::new();
    let mut add = |text: &str| out.push(text.to_string());
    if crate::stock::is_breeding_pair(item) {
        add("Starter breeding pair for an empty enclosed Pasture Gate");
    }
    if crate::stock::is_livestock_crate(item) {
        add("Relocate surplus pair to a Pasture Gate or process in an Abattoir");
    }
    if crop_of_item(item).is_some() {
        add("Seed");
    }
    if let Some(pf) = crate::food::player_food(item) {
        add(&format!("Ready to eat · {}", pf.kind.label()));
    }
    if crate::food::food(item).is_some() {
        add("Town food");
    }
    if item == WOOL {
        add("Saves a town upkeep");
    }
    if crate::stock::is_feed_item(item) {
        add("Animal feed");
    }
    if let Some(f) = fertiliser_of_item(item) {
        let parts = [("nitrogen", f.n_kg_t + f.fresh_n_kg_t), ("phosphorus", f.p_kg_t), ("potassium", f.k_kg_t)];
        let most = parts.iter().fold(0.0, |m: f64, p| m.max(p.1));
        let named: Vec<&str> = parts.iter().filter(|p| p.1 > 0.0 && p.1 * NAMED >= most).map(|p| p.0).collect();
        add(&format!("Fertiliser ({})", named.join(", ")));
    }
    out
}
