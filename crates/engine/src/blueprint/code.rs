//! A blueprint as text players can paste to each other: [`PREFIX`], then base64 of the bytes below and a
//! checksum. It has no `_`, `*` or `~`: chats take those for formatting, and a copy then lacks them. The browser stores
//! the library in the same form (`web/src/save/blueprint-store.ts`), so there is one format.
//!
//! Bytes: version, name, box size, then every *kind* of piece (block, tier, facing, setups) with where its pieces stand
//! as runs of equal steps, so a line of belts is a few bytes; then the wires as pairs of piece numbers. All counts are
//! varints. Ids are the game's own, which are only ever appended, so old text keeps working; text from a newer game
//! that names something unknown is refused as a whole.
//!
//! The text comes from strangers: every count is checked against a limit before anything is kept, and a piece must be
//! something a player can build. To add to the format: a new version that still reads the old ones.

use crate::bytes::{fnv1a, ByteReader, ByteWriter};
use crate::factory::{self, Setup};
use crate::ghosts::Ghost;
use crate::math::IVec3;

use super::{clean_name, Blueprint, Entry, MAX_ENTRIES, MAX_NAME, MAX_SPAN};

pub const PREFIX: &str = "OCBP1.";
const VERSION: u8 = 1;
/// Setups one kind of piece can carry.
const MAX_SETUPS: usize = 64;
const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// What is wrong with a pasted text, worded for the player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bad {
    /// No blueprint in it at all.
    NotOne,
    /// Cut off or mistyped: the checksum differs.
    Damaged,
    /// Sound, but it names something this version of the game does not have.
    Unknown,
}

impl Bad {
    pub fn words(self) -> &'static str {
        match self {
            Bad::NotOne => "That text holds no blueprint",
            Bad::Damaged => "Part of that blueprint text is missing: copy all of it",
            Bad::Unknown => "That blueprint needs a newer version of the game",
        }
    }
}

impl Blueprint {
    /// The blueprint as text.
    pub fn to_text(&self) -> String {
        let mut w = ByteWriter::default();
        w.u8(VERSION);
        var(&mut w, self.name.len());
        self.name.bytes().for_each(|b| w.u8(b));
        self.write_layout(&mut w);
        let sum = fnv1a(&w.bytes) as u32;
        w.u8(sum as u8);
        w.u16((sum >> 8) as u16);
        let mut out = String::from(PREFIX);
        for three in w.bytes.chunks(3) {
            let bits = three.iter().fold(0u32, |n, &b| n << 8 | u32::from(b)) << (8 * (3 - three.len()));
            for k in 0..=three.len() {
                out.push(DIGITS[(bits >> (18 - 6 * k)) as usize & 63] as char);
            }
        }
        out
    }

    /// The first blueprint in `text`, whatever stands around it.
    pub fn from_text(text: &str) -> Result<Blueprint, Bad> {
        let at = text.find(PREFIX).ok_or(Bad::NotOne)?;
        let mut bytes = Vec::new();
        let (mut bits, mut held) = (0u32, 0);
        for c in text[at + PREFIX.len()..].bytes() {
            let Some(d) = DIGITS.iter().position(|&x| x == c) else { break };
            bits = bits << 6 | d as u32;
            held += 6;
            if held >= 8 {
                held -= 8;
                bytes.push((bits >> held) as u8);
                bits &= (1 << held) - 1;
            }
        }
        let body = bytes.len().checked_sub(3).ok_or(Bad::Damaged)?;
        let sum = fnv1a(&bytes[..body]) as u32;
        if bytes[body..] != [sum as u8, (sum >> 8) as u8, (sum >> 16) as u8] {
            return Err(Bad::Damaged);
        }
        let mut r = ByteReader::new(&bytes[..body]);
        if r.u8() != Some(VERSION) {
            return Err(Bad::Unknown);
        }
        read_code(&mut r).filter(|_| r.is_done()).ok_or(Bad::Unknown)
    }

    /// What identifies the layout: a hash of everything but its name.
    pub(super) fn layout_id(&self) -> u64 {
        let mut w = ByteWriter::default();
        self.write_layout(&mut w);
        fnv1a(&w.bytes)
    }

    fn write_layout(&self, w: &mut ByteWriter) {
        [self.size.x, self.size.y, self.size.z].iter().for_each(|&n| w.u8(n as u8));
        // The entry in each cell, so kinds and their pieces come in cell order whatever order they were copied in.
        let mut grid = vec![u16::MAX; (self.size.x * self.size.y * self.size.z) as usize];
        for (i, e) in self.entries.iter().enumerate() {
            grid[cell_number(e.off, self.size)] = i as u16;
        }
        let mut kinds: Vec<Vec<usize>> = Vec::new();
        for i in grid.iter().filter(|&&i| i != u16::MAX).map(|&i| i as usize) {
            match kinds.iter_mut().find(|k| same_kind(&self.entries[k[0]], &self.entries[i])) {
                Some(kind) => kind.push(i),
                None => kinds.push(vec![i]),
            }
        }
        var(w, kinds.len());
        for kind in &kinds {
            let e = &self.entries[kind[0]];
            w.block(e.block);
            w.u8(e.facing);
            w.u8(e.tier);
            var(w, plain(e).count());
            plain(e).for_each(|s| s.write(w));
            var(w, kind.len());
            let mut at = 0;
            let steps: Vec<usize> = kind
                .iter()
                .map(|&i| {
                    let here = cell_number(self.entries[i].off, self.size);
                    let step = here - at;
                    at = here;
                    step
                })
                .collect();
            for run in steps.chunk_by(|a, b| a == b) {
                var(w, run[0]);
                var(w, run.len() - 1);
            }
        }
        // Pieces are numbered as they were written.
        let order: Vec<usize> = kinds.into_iter().flatten().collect();
        let mut number = vec![0; self.entries.len()];
        order.iter().enumerate().for_each(|(n, &i)| number[i] = n);
        let mut wires = Vec::new();
        for (n, &i) in order.iter().enumerate() {
            let e = &self.entries[i];
            for s in &e.setup {
                let Setup::Wire(to) = *s else { continue };
                let there = Some(e.off + to).filter(|&c| inside(c, self.size)).map(|c| grid[cell_number(c, self.size)]);
                let to = there.filter(|&i| i != u16::MAX).map(|i| number[i as usize]);
                wires.extend(to.filter(|&m| m > n).map(|m| (n, m)));
            }
        }
        // A pole's wires come in the order they were drawn; the text must not depend on it.
        crate::math::sort_small_by_key(&mut wires, |&w| w);
        var(w, wires.len());
        let mut last = 0;
        for (a, b) in wires {
            var(w, a - last);
            var(w, b - a);
            last = a;
        }
    }
}

fn read_code(r: &mut ByteReader) -> Option<Blueprint> {
    let len = read_var(r, MAX_NAME * 4)?;
    let name = String::from_utf8(r.bytes(len)?.to_vec()).ok()?;
    let mut side = || r.u8().map(i32::from).filter(|n| (1..=MAX_SPAN).contains(n));
    let (x, y, z) = (side()?, side()?, side()?);
    let size = IVec3::new(x, y, z);
    let cells = (size.x * size.y * size.z) as usize;
    let mut entries: Vec<Entry> = Vec::new();
    for _ in 0..read_var(r, MAX_ENTRIES)? {
        let (block, facing, tier) = (r.block()?, r.u8()?, r.u8()?);
        let ghost = Ghost { pos: IVec3::ZERO, block, facing, tier };
        if factory::clean_facing(block, facing) != facing || ghost.item().places() != Some(block) {
            return None;
        }
        let setup = (0..read_var(r, MAX_SETUPS)?)
            .map(|_| Setup::read(r).filter(|s| !matches!(s, Setup::Wire(_))))
            .collect::<Option<Vec<_>>>()?;
        let count = read_var(r, MAX_ENTRIES - entries.len())?;
        let (mut at, mut left) = (0, count);
        while left > 0 {
            let (step, run) = (read_var(r, cells)?, read_var(r, left - 1)? + 1);
            for _ in 0..run {
                at += step;
                if at >= cells || step == 0 && left != count {
                    return None;
                }
                let (n, layer) = (at as i32, size.x * size.z);
                let off = IVec3::new(n % size.x, n / layer, n % layer / size.x);
                entries.push(Entry { off, block, facing, tier, setup: setup.clone() });
                left -= 1;
            }
        }
    }
    let mut a = 0;
    for _ in 0..read_var(r, MAX_ENTRIES * 4)? {
        a += read_var(r, entries.len())?;
        let b = a + read_var(r, entries.len())?;
        let (from, to) = (entries.get(a)?.off, entries.get(b).filter(|_| b > a)?.off);
        entries[a].setup.push(Setup::Wire(to - from));
        entries[b].setup.push(Setup::Wire(from - to));
    }
    let mut taken = vec![false; cells];
    entries.retain(|e| !std::mem::replace(&mut taken[cell_number(e.off, size)], true));
    (!entries.is_empty()).then(|| Blueprint::new(clean_name(&name), size, entries))
}

fn inside(off: IVec3, size: IVec3) -> bool {
    (0..size.x).contains(&off.x) && (0..size.y).contains(&off.y) && (0..size.z).contains(&off.z)
}

/// The cells of a box in order: along x, then z, then up.
fn cell_number(off: IVec3, size: IVec3) -> usize {
    ((off.y * size.z + off.z) * size.x + off.x) as usize
}

/// A piece's setups but its wires, which are written apart.
fn plain(e: &Entry) -> impl Iterator<Item = &Setup> {
    e.setup.iter().filter(|s| !matches!(s, Setup::Wire(_)))
}

fn same_kind(a: &Entry, b: &Entry) -> bool {
    (a.block, a.facing, a.tier) == (b.block, b.facing, b.tier) && plain(a).eq(plain(b))
}

/// Seven bits a byte, the lowest first.
fn var(w: &mut ByteWriter, mut n: usize) {
    while n >= 128 {
        w.u8(n as u8 | 128);
        n >>= 7;
    }
    w.u8(n as u8);
}

/// Reads a varint of at most `max`.
fn read_var(r: &mut ByteReader, max: usize) -> Option<usize> {
    let mut n = 0usize;
    for shift in [0, 7, 14, 21] {
        let b = r.u8()? as usize;
        n |= (b & 127) << shift;
        if b < 128 {
            return Some(n).filter(|&n| n <= max);
        }
    }
    None
}

#[cfg(test)]
mod tests;
