//! Food as Carbs, Fat and Protein (`FOOD-MACROS`, `docs/specs/archive/food.md`, decisions D-055/D-056): what every food item
//! is made of, and how a town picks whole items from its depot to eat a minute of energy in its own mix.
//!
//! - [`FOODS`]: one row per edible item: its mass and its real grams of carbs, fat and protein per kg (USDA, rounded).
//!   Energy is 4 / 9 / 4 kcal per gram ([`KCAL_PER_G`]). The player sees only the three-part share; the grams stay here.
//! - [`diet`]: a town's minute of food energy split by its kind's mix. A macro counts only once the players have made a
//!   food rich enough in it (its share of that food's energy at least the mix asks), and the active macros share the
//!   whole budget, so a town never starts to stall because something new was made (as the old per-food lines worked).
//! - [`cover`]: which whole items go toward a minute's diet, purest first, and the share of it they meet. Leftover
//!   energy from whole items is not kept: nothing new is saved.
//!
//! - [`SORTING`]: the food processors (Mill, Dairy, Abattoir, Fish House), one per source, each splitting any raw good of its
//!   source into the same four slots: Carbs, Fat, Protein, and what goes back to the farm (`food/tests.rs` lints it).
//!
//! Invariants: pure data and pure functions of their arguments (deterministic; item order breaks ties). To add a food:
//! a row in `FOODS` (`food/tests.rs` fails for a food-machine output that is neither a food nor in `NOT_FOOD`).

use crate::item::{
    ItemId, ANIMAL_FAT, BEEF, BUTTER, CHEESE, CHERRIES, CHICKEN, COCONUT, EGGS, FISH_FILLET, FISH_OIL, FLOUR, MILK,
    MUTTON, OILY_FISH, PORK, POTATO, VEG_OIL, VEG_PROTEIN, WHITE_FISH,
};
use crate::recipes::Category;

pub mod card;
pub mod fruit;
pub mod hunger;
pub mod player;
pub mod starter;

pub use fruit::Fruit;
pub use hunger::{Hunger, FED_HAND_BONUS_PERMILLE};
pub use player::{is_edible, player_food, satiety_ticks, MAX_SATIETY, MEAL_TICKS};
#[cfg(test)]
pub use player::{PlayerFood, PortionKind, MIXED_MEAL_TICKS, PLAYER_FOODS, SNACK_TICKS};
pub use starter::{identity_key, StarterGrants};

#[cfg(test)]
mod tests;

/// The three macros' names, in the order of every `[_; 3]` here: Carbs 0, Fat 1, Protein 2.
pub const MACRO_NAMES: [&str; 3] = ["Carbs", "Fat", "Protein"];
/// Food energy per gram of each.
pub const KCAL_PER_G: [u64; 3] = [4, 9, 4];

/// A food: its item, its mass in kg, and its grams of carbs, fat and protein per kg.
pub struct Food {
    pub item: ItemId,
    pub kg: u64,
    pub g_per_kg: [u64; 3],
}

/// Every food a town eats. Crates are 10 kg (a Silo holds 100,000 items in 1,000 t); whole fish are one fish
/// (`fish::rod` lands 3 kg cod, 1 kg herring).
pub const FOODS: &[Food] = &[
    Food { item: POTATO, kg: 10, g_per_kg: [170, 1, 20] },
    Food { item: FLOUR, kg: 10, g_per_kg: [760, 10, 100] },
    Food { item: VEG_OIL, kg: 10, g_per_kg: [0, 1000, 0] },
    Food { item: VEG_PROTEIN, kg: 10, g_per_kg: [200, 10, 650] },
    Food { item: MILK, kg: 10, g_per_kg: [48, 35, 33] },
    Food { item: EGGS, kg: 10, g_per_kg: [7, 95, 126] },
    // Skim-milk cheese: the Dairy churns the cream into butter first.
    Food { item: CHEESE, kg: 10, g_per_kg: [10, 20, 300] },
    Food { item: BUTTER, kg: 10, g_per_kg: [0, 810, 9] },
    // Lean meat: the Abattoir trims the fat into Animal Fat (USDA, lean only).
    Food { item: BEEF, kg: 10, g_per_kg: [0, 50, 220] },
    Food { item: MUTTON, kg: 10, g_per_kg: [0, 60, 200] },
    Food { item: PORK, kg: 10, g_per_kg: [0, 50, 210] },
    Food { item: CHICKEN, kg: 10, g_per_kg: [0, 30, 230] },
    Food { item: ANIMAL_FAT, kg: 10, g_per_kg: [0, 1000, 0] },
    Food { item: WHITE_FISH, kg: crate::fish::rod::WHITE_FISH_KG as u64, g_per_kg: [0, 7, 180] },
    Food { item: OILY_FISH, kg: crate::fish::rod::OILY_FISH_KG as u64, g_per_kg: [0, 90, 180] },
    // The Fish House trims the fat into Fish Oil, so the fillet of any fish is lean; the oil comes in 5 kg cans.
    Food { item: FISH_FILLET, kg: 10, g_per_kg: [0, 20, 180] },
    Food { item: FISH_OIL, kg: 5, g_per_kg: [0, 1000, 0] },
    // Tree fruit (`fruit.rs`): sweet cherries, and the coconut's flesh (its milk and husk left out).
    Food { item: CHERRIES, kg: 10, g_per_kg: [160, 2, 11] },
    Food { item: COCONUT, kg: 10, g_per_kg: [152, 335, 33] },
];

/// The food processors (`FOOD-SYM`): each splits any raw good of its source into Carbs, Fat and Protein out the front
/// and what goes back to the farm, its recipe's last output, out the side (`factory/process/work.rs`).
pub const SORTING: [Category; 4] = [Category::Milling, Category::Dairy, Category::Abattoir, Category::Filleting];

/// Its row, if `item` is a food.
pub fn food(item: ItemId) -> Option<&'static Food> {
    FOODS.iter().find(|f| f.item == item)
}

/// The energy (kcal) one `item` carries as carbs, fat and protein; zeros for anything that is not food.
pub fn kcal(item: ItemId) -> [u64; 3] {
    food(item).map_or([0; 3], |f| std::array::from_fn(|m| f.kg * f.g_per_kg[m] * KCAL_PER_G[m]))
}

/// Its share of each macro in its energy, in per mille (zeros for anything that is not food).
pub fn shares(item: ItemId) -> [u64; 3] {
    let e = kcal(item);
    let total: u64 = e.iter().sum();
    if total == 0 {
        return [0; 3];
    }
    e.map(|x| x * 1000 / total)
}

/// A minute's food energy (kcal) split by `mix` (percent per macro): a macro counts once `made` holds a food whose
/// share of it is at least the mix's; the counted macros share all of `total`. All zeros when none counts.
pub fn diet(total: u64, mix: [u64; 3], made: impl Fn(ItemId) -> bool) -> [u64; 3] {
    let active: [bool; 3] =
        std::array::from_fn(|m| mix[m] > 0 && FOODS.iter().any(|f| made(f.item) && shares(f.item)[m] >= mix[m] * 10));
    let weight: u64 = (0..3).filter(|&m| active[m]).map(|m| mix[m]).sum();
    if weight == 0 {
        return [0; 3];
    }
    std::array::from_fn(|m| if active[m] { total * mix[m] / weight } else { 0 })
}

/// Whole items from what `held` says the depot has that go toward `need` (kcal per macro), in item order, and the
/// share of the need they meet in per mille (each macro counted up to its need). Greedy: while a macro is short (the
/// one furthest from its need, by share), take one of the food purest in it (most of its energy in that macro; lower
/// item id on a tie), among foods rich enough in it (their share of it at least half the need's, so flour is no
/// protein food). A macro no such food is left for stays short. Never takes more than is held.
pub fn cover(held: impl Fn(ItemId) -> u32, need: [u64; 3]) -> (Vec<(ItemId, u32)>, u64) {
    let whole: u64 = need.iter().sum();
    let mut got = [0u64; 3];
    let mut open = need.map(|n| n > 0);
    let mut taken: Vec<(ItemId, u32)> = Vec::new();
    loop {
        // The open macro furthest behind, as a share of its need (cross-multiplied, so no division).
        let short = (0..3)
            .filter(|&m| open[m] && got[m] < need[m])
            .max_by(|&a, &b| ((need[a] - got[a]) * need[b]).cmp(&((need[b] - got[b]) * need[a])).then(b.cmp(&a)));
        let Some(m) = short else { break };
        let left = |item: ItemId| held(item) - taken.iter().find(|t| t.0 == item).map_or(0, |t| t.1);
        let best = FOODS
            .iter()
            .filter(|f| shares(f.item)[m] * whole * 2 >= need[m] * 1000 && left(f.item) > 0)
            .max_by(|a, b| shares(a.item)[m].cmp(&shares(b.item)[m]).then(b.item.0.cmp(&a.item.0)));
        let Some(f) = best else {
            open[m] = false;
            continue;
        };
        match taken.iter_mut().find(|t| t.0 == f.item) {
            Some(t) => t.1 += 1,
            None => taken.push((f.item, 1)),
        }
        let e = kcal(f.item);
        (0..3).for_each(|k| got[k] += e[k]);
    }
    crate::math::sort_small_by_key(&mut taken, |t| t.0 .0);
    let met: u64 = (0..3).map(|m| got[m].min(need[m])).sum();
    (taken, (met * 1000).checked_div(whole).unwrap_or(0))
}
