//! Equipment: what a player wears. Seven slots (`SLOT_NAMES`), kept in the [`Inventory`] (`worn`, saved since
//! version 29, so a player who leaves keeps them), each taking the gear made for it ([`GEAR`], data).
//!
//! - **Back** (hauler packs) opens more backpack pages: [`Inventory::capacity`] is the base 54 slots (9 hotbar + 45
//!   backpack) plus the pack's. A pack comes off only while the pages it opens are empty, so no stack is ever stranded.
//!   The packs are five tiers ([`PACKS`]: +45 slots per tier, one 5×9 page each).
//! - **Boots** change the body's walking and jumping, and servo boots step up a whole block ([`Inventory::boost`], read
//!   by `authority.rs` into the body each tick). Bodies are not core state, so this never reaches the hash.
//! - **Torso** (the exo frame) lengthens the hands' reach ([`Inventory::reach`]), read where the hands aim.
//! - **Tool belt** (the Tool Belt Mk1–Mk5, `tool_belt/`) breaks stone, wood and soil by hand and keeps ore.
//! - **Jetpack** (the coal jetpack) and **hover pack** share one slot, so only one can be worn: each works only while worn
//!   ([`Inventory::has_jetpack`], [`Inventory::has_hover_pack`]), and putting one on sends the other to the backpack.
//! - **Gloves** (the work gloves) speed hand crafting: [`Effect::crafting`] joins `perks::player_bonus`.
//! - **Head** (the X-ray goggles) shows buried builds ([`Inventory::has_xray_goggles`]); only the host draws it, and
//!   whether it is switched on is a local setting (`xray.rs`), never core state. The headlamp and the goggles both light
//!   the ground ahead like a held lamp ([`Inventory::head_light`], `held_light.rs`).
//! - A flight pack with nothing left to burn glides while jump is held (`Boost::glide`).
//!
//! Packs, gloves and belts are ladders of five: `Action::UpgradeGear` raises the worn one a tier in place
//! ([`next_tier`], [`Inventory::upgrade_worn`]) for the same step its hand recipe takes, so a full pack never has to
//! come off. Gear is one item per slot and never stacks. Actions: `ClickGear` (the equipment panel: swap with the
//! cursor, or with Shift take off) and shift-click on a gear item in the inventory (`Inventory::wear_from`).
//! To add gear: an item id and row (`item.rs`), a texture (`textures/gear.rs`), a row in [`GEAR`], a recipe
//! (`recipes/gear.rs`) and a tech (`research/personal.rs`).

#[cfg(test)]
mod tests;

use crate::factory::upgrades;
use crate::inventory::{Inventory, Stack, INVENTORY_SLOTS};
use crate::item::{
    ItemId, CRAFT_GLOVES, EXO_FRAME, HAULER_PACK, HAULER_PACK_MK2, HAULER_PACK_MK3, HAULER_PACK_MK4, HAULER_PACK_MK5,
    HEADLAMP, HOVER_PACK, JETPACK, SCANNER, SCANNER_MK2, SERVO_BOOTS, SPRING_BOOTS, TOOL_BELT, TOOL_BELT_MK2,
    TOOL_BELT_MK3, TOOL_BELT_MK4, TOOL_BELT_MK5, WORK_GLOVES, WORK_GLOVES_MK2, WORK_GLOVES_MK3, WORK_GLOVES_MK4,
    XRAY_GOGGLES,
};
use crate::player::Boost;

pub const SLOTS: usize = 7;
pub const SLOT_NAMES: [&str; SLOTS] = ["Back", "Boots", "Torso", "Tool belt", "Flight pack", "Gloves", "Head"];
pub(crate) const BACK: usize = 0;
pub(crate) const BOOTS: usize = 1;
pub(crate) const TORSO: usize = 2;
pub(crate) const BELT: usize = 3;
pub(crate) const JET: usize = 4;
pub(crate) const GLOVES: usize = 5;
pub(crate) const HEAD: usize = 6;
/// Slots saves before version 43 had (no jetpack slot).
pub const LEGACY_SLOTS: usize = 4;
/// Slots saves of version 43 had (no gloves slot).
pub const JETPACK_SLOTS: usize = 5;
/// Slots saves of versions 44 to 77 had (no head slot).
pub const GLOVES_SLOTS: usize = 6;

/// What a piece of gear changes: extra backpack slots, hand-crafting speed (thousandths added, as the techs add), and
/// multipliers (1.0 is no change), whether walking steps up a whole block, and the hands' reach (0 is the usual).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Effect {
    pub pack: usize,
    pub crafting: u32,
    /// Walking and sprinting both; `sprint` multiplies sprinting on top.
    pub walk: f64,
    pub sprint: f64,
    pub jump: f64,
    pub step: bool,
    pub reach: f64,
}

const NONE: Effect = Effect { pack: 0, crafting: 0, walk: 1.0, sprint: 1.0, jump: 1.0, step: false, reach: 0.0 };

/// How far bare hands reach, in blocks (`interaction::REACH` is this).
pub const HAND_REACH: f64 = 5.0;
/// How far the hands reach in an exo frame.
pub const EXO_REACH: f64 = 8.0;
/// The riser servo boots walk up: a whole block (bare feet take `player::STEP_HEIGHT`).
const SERVO_STEP: f64 = 1.05;

pub struct Gear {
    pub item: ItemId,
    /// Which equipment slot it goes in.
    pub slot: usize,
    pub effect: Effect,
    /// What it does, in the player's words (the inventory tooltip).
    pub blurb: &'static str,
}

/// Jumping 1.32 blocks becomes about 2: the speed scales by the square root of the heights.
const SPRING_JUMP: f64 = 1.23;

/// The hauler packs, Mk1 first: each tier adds one full 5×9 backpack page (+45 slots, up to +225 at Mk5).
pub const PACKS: [ItemId; 5] = [HAULER_PACK, HAULER_PACK_MK2, HAULER_PACK_MK3, HAULER_PACK_MK4, HAULER_PACK_MK5];
/// The work gloves, Mk1 first: +25% hand-crafting speed per tier, up to +125% at Mk5 (`CRAFT_GLOVES`).
pub const GLOVES_TIERS: [ItemId; 5] = [WORK_GLOVES, WORK_GLOVES_MK2, WORK_GLOVES_MK3, WORK_GLOVES_MK4, CRAFT_GLOVES];
/// Kits one pack or glove upgrade takes (of the kind of the tier it reaches, `upgrades::kit`).
pub const PACK_KITS: u32 = 4;

pub const GEAR: [Gear; 22] = [
    Gear { item: HAULER_PACK, slot: BACK, effect: Effect { pack: 45, ..NONE }, blurb: "+45 backpack slots (1 page)" },
    Gear {
        item: HAULER_PACK_MK2,
        slot: BACK,
        effect: Effect { pack: 90, ..NONE },
        blurb: "+90 backpack slots (2 pages)",
    },
    Gear {
        item: HAULER_PACK_MK3,
        slot: BACK,
        effect: Effect { pack: 135, ..NONE },
        blurb: "+135 backpack slots (3 pages)",
    },
    Gear {
        item: HAULER_PACK_MK4,
        slot: BACK,
        effect: Effect { pack: 180, ..NONE },
        blurb: "+180 backpack slots (4 pages)",
    },
    Gear {
        item: HAULER_PACK_MK5,
        slot: BACK,
        effect: Effect { pack: 225, ..NONE },
        blurb: "+225 backpack slots (5 pages)",
    },
    Gear { item: SPRING_BOOTS, slot: BOOTS, effect: Effect { jump: SPRING_JUMP, ..NONE }, blurb: "Jump 2 blocks high" },
    Gear {
        item: SERVO_BOOTS,
        slot: BOOTS,
        effect: Effect { walk: 1.15, step: true, ..NONE },
        blurb: "Step up a whole block as you walk · 15% faster",
    },
    Gear {
        item: EXO_FRAME,
        slot: TORSO,
        effect: Effect { reach: EXO_REACH, ..NONE },
        blurb: "Reach 8 blocks instead of 5",
    },
    // What a belt does lives in `tool_belt/` (speed, ore kept, crouch-mining), which reads the worn one.
    Gear { item: TOOL_BELT, slot: BELT, effect: NONE, blurb: "Mine stone, wood and soil 2× as fast · 3 ore a block" },
    Gear { item: TOOL_BELT_MK2, slot: BELT, effect: NONE, blurb: "Mine 4× as fast · 4 ore a block" },
    Gear { item: TOOL_BELT_MK3, slot: BELT, effect: NONE, blurb: "Mine 6× as fast · 5 ore · crouch: a 1×2 tunnel" },
    Gear {
        item: TOOL_BELT_MK4, slot: BELT, effect: NONE, blurb: "Mine 8× as fast · crouch: a 3×3 face of one kind"
    },
    Gear {
        item: TOOL_BELT_MK5,
        slot: BELT,
        effect: NONE,
        blurb: "Mine 10× as fast · crouch: 32 joined blocks of a kind",
    },
    // Its thrust and fuel live in `helpers/`, which asks `Inventory::has_jetpack`.
    Gear { item: JETPACK, slot: JET, effect: NONE, blurb: "Hold jump in the air to fly, burning coal from the pack" },
    // Its charge and hover live in `helpers/`, which asks `Inventory::has_hover_pack`. It shares the jetpack's slot.
    Gear {
        item: HOVER_PACK,
        slot: JET,
        effect: NONE,
        blurb: "Hold jump in the air to hover; charge it near a power pole",
    },
    Gear {
        item: WORK_GLOVES,
        slot: GLOVES,
        effect: Effect { crafting: 250, ..NONE },
        blurb: "Craft by hand 25% faster",
    },
    Gear {
        item: WORK_GLOVES_MK2,
        slot: GLOVES,
        effect: Effect { crafting: 500, ..NONE },
        blurb: "Craft by hand 50% faster",
    },
    Gear {
        item: WORK_GLOVES_MK3,
        slot: GLOVES,
        effect: Effect { crafting: 750, ..NONE },
        blurb: "Craft by hand 75% faster",
    },
    Gear {
        item: WORK_GLOVES_MK4,
        slot: GLOVES,
        effect: Effect { crafting: 1000, ..NONE },
        blurb: "Craft by hand 100% faster",
    },
    Gear {
        item: CRAFT_GLOVES,
        slot: GLOVES,
        effect: Effect { crafting: 1250, ..NONE },
        blurb: "Craft by hand 125% faster",
    },
    // What it shows is presentation (`web/src/render/xray.ts`, which asks `Game::xray_on`); the core only holds it.
    Gear {
        item: XRAY_GOGGLES,
        slot: HEAD,
        effect: NONE,
        blurb: "See belts, pipes and machines through the ground · a light",
    },
    Gear { item: HEADLAMP, slot: HEAD, effect: NONE, blurb: "Lights the way ahead like a lamp in hand" },
];

/// The gear that comes in tiers, Mk1 first, for the tier chip on its icon (GEAR-ICONS): packs, gloves, belts and the
/// scanner. Machines' tiers are `factory::tiers::FAMILIES`.
pub const LADDERS: [&[ItemId]; 4] = [
    &PACKS,
    &GLOVES_TIERS,
    &[TOOL_BELT, TOOL_BELT_MK2, TOOL_BELT_MK3, TOOL_BELT_MK4, TOOL_BELT_MK5],
    &[SCANNER, SCANNER_MK2],
];

/// The tier (0 is Mk1) of a piece of gear in [`LADDERS`].
pub fn ladder_tier(item: ItemId) -> Option<u8> {
    LADDERS.iter().find_map(|l| l.iter().position(|&i| i == item)).map(|t| t as u8)
}

pub fn gear(item: ItemId) -> Option<&'static Gear> {
    GEAR.iter().find(|g| g.item == item)
}

/// The tier above `item` with what that step takes (an item and how many; the same step as its hand recipe in
/// `recipes/gear.rs`): packs and gloves take `PACK_KITS` kits of the tier they reach, belts `tool_belt::STEPS`.
/// `None` for anything but a pack, gloves or belt below Mk5.
pub fn next_tier(item: ItemId) -> Option<(ItemId, ItemId, u32)> {
    for ladder in [&PACKS, &GLOVES_TIERS] {
        if let Some(i) = ladder.iter().position(|&p| p == item) {
            return Some((*ladder.get(i + 1)?, upgrades::kit(i as u8 + 1)?, PACK_KITS));
        }
    }
    crate::tool_belt::next_belt(item)
}

/// Test helper: `stream` (core bytes, with every player's inventory as the current format writes it) with each
/// inventory cut back to the format before version 78, the head slot gone. The older-format helpers
/// (`helpers::before_drone_orders` and so `offhand::before_offhand`) end with it.
#[cfg(test)]
pub(crate) fn before_head_slot(sim: &crate::sim::Sim, stream: &[u8]) -> Vec<u8> {
    let mut out = stream.to_vec();
    for p in sim.players.iter().flatten() {
        // Save 121 appended `PlayerCore::hunger` right after `helpers`: strip it for pre-121 readers.
        let mut lead = crate::bytes::ByteWriter::default();
        p.inventory.write_state(&mut lead);
        lead.u64(p.key);
        p.crafts.write_state(&mut lead);
        p.helpers.write_state(&mut lead);
        let mut hunger_w = crate::bytes::ByteWriter::default();
        p.hunger.write_state(&mut hunger_w);
        if let Some(at) = out.windows(lead.bytes.len()).position(|s| s == lead.bytes) {
            let h_start = at + lead.bytes.len();
            if out.get(h_start..h_start + hunger_w.bytes.len()) == Some(hunger_w.bytes.as_slice()) {
                out.drain(h_start..h_start + hunger_w.bytes.len());
            }
        }
        let mut now = crate::bytes::ByteWriter::default();
        p.inventory.write_state(&mut now);
        let at = out.windows(now.bytes.len()).position(|s| s == now.bytes).expect("the inventory's bytes");
        out.splice(at..at + now.bytes.len(), p.inventory.state_before_head_slot());
    }
    // Save 86 appended `open_rings` (1 byte) and `belts_laid` (4 bytes) to `Research::write_state`; strip them for pre-86 readers.
    let mut res = crate::bytes::ByteWriter::default();
    sim.factory.research.write_state(&mut res);
    if let Some(at) = out.windows(res.bytes.len()).position(|s| s == res.bytes) {
        out.drain(at + res.bytes.len() - 5..at + res.bytes.len());
    }
    out
}

/// What everything in `worn` does together: slots add up, multipliers multiply.
pub fn effect(worn: &[ItemId; SLOTS]) -> Effect {
    let mut e = NONE;
    for g in worn.iter().filter_map(|&i| gear(i)) {
        e.pack += g.effect.pack;
        e.crafting += g.effect.crafting;
        e.walk *= g.effect.walk;
        e.sprint *= g.effect.sprint;
        e.jump *= g.effect.jump;
        e.step |= g.effect.step;
        e.reach = e.reach.max(g.effect.reach);
    }
    e
}

impl Inventory {
    /// Slots in use: the base ones and the worn pack's rows.
    pub fn capacity(&self) -> usize {
        INVENTORY_SLOTS + effect(&self.worn).pack
    }

    /// Whether a jetpack is worn (it does nothing in the pack).
    pub fn has_jetpack(&self) -> bool {
        self.worn[JET] == JETPACK
    }

    /// Whether a hover pack is worn (it does nothing in the backpack, and it takes the jetpack's place).
    pub fn has_hover_pack(&self) -> bool {
        self.worn[JET] == HOVER_PACK
    }

    /// Whether X-ray goggles are worn (they do nothing in the pack).
    pub fn has_xray_goggles(&self) -> bool {
        self.worn[HEAD] == XRAY_GOGGLES
    }

    /// Whether the head wears a light: the headlamp, or the goggles' lamps.
    pub fn head_light(&self) -> bool {
        matches!(self.worn[HEAD], HEADLAMP | XRAY_GOGGLES)
    }

    /// How far the hands reach (out of ghost mode and away from the planner): further in an exo frame.
    pub fn reach(&self) -> f64 {
        let r = effect(&self.worn).reach;
        if r > 0.0 {
            r
        } else {
            HAND_REACH
        }
    }

    /// Reading a save from before the jetpack slot: a jetpack that sat in the pack (where it used to work) goes on.
    pub(crate) fn wear_old_jetpack(&mut self) {
        if let Some(i) = self.slots.iter().position(|s| s.item == JETPACK && s.count > 0) {
            if self.worn[JET] == ItemId::NONE {
                self.slots[i] = Stack::default();
                self.worn[JET] = JETPACK;
            }
        }
    }

    /// What the worn gear does to the body's movement.
    pub fn boost(&self) -> Boost {
        let e = effect(&self.worn);
        let step = if e.step { SERVO_STEP } else { crate::player::STEP_HEIGHT };
        Boost { walk: e.walk, sprint: e.walk * e.sprint, jump: e.jump, step, glide: self.worn[JET] != ItemId::NONE }
    }

    /// Whether any slot past [`Inventory::capacity`] holds something (an invalid state: a pack came off full).
    pub fn stranded(&self) -> bool {
        self.slots[self.capacity()..].iter().any(|s| !s.is_empty())
    }

    /// `Action::ClickGear` on equipment slot `slot`. Without Shift: the cursor stack swaps with the worn item (only
    /// gear for that slot goes on; an empty cursor takes it off). With Shift: the worn item goes into the inventory.
    pub fn click_gear(&mut self, slot: usize, shift: bool) {
        let Some(&old) = self.worn.get(slot) else { return };
        let backup = self.clone();
        let done = if shift {
            old != ItemId::NONE && self.set_worn(slot, ItemId::NONE) && self.add(old, 1) == 0
        } else if self.cursor.is_empty() {
            let ok = old != ItemId::NONE && self.set_worn(slot, ItemId::NONE);
            self.cursor = if ok { Stack { item: old, count: 1 } } else { Stack::default() };
            ok
        } else {
            let c = self.cursor;
            let fits = c.count == 1 && gear(c.item).is_some_and(|g| g.slot == slot);
            let ok = fits && self.set_worn(slot, c.item);
            if ok {
                self.cursor = if old == ItemId::NONE { Stack::default() } else { Stack { item: old, count: 1 } };
            }
            ok
        };
        if done {
            self.version += 1;
        } else {
            *self = backup;
        }
    }

    /// Shift-click on a gear item in inventory `slot`: puts it on, and what it replaces goes into the inventory.
    /// Returns whether `slot` held gear that went on.
    pub fn wear_from(&mut self, slot: usize) -> bool {
        let Some(&stack) = self.slots.get(slot) else { return false };
        let Some(g) = gear(stack.item).filter(|_| stack.count == 1) else { return false };
        let backup = self.clone();
        let old = self.worn[g.slot];
        self.slots[slot] = Stack::default();
        let done = self.set_worn(g.slot, g.item) && (old == ItemId::NONE || self.add(old, 1) == 0);
        if done {
            self.version += 1;
        } else {
            *self = backup;
        }
        done
    }

    /// `Action::UpgradeGear`: raises what is worn in `slot` a tier ([`next_tier`]) for that step's items from the
    /// inventory, if `unlocked(next tier)`. Only a pack changes the room, and only upward, so nothing is stranded.
    /// Returns whether it did.
    pub fn upgrade_worn(&mut self, slot: usize, unlocked: impl Fn(ItemId) -> bool) -> bool {
        let Some(&worn) = self.worn.get(slot) else { return false };
        let Some((next, cost, n)) = next_tier(worn) else { return false };
        if !unlocked(next) || self.count(cost) < n {
            return false;
        }
        self.remove(cost, n);
        self.worn[slot] = next;
        self.version += 1;
        true
    }

    /// Test helper: this inventory's state bytes as saves before version 78 wrote them (36 base + 99 extra slots,
    /// without the seventh worn slot, followed by the left-hand stack).
    #[cfg(test)]
    pub(crate) fn state_before_head_slot(&self) -> Vec<u8> {
        use crate::inventory::{LEGACY_INVENTORY_SLOTS, LEGACY_MAX_SLOTS};
        assert_eq!(self.worn[HEAD], ItemId::NONE, "a save before 78 had no head slot");
        let mut w = crate::bytes::ByteWriter::default();
        for s in &self.slots[..LEGACY_INVENTORY_SLOTS] {
            s.write_state(&mut w);
        }
        self.cursor.write_state(&mut w);
        w.u8(self.selected as u8);
        for s in &self.slots[LEGACY_INVENTORY_SLOTS..LEGACY_MAX_SLOTS] {
            s.write_state(&mut w);
        }
        for &item in &self.worn[..GLOVES_SLOTS] {
            w.item(item);
        }
        self.offhand.write_state(&mut w);
        w.bytes
    }

    /// Puts `item` in equipment `slot` unless that would strand a stack beyond the new capacity.
    fn set_worn(&mut self, slot: usize, item: ItemId) -> bool {
        let old = std::mem::replace(&mut self.worn[slot], item);
        if self.stranded() {
            self.worn[slot] = old;
            return false;
        }
        true
    }
}
