//! What a filter sends where: each of its three outputs (straight on, left, right, as `Router::out_dirs` orders them)
//! has a list of picked items, and at least one output takes everything else (`rest`, one bit an output). An item may
//! be picked for several outputs: it goes only those ways, taking turns (`Router::pass_on`); anything not picked goes
//! only to the `rest` outputs (round robin when more than one, as filters before save version 72 sent everything but
//! their item to both sides).
//!
//! Changed only through `Action::FilterPick` and `Action::FilterRest` (`Factory::filter_pick`, `filter_rest`).
//! Invariants: `rest` is never 0; no list holds `NONE`, a repeat or more than `MAX_PICKS`. Before save version 97 an
//! item was on at most one list.

use crate::bytes::{ByteReader, ByteWriter};
use crate::item::{self, ItemId};

/// The outputs, in `Router::out_dirs` order.
pub const STRAIGHT: u8 = 0;
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
/// `FilterPick`'s "out" that sends an item nowhere in particular: off every list, so it goes with everything else.
pub const UNPICKED: u8 = 3;
/// `FilterPick`'s "out" `DROP + o` takes an item off output `o`'s list only.
pub const DROP: u8 = 4;
/// The most items one output can list.
pub const MAX_PICKS: usize = 8;
const OUTPUTS: usize = 3;
const NAMES: [&str; OUTPUTS] = ["Straight on", "Left", "Right"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterRules {
    /// The items picked for each output: straight, left, right.
    pub picks: [Vec<ItemId>; OUTPUTS],
    /// The outputs that take everything not picked: bit `1 << out`.
    pub rest: u8,
}

impl Default for FilterRules {
    /// A new filter passes everything straight on until something is picked for a side.
    fn default() -> Self {
        FilterRules { picks: Default::default(), rest: 1 << STRAIGHT }
    }
}

impl FilterRules {
    /// The rules of a filter from before save version 72: its one item straight on, everything else to the sides.
    pub fn legacy(item: ItemId) -> Self {
        let mut rules = FilterRules { picks: Default::default(), rest: 1 << LEFT | 1 << RIGHT };
        if item != ItemId::NONE {
            rules.picks[STRAIGHT as usize].push(item);
        }
        rules
    }

    /// The outputs `item` may leave by: bit `1 << out`, never 0.
    pub fn outputs(&self, item: ItemId) -> u8 {
        let picked = (0..OUTPUTS).filter(|&o| self.picks[o].contains(&item)).fold(0, |m, o| m | 1 << o);
        if picked != 0 {
            picked
        } else {
            self.rest
        }
    }

    /// Whether `item` may leave by output `out`.
    #[cfg(test)]
    pub fn allows(&self, item: ItemId, out: usize) -> bool {
        self.outputs(item) & 1 << out != 0
    }

    /// Also sends `item` out `out` (other lists keep it), takes it off every list with `UNPICKED`, or off output `o`
    /// only with `DROP + o`. Refused (false) for an unknown item, an output past those, or a full list.
    pub fn pick(&mut self, item: ItemId, out: u8) -> bool {
        if item == ItemId::NONE || !item.is_valid() || out >= DROP + OUTPUTS as u8 {
            return false;
        }
        if out >= DROP {
            self.picks[(out - DROP) as usize].retain(|&i| i != item);
        } else if out == UNPICKED {
            for list in &mut self.picks {
                list.retain(|&i| i != item);
            }
        } else if !self.picks[out as usize].contains(&item) {
            if self.picks[out as usize].len() >= MAX_PICKS {
                return false;
            }
            self.picks[out as usize].push(item);
        }
        true
    }

    /// Makes output `out` the one that takes everything else (alone); what was picked for it goes with everything else,
    /// that is still that way.
    pub fn set_rest(&mut self, out: u8) -> bool {
        if out as usize >= OUTPUTS {
            return false;
        }
        self.rest = 1 << out;
        self.picks[out as usize].clear();
        true
    }

    /// One line an output: where each picked item goes and which way everything else does.
    pub fn describe(&self) -> String {
        let rest = (0..OUTPUTS).filter(|&o| self.rest & 1 << o != 0).count();
        let line = |o: usize| {
            let name = |i: ItemId| match self.outputs(i).count_ones() {
                1 => item::name(i).to_string(),
                _ => format!("{} (in turn)", item::name(i)),
            };
            let picked: Vec<String> = self.picks[o].iter().map(|&i| name(i)).collect();
            let what = match (self.rest & 1 << o != 0, picked.is_empty()) {
                (true, _) if rest > 1 => "everything else (shared)".to_string(),
                (true, _) => "everything else".to_string(),
                (false, true) => "nothing".to_string(),
                (false, false) => picked.join(", "),
            };
            format!("{}: {what}", NAMES[o])
        };
        [LEFT as usize, STRAIGHT as usize, RIGHT as usize].map(line).join("\n")
    }

    /// For the panel (`api/machine.rs`): `rest`, then each output's count and items, straight, left, right.
    pub fn to_ints(&self) -> Vec<i32> {
        let mut out = vec![i32::from(self.rest)];
        for list in &self.picks {
            out.push(list.len() as i32);
            out.extend(list.iter().map(|i| i32::from(i.0)));
        }
        out
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.u8(self.rest);
        for list in &self.picks {
            w.u8(list.len() as u8);
            for &i in list {
                w.item(i);
            }
        }
    }

    /// Reads what `write_state` wrote; `None` when it breaks an invariant.
    pub fn read_state(r: &mut ByteReader) -> Option<Self> {
        let mut rules = FilterRules { picks: Default::default(), rest: r.u8()? };
        if rules.rest == 0 || rules.rest >= 1 << OUTPUTS {
            return None;
        }
        for list in &mut rules.picks {
            let n = r.u8()? as usize;
            if n > MAX_PICKS {
                return None;
            }
            for _ in 0..n {
                let i = r.item()?;
                if i == ItemId::NONE || list.contains(&i) {
                    return None;
                }
                list.push(i);
            }
        }
        Some(rules)
    }
}

#[cfg(test)]
mod tests;
