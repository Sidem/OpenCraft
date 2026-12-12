//! One card for every food source (`FARM-FACE`, `docs/specs/archive/food.md` section 5): a field, a pen and a fishing ground
//! all show their state, one health bar (Fertility, Condition, Stock), what they yield (item icons, which carry each
//! food's macro strip) and, while the player crouches, the numbers behind the bar as chips. The HUD has no hover while
//! the mouse steers, so crouching stands in for a tooltip (a `Hold Ctrl` key chip says so).
//!
//! Invariants: presentation text only (`web/src/ui/target-card.ts` draws it), built from what the source passes in.
//! To add a source: fill a [`SourceCard`] (`farm/card.rs`, `stock/card.rs`, `fish/card.rs`).

use crate::factory::{hud_bar, hud_items, hud_keys, hud_stats, hud_status};
use crate::item::ItemId;

/// What a food source shows.
pub struct SourceCard {
    /// The status line: what it is and what it is doing, and its tone (`ok`, `warn`, `err`, `off`, `info`).
    pub state: String,
    pub tone: &'static str,
    /// The health bar's name and its value in percent (`None`: nothing to measure, such as a pen with no herd).
    pub health: &'static str,
    pub pct: Option<u32>,
    /// What it gives: items and how many (a harvest, a day's produce, a catch).
    pub yields: Vec<(ItemId, u32)>,
    /// The numbers behind the bar, shown as chips while the player crouches.
    pub detail: Vec<String>,
    /// What a right click does to it now, as a key chip.
    pub action: Option<&'static str>,
}

/// A health bar's tone: good from [`GOOD`] percent, low from [`LOW`], poor below.
pub const GOOD: u32 = 70;
pub const LOW: u32 = 35;

pub fn tone(pct: u32) -> &'static str {
    if pct >= GOOD {
        "ok"
    } else if pct >= LOW {
        "warn"
    } else {
        "err"
    }
}

impl SourceCard {
    /// The card's lines for the target card, with the detail chips when `details` (the player crouches).
    pub fn render(&self, details: bool) -> String {
        let mut lines = vec![hud_status(self.tone, &self.state)];
        lines.push(match self.pct {
            Some(p) => hud_bar(self.health, u64::from(p), 100, &format!("{p}%"), tone(p)),
            None => hud_bar(self.health, 0, 100, "-", "off"),
        });
        lines.extend(hud_items("Yields", &self.yields));
        let mut keys: Vec<(&str, &str)> = self.action.map(|a| ("RMB", a)).into_iter().collect();
        if details {
            lines.extend(hud_stats(&self.detail));
        } else if !self.detail.is_empty() {
            keys.push(("Hold Ctrl", "Details"));
        }
        if !keys.is_empty() {
            lines.push(hud_keys(&keys));
        }
        lines.join("\n")
    }
}
