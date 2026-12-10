//! Bulk agricultural tonnage storage (`TOWN-FOOD`): a single `(item, count)` counter holding up to [`GRAIN_SILO_CAP`]
//! items (**1,000 tonnes** at `10 kg/item`, covering a City's 784 t winter reserve in `docs/specs/farm.md` section 4)
//! instead of individual inventory stacks.
//!
//! Accepts dry farm/food commodities ([`accepts_bulk`]): all eight crops, straw, flour, bran, bread, milled rice and
//! soymeal. Holds one commodity at a time until emptied; feeds the front outlet belt at full belt speed (1 item/tick)
//! and exposes its 0–100% fill to sensors (`factory/sensor.rs`).

use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::Stack;
use crate::item::{self, ItemId, BRAN, BREAD, FLOUR, MILLED_RICE, SOYMEAL, STRAW};
use crate::math::IVec3;

use super::super::belt::Belt;
use super::super::describe::{fmt_int, hud_bar};
use super::super::provenance::Tag;
use super::{Extra, Processor};

/// Maximum items one Grain Silo holds: 100,000 items × 10 kg/item = 1,000 tonnes.
pub const GRAIN_SILO_CAP: u32 = 100_000;

/// Whether `item` is a dry agricultural or food bulk commodity accepted by a Grain Silo.
pub const fn accepts_bulk(item: ItemId) -> bool {
    crate::farm::crop_of_item(item).is_some()
        || matches!(item.0, x if x == STRAW.0 || x == FLOUR.0 || x == BRAN.0 || x == BREAD.0 || x == MILLED_RICE.0 || x == SOYMEAL.0)
}

/// One Grain Silo's bulk commodity store (`Extra::Bulk`; 6 bytes saved).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Bulk {
    pub item: ItemId,
    pub count: u32,
}

impl Bulk {
    /// How many more of `item` fit (0 for non-bulk items or a different commodity while non-empty).
    pub fn room_for(&self, item: ItemId) -> u32 {
        if !accepts_bulk(item) {
            return 0;
        }
        if self.count == 0 || self.item == item {
            GRAIN_SILO_CAP.saturating_sub(self.count)
        } else {
            0
        }
    }

    /// Adds up to `n` of `item`; returns how many went in.
    pub fn add(&mut self, item: ItemId, n: u32) -> u32 {
        let put = n.min(self.room_for(item));
        if put > 0 {
            self.item = item;
            self.count += put;
        }
        put
    }

    /// Offers held items to `take(item, count)`, which returns how many it accepted.
    pub fn drain(&mut self, mut take: impl FnMut(ItemId, u32) -> u32) {
        if self.count == 0 {
            return;
        }
        let taken = take(self.item, self.count).min(self.count);
        self.count -= taken;
        if self.count == 0 {
            self.item = ItemId::NONE;
        }
    }

    /// Fill percentage `0..=100` for sensors (returns at least 1 while non-empty so "holds anything" rules trigger).
    pub fn fullness(&self) -> u8 {
        if self.count == 0 {
            return 0;
        }
        ((u64::from(self.count) * 100) / u64::from(GRAIN_SILO_CAP)).clamp(1, 100) as u8
    }

    /// Pushes one item into the next front outlet belt that accepts it (round-robin).
    pub fn feed(&mut self, outs: &[u32], next_out: &mut usize, belts: &mut [Belt], from: IVec3) {
        if self.count == 0 || outs.is_empty() {
            return;
        }
        let n = outs.len();
        for i in 0..n {
            let slot = (*next_out + i) % n;
            if belts[outs[slot] as usize].accept(self.item, 1, Tag::made_at(from), false, 0.0) {
                self.count -= 1;
                if self.count == 0 {
                    self.item = ItemId::NONE;
                }
                *next_out = (slot + 1) % n;
                return;
            }
        }
    }

    /// Formats the held mass in tonnes (`1 item = 10 kg = 0.01 t`): e.g. `"784 / 1,000 t"`, `"42.5 / 1,000 t"`, `"80 kg / 1,000 t"`.
    pub fn tonnes_label(&self) -> String {
        let cap_t = fmt_int(u64::from(GRAIN_SILO_CAP / 100));
        if self.count == 0 {
            return format!("0 / {cap_t} t");
        }
        if self.count < 10 {
            return format!("{} kg / {cap_t} t", self.count * 10);
        }
        let tenths = self.count / 10;
        let whole = fmt_int(u64::from(tenths / 10));
        let frac = tenths % 10;
        if frac == 0 {
            format!("{whole} / {cap_t} t")
        } else {
            format!("{whole}.{frac} / {cap_t} t")
        }
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.item(self.item);
        w.u32(self.count);
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Bulk> {
        let item = r.item()?;
        let count = r.u32()?.min(GRAIN_SILO_CAP);
        Some(if count == 0 { Bulk::default() } else { Bulk { item, count } })
    }
}

impl Processor {
    /// Bulk silo storage reference, if this processor is a Grain Silo.
    pub fn bulk(&self) -> Option<&Bulk> {
        match &self.extra {
            Extra::Bulk(b) => Some(b),
            _ => None,
        }
    }

    pub(super) fn bulk_room(&self, item: ItemId) -> u32 {
        self.bulk().map_or(0, |b| b.room_for(item))
    }

    pub(super) fn bulk_insert(&mut self, item: ItemId, n: u32) -> u32 {
        match &mut self.extra {
            Extra::Bulk(b) => b.add(item, n),
            _ => 0,
        }
    }

    pub(in crate::factory) fn bulk_drain(&mut self, take: impl FnMut(ItemId, u32) -> u32) {
        if let Extra::Bulk(b) = &mut self.extra {
            b.drain(take);
        }
    }

    pub(super) fn bulk_step(&mut self, belts: &mut [Belt]) {
        if let Extra::Bulk(b) = &mut self.extra {
            b.feed(&self.outs, &mut self.next_out, belts, self.pos);
        }
    }

    pub(super) fn bulk_contents(&self) -> Option<Stack> {
        self.bulk().filter(|b| b.count > 0).map(|b| Stack { item: b.item, count: b.count })
    }

    pub(super) fn bulk_panel_slot(&self) -> Option<Stack> {
        self.bulk().map(|b| if b.count > 0 { Stack { item: b.item, count: b.count } } else { Stack::default() })
    }

    pub(super) fn bulk_status_text(&self) -> Option<String> {
        let b = self.bulk()?;
        Some(if b.count == 0 {
            "Empty · holds up to 1,000 t of one crop, flour, bread, feed or straw".to_string()
        } else {
            format!("Holding {} {}", b.tonnes_label(), item::name(b.item))
        })
    }

    pub(super) fn bulk_hud_line(&self) -> Option<String> {
        let b = self.bulk()?;
        let tone = if b.count >= GRAIN_SILO_CAP { "warn" } else { "accent" };
        Some(hud_bar("Grain", u64::from(b.count), u64::from(GRAIN_SILO_CAP), &b.tonnes_label(), tone))
    }

    pub(super) fn bulk_stored_item(&self) -> Option<(ItemId, u32)> {
        self.bulk().filter(|b| b.count > 0).map(|b| (b.item, b.count))
    }
}
