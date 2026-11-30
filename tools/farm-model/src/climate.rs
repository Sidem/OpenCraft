//! The game's calendar and climate, copied from `crates/engine/src/daytime.rs` and `weather/climate.rs` (integer maths
//! kept). A game year is one real year of biology: 36 game days, so one game day stands for 365/36 real days.

pub const TICK_RATE: u64 = 60;
pub const DAY_TICKS: u64 = 20 * 60 * TICK_RATE;
pub const YEAR_DAYS: u64 = 36;
pub const YEAR_TICKS: u64 = YEAR_DAYS * DAY_TICKS;
const START: u64 = DAY_TICKS * 7 / 24;
/// Real days of biology in one game day when the calendar is true to life.
pub const R: f64 = 365.0 / YEAR_DAYS as f64;

fn wave(at: i64, period: i64) -> i64 {
    let half = period / 2;
    if at < half {
        4000 * at * (half - at) / (half * half)
    } else {
        -4000 * (at - half) * (2 * half - at) / (half * half)
    }
}

/// `Climate::mean_temperature` at sea level on game day `day` (midday), in °C, for a climate `warmth` (thousandths).
pub fn day_mean_c(warmth: i32, day: u64) -> f64 {
    let year = YEAR_TICKS as i64;
    let at = (day * DAY_TICKS + DAY_TICKS / 2 + START) as i64;
    let yw = 120 * wave((at + year - year / 8) % year, year) / 1000;
    let mean = 100 + i64::from(warmth) * 400 / 1000;
    (mean + yw) as f64 / 10.0
}

pub const CLIMATES: [(&str, i32); 5] =
    [("tundra", -500), ("cool", -200), ("temperate", 0), ("warm", 250), ("hot", 500)];
