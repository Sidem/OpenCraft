//! Actions as bytes, for the wire (co-op, `net/`): a tag byte per variant, then its fields in
//! declaration order, through `ByteWriter` / `ByteReader`.
//!
//! Invariants: reads validate like save reads: an unknown tag, a bad bool, an unknown item or a short
//! buffer gives `None`, never a panic. `apply` still checks every value against the state, so a
//! well-formed but odd action (a slot past the end, a missing machine) does nothing. Tags are the
//! wire format: append, never renumber.
//! To add an action: the next tag in `write` (the compiler asks for the arm) and in `read` (`codec/read.rs`); the
//! round-trip test in `action/tests.rs` asks for a sample.

use super::Action;
use crate::bytes::ByteWriter;

mod read;

/// Number of tags in use; `read` refuses the rest.
#[cfg(test)]
pub const TAG_COUNT: u8 = 109;
/// Tags only read, never written: 4, the filter's old one item straight on, now a `FilterPick` (tag 73); 38, the
/// personal drone's old fetch, now an `Action::Drone` (tag 72); 53 and 84, the old pack and gloves upgrades, now an
/// `UpgradeGear` (tag 85); 89, the single-floor `SetGrader`, now layered (tag 102).
#[cfg(test)]
pub const READ_ONLY: [u8; 5] = [4, 38, 53, 84, 89];

impl Action {
    pub fn write(&self, w: &mut ByteWriter) {
        match *self {
            Action::BreakBlock { pos } => {
                w.u8(0);
                w.ivec3(pos);
            }
            Action::PlaceBlock { pos, slot, facing, against } => {
                w.u8(1);
                w.ivec3(pos);
                w.u8(slot);
                w.u8(facing);
                w.ivec3(against);
            }
            Action::TakeContents { pos } => {
                w.u8(2);
                w.ivec3(pos);
            }
            Action::SetRecipe { pos, recipe } => {
                w.u8(3);
                w.ivec3(pos);
                w.u16(recipe);
            }
            Action::SetResearch { tech } => {
                w.u8(5);
                w.u8(tech);
            }
            Action::Insert { pos, item } => {
                w.u8(6);
                w.ivec3(pos);
                w.item(item);
            }
            Action::Craft { recipe, times } => {
                w.u8(7);
                w.u16(recipe);
                w.u32(times);
            }
            Action::CancelCraft { order } => {
                w.u8(26);
                w.u16(order);
            }
            Action::ClickSlot { slot, shift } => {
                w.u8(8);
                w.u16(slot);
                w.bool(shift);
            }
            Action::ClickBox { pos, slot, shift } => {
                w.u8(9);
                w.ivec3(pos);
                w.u8(slot);
                w.bool(shift);
            }
            Action::StoreSlot { pos, slot } => {
                w.u8(10);
                w.ivec3(pos);
                w.u16(slot);
            }
            Action::CloseInventory => w.u8(11),
            Action::SelectSlot { slot } => {
                w.u8(12);
                w.u8(slot);
            }
            Action::ScrollSlot { delta } => {
                w.u8(13);
                w.u8(delta as u8);
            }
            Action::DropSelected { count } => {
                w.u8(14);
                w.u32(count);
            }
            Action::PickUp { item, count } => {
                w.u8(15);
                w.item(item);
                w.u32(count);
            }
            Action::Give { item, count } => {
                w.u8(16);
                w.item(item);
                w.u32(count);
            }
            Action::Join { key } => {
                w.u8(17);
                w.u64(key);
            }
            Action::Leave { pos } => {
                w.u8(18);
                w.vec3(pos);
            }
            Action::Rotate { pos } => {
                w.u8(19);
                w.ivec3(pos);
            }
            Action::BendBelt { pos, bend } => {
                w.u8(68);
                w.ivec3(pos);
                w.u8(bend);
            }
            Action::EditSign { pos, line, text, back, ink } => {
                w.u8(69);
                w.ivec3(pos);
                w.u8(line);
                text.iter().for_each(|&b| w.u8(b));
                w.u32(back);
                w.u32(ink);
            }
            Action::SetLed { pos, step, rgb } => {
                w.u8(77);
                w.ivec3(pos);
                w.u8(step);
                w.u32(rgb);
            }
            Action::SetQuarry { pos, width, depth, paused } => {
                w.u8(20);
                w.ivec3(pos);
                w.u8(width);
                w.u8(depth);
                w.bool(paused);
            }
            Action::MarkSite { a, b, level, job } => {
                w.u8(21);
                for v in [a.0, a.1, b.0, b.1, level] {
                    w.i32(v);
                }
                w.u8(job as u8);
            }
            Action::MarkTunnel { from, to, size } => {
                w.u8(40);
                w.ivec3(from);
                w.ivec3(to);
                w.u8(size);
            }
            Action::RemoveSite { id } => {
                w.u8(22);
                w.u32(id);
            }
            Action::Upgrade { pos, tier } => {
                w.u8(23);
                w.ivec3(pos);
                w.u8(tier);
            }
            Action::Connect { pole, to } => {
                w.u8(27);
                w.ivec3(pole);
                w.ivec3(to);
            }
            Action::Disconnect { pole, to } => {
                w.u8(28);
                w.ivec3(pole);
                w.ivec3(to);
            }
            Action::QuickMoveAll { slot } => {
                w.u8(29);
                w.u16(slot);
            }
            Action::StoreAll { pos, slot } => {
                w.u8(30);
                w.ivec3(pos);
                w.u16(slot);
            }
            Action::TakeAll { pos, slot } => {
                w.u8(31);
                w.ivec3(pos);
                w.u8(slot);
            }
            Action::SetSensor { pos, rule } => {
                w.u8(32);
                w.ivec3(pos);
                w.u8(rule);
            }
            Action::PlaceGhost { pos, slot, facing } => {
                w.u8(33);
                w.ivec3(pos);
                w.u8(slot);
                w.u8(facing);
            }
            Action::RemoveGhost { pos } => {
                w.u8(34);
                w.ivec3(pos);
            }
            Action::BuildGhost { pos } => {
                w.u8(76);
                w.ivec3(pos);
            }
            Action::SetGhost { pos, setup } => {
                w.u8(100);
                w.ivec3(pos);
                setup.write(w);
            }
            Action::ExactPlans { on } => {
                w.u8(101);
                w.bool(on);
            }
            Action::PlantGhost { pos, block, facing, tier } => {
                w.u8(35);
                w.ivec3(pos);
                w.block(block);
                w.u8(facing);
                w.u8(tier);
            }
            Action::MarkRemoval { pos } => {
                w.u8(36);
                w.ivec3(pos);
            }
            Action::Jetpack { on } => {
                w.u8(37);
                w.bool(on);
            }
            Action::Drone { order, at } => {
                w.u8(72);
                order.write(w);
                w.ivec3(at);
            }
            Action::Offhand { swap } => {
                w.u8(65);
                w.bool(swap);
            }
            Action::ToggleDoor { pos } => {
                w.u8(66);
                w.ivec3(pos);
            }
            Action::ThrowCursorAll => w.u8(67),
            Action::ClickGear { slot, shift } => {
                w.u8(39);
                w.u8(slot);
                w.bool(shift);
            }
            Action::PlaceTrain { pos, slot } => {
                w.u8(41);
                w.ivec3(pos);
                w.u8(slot);
            }
            Action::TakeTrain { pos } => {
                w.u8(42);
                w.ivec3(pos);
            }
            Action::TrainStop { node, dock, clear } => {
                w.u8(43);
                w.ivec3(node);
                w.ivec3(dock);
                w.bool(clear);
            }
            Action::DropStop { train, index } => {
                w.u8(70);
                w.u32(train);
                w.u8(index);
            }
            Action::ToggleSignal { pos, slot } => {
                w.u8(44);
                w.ivec3(pos);
                w.u8(slot);
            }
            Action::Hover { on } => {
                w.u8(45);
                w.bool(on);
            }
            Action::Charge { pole, on } => {
                w.u8(46);
                w.ivec3(pole);
                w.bool(on);
            }
            Action::SetRoute { from, to, clear } => {
                w.u8(47);
                w.ivec3(from);
                w.ivec3(to);
                w.bool(clear);
            }
            Action::RightClickSlot { slot, shift } => {
                w.u8(48);
                w.u16(slot);
                w.bool(shift);
            }
            Action::RightClickBox { pos, slot, shift } => {
                w.u8(49);
                w.ivec3(pos);
                w.u8(slot);
                w.bool(shift);
            }
            Action::ThrowCursor => w.u8(50),
            Action::TakeOneSlot { slot } => {
                w.u8(54);
                w.u16(slot);
            }
            Action::TakeOneBox { pos, slot } => {
                w.u8(55);
                w.ivec3(pos);
                w.u8(slot);
            }
            Action::TakeMachineSlot { pos, slot } => {
                w.u8(56);
                w.ivec3(pos);
                w.u8(slot);
            }
            Action::InsertCursor { pos } => {
                w.u8(57);
                w.ivec3(pos);
            }
            Action::SetHarbourProduct { pos, item } => {
                w.u8(58);
                w.ivec3(pos);
                w.item(item);
            }
            Action::OpenVault { pos, dials } => {
                w.u8(59);
                w.ivec3(pos);
                w.u32(dials);
            }
            Action::SetChannel { pos, channel } => {
                w.u8(60);
                w.ivec3(pos);
                w.u8(channel);
            }
            Action::ClearCover { pos } => {
                w.u8(61);
                w.ivec3(pos);
            }
            Action::TakeBeltItem { pos, item, at } => {
                w.u8(62);
                w.ivec3(pos);
                w.item(item);
                w.u8(at);
            }
            Action::LessonTaught { bit } => {
                w.u8(63);
                w.u8(bit);
            }
            Action::QueueResearch { tech } => {
                w.u8(51);
                w.u8(tech);
            }
            Action::UnqueueResearch { tech } => {
                w.u8(52);
                w.u8(tech);
            }
            Action::SortInventory => w.u8(24),
            Action::SortBox { pos } => {
                w.u8(25);
                w.ivec3(pos);
            }
            Action::TakeApart { recipe, times } => {
                w.u8(64);
                w.u16(recipe);
                w.u16(times);
            }
            Action::LabelBox { pos, label } => {
                w.u8(71);
                w.ivec3(pos);
                w.u8(label);
            }
            Action::FilterPick { pos, item, out } => {
                w.u8(73);
                w.ivec3(pos);
                w.item(item);
                w.u8(out);
            }
            Action::FilterRest { pos, out } => {
                w.u8(74);
                w.ivec3(pos);
                w.u8(out);
            }
            Action::ChopTree { pos, at, from } => {
                w.u8(75);
                w.ivec3(pos);
                w.vec3(at);
                w.u8(from);
            }
            Action::SetMachineEnabled { pos, on } => {
                w.u8(78);
                w.ivec3(pos);
                w.bool(on);
            }
            Action::UpgradeDeposits => w.u8(79),
            Action::Ignite { pos, heat } => {
                w.u8(80);
                w.ivec3(pos);
                w.u8(heat);
            }
            Action::Flame { origin, dir } => {
                w.u8(81);
                w.vec3(origin);
                w.vec3(dir);
            }
            Action::PlaceShaped { pos, slot, shape } => {
                w.u8(82);
                w.ivec3(pos);
                w.u8(slot);
                w.u8(shape);
            }
            Action::PaintFace { pos, face, colour } => {
                w.u8(83);
                w.ivec3(pos);
                w.u8(face);
                w.u8(colour);
            }
            Action::UpgradeGear { slot } => {
                w.u8(85);
                w.u8(slot);
            }
            Action::MineWide { pos, face } => {
                w.u8(86);
                w.ivec3(pos);
                w.u8(face);
            }
            Action::GrowGrass { pos } => {
                w.u8(87);
                w.ivec3(pos);
            }
            Action::HangRope { pos, slot } => {
                w.u8(88);
                w.ivec3(pos);
                w.u8(slot);
            }
            Action::SetGrader { pos, spare_ores, floors, width, depth, offset } => {
                w.u8(102);
                w.ivec3(pos);
                w.bool(spare_ores);
                floors.write_state(w);
                w.u8(width);
                w.u8(depth);
                w.u8(offset as u8);
            }
            Action::FreezeWater { pos } => {
                w.u8(90);
                w.ivec3(pos);
            }
            Action::CheckIceMelt { pos } => {
                w.u8(91);
                w.ivec3(pos);
            }
            Action::MeltInventoryIce { pos } => {
                w.u8(92);
                w.ivec3(pos);
            }
            Action::LockBoxSlot { pos, slot, on } => {
                w.u8(93);
                w.ivec3(pos);
                w.u8(slot);
                w.bool(on);
            }
            Action::PlaceLifter { pos, slot, facing } => {
                w.u8(94);
                w.ivec3(pos);
                w.u8(slot);
                w.u8(facing);
            }
            Action::TakeLifter { id } => {
                w.u8(95);
                w.u32(id);
            }
            Action::BoardLifter { id } => {
                w.u8(96);
                w.u32(id);
            }
            Action::ParkLifter { pos, facing } => {
                w.u8(97);
                w.ivec3(pos);
                w.u8(facing);
            }
            Action::LiftBox { box_pos, from } => {
                w.u8(98);
                w.ivec3(box_pos);
                w.ivec3(from);
            }
            Action::DropBox { target, from } => {
                w.u8(99);
                w.ivec3(target);
                w.ivec3(from);
            }
            Action::Till { pos } => {
                w.u8(103);
                w.ivec3(pos);
            }
            Action::Sow { pos, slot } => {
                w.u8(104);
                w.ivec3(pos);
                w.u8(slot);
            }
            Action::Harvest { pos } => {
                w.u8(105);
                w.ivec3(pos);
            }
            Action::ConfigureSensor { pos, config } => {
                w.u8(106);
                w.ivec3(pos);
                w.u8(config.stat as u8);
                w.u8(config.op as u8);
                w.u16(config.on_at as u16);
                w.u16(config.off_at as u16);
                w.u8(config.out_ch);
                w.u8(config.in_a);
                w.u8(config.in_b);
            }
            Action::SetBreaker { pos, channel, closed } => {
                w.u8(107);
                w.ivec3(pos);
                w.u8(channel);
                w.bool(closed);
            }
            Action::Fertilize { pos, slot } => {
                w.u8(108);
                w.ivec3(pos);
                w.u8(slot);
            }
        }
    }

    /// Whether a peer may send this for its own player. Joining, leaving, pickups, the grass/ice sweeps and world
    /// upgrades are the authority's (the host's) to issue.
    pub fn is_peer_input(&self) -> bool {
        !matches!(
            self,
            Action::Join { .. }
                | Action::Leave { .. }
                | Action::PickUp { .. }
                | Action::GrowGrass { .. }
                | Action::FreezeWater { .. }
                | Action::CheckIceMelt { .. }
                | Action::MeltInventoryIce { .. }
                | Action::UpgradeDeposits
        )
    }
}
