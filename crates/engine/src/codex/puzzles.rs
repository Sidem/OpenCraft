//! Which logic bench puzzles the world has solved, and with how few sensors (`factory/process/bench/`). Saved beside the
//! codex from `SAVE_VERSION` 115, shared by everyone in a co-op world.
//!
//! Invariant: an entry is the fewest parts so far plus one (0: not solved), so it only ever becomes better.

use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::PUZZLES;

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Puzzles {
    best: [u8; PUZZLES.len()],
}

impl Puzzles {
    /// Notes `puzzle` solved with `parts` sensors.
    pub fn solved_with(&mut self, puzzle: u8, parts: u8) {
        if let Some(b) = self.best.get_mut(usize::from(puzzle)) {
            let n = parts.saturating_add(1);
            *b = if *b == 0 { n } else { n.min(*b) };
        }
    }

    /// The fewest sensors `puzzle` was solved with, if it was.
    pub fn best(&self, puzzle: usize) -> Option<u8> {
        self.best.get(puzzle)?.checked_sub(1)
    }

    pub fn solved(&self) -> u32 {
        self.best.iter().filter(|&&b| b > 0).count() as u32
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.count(self.best.len());
        self.best.iter().for_each(|&b| w.u8(b));
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Puzzles> {
        let mut p = Puzzles::default();
        for k in 0..r.count()? {
            *p.best.get_mut(k)? = r.u8()?;
        }
        Some(p)
    }
}
