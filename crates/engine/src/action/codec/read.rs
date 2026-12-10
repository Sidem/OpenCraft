//! Reading an action back from bytes (`Action::read`): one arm per tag, fields in the order `write` puts them (`codec.rs`
//! holds the format's rules). A new action: its tag here as well.

use super::super::Action;
use crate::bytes::ByteReader;
use crate::factory::{Job, Setup};
use crate::helpers::drone::{DroneOrder, Job as DroneJob};

fn read_inv_slot(r: &mut ByteReader) -> Option<u16> {
    if r.version >= 106 {
        r.u16()
    } else {
        r.u8().map(u16::from)
    }
}

impl Action {
    pub fn read(r: &mut ByteReader) -> Option<Action> {
        Some(match r.u8()? {
            0 => Action::BreakBlock { pos: r.ivec3()? },
            1 => Action::PlaceBlock { pos: r.ivec3()?, slot: r.u8()?, facing: r.u8()?, against: r.ivec3()? },
            2 => Action::TakeContents { pos: r.ivec3()? },
            3 => Action::SetRecipe { pos: r.ivec3()?, recipe: r.u16()? },
            4 => Action::FilterPick { pos: r.ivec3()?, item: r.item()?, out: 0 },
            5 => Action::SetResearch { tech: r.u8()? },
            6 => Action::Insert { pos: r.ivec3()?, item: r.item()? },
            7 => Action::Craft { recipe: r.u16()?, times: r.u32()? },
            8 => Action::ClickSlot { slot: read_inv_slot(r)?, shift: r.bool()? },
            9 => Action::ClickBox { pos: r.ivec3()?, slot: r.u8()?, shift: r.bool()? },
            10 => Action::StoreSlot { pos: r.ivec3()?, slot: read_inv_slot(r)? },
            11 => Action::CloseInventory,
            12 => Action::SelectSlot { slot: r.u8()? },
            13 => Action::ScrollSlot { delta: r.u8()? as i8 },
            14 => Action::DropSelected { count: r.u32()? },
            15 => Action::PickUp { item: r.item()?, count: r.u32()? },
            16 => Action::Give { item: r.item()?, count: r.u32()? },
            17 => Action::Join { key: r.u64()? },
            18 => Action::Leave { pos: r.vec3()? },
            19 => Action::Rotate { pos: r.ivec3()? },
            20 => Action::SetQuarry { pos: r.ivec3()?, width: r.u8()?, depth: r.u8()?, paused: r.bool()? },
            21 => Action::MarkSite {
                a: (r.i32()?, r.i32()?),
                b: (r.i32()?, r.i32()?),
                level: r.i32()?,
                job: Job::from_byte(r.u8()?)?,
            },
            22 => Action::RemoveSite { id: r.u32()? },
            23 => Action::Upgrade { pos: r.ivec3()?, tier: r.u8()? },
            24 => Action::SortInventory,
            25 => Action::SortBox { pos: r.ivec3()? },
            26 => Action::CancelCraft { order: r.u16()? },
            27 => Action::Connect { pole: r.ivec3()?, to: r.ivec3()? },
            28 => Action::Disconnect { pole: r.ivec3()?, to: r.ivec3()? },
            29 => Action::QuickMoveAll { slot: read_inv_slot(r)? },
            30 => Action::StoreAll { pos: r.ivec3()?, slot: read_inv_slot(r)? },
            31 => Action::TakeAll { pos: r.ivec3()?, slot: r.u8()? },
            32 => Action::SetSensor { pos: r.ivec3()?, rule: r.u8()? },
            60 => Action::SetChannel { pos: r.ivec3()?, channel: r.u8()? },
            61 => Action::ClearCover { pos: r.ivec3()? },
            62 => Action::TakeBeltItem { pos: r.ivec3()?, item: r.item()?, at: r.u8()? },
            63 => Action::LessonTaught { bit: r.u8()? },
            64 => Action::TakeApart { recipe: r.u16()?, times: r.u16()? },
            65 => Action::Offhand { swap: r.bool()? },
            66 => Action::ToggleDoor { pos: r.ivec3()? },
            67 => Action::ThrowCursorAll,
            68 => Action::BendBelt { pos: r.ivec3()?, bend: r.u8()? },
            69 => Action::EditSign {
                pos: r.ivec3()?,
                line: r.u8()?,
                text: r.bytes(crate::signs::LINE_BYTES)?.try_into().ok()?,
                back: r.u32()?,
                ink: r.u32()?,
            },
            33 => Action::PlaceGhost { pos: r.ivec3()?, slot: r.u8()?, facing: r.u8()? },
            34 => Action::RemoveGhost { pos: r.ivec3()? },
            36 => Action::MarkRemoval { pos: r.ivec3()? },
            37 => Action::Jetpack { on: r.bool()? },
            38 => {
                let item = r.item()?;
                let job = DroneJob::Fetch {
                    item,
                    count: crate::item::stack_size(item),
                    slot: crate::helpers::drone::ANY_SLOT,
                };
                Action::Drone { order: DroneOrder::Job(job), at: r.ivec3()? }
            }
            39 => Action::ClickGear { slot: r.u8()?, shift: r.bool()? },
            40 => Action::MarkTunnel { from: r.ivec3()?, to: r.ivec3()?, size: r.u8()? },
            41 => Action::PlaceTrain { pos: r.ivec3()?, slot: r.u8()? },
            42 => Action::TakeTrain { pos: r.ivec3()? },
            43 => Action::TrainStop { node: r.ivec3()?, dock: r.ivec3()?, clear: r.bool()? },
            70 => Action::DropStop { train: r.u32()?, index: r.u8()? },
            44 => Action::ToggleSignal { pos: r.ivec3()?, slot: r.u8()? },
            45 => Action::Hover { on: r.bool()? },
            46 => Action::Charge { pole: r.ivec3()?, on: r.bool()? },
            47 => Action::SetRoute { from: r.ivec3()?, to: r.ivec3()?, clear: r.bool()? },
            48 => Action::RightClickSlot { slot: read_inv_slot(r)?, shift: r.bool()? },
            49 => Action::RightClickBox { pos: r.ivec3()?, slot: r.u8()?, shift: r.bool()? },
            50 => Action::ThrowCursor,
            51 => Action::QueueResearch { tech: r.u8()? },
            52 => Action::UnqueueResearch { tech: r.u8()? },
            53 => Action::UpgradeGear { slot: 0 },
            54 => Action::TakeOneSlot { slot: read_inv_slot(r)? },
            55 => Action::TakeOneBox { pos: r.ivec3()?, slot: r.u8()? },
            56 => Action::TakeMachineSlot { pos: r.ivec3()?, slot: r.u8()? },
            57 => Action::InsertCursor { pos: r.ivec3()? },
            58 => Action::SetHarbourProduct { pos: r.ivec3()?, item: r.item()? },
            59 => Action::OpenVault { pos: r.ivec3()?, dials: r.u32()? },
            71 => Action::LabelBox { pos: r.ivec3()?, label: r.u8()? },
            72 => Action::Drone { order: DroneOrder::read(r)?, at: r.ivec3()? },
            73 => Action::FilterPick { pos: r.ivec3()?, item: r.item()?, out: r.u8()? },
            74 => Action::FilterRest { pos: r.ivec3()?, out: r.u8()? },
            75 => Action::ChopTree { pos: r.ivec3()?, at: r.vec3()?, from: r.u8()? },
            76 => Action::BuildGhost { pos: r.ivec3()? },
            77 => Action::SetLed { pos: r.ivec3()?, step: r.u8()?, rgb: r.u32()? },
            78 => Action::SetMachineEnabled { pos: r.ivec3()?, on: r.bool()? },
            79 => Action::UpgradeDeposits,
            80 => Action::Ignite { pos: r.ivec3()?, heat: r.u8()? },
            81 => Action::Flame { origin: r.vec3()?, dir: r.vec3()? },
            82 => Action::PlaceShaped { pos: r.ivec3()?, slot: r.u8()?, shape: r.u8()? },
            83 => Action::PaintFace { pos: r.ivec3()?, face: r.u8()?, colour: r.u8()? },
            84 => Action::UpgradeGear { slot: 5 },
            85 => Action::UpgradeGear { slot: r.u8()? },
            86 => Action::MineWide { pos: r.ivec3()?, face: r.u8()? },
            87 => Action::GrowGrass { pos: r.ivec3()? },
            88 => Action::HangRope { pos: r.ivec3()?, slot: r.u8()? },
            89 => Action::SetGrader {
                pos: r.ivec3()?,
                spare_ores: r.bool()?,
                floors: crate::factory::FloorStack::single(r.block()?, 1),
                width: r.u8()?,
                depth: r.u8()?,
                offset: r.u8()? as i8,
            },
            90 => Action::FreezeWater { pos: r.ivec3()? },
            91 => Action::CheckIceMelt { pos: r.ivec3()? },
            92 => Action::MeltInventoryIce { pos: r.ivec3()? },
            93 => Action::LockBoxSlot { pos: r.ivec3()?, slot: r.u8()?, on: r.bool()? },
            94 => Action::PlaceLifter { pos: r.ivec3()?, slot: r.u8()?, facing: r.u8()? },
            95 => Action::TakeLifter { id: r.u32()? },
            96 => Action::BoardLifter { id: r.u32()? },
            97 => Action::ParkLifter { pos: r.ivec3()?, facing: r.u8()? },
            98 => Action::LiftBox { box_pos: r.ivec3()?, from: r.ivec3()? },
            99 => Action::DropBox { target: r.ivec3()?, from: r.ivec3()? },
            100 => Action::SetGhost { pos: r.ivec3()?, setup: Setup::read(r)? },
            101 => Action::ExactPlans { on: r.bool()? },
            102 => Action::SetGrader {
                pos: r.ivec3()?,
                spare_ores: r.bool()?,
                floors: crate::factory::FloorStack::read_state(r)?,
                width: r.u8()?,
                depth: r.u8()?,
                offset: r.u8()? as i8,
            },
            35 => Action::PlantGhost { pos: r.ivec3()?, block: r.block()?, facing: r.u8()?, tier: r.u8()? },
            _ => return None,
        })
    }
}
