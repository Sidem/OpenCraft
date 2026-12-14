//! Player-food whitelist (`MEAL-STOVE`, `HUNGER`, D-073): explicitly lists items a human player may eat or pack in
//! their meal reserve. Never inferred from town macros (`FOODS`): raw crops, flour, raw meat, raw fish and oils are
//! cooking ingredients, not ready-to-eat meals.
//!
//! Portions are integer simulation ticks at 60 Hz (`FOOD-RETUNE`, D-076, `docs/specs/meals.md`): a full stomach is
//! one 20-minute game day, a snack a quarter of it, a packed meal half and a hearty meal three quarters, so a player
//! eats about twice a game day.
//!
//! To add a ready-to-eat player food: append a row to [`PLAYER_FOODS`]. To tune hunger: the four constants below.

use crate::daytime::DAY_TICKS;
use crate::item::{ItemId, CHEESE, CHERRIES, COCONUT, MIXED_MEAL, PACKED_MEAL};

/// Full stomach capacity: one game day (20 minutes at 60 Hz).
pub const MAX_SATIETY: u32 = DAY_TICKS as u32;
/// A snack (fruit, cheese): a quarter of a full stomach (5 minutes).
pub const SNACK_TICKS: u32 = MAX_SATIETY / 4;
/// An ordinary packed meal: half a full stomach (10 minutes).
pub const MEAL_TICKS: u32 = MAX_SATIETY / 2;
/// A mixed hearty meal: three quarters of a full stomach (15 minutes).
pub const MIXED_MEAL_TICKS: u32 = MAX_SATIETY / 4 * 3;

/// Meal portion size tier for player eating and packing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum PortionKind {
    Snack = 0,
    Ordinary = 1,
    Mixed = 2,
}

impl PortionKind {
    pub const fn ticks(self) -> u32 {
        match self {
            PortionKind::Snack => SNACK_TICKS,
            PortionKind::Ordinary => MEAL_TICKS,
            PortionKind::Mixed => MIXED_MEAL_TICKS,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            PortionKind::Snack => "Snack (5 min)",
            PortionKind::Ordinary => "Meal (10 min)",
            PortionKind::Mixed => "Hearty meal (15 min)",
        }
    }
}

/// One explicitly whitelisted ready-to-eat item for players.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PlayerFood {
    pub item: ItemId,
    pub kind: PortionKind,
    pub ticks: u32,
}

/// Explicit whitelist of ready-to-eat player foods. Never inferred from `food::FOODS`.
pub const PLAYER_FOODS: &[PlayerFood] = &[
    PlayerFood { item: CHERRIES, kind: PortionKind::Snack, ticks: PortionKind::Snack.ticks() },
    PlayerFood { item: COCONUT, kind: PortionKind::Snack, ticks: PortionKind::Snack.ticks() },
    PlayerFood { item: CHEESE, kind: PortionKind::Snack, ticks: PortionKind::Snack.ticks() },
    PlayerFood { item: PACKED_MEAL, kind: PortionKind::Ordinary, ticks: PortionKind::Ordinary.ticks() },
    PlayerFood { item: MIXED_MEAL, kind: PortionKind::Mixed, ticks: PortionKind::Mixed.ticks() },
];

/// Returns the player-food row for `item`, or `None` for non-edible items and raw cooking ingredients.
pub fn player_food(item: ItemId) -> Option<&'static PlayerFood> {
    PLAYER_FOODS.iter().find(|f| f.item == item)
}

/// Whether a player may eat or pack `item` directly.
#[inline]
pub fn is_edible(item: ItemId) -> bool {
    player_food(item).is_some()
}

/// Satiety ticks restored by eating one `item` (`0` if not directly edible).
#[inline]
pub fn satiety_ticks(item: ItemId) -> u32 {
    player_food(item).map_or(0, |f| f.ticks)
}
