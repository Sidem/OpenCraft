//! Canonical save/load serialisation and backward-compatible migration for the Site Grader (`factory/process/grader/`).
//!
//! Versions inside the grader payload (`STATE_MAGIC = 0xFFFF`, then `ver`):
//! - v1 (no magic): prototype fixed 19×18 area, single Concrete floor, untyped fill count.
//! - v2 (`ver = 2` or `ByteReader::grader_v2_layout` for save 92): fixed 19×18 area, `spare_ores`, single `floor`,
//!   typed hopper.
//! - v3 (`ver = 3`, saves 93..=104): custom `width`/`depth`/`offset`, `spare_ores`, single `floor`, typed hopper.
//! - v4 (`ver = 4`, save 105+): replaces single `floor` with `FloorStack` (up to 4 layered floor strata, 0..=10 deep).

use crate::block::{AIR, CONCRETE, DIRT};
use crate::bytes::{ByteReader, ByteWriter};
use crate::math::IVec3;

use super::floors::FloorStack;
use super::{
    Grader, ACT_FELL, DEFAULT_DEPTH, DEFAULT_WIDTH, FILL_CAP, MAX_DEPTH, MAX_OFFSET, MAX_WIDTH, MIN_DEPTH, MIN_WIDTH,
};

/// Self-describing state header written by `Grader::write_state` so saves upgrade cleanly.
const STATE_MAGIC: u16 = 0xFFFF;
const STATE_VER: u8 = 4;

impl Grader {
    pub(crate) fn write_state(&self, w: &mut ByteWriter) {
        w.u16(STATE_MAGIC);
        w.u8(STATE_VER);
        w.u16(self.col);
        for v in [self.cur, self.prev] {
            w.i32(v.x);
            w.i32(v.y);
            w.i32(v.z);
        }
        w.u8(self.active);
        w.u8(self.width);
        w.u8(self.depth);
        w.u8(self.offset as u8);
        w.bool(self.spare_ores);
        self.floors.write_state(w);
        w.u8(self.hopper.len().min(u8::MAX as usize) as u8);
        for &(b, n) in self.hopper.iter().take(u8::MAX as usize) {
            w.block(b);
            w.u16(n);
        }
        w.u32(self.cut_count);
        w.u32(self.fill_count);
        w.u32(self.paved_count);
        w.u32(self.trees_felled);
        w.u16(self.rest);
        w.bool(self.pass_worked);
    }

    pub(crate) fn read_state(r: &mut ByteReader) -> Option<Grader> {
        if r.grader_v2_layout {
            return Self::read_v2_state(r);
        }
        let head = r.u16()?;
        if head == STATE_MAGIC {
            return match r.u8()? {
                2 => Self::read_v2_state(r),
                3 => Self::read_v3_or_v4_state(r, false),
                STATE_VER => Self::read_v3_or_v4_state(r, true),
                _ => None,
            };
        }
        Self::read_v1_state(r, head)
    }

    /// Reads v3 (single `floor` block) or v4 (`FloorStack`) state payloads.
    fn read_v3_or_v4_state(r: &mut ByteReader, layered: bool) -> Option<Grader> {
        let col = r.u16()?;
        let cur = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
        let prev = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
        let active = r.u8()?;
        let width = r.u8()?;
        let depth = r.u8()?;
        let offset = r.u8()? as i8;
        let spare_ores = r.bool()?;
        let floors = if layered { FloorStack::read_state(r)? } else { FloorStack::single(r.block()?, 1) };
        let (hopper, total) = read_hopper(r)?;
        let cut_count = r.u32()?;
        let fill_count = r.u32()?;
        let paved_count = r.u32()?;
        let trees_felled = r.u32()?;
        let rest = r.u16()?;
        let pass_worked = r.bool()?;
        let cols = u16::from(width).saturating_mul(u16::from(depth));
        let ok = (MIN_WIDTH..=MAX_WIDTH).contains(&width)
            && (MIN_DEPTH..=MAX_DEPTH).contains(&depth)
            && (-MAX_OFFSET..=MAX_OFFSET).contains(&offset)
            && col < cols
            && active <= ACT_FELL
            && total <= u32::from(FILL_CAP);
        ok.then_some(Grader {
            col,
            cur,
            prev,
            active,
            width,
            depth,
            offset,
            spare_ores,
            floors,
            hopper,
            cut_count,
            fill_count,
            paved_count,
            trees_felled,
            rest,
            pass_worked,
            needs_floor: false,
            missing_floor: AIR,
        })
    }

    /// Reads the v1 prototype demo layout (`col` directly, single `fill` + `fill_block`).
    fn read_v1_state(r: &mut ByteReader, col: u16) -> Option<Grader> {
        let cur = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
        let prev = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
        let active = r.u8()?;
        let fill = r.u16()?;
        let fill_block = r.block()?;
        let cut_count = r.u32()?;
        let fill_count = r.u32()?;
        let paved_count = r.u32()?;
        let trees_felled = r.u32()?;
        let rest = r.u16()?;
        let pass_worked = r.bool()?;
        let cols = u16::from(DEFAULT_WIDTH) * u16::from(DEFAULT_DEPTH);
        let ok = col < cols && active <= ACT_FELL && fill <= 512;
        if !ok {
            return None;
        }
        let mut hopper = Vec::new();
        let kept = fill.min(FILL_CAP);
        if kept > 0 {
            hopper.push((if fill_block == AIR { DIRT } else { fill_block }, kept));
        }
        Some(Grader {
            col,
            cur,
            prev,
            active,
            width: DEFAULT_WIDTH,
            depth: DEFAULT_DEPTH,
            offset: 0,
            spare_ores: true,
            floors: FloorStack::single(CONCRETE, 1),
            hopper,
            cut_count,
            fill_count,
            paved_count,
            trees_felled,
            rest,
            pass_worked,
            needs_floor: false,
            missing_floor: AIR,
        })
    }

    /// Reads the v2 prototype layout (`spare_ores`, `floor`, typed `hopper`, fixed `DEFAULT_WIDTH × DEFAULT_DEPTH`).
    fn read_v2_state(r: &mut ByteReader) -> Option<Grader> {
        let col = r.u16()?;
        let cur = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
        let prev = IVec3::new(r.i32()?, r.i32()?, r.i32()?);
        let active = r.u8()?;
        let spare_ores = r.bool()?;
        let floor = r.block()?;
        let (hopper, total) = read_hopper(r)?;
        let cut_count = r.u32()?;
        let fill_count = r.u32()?;
        let paved_count = r.u32()?;
        let trees_felled = r.u32()?;
        let rest = r.u16()?;
        let pass_worked = r.bool()?;
        let cols = u16::from(DEFAULT_WIDTH) * u16::from(DEFAULT_DEPTH);
        let ok = col < cols && active <= ACT_FELL && total <= u32::from(FILL_CAP);
        ok.then_some(Grader {
            col,
            cur,
            prev,
            active,
            width: DEFAULT_WIDTH,
            depth: DEFAULT_DEPTH,
            offset: 0,
            spare_ores,
            floors: FloorStack::single(floor, 1),
            hopper,
            cut_count,
            fill_count,
            paved_count,
            trees_felled,
            rest,
            pass_worked,
            needs_floor: false,
            missing_floor: AIR,
        })
    }
}

fn read_hopper(r: &mut ByteReader) -> Option<(Vec<(crate::block::BlockId, u16)>, u32)> {
    let hlen = usize::from(r.u8()?);
    let mut hopper = Vec::with_capacity(hlen);
    let mut total = 0u32;
    for _ in 0..hlen {
        let b = r.block()?;
        let n = r.u16()?;
        if n > 0 {
            total = total.saturating_add(u32::from(n));
            hopper.push((b, n));
        }
    }
    Some((hopper, total))
}
