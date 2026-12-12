//! Managed fishing (`FISH-NET`, `Q-05`): what one haul of a Fishing Platform's net lands. A platform fishes a quarter
//! of the effort that takes a ground's maximum sustainable yield, so four take all of it, and no haul ever takes a
//! stock below half of its unfished size ([`floor_kg`]), where it grows fastest: more platforms share the same yearly
//! catch instead of emptying the sea.
//!
//! Invariants: whole numbers only; what is less than a whole fish is carried to the next haul and stays in the stock
//! until it is landed. The machine is `factory/process/fishing/`; boats will land through [`Fisheries::haul`] too. To
//! tune: [`HAUL_TICKS`] (how long a haul takes; the catch a year does not depend on it).

use crate::daytime::{DAY_TICKS, YEAR_DAYS};
use crate::item::ItemId;

use super::rod::catch_of;
use super::stock::BIOLOGY_K;
use super::{Fisheries, Ground};

/// Ticks one haul takes: the net down, the wait and the net up.
pub const HAUL_TICKS: u64 = 40 * 60;

/// The stock managed fishing leaves in `ground`, kg: half of its unfished size.
pub fn floor_kg(ground: &Ground) -> u64 {
    ground.k_kg.div_ceil(2)
}

/// Grams one haul catches from a stock of `stock_kg`: a quarter of the MSY mortality (`F = r·k/2` a game year) over
/// the haul's time.
fn haul_grams(ground: &Ground, stock_kg: u64) -> u64 {
    let f_milli = ground.r_milli() * BIOLOGY_K / 8;
    stock_kg * f_milli * HAUL_TICKS / (DAY_TICKS * YEAR_DAYS)
}

/// Whole fish a platform lands in a game day from a stock of `stock_kg`.
pub fn day_catch(ground: &Ground, stock_kg: u64) -> (ItemId, u32) {
    let (item, kg) = catch_of(ground);
    (item, (haul_grams(ground, stock_kg) * (DAY_TICKS / HAUL_TICKS) / (u64::from(kg) * 1000)) as u32)
}

impl Fisheries {
    /// Whether `ground` holds at least one fish more than its floor on `today`.
    pub fn can_haul(&self, ground: &Ground, today: u32) -> bool {
        self.stock_kg(ground, today) >= floor_kg(ground) + u64::from(catch_of(ground).1)
    }

    /// Lands one haul from `ground` on `today`: the fish and how many, at most `room` and never below the floor.
    /// `carry_g` holds the grams short of a whole fish from one haul to the next.
    pub fn haul(&mut self, ground: &Ground, today: u32, carry_g: &mut u32, room: u32) -> (ItemId, u32) {
        let (item, kg) = catch_of(ground);
        let stock = self.stock_kg(ground, today);
        let fish_g = u64::from(kg) * 1000;
        let caught_g = u64::from(*carry_g) + haul_grams(ground, stock);
        let spare = stock.saturating_sub(floor_kg(ground)) / u64::from(kg);
        let landed = (caught_g / fish_g).min(spare).min(u64::from(room)) as u32;
        // Whole fish that don't fit or may not be taken swim on.
        *carry_g = (caught_g % fish_g) as u32;
        if landed > 0 {
            self.take_kg(ground, today, landed * kg);
        }
        (item, landed)
    }
}
