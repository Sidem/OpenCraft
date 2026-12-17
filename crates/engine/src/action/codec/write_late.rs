//! The later half of [`Action::write`] (`codec.rs`, split for size): the tags from `ClearCover` on, the same rules
//! as there. To add an action: its arm with the next tag at the end here, its read in `codec/read.rs`; the round-trip
//! test in `action/tests.rs` asks for a sample (an arm missing from both halves panics there).

use crate::action::Action;
use crate::bytes::ByteWriter;

impl Action {
    pub(super) fn write_late(&self, w: &mut ByteWriter) {
        match *self {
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
                config.write(w);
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
            Action::CastRod { pos, slot } => {
                w.u8(109);
                w.ivec3(pos);
                w.u8(slot);
            }
            Action::ReelRod => w.u8(110),
            Action::ConnectSignal { from, to } => {
                w.u8(111);
                w.ivec3(from);
                w.ivec3(to);
            }
            Action::CutSignal { from, to } => {
                w.u8(112);
                w.ivec3(from);
                w.ivec3(to);
            }
            Action::FlipSwitch { pos } => {
                w.u8(113);
                w.ivec3(pos);
            }
            Action::BenchPick { pos, puzzle } => {
                w.u8(114);
                w.ivec3(pos);
                w.u8(puzzle);
            }
            Action::BenchRun { pos } => {
                w.u8(115);
                w.ivec3(pos);
            }
            Action::BenchPost { pos, post } => {
                w.u8(116);
                w.ivec3(pos);
                w.u8(post);
            }
            Action::Rest(crate::rest::Lying { at, pace }) => {
                w.u8(117);
                w.ivec3(at);
                w.u8(pace);
            }
            Action::Gather { pos } => {
                w.u8(118);
                w.ivec3(pos);
            }
            Action::ClaimStarter => w.u8(119),
            Action::Eat { slot, allow_waste } => {
                w.u8(120);
                w.u16(slot);
                w.bool(allow_waste);
            }
            Action::PackMeal { slot, count } => {
                w.u8(121);
                w.u16(slot);
                w.u32(count);
            }
            Action::ToggleAutoEat { on } => {
                w.u8(122);
                w.bool(on);
            }
            Action::SetHome { bed, meal_box } => {
                w.u8(123);
                w.ivec3(bed);
                w.bool(meal_box.is_some());
                if let Some(b) = meal_box {
                    w.ivec3(b);
                }
            }
            Action::RefillReserve { bed, box_pos } => {
                w.u8(124);
                w.ivec3(bed);
                w.ivec3(box_pos);
            }
            Action::SetWake { target } => {
                w.u8(125);
                w.u8(target);
            }
            Action::Untill { pos } => {
                w.u8(126);
                w.ivec3(pos);
            }
            Action::InsertCount { pos, item, count } => {
                w.u8(128);
                w.ivec3(pos);
                w.item(item);
                w.u32(count);
            }
            Action::Dispatch(change) => {
                use crate::factory::dispatch::DispatchChange;
                w.u8(129);
                match change {
                    DispatchChange::Order(ix) => {
                        w.u8(0);
                        ix.iter().for_each(|&i| w.u8(i));
                    }
                    DispatchChange::Priority { pos, level } => {
                        w.u8(1);
                        w.ivec3(pos);
                        w.u8(level);
                    }
                }
            }
            Action::Pickup(change) => {
                use crate::pickup::PickupChange;
                w.u8(130);
                match change {
                    PickupChange::Skip { item, skip } => {
                        w.u8(0);
                        w.item(item);
                        w.bool(skip);
                    }
                    PickupChange::Grab { id } => {
                        w.u8(1);
                        w.u32(id);
                    }
                }
            }
            Action::PlacePass(p) => {
                w.u8(131);
                w.ivec3(p.entry);
                w.ivec3(p.exit);
                w.u8(p.slot);
                w.u8(p.facing);
                w.u8(p.exit_facing);
            }
            _ => unreachable!("written by `Action::write`"),
        }
    }
}
