//! A fishing ground's card (`FARM-FACE`, the shape is `food/card.rs`): its kind of fish, one Stock bar (what it holds
//! now, a share of its unfished stock), what a day's fishing at the most it can sustain would land, and its tonnes,
//! yearly limit and size as the detail. Shown with a rod in hand over the water it lives in (`rod_hands.rs`).
//!
//! Invariants: reads only. To show another ground fact: a chip in `detail`.

use super::rod::catch_of;
use super::{Ground, KINDS};
use crate::daytime::YEAR_DAYS;
use crate::food::card::{tone, SourceCard};

/// The card for `ground`, holding `stock_kg` of fish now.
pub fn ground_card(ground: &Ground, stock_kg: u64) -> SourceCard {
    let pct = (stock_kg * 100 / ground.k_kg.max(1)) as u32;
    let (fish, kg) = catch_of(ground);
    let msy = ground.msy_kg_year();
    SourceCard {
        state: KINDS[usize::from(ground.kind)].name.to_string(),
        tone: tone(pct),
        health: "Stock",
        pct: Some(pct),
        yields: vec![(fish, (msy / YEAR_DAYS / u64::from(kg.max(1))) as u32)],
        detail: vec![
            format!("{} t of fish", stock_kg / 1000),
            format!("Up to {} t a year", msy / 1000),
            format!("{} cells", ground.cells),
        ],
        action: None,
    }
}
