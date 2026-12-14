//! Per-player satiety, packed-meal reserve, safe automatic eating, and home shelter binding (`HUNGER`, `HOME-REST`,
//! D-073). Stored on `PlayerCore` and `Away` (saved since `SAVE_VERSION = 121`).
//!
//! Invariants:
//! - Pure integer simulation ticks (`0..=MAX_SATIETY`, one game day at 60 Hz; 3,600 ticks = 1 minute).
//! - Auto-eat pulls ONLY from `reserve` at the first tick the entire portion fits (`satiety + gain <= MAX_SATIETY`),
//!   so zero ticks are wasted and no portion is ever cut short before any warning or `hungry_ticks` increment.
//! - The reserve is the meal slot beside the hotbar (`FOOD-RETUNE`): the cursor drops a ready-to-eat stack into it
//!   (`click_cursor`) and shift-click packs one from the inventory.
//! - Fed benefit (+15% bare-hand mining and hand crafting) is removed cleanly at `0`; locomotion, flight, reach,
//!   powered tools, machines, and research are never impaired.

use crate::bytes::{ByteReader, ByteWriter};
use crate::food::player::{is_edible, satiety_ticks, MAX_SATIETY};
use crate::inventory::{click_stack, Inventory, Stack};
use crate::item::{stack_size, ItemId};
use crate::math::IVec3;

/// Hand-work speed bonus in thousandths while fed (`+15%` bare-hand mining and hand crafting; `0` when hungry).
pub const FED_HAND_BONUS_PERMILLE: u32 = 150;
/// `Action::PackMeal` slot meaning "the meal slot clicked with the cursor stack" (`u16::MAX` is the reserve itself).
pub const MEAL_SLOT_CLICK: u16 = u16::MAX - 1;
/// Threshold in ticks below which a quiet low-satiety warning shows when reserve cannot cover the next meal (5 min).
pub const LOW_SATIETY_TICKS: u32 = 18_000;

/// Per-player satiety, dedicated meal reserve, auto-eat toggle, hunger telemetry, and home bed/box binding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hunger {
    /// Current satiety in integer simulation ticks (`0..=MAX_SATIETY`). Starts full.
    pub satiety: u32,
    /// Dedicated packed-meal reserve slot (holds one stack of a whitelisted ready-to-eat food).
    pub reserve: Stack,
    /// Whether auto-eat is enabled for `reserve` (default `true`).
    pub auto_eat: bool,
    /// Total active ticks spent at `satiety == 0` (telemetry before any fatigue tuning; minutes = ticks / 3600).
    pub hungry_ticks: u64,
    /// Sheltered home bed cell (`HOME-REST`), cleared automatically if the bed or shelter is destroyed.
    pub home: Option<IVec3>,
    /// Designated adjacent storage box beside `home` for meal reserve refills and optional drone fetch.
    pub meal_box: Option<IVec3>,
}

impl Default for Hunger {
    fn default() -> Self {
        Self::full()
    }
}

impl Hunger {
    /// Fresh full character (also the one-time migration default for pre-v121 characters).
    pub const fn full() -> Self {
        Self {
            satiety: MAX_SATIETY,
            reserve: Stack { item: ItemId::NONE, count: 0 },
            auto_eat: true,
            hungry_ticks: 0,
            home: None,
            meal_box: None,
        }
    }

    /// Ticks of satiety that would be wasted if the player manually ate `item` right now (`0` if it fits cleanly).
    pub fn manual_waste(&self, item: ItemId) -> u32 {
        let gain = satiety_ticks(item);
        if gain == 0 {
            return 0;
        }
        self.satiety.saturating_add(gain).saturating_sub(MAX_SATIETY)
    }

    /// Applies eating one whitelisted `item`. Returns `Some(wasted_ticks)` if edible, else `None`.
    pub fn eat_item(&mut self, item: ItemId) -> Option<u32> {
        let gain = satiety_ticks(item);
        if gain == 0 {
            return None;
        }
        let waste = self.satiety.saturating_add(gain).saturating_sub(MAX_SATIETY);
        self.satiety = self.satiety.saturating_add(gain).min(MAX_SATIETY);
        Some(waste)
    }

    /// Packs up to `count` of an edible item from `inv.slots[slot]` into `self.reserve`. Returns how many moved.
    pub fn pack_from(&mut self, inv: &mut Inventory, slot: usize, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        let Some(s) = inv.slots.get_mut(slot) else { return 0 };
        if s.is_empty() || !is_edible(s.item) {
            return 0;
        }
        if !self.reserve.is_empty() && self.reserve.item != s.item {
            return 0;
        }
        let max = stack_size(s.item);
        let room = max.saturating_sub(self.reserve.count);
        let moved = count.min(s.count).min(room);
        if moved == 0 {
            return 0;
        }
        self.reserve.item = s.item;
        self.reserve.count += moved;
        s.count -= moved;
        if s.count == 0 {
            *s = Stack::default();
        }
        inv.version = inv.version.wrapping_add(1);
        moved
    }

    /// An inventory-screen click on the meal slot with the cursor stack: an empty cursor picks the reserve up; a
    /// ready-to-eat stack goes in, merges or swaps like any slot; anything else is refused. Returns whether it changed.
    pub fn click_cursor(&mut self, inv: &mut Inventory) -> bool {
        if !inv.cursor.is_empty() && !is_edible(inv.cursor.item) {
            return false;
        }
        let changed = click_stack(&mut self.reserve, &mut inv.cursor);
        if changed {
            inv.version = inv.version.wrapping_add(1);
        }
        changed
    }

    /// Moves up to `count` items from `self.reserve` back into `inv`. Returns how many moved.
    pub fn unpack_to(&mut self, inv: &mut Inventory, count: u32) -> u32 {
        if count == 0 || self.reserve.is_empty() {
            return 0;
        }
        let want = count.min(self.reserve.count);
        let left = inv.add(self.reserve.item, want);
        let moved = want - left;
        if moved > 0 {
            self.reserve.count -= moved;
            if self.reserve.count == 0 {
                self.reserve = Stack::default();
            }
        }
        moved
    }

    /// Total projected endurance in ticks (current stomach + reserve portions).
    pub fn projected_ticks(&self) -> u64 {
        let res = if self.reserve.is_empty() {
            0
        } else {
            u64::from(self.reserve.count) * u64::from(satiety_ticks(self.reserve.item))
        };
        u64::from(self.satiety) + res
    }

    /// True if `self.reserve` can auto-eat a fitting meal when satiety reaches `after_drain`.
    #[inline]
    fn can_auto_eat_at(&self, after_drain: u32) -> bool {
        if !self.auto_eat || self.reserve.is_empty() {
            return false;
        }
        let gain = satiety_ticks(self.reserve.item);
        gain > 0 && after_drain.saturating_add(gain) <= MAX_SATIETY
    }

    /// Advances hunger by one active simulation tick: drains 1 tick, auto-eats from `reserve` at the first tick the
    /// entire portion fits (before any warning or `hungry_ticks` increment at `0`), and records `hungry_ticks` if empty.
    /// Returns `Some(item)` when a portion was auto-eaten on this tick.
    pub fn step_tick(&mut self) -> Option<ItemId> {
        self.satiety = self.satiety.saturating_sub(1);
        if self.can_auto_eat_at(self.satiety) {
            let item = self.reserve.item;
            let gain = satiety_ticks(item);
            self.reserve.count -= 1;
            if self.reserve.count == 0 {
                self.reserve = Stack::default();
            }
            self.satiety += gain;
            return Some(item);
        }
        if self.satiety == 0 {
            self.hungry_ticks = self.hungry_ticks.saturating_add(1);
        }
        None
    }

    /// True if stepping one more active tick would leave the player at `satiety == 0` with no fitting auto-eat meal
    /// (used to stop fast rest before any uncovered tick).
    pub fn would_go_uncovered_next_tick(&self) -> bool {
        if self.satiety == 0 {
            return !self.can_auto_eat_at(0);
        }
        let next = self.satiety - 1;
        next == 0 && !self.can_auto_eat_at(0)
    }

    /// Exact number of active ticks from now until the player would hit an uncovered tick (taking `auto_eat` and
    /// `reserve` into account), plus `(reserve_left, satiety_left)` after advancing `ticks` ticks.
    pub fn simulate_window(&self, max_ticks: u64) -> (u64, u32, u32, bool) {
        let mut sat = self.satiety;
        let mut count = if self.auto_eat && !self.reserve.is_empty() { self.reserve.count } else { 0 };
        let gain = if count > 0 { satiety_ticks(self.reserve.item) } else { 0 };
        let mut elapsed = 0u64;
        while elapsed < max_ticks {
            if sat == 0 {
                if count > 0 && gain > 0 && gain <= MAX_SATIETY {
                    count -= 1;
                    sat = gain;
                } else {
                    return (elapsed, count, sat, true);
                }
            }
            // Jump directly to the next auto-eat threshold or end of window in O(1) per meal.
            let trigger = if count > 0 && gain > 0 && gain <= MAX_SATIETY { MAX_SATIETY - gain } else { 0 };
            let step_avail = if sat > trigger { u64::from(sat - trigger) } else { 1 };
            let rem = max_ticks - elapsed;
            if rem < step_avail {
                sat -= rem as u32;
                elapsed += rem;
                break;
            }
            if trigger == 0 && count == 0 {
                // Stop 1 tick before hitting 0 (no uncovered tick!).
                let safe = u64::from(sat.saturating_sub(1));
                if safe >= rem {
                    sat -= rem as u32;
                    elapsed += rem;
                    return (elapsed, count, sat, false);
                }
                sat -= safe as u32;
                elapsed += safe;
                return (elapsed, count, sat, true);
            }
            sat -= step_avail as u32;
            elapsed += step_avail;
            if count > 0 && gain > 0 && sat.saturating_add(gain) <= MAX_SATIETY {
                count -= 1;
                sat += gain;
            }
        }
        (elapsed, count, sat, false)
    }

    /// True if the quiet low-satiety warning should display for this player.
    pub fn is_low_warning(&self) -> bool {
        if self.satiety == 0 {
            return true;
        }
        if self.satiety > LOW_SATIETY_TICKS {
            return false;
        }
        // Only warn if auto-eat will NOT cleanly cover them when satiety drops further.
        !(self.auto_eat && !self.reserve.is_empty() && satiety_ticks(self.reserve.item) > 0)
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.u32(self.satiety);
        self.reserve.write_state(w);
        w.bool(self.auto_eat);
        w.u64(self.hungry_ticks);
        w.bool(self.home.is_some());
        if let Some(h) = self.home {
            w.ivec3(h);
        }
        w.bool(self.meal_box.is_some());
        if let Some(b) = self.meal_box {
            w.ivec3(b);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Hunger> {
        let satiety = r.u32()?.min(MAX_SATIETY);
        let reserve = Stack::read_state(r)?;
        if !reserve.is_empty() && !is_edible(reserve.item) {
            return None;
        }
        let auto_eat = r.bool()?;
        let hungry_ticks = r.u64()?;
        let home = if r.bool()? { Some(r.ivec3()?) } else { None };
        let meal_box = if r.bool()? { Some(r.ivec3()?) } else { None };
        Some(Hunger { satiety, reserve, auto_eat, hungry_ticks, home, meal_box })
    }
}
