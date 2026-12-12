//! Binary save/load for [`Fisheries`] (`SAVE_VERSION >= 113`), shared by world saves and co-op `state_hash`: the
//! fished grounds' records in id order (16 bytes each), then the rods' lines in the water by player (an empty count
//! when none). Older saves load with no ground fished and no line out.

use crate::bytes::{ByteReader, ByteWriter};

use super::stock::Record;
use super::{Cast, Fisheries};

impl Fisheries {
    pub fn write_state(&self, w: &mut ByteWriter) {
        w.count(self.records.len());
        for (&(x, z), r) in &self.records {
            w.i32(x);
            w.i32(z);
            w.u32(r.b_kg);
            w.u32(r.day);
        }
        w.count(self.casts.len());
        for (&player, c) in &self.casts {
            w.u8(player);
            w.ivec3(c.pos);
            w.u64(c.bite.map_or(0, |b| b + 1));
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Fisheries> {
        let mut f = Fisheries::default();
        for _ in 0..r.count()? {
            let id = (r.i32()?, r.i32()?);
            let rec = Record { b_kg: r.u32()?, day: r.u32()? };
            f.records.insert(id, rec);
        }
        for _ in 0..r.count()? {
            let player = r.u8()?;
            let pos = r.ivec3()?;
            let bite = r.u64()?.checked_sub(1);
            f.casts.insert(player, Cast { pos, bite });
        }
        Some(f)
    }
}
