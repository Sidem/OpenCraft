//! The blueprints a world kept before 0.19, when each world had its own list (`WorldMeta.blueprints` in the browser). The
//! host hands them in once and the library takes them over; nothing writes these bytes any more.

use crate::block;
use crate::bytes::ByteReader;
use crate::factory;

use super::{clean_name, Blueprint, Entry, MAX_NAME, MAX_SPAN};

const FORMAT: u8 = 1;
const MAX_LIST: usize = 64;
const MAX_PIECES: usize = 1024;

/// Reads the old bytes; `None` for anything damaged or too large.
pub fn import(bytes: &[u8]) -> Option<Vec<Blueprint>> {
    let mut r = ByteReader::new(bytes);
    if r.u8()? != FORMAT {
        return None;
    }
    let n = r.count().filter(|&n| n <= MAX_LIST)?;
    let mut list = Vec::new();
    for _ in 0..n {
        let len = r.count().filter(|&n| n <= MAX_NAME * 4)?;
        let name = String::from_utf8(r.bytes(len)?.to_vec()).ok()?;
        let size = r.ivec3()?;
        let count = r.count().filter(|&n| n <= MAX_PIECES)?;
        if [size.x, size.y, size.z].iter().any(|n| !(1..=MAX_SPAN).contains(n)) {
            return None;
        }
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let (off, block, facing, tier) = (r.ivec3()?, r.block()?, r.u8()?, r.u8()?);
            let inside = (0..size.x).contains(&off.x) && (0..size.y).contains(&off.y) && (0..size.z).contains(&off.z);
            if !inside || facing != factory::clean_facing(block, facing) || block == block::AIR {
                return None;
            }
            entries.push(Entry { off, block, facing, tier, setup: Vec::new() });
        }
        list.push(Blueprint::new(clean_name(&name), size, entries));
    }
    Some(list)
}
