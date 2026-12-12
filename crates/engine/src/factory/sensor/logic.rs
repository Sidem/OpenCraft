//! Universal stat reader, logic gates, cyclic timers, and 8-channel signal bus for `LOGIC-CTRL`.
//!
//! Pure deterministic integer math over read-only world/factory/farm/weather/settlement state (`LogicWorld`).
//! Channels `1..=8` (`0` = none) are the radio: every sensor, gate and breaker in the world shares them, with no wire.
//! Signal wires (`factory/signal.rs`) have no such limit; a circuit of any size is wired.

use crate::block::{self, tex};
use crate::daytime::{sunlight, DAY_TICKS, START};
use crate::farm::{Farms, Field, FieldStatus};
use crate::math::IVec3;
use crate::settlements::Settlements;
use crate::stock::{Stock, MAX_COVER_KG_HA, MAX_PEN_AGENTS};
use crate::weather::{Atmosphere, Climate, Reading};
use crate::world::World;
use crate::TICK_RATE;

use super::super::links::Slot;
use super::super::pipes::Part;
use super::super::process::{Energy, Pick};
use super::super::Factory;

/// Number of global logic signal channels (`1..=8`; `0` means none).
pub const CHANNEL_COUNT: u8 = 8;

/// Channel names & RGB hex colours (indices `1..=8`; index `0` is none).
pub const CHANNEL_NAMES: [&str; 9] = ["None", "Red", "Amber", "Green", "Cyan", "Blue", "Violet", "Pink", "White"];
pub const CHANNEL_COLOURS: [u32; 9] =
    [0x94a3b8, 0xef4444, 0xf59e0b, 0x22c55e, 0x06b6d4, 0x3b82f6, 0xa855f7, 0xec4899, 0xf8fafc];

#[inline]
pub fn channel_name(ch: u8) -> &'static str {
    CHANNEL_NAMES.get(usize::from(ch)).copied().unwrap_or("None")
}

#[inline]
pub fn channel_colour(ch: u8) -> u32 {
    CHANNEL_COLOURS.get(usize::from(ch)).copied().unwrap_or(0x94a3b8)
}

/// Texture layer used on 3D Sensor / Power Breaker channel badges (`ch` in `1..=8`).
#[inline]
pub fn channel_layer(ch: u8) -> u16 {
    match ch {
        1 => tex::LAMP_RED,
        2 => tex::LAMP_YELLOW,
        3 => tex::LAMP_GREEN,
        4 => tex::PIPE_WATER,
        5 => tex::LAMP_BLUE,
        6 => tex::VIOLET_PACK,
        7 => tex::GROW_DIODE,
        8 => tex::PIGMENT_WHITE,
        _ => tex::FRAME,
    }
}

/// Measurable stat a Sensor can read (`u8` saved from `SAVE_VERSION = 108`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum StatKind {
    #[default]
    Auto = 0,
    SoilMoisture = 1,
    CropGrowth = 2,
    SkyLight = 3,
    ClockHour = 4,
    Temperature = 5,
    Humidity = 6,
    Rain = 7,
    StorageFill = 8,
    PipeWater = 9,
    BatteryCharge = 10,
    PowerGrid = 11,
    TownSupplied = 12,
    SoilN = 13,
    SoilP = 14,
    SoilK = 15,
    PastureCover = 16,
    HerdCount = 17,
    BeltPulse = 18,
}

pub const STAT_COUNT: usize = 19;

impl StatKind {
    pub const fn from_u8(v: u8) -> Option<StatKind> {
        match v {
            0 => Some(StatKind::Auto),
            1 => Some(StatKind::SoilMoisture),
            2 => Some(StatKind::CropGrowth),
            3 => Some(StatKind::SkyLight),
            4 => Some(StatKind::ClockHour),
            5 => Some(StatKind::Temperature),
            6 => Some(StatKind::Humidity),
            7 => Some(StatKind::Rain),
            8 => Some(StatKind::StorageFill),
            9 => Some(StatKind::PipeWater),
            10 => Some(StatKind::BatteryCharge),
            11 => Some(StatKind::PowerGrid),
            12 => Some(StatKind::TownSupplied),
            13 => Some(StatKind::SoilN),
            14 => Some(StatKind::SoilP),
            15 => Some(StatKind::SoilK),
            16 => Some(StatKind::PastureCover),
            17 => Some(StatKind::HerdCount),
            18 => Some(StatKind::BeltPulse),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            StatKind::Auto => "Auto",
            StatKind::SoilMoisture => "Soil Moisture",
            StatKind::CropGrowth => "Crop Growth",
            StatKind::SkyLight => "Sky Light",
            StatKind::ClockHour => "Clock Hour",
            StatKind::Temperature => "Temperature",
            StatKind::Humidity => "Air Humidity",
            StatKind::Rain => "Rainfall",
            StatKind::StorageFill => "Storage / Belt",
            StatKind::PipeWater => "Pipe Water",
            StatKind::BatteryCharge => "Battery Charge",
            StatKind::PowerGrid => "Power Grid",
            StatKind::TownSupplied => "Town Upkeep",
            StatKind::SoilN => "Soil N",
            StatKind::SoilP => "Soil P",
            StatKind::SoilK => "Soil K",
            StatKind::PastureCover => "Pasture Grass",
            StatKind::HerdCount => "Herd Count",
            StatKind::BeltPulse => "Belt Pulse",
        }
    }

    pub const fn unit(self) -> &'static str {
        match self {
            StatKind::ClockHour => "h",
            StatKind::Temperature => "°C",
            StatKind::HerdCount | StatKind::BeltPulse => "",
            _ => "%",
        }
    }

    /// The dials that make sense when it is first picked, where those in use do not carry over (night, for the clock).
    pub const fn first_dials(self) -> Option<(i16, i16)> {
        match self {
            StatKind::ClockHour => Some((18, 6)),
            StatKind::BeltPulse => Some((1, 0)),
            _ => None,
        }
    }

    pub const fn bounds(self) -> (i16, i16) {
        match self {
            StatKind::ClockHour => (0, 23),
            StatKind::BeltPulse => (0, 1),
            StatKind::Temperature => (-30, 50),
            StatKind::HerdCount => (0, MAX_PEN_AGENTS as i16),
            _ => (0, 100),
        }
    }
}

/// What a sensor block does (`u8`, saved). Three threes, in the panel's order: what makes a signal by itself
/// (a reading, a switch, a clock), then what its inputs decide, then what takes time or remembers.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum LogicOp {
    /// On and off at the two dials of a reading (`StatKind`).
    #[default]
    Threshold = 0,
    /// Flipped by hand; a button that springs back if its second dial says after how long.
    Switch = 1,
    /// On for one dial's seconds, then off for the other's.
    Timer = 2,
    /// Every input on.
    And = 3,
    /// Any input on.
    Or = 4,
    /// No input on.
    Not = 5,
    /// An odd number of inputs on (with two: one or the other).
    Xor = 6,
    /// Flips each time its input comes on.
    Toggle = 7,
    /// Follows its input late: one dial's seconds to come on, the other's to go off.
    Delay = 8,
}

pub const OP_COUNT: usize = 9;

impl LogicOp {
    pub const ALL: [LogicOp; OP_COUNT] = [
        LogicOp::Threshold,
        LogicOp::Switch,
        LogicOp::Timer,
        LogicOp::And,
        LogicOp::Or,
        LogicOp::Not,
        LogicOp::Xor,
        LogicOp::Toggle,
        LogicOp::Delay,
    ];

    pub fn from_u8(v: u8) -> Option<LogicOp> {
        LogicOp::ALL.get(usize::from(v)).copied()
    }

    /// The op a save from before 115 means by `v`, where 1 and 2 were "always on" and "always off" (now a switch, which
    /// keeps the `on` it was saved with).
    pub fn from_v114(v: u8) -> Option<LogicOp> {
        match v {
            0 | 1 => LogicOp::from_u8(v),
            2..=7 => LogicOp::from_u8(v - 1),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            LogicOp::Threshold => "Sensor",
            LogicOp::Switch => "Switch",
            LogicOp::Timer => "Timer",
            LogicOp::And => "AND",
            LogicOp::Or => "OR",
            LogicOp::Not => "NOT",
            LogicOp::Xor => "XOR",
            LogicOp::Toggle => "Toggle",
            LogicOp::Delay => "Delay",
        }
    }

    /// When it is on, in a few words (tooltips and the panel).
    pub const fn rule(self) -> &'static str {
        match self {
            LogicOp::Threshold => "At each threshold the output changes. Between them it holds its previous state.",
            LogicOp::Switch => "On or off by your hand",
            LogicOp::Timer => "On and off by the clock",
            LogicOp::And => "On while every input is on",
            LogicOp::Or => "Lights up while any input is on. Use as a signal lamp or pass the signal on.",
            LogicOp::Not => "On while no input is on",
            LogicOp::Xor => "On while an odd number of inputs is on",
            LogicOp::Toggle => "Flips when the combined input changes from off to on",
            LogicOp::Delay => "Follows its input, but late",
        }
    }

    /// The dials it starts with. A reading's are percent; a clock's and a delay's are seconds; a switch's second one is
    /// after how many seconds it springs back (0: it stays).
    pub const fn first_dials(self) -> (i16, i16) {
        match self {
            LogicOp::Threshold => (75, 95),
            LogicOp::Timer | LogicOp::Delay => (1, 1),
            _ => (0, 0),
        }
    }

    /// The seconds its two dials can be set to, lowest and highest (`(0, 0)`: that dial does nothing). `None` for a
    /// reading, whose dials go by what it reads.
    pub const fn seconds(self) -> Option<[(i16, i16); 2]> {
        match self {
            LogicOp::Threshold => None,
            LogicOp::Switch => Some([(0, 0), (0, 60)]),
            LogicOp::Timer => Some([(1, 120), (1, 120)]),
            LogicOp::Delay => Some([(0, 120), (0, 120)]),
            _ => Some([(0, 0), (0, 0)]),
        }
    }

    /// What its two dials are called.
    pub const fn dial_names(self) -> [&'static str; 2] {
        match self {
            LogicOp::Switch => ["", "Springs back"],
            LogicOp::Timer => ["On for", "Off for"],
            LogicOp::Delay => ["On after", "Off after"],
            _ => ["On at", "Off at"],
        }
    }

    /// Whether it listens to signal wires and channels.
    pub const fn listens(self) -> bool {
        !matches!(self, LogicOp::Threshold | LogicOp::Switch | LogicOp::Timer)
    }

    /// Whether `on` has `n` of its inputs on (the gates; `None` for a mode that is no gate).
    pub fn gate(self, on: usize, of: usize) -> Option<bool> {
        Some(match self {
            LogicOp::And => of > 0 && on == of,
            LogicOp::Or => on > 0,
            LogicOp::Not => on == 0,
            LogicOp::Xor => on % 2 == 1,
            _ => return None,
        })
    }
}

/// Read-only world context passed from `Sim::step` into `Factory::step_logic`.
pub struct LogicWorld<'a> {
    pub world: &'a World,
    pub farms: &'a Farms,
    pub stock: &'a Stock,
    pub atmosphere: &'a Atmosphere,
    pub settlements: &'a Settlements,
    pub tick: u64,
}

/// Evaluates `stat` for a sensor at `pos` looking behind at `behind`.
pub(super) fn read_stat(f: &Factory, ctx: &LogicWorld<'_>, stat: StatKind, pos: IVec3, behind: IVec3) -> Option<i16> {
    match stat {
        StatKind::BeltPulse => match *f.at.get(&behind)? {
            Slot::Belt(i) => Some(i16::from(f.belts[i as usize].pulse)),
            _ => None,
        },
        StatKind::Auto => read_storage(f, behind)
            .or_else(|| nearest_field(ctx.farms, behind).map(|fld| (fld.moisture / 10) as i16))
            .or_else(|| read_pipe_water(f, behind))
            .or_else(|| read_battery(f, behind))
            .or_else(|| read_power_grid(f, behind))
            .or_else(|| read_town(ctx.settlements, behind)),
        StatKind::SoilMoisture => nearest_field(ctx.farms, behind).map(|fld| (fld.moisture / 10) as i16),
        StatKind::CropGrowth => nearest_field(ctx.farms, behind).map(|fld| match fld.status {
            FieldStatus::Ripe => 100,
            FieldStatus::Growing => (fld.growth_progress(ctx.tick) * 100.0).round() as i16,
            _ => 0,
        }),
        StatKind::SkyLight => {
            let sun = u64::from(sunlight(ctx.tick));
            let sky = nearest_field(ctx.farms, behind)
                .map_or_else(|| local_sky_permille(ctx.world, pos), |fld| u64::from(fld.sky_exposure));
            Some(((sun * sky) / 10_000).min(100) as i16)
        }
        StatKind::ClockHour => Some(((((ctx.tick + START) % DAY_TICKS) * 24) / DAY_TICKS) as i16),
        StatKind::Temperature => {
            if let Some(fld) = nearest_field(ctx.farms, behind).or_else(|| nearest_field(ctx.farms, pos)) {
                if fld.enclosed || fld.heat_tenths > 0 {
                    return Some((fld.air_temp_tenths(ctx.world, ctx.tick) / 10) as i16);
                }
            }
            let climate = Climate::at(ctx.world.generator(), pos.x, pos.z);
            Some((climate.day_mean(pos.y, ctx.tick) / 10) as i16)
        }
        StatKind::Humidity => {
            let r = Reading::at(ctx.atmosphere, ctx.world.generator(), pos.x, pos.y, pos.z);
            if let Some(fld) = nearest_field(ctx.farms, behind).or_else(|| nearest_field(ctx.farms, pos)) {
                if fld.enclosed {
                    return Some((fld.air_humidity_permille(r.humidity.max(0) as u32) / 10).clamp(0, 100) as i16);
                }
            }
            Some((r.humidity / 10).clamp(0, 100) as i16)
        }
        StatKind::Rain => {
            let r = Reading::at(ctx.atmosphere, ctx.world.generator(), pos.x, pos.y, pos.z);
            Some((r.sky.precip / 10).clamp(0, 100) as i16)
        }
        StatKind::StorageFill => read_storage(f, behind),
        StatKind::PipeWater => read_pipe_water(f, behind),
        StatKind::BatteryCharge => read_battery(f, behind),
        StatKind::PowerGrid => read_power_grid(f, behind),
        StatKind::TownSupplied => read_town(ctx.settlements, behind),
        StatKind::SoilN => nearest_field(ctx.farms, behind).map(|fld| i16::from(fld.soil_bars().0)),
        StatKind::SoilP => nearest_field(ctx.farms, behind).map(|fld| i16::from(fld.soil_bars().1)),
        StatKind::SoilK => nearest_field(ctx.farms, behind).map(|fld| i16::from(fld.soil_bars().2)),
        StatKind::PastureCover => ctx
            .stock
            .pen_near(behind, 6)
            .or_else(|| ctx.stock.pen_near(pos, 6))
            .map(|p| ((u32::from(p.cover_kg_ha) * 100) / u32::from(MAX_COVER_KG_HA)).min(100) as i16),
        StatKind::HerdCount => ctx
            .stock
            .pen_near(behind, 6)
            .or_else(|| ctx.stock.pen_near(pos, 6))
            .map(|p| p.animals.len().min(MAX_PEN_AGENTS) as i16),
    }
}

/// Evaluates threshold hysteresis (or wrap-around day/night window for `ClockHour`).
pub(super) fn eval_threshold(stat: StatKind, val: i16, on_at: i16, off_at: i16, prev: bool) -> bool {
    if stat == StatKind::BeltPulse {
        return val != 0;
    }
    if stat == StatKind::ClockHour {
        return if on_at <= off_at { val >= on_at && val < off_at } else { val >= on_at || val < off_at };
    }
    if on_at <= off_at {
        if val <= on_at {
            true
        } else if val >= off_at {
            false
        } else {
            prev
        }
    } else if val >= on_at {
        true
    } else if val <= off_at {
        false
    } else {
        prev
    }
}

/// Deterministic cyclic timer: ON for `on_s` seconds, OFF for `off_s` seconds.
pub(super) fn eval_timer(tick: u64, on_at: i16, off_at: i16) -> bool {
    let on_s = u64::from(on_at.max(1) as u16);
    let off_s = u64::from(off_at.max(1) as u16);
    let sec = tick / u64::from(TICK_RATE);
    (sec % (on_s + off_s)) < on_s
}

/// Finds a field directly at `behind`, directly beneath `behind`, or nearest within 4 horizontal blocks.
fn nearest_field(farms: &Farms, behind: IVec3) -> Option<&Field> {
    let down = IVec3::new(behind.x, behind.y - 1, behind.z);
    if let Some(f) = farms.field_at(behind).or_else(|| farms.field_at(down)) {
        return Some(f);
    }
    farms
        .fields
        .iter()
        .filter(|f| {
            (f.min.y - behind.y).abs() <= 2
                && behind.x >= f.min.x - 4
                && behind.x <= f.max_x() + 4
                && behind.z >= f.min.z - 4
                && behind.z <= f.max_z() + 4
        })
        .min_by_key(|f| {
            let c = f.center();
            (c.x - behind.x).abs() + (c.z - behind.z).abs()
        })
}

fn local_sky_permille(world: &World, pos: IVec3) -> u64 {
    for dy in 1..=24 {
        let p = IVec3::new(pos.x, pos.y + dy, pos.z);
        let Some(b) = world.get_block(p) else { continue };
        if b == block::AIR || block::is_glass(b) || block::LIQUID[b as usize] {
            continue;
        }
        if block::is_leaves(b) {
            return 400;
        }
        if block::OPAQUE[b as usize] || block::SOLID[b as usize] {
            return 0;
        }
    }
    1000
}

fn read_storage(f: &Factory, cell: IVec3) -> Option<i16> {
    f.level_at(cell).map(i16::from)
}

fn read_pipe_water(f: &Factory, cell: IVec3) -> Option<i16> {
    match *f.at.get(&cell)? {
        Slot::Pipe(i) => {
            let p = &f.pipework[i as usize];
            if p.part == Part::Pump {
                let hold = super::super::pumping::PUMP_TIERS[usize::from(p.tier)].hold.max(1);
                Some(((p.held * 100) / hold).min(100) as i16)
            } else {
                Some(if p.pressure > 0 { (u32::from(p.pressure) / 10).min(100) as i16 } else { 0 })
            }
        }
        Slot::Process(i) => {
            let p = &f.processors[i as usize];
            p.takes_water().then(|| ((p.steam.water * 100) / 4).min(100) as i16)
        }
        _ => None,
    }
}

fn read_battery(f: &Factory, cell: IVec3) -> Option<i16> {
    let &Slot::Process(i) = f.at.get(&cell)? else { return None };
    let p = &f.processors[i as usize];
    (p.energy() == Energy::Accumulator).then(|| i16::from(p.accumulator_pct()))
}

fn read_power_grid(f: &Factory, cell: IVec3) -> Option<i16> {
    let pole = match *f.at.get(&cell)? {
        Slot::Pole(i) => Some(i),
        Slot::Process(i) => f.power.process_pole.get(i as usize).copied().flatten(),
        Slot::Miner(i) => f.power.miner_pole.get(i as usize).copied().flatten(),
        Slot::Generator(i) => f.power.gen_pole.get(i as usize).copied().flatten(),
        Slot::Pipe(i) => f.power.pipe_pole.get(i as usize).copied().flatten(),
        _ => None,
    }?;
    let speed = f.power.speed(Some(pole));
    Some((speed / 10).min(100) as i16)
}

fn read_town(settlements: &Settlements, cell: IVec3) -> Option<i16> {
    settlements
        .towns
        .iter()
        .filter(|t| !t.dormant)
        .filter(|t| {
            let d = t.pos - cell;
            d.x.abs() <= 4 && d.z.abs() <= 4 && d.y.abs() <= 4
        })
        .min_by_key(|t| {
            let d = t.pos - cell;
            d.x.abs() + d.z.abs() + d.y.abs()
        })
        .map(|t| if t.stalled { 0 } else { 100 })
}

/// Checks if a processor at `cell` can be switched directly by an adjacent sensor (Sprinklers, Grow Lights, Heaters).
pub(super) fn switchable_process(pick: Pick) -> bool {
    matches!(pick, Pick::Irrigate | Pick::GrowLight | Pick::Heat)
}
