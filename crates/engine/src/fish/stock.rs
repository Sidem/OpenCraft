//! A fished ground's stock (`FISH-GROUND`): Schaefer surplus production, `dB/dt = r·B·(1 − B/K) − catch`, stepped
//! once a game day at biology `k` (`D-043`), as `tools/farm-model/src/fish.rs` steps it. The sea never freezes, so it
//! grows all year.
//!
//! Invariants: whole kilograms in `u64` maths (no floats); a record only exists once a ground was first fished, and
//! catching up a stock left alone replays each missed day in order, so what it holds never depends on when anyone
//! looked. To tune: [`BIOLOGY_K`], the kinds' `r` (`mod.rs`).

use crate::daytime::YEAR_DAYS;

/// Biology runs at 6× the calendar (`D-043`).
pub const BIOLOGY_K: u64 = 6;
/// Longest gap replayed day by day; any stock left this long has long since regrown to its unfished size.
const MAX_REPLAY_DAYS: u32 = 4000;

/// One fished ground: its stock (kg of whole fish) and the game day it was last brought up to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Record {
    pub b_kg: u32,
    pub day: u32,
}

/// One game day of growth for stock `b` of unfished size `k` and intrinsic growth `r_milli` (thousandths a real year).
pub fn grow_day(b: u64, k: u64, r_milli: u64) -> u64 {
    if k == 0 || b >= k {
        return b.min(k);
    }
    let g = u128::from(r_milli * BIOLOGY_K) * u128::from(b) * u128::from(k - b)
        / (u128::from(k) * 1000 * u128::from(YEAR_DAYS));
    (b + g as u64).min(k)
}

impl Record {
    /// An unfished stock of size `k` on day `day`.
    pub fn unfished(k: u64, day: u32) -> Record {
        Record { b_kg: k.min(u64::from(u32::MAX)) as u32, day }
    }

    /// Grows the stock through every day from its last up to `today` (a stock left very long is simply full).
    pub fn catch_up(&mut self, k: u64, r_milli: u64, today: u32) {
        let days = today.saturating_sub(self.day);
        if days > MAX_REPLAY_DAYS {
            self.b_kg = k as u32;
        } else {
            let mut b = u64::from(self.b_kg);
            for _ in 0..days {
                b = grow_day(b, k, r_milli);
            }
            self.b_kg = b as u32;
        }
        self.day = self.day.max(today);
    }

    /// Takes one game day of fishing at mortality `f_milli` (thousandths of the stock a game year): `q·effort·B`.
    /// Returns the kilograms caught.
    pub fn take(&mut self, f_milli: u32) -> u32 {
        let catch = u64::from(self.b_kg) * u64::from(f_milli) / (1000 * YEAR_DAYS);
        self.b_kg -= catch as u32;
        catch as u32
    }
}
