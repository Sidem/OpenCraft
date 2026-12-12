//! Behaviour bouts and the needs behind them (`FARM-STOCK`): what an animal does next, and how its hunger, tiredness,
//! gut and bowel change each brain tick (6 Hz).
//!
//! Real cattle graze about a third of the day and lie down about half of it, mostly at night, in bouts of an hour or
//! so. So needs here change slowly, and an animal that starts grazing or lying down keeps at it until the need is
//! met (hysteresis), instead of re-deciding six times a second: a grazing or lying bout lasts about a game hour, and a
//! herd lies through the night, getting up once or twice to graze.
//!
//! Invariants: pure integer state on [`Animal`], no new saved fields. Daily totals stay calibrated to
//! `tools/farm-model` through `pasture.rs` and `pen.rs` (pasture and trough eaten per bite, `BITE_SHARE_MILLI`), so
//! a bite here is small and frequent; what is bitten is the grass at the muzzle or a trough within reach (`forage.rs`). To tune: the constants below, then `stock/tests/bouts.rs` measures a herd's day.

use crate::daytime::DAY_TICKS;

use super::agent::{AgentStepResult, Animal, AnimalAction, PeerView, PenEnv, BRAIN_INTERVAL};
use super::brain::BrainOut;
use super::forage::{self, Bite};

/// Hunger at which an animal on food starts grazing (sooner if its brain wants to), must graze, and is full.
const GRAZE_START: u16 = 450;
const GRAZE_URGENT: u16 = 650;
const GRAZE_FULL: u16 = 60;
/// Tiredness at which an animal lies down by day, at night, and is rested.
const REST_START: u16 = 550;
const NIGHT_REST_START: u16 = 150;
const REST_DONE: u16 = 80;
/// Hunger that gets a lying animal up to graze at night.
const NIGHT_WAKE: u16 = 560;
/// `PenEnv::night_or_rain` at or above this is night (rain alone is lower).
const NIGHT: i16 = 800;
/// Hunger grows at this share (thousandths) of the rate `tools/farm-model` was calibrated with, so bouts last 4×
/// longer.
const HUNGER_PACE_MILLI: u32 = 250;
/// Hunger one bite of grass or trough feed fills (thousandths, rounded by tick), and the gut it fills. Smaller
/// bites mean longer grazing for the same daily intake.
const BITE_HUNGER_MILLI: u32 = 1500;
const BITE_GUT: u16 = 5;
/// Tiredness shed every other brain tick while lying down.
const REST_RECOVERY: u16 = 3;
/// A grazing animal ambles along at this fraction of its walking speed, and walks on at the second to find food
/// when there is none at its muzzle.
pub const GRAZE_PACE_DIV: i32 = 8;
pub const SEARCH_PACE_DIV: i32 = 3;
/// Pasture eaten per bite, in thousandths of the calibrated bite (which filled 42 hunger, gut 36), so pasture eaten
/// per day stays as calibrated (`pasture.rs`).
pub const BITE_SHARE_MILLI: u32 = BITE_HUNGER_MILLI * 1000 / (42 * HUNGER_PACE_MILLI);
/// The same for trough feed, whose calibrated bite filled 50 hunger.
pub const TROUGH_SHARE_MILLI: u32 = BITE_HUNGER_MILLI * 1000 / (50 * HUNGER_PACE_MILLI);

/// `milli` thousandths rounded to a whole number, the fraction up or down by a hash of `tick` (so many small bites
/// add up to the right total without a saved remainder).
pub(super) fn dither(milli: u32, tick: u64) -> u32 {
    let roll = (tick.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) % 1000;
    milli / 1000 + u32::from(roll < u64::from(milli % 1000))
}

/// The action `a` takes now, given its brain's drives and what it senses (food and mate/kin closeness `0..=1000`).
pub(super) fn choose(
    a: &Animal,
    brain: &BrainOut,
    env: &PenEnv,
    food_cls: i16,
    mate_cls: i16,
    kin_cls: i16,
) -> AnimalAction {
    let night = env.night_or_rain >= NIGHT;
    let has_food = food_cls >= 180;
    // Hunger gets a lying animal up only if there is something to eat.
    let content = a.hunger < NIGHT_WAKE || !has_food;
    // Keep going: a bout ends when its need is met (or a stronger one wins).
    match a.action {
        AnimalAction::Rest if content && (a.tiredness > REST_DONE || night) => return AnimalAction::Rest,
        AnimalAction::Graze if has_food && a.hunger > GRAZE_FULL && a.tiredness < 900 => return AnimalAction::Graze,
        _ => {}
    }
    if brain.excrete >= 350 && a.excretion >= 650 {
        return AnimalAction::Excrete;
    }
    let tired = a.tiredness >= REST_START || (night && a.tiredness >= NIGHT_REST_START);
    if tired && content && (brain.rest >= 300 || night || a.tiredness >= 800) {
        AnimalAction::Rest
    } else if has_food && (a.hunger >= GRAZE_URGENT || (a.hunger >= GRAZE_START && brain.graze >= 160)) {
        AnimalAction::Graze
    } else if brain.court_follow >= 220 && (mate_cls >= 150 || kin_cls >= 200) {
        AnimalAction::Court
    } else if brain.speed >= 180 {
        AnimalAction::Walk
    } else {
        AnimalAction::Idle
    }
}

/// One brain tick of needs for `a` (hunger, tiredness, digestion, eating, excreting, conceiving), reporting bites,
/// dung and conceptions in `res`.
pub(super) fn step_needs(
    a: &mut Animal,
    env: &PenEnv,
    peers: &[PeerView],
    can_breed: bool,
    tick: u64,
    res: &mut AgentStepResult,
) {
    let pheno = a.phenotype();
    let spec = a.species.spec();
    // Tiredness moves every other brain tick (3 Hz).
    let n = (tick + u64::from(a.id)) / BRAIN_INTERVAL;
    let slow = n.is_multiple_of(2);
    let min_t = spec.comfort_min_t - pheno.cold_bonus_t;
    let max_t = spec.comfort_max_t - pheno.heat_penalty_t;
    let heat_fatigue = u16::from(slow && env.temp_tenths > max_t);
    // Hunger grows at HUNGER_PACE_MILLI of the calibrated rate (2 per brain tick, scaled by the hunger gene, +1 in
    // the cold), the fraction rounded by tick so daily intake matches it exactly.
    let rate = (2 * u32::from(pheno.hunger_rate_mul) / 1000).max(1) + u32::from(env.temp_tenths < min_t);
    a.hunger = (a.hunger + dither(rate * HUNGER_PACE_MILLI, tick ^ u64::from(a.id) << 32) as u16).min(1000);

    // Gut digestion -> converts eaten food into excretion fullness; a full bowel empties mid-bout, as cattle dung
    // while grazing, instead of breaking the bout.
    if a.gut >= 6 {
        a.gut -= 6;
        a.excretion = a.excretion.saturating_add(4).min(1000);
    }
    if a.excretion >= 900 && matches!(a.action, AnimalAction::Graze | AnimalAction::Rest) {
        a.excretion -= 320;
        res.excreted = true;
    }

    let active = u16::from(slow) + heat_fatigue;
    match a.action {
        AnimalAction::Graze => {
            match forage::bite_now(a, env) {
                Bite::Grass(x, z) => res.grazed_at = Some((x, z)),
                Bite::Trough => res.ate_trough = true,
                Bite::Nothing => {}
            }
            if res.grazed_at.is_some() || res.ate_trough {
                let bite = dither(BITE_HUNGER_MILLI, tick ^ u64::from(a.id) << 40) as u16;
                a.hunger = a.hunger.saturating_sub(bite);
                a.gut = (a.gut + BITE_GUT).min(1000);
            }
            a.tiredness = a.tiredness.saturating_add(active).min(1000);
        }
        AnimalAction::Rest => {
            if slow {
                a.tiredness = a.tiredness.saturating_sub(REST_RECOVERY);
            }
        }
        AnimalAction::Excrete => {
            if a.excretion >= 250 {
                a.excretion = a.excretion.saturating_sub(320);
                res.excreted = true;
            }
            a.action = AnimalAction::Idle;
        }
        AnimalAction::Court => {
            a.tiredness = a.tiredness.saturating_add(2 * active).min(1000);
            // Female conceives if courting within 2.2 blocks of a mature male peer!
            if can_breed && !a.male && a.is_mature() && a.gestation_ticks == 0 && a.repro_cooldown == 0 {
                let near = |p: &&PeerView| {
                    p.male && p.mature && (p.x_mm - a.x_mm).abs() <= 2200 && (p.z_mm - a.z_mm).abs() <= 2200
                };
                if let Some(sire) = peers.iter().find(near) {
                    a.gestation_ticks = (u64::from(spec.gestation_days) * DAY_TICKS) as u32;
                    a.sire_genome = sire.genome;
                }
            }
        }
        // Standing tires too, so between grazing bouts the herd lies down to chew the cud.
        AnimalAction::Walk | AnimalAction::Idle => {
            a.tiredness = a.tiredness.saturating_add(active).min(1000);
        }
    }
}
