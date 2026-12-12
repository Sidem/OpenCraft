//! What every townsperson does when (`townsfolk/mod.rs`): a pure function of the town, the person and the clock, so
//! every co-op player sees the same people in the same places.
//!
//! A day has [`SLOTS`] slots of [`SLOT`] ticks. The sun decides ([`part`]): people sleep while it is down, stay home
//! awake for the first dark slot, eat together at noon and in the last light while the depot holds food, and between
//! those they chat in pairs, run errands at the depot, stroll to a neighbour's door, or play (children). Rain keeps
//! them home. To tune: the shares in [`doing`]; to add an activity: an [`Act`], its share, its place
//! (`person.rs` `stop`) and its pose (`person.rs` `pose_of`).

use crate::daytime::{sunlight, DAY_TICKS, START};
use crate::math::hash3;
use crate::settlements::{Plot, RoofKind};
use crate::TICK_RATE;

/// Ticks in one slot (75 s, an hour and a half of game time); a day holds a whole number of them.
pub const SLOT: u64 = 75 * TICK_RATE as u64;
pub const SLOTS: u64 = DAY_TICKS / SLOT;
/// The slot of the day that starts at noon.
const NOON: u64 = SLOTS / 2;
/// Most people round one meal.
pub const TABLE: usize = 4;
/// Most children in one ring of play.
pub const RING: usize = 5;
/// In a hundred: pairs that meet for a chat, people on an errand, people who stay in.
const CHAT: u32 = 42;
const ERRAND: u32 = 24;
const INDOORS: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Sleep,
    Home,
    Meal,
    Chat,
    Errand,
    Stroll,
    Play,
}

/// Someone who lives in a town: their house, which of its beds is theirs, and a number of their own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Resident {
    pub plot: u16,
    pub bed: u8,
    pub child: bool,
    pub seed: u32,
}

/// What a person does in a slot, and with whom: `group` names the place they share, `seat` of `seats` is theirs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Doing {
    pub act: Act,
    pub group: u32,
    pub seat: u8,
    pub seats: u8,
}

/// The town as its people's day sees it.
#[derive(Clone, Copy, Debug)]
pub struct Mood {
    pub seed: u32,
    /// The depot holds food.
    pub fed: bool,
    pub rain: bool,
}

/// Who lives in the houses of `plots`, in building order: two to a one-storey house, two and a child to a bigger one,
/// nobody in a small watchtower.
pub fn residents(plots: &[Plot], town: u32) -> Vec<Resident> {
    let mut out = Vec::new();
    for (p, plot) in plots.iter().enumerate() {
        let s = plot.shape();
        let beds = match (s.roof, s.storeys) {
            (RoofKind::Crenel, _) if s.w < 7 => 0,
            (_, 1) => 2,
            _ => 3,
        };
        for bed in 0..beds {
            let seed = hash3(town, p as i32, i32::from(bed), 91);
            out.push(Resident { plot: p as u16, bed, child: bed == 2 || (bed == 1 && p % 3 == 1), seed });
        }
    }
    out
}

/// The slot `tick` falls in, counted from the world's first midnight.
pub fn slot_of(tick: u64) -> u64 {
    (tick + START) / SLOT
}

/// The tick slot `s` starts at, in seconds (negative for slots before the world began).
pub fn starts(s: u64) -> f64 {
    ((s * SLOT) as f64 - START as f64) / f64::from(TICK_RATE)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Night,
    Waking,
    Day,
    Meal,
    Evening,
}

/// Which part of the day slot `s` is, by the sun at its middle.
pub fn part(s: u64) -> Part {
    let up = |s: u64| sunlight((s * SLOT + SLOT / 2).saturating_sub(START)) > 0;
    match (up(s.saturating_sub(1)), up(s), up(s + 1)) {
        (true, false, _) => Part::Evening,
        (_, false, _) => Part::Night,
        (_, _, false) => Part::Meal,
        _ if s % SLOTS == NOON => Part::Meal,
        (false, ..) => Part::Waking,
        _ => Part::Day,
    }
}

/// What person `i` of `people` does in slot `s`.
pub fn doing(people: &[Resident], i: usize, s: u64, mood: &Mood) -> Doing {
    let (n, who) = (people.len(), &people[i]);
    let alone = |act| Doing { act, group: who.seed, seat: 0, seats: 1 };
    let roll = |salt: i32, k: u32| hash3(mood.seed ^ k, s as i32, salt, 7);
    let part = part(s);
    match part {
        Part::Night => return alone(Act::Sleep),
        Part::Evening => return alone(Act::Home),
        Part::Waking if who.seed.is_multiple_of(2) => return alone(Act::Home),
        _ if mood.rain => return alone(Act::Home),
        _ => {}
    }
    // Everyone's number this slot: it picks who sits and who meets with whom.
    let turn = roll(1, 0) as usize % n;
    if part == Part::Meal && mood.fed {
        let rank = (i + turn) % n;
        let (table, seat) = (rank / TABLE, rank % TABLE);
        let seats = TABLE.min(n - table * TABLE);
        return Doing { act: Act::Meal, group: table as u32, seat: seat as u8, seats: seats as u8 };
    }
    // In a slot of play all the town's children run about in rings.
    let play = roll(2, 0).is_multiple_of(2);
    if play && who.child {
        let before = people[..i].iter().filter(|p| p.child).count();
        let all = people.iter().filter(|p| p.child).count();
        let (ring, seats) = (before / RING, RING.min(all - before / RING * RING));
        let seat = (before % RING) as u8;
        return Doing { act: Act::Play, group: roll(3, ring as u32 + 1), seat, seats: seats as u8 };
    }
    // `turn - i` pairs people up: it sends each of two to the other.
    let other = (turn + n - i) % n;
    let pair = i.min(other) as u32;
    if other != i && !(play && people[other].child) && roll(4, pair) % 100 < CHAT {
        let both_up = part != Part::Waking || !people[other].seed.is_multiple_of(2);
        if both_up {
            return Doing { act: Act::Chat, group: roll(5, pair), seat: u8::from(i > other), seats: 2 };
        }
    }
    match roll(6, who.seed) % 100 {
        r if r < ERRAND => alone(Act::Errand),
        r if r < ERRAND + INDOORS => alone(Act::Home),
        _ => Doing { act: Act::Stroll, group: roll(7, who.seed), seat: 0, seats: 1 },
    }
}
