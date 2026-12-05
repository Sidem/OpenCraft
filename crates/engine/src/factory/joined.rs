//! What is joined to a machine along belts and pipes, piece by piece (read-only). Holding Z copies it
//! (`blueprint/line.rs`). The links are `relink`'s, so they are those of the last `update`.
//!
//! A pole, fibre node or sensor comes with what hangs on it, and the way ends there: else every machine on the power grid
//! would be joined. A new kind of machine that hands goods on: its list in [`Factory::joint`] and [`Factory::joins`].

use crate::math::IVec3;

use super::links::{Link, Slot};
use super::{Factory, FACES};

/// Every machine as a number, and who it is joined to: `to[first[n]..first[n + 1]]` are the neighbours of `n`. From
/// `ends` on, the way ends.
struct Joins {
    pos: Vec<IVec3>,
    ends: usize,
    first: Vec<u32>,
    to: Vec<u32>,
}

impl Factory {
    /// The anchors of what is joined to the machine covering `cell`, itself first, nearest first, each with how many
    /// pieces the way there takes. `takes` says whether one may be taken; nothing beyond one that may not is.
    pub fn joined_to(&self, cell: IVec3, mut takes: impl FnMut(IVec3) -> bool) -> Vec<(u32, IVec3)> {
        let j = self.joins();
        let start = self.anchor_of(cell).and_then(|a| self.at.get(&a)).and_then(|&s| self.joint(s));
        let Some(start) = start else { return Vec::new() };
        let mut seen = vec![false; j.pos.len()];
        seen[start] = true;
        let (mut way, mut out, mut i) = (vec![(0, start)], Vec::new(), 0);
        while let Some(&(far, n)) = way.get(i) {
            i += 1;
            if !takes(j.pos[n]) {
                continue;
            }
            out.push((far, j.pos[n]));
            if n >= j.ends && n != start {
                continue;
            }
            for &m in &j.to[j.first[n] as usize..j.first[n + 1] as usize] {
                if !std::mem::replace(&mut seen[m as usize], true) {
                    way.push((far + 1, m as usize));
                }
            }
        }
        out
    }

    /// The number of `slot` in [`Joins`]: the lists one after another.
    fn joint(&self, slot: Slot) -> Option<usize> {
        let (list, i) = match slot {
            Slot::Belt(i) => (0, i),
            Slot::Pipe(i) => (1, i),
            Slot::Router(i) => (2, i),
            Slot::Process(i) => (3, i),
            Slot::Miner(i) => (4, i),
            Slot::Storage(i) => (5, i),
            Slot::Generator(i) => (6, i),
            Slot::Lab(i) => (7, i),
            Slot::Quarry(i) => (8, i),
            Slot::Pole(i) => (9, i),
            Slot::Node(i) => (10, i),
            Slot::Sensor(i) => (11, i),
            Slot::Rail(_) => return None,
        };
        let sizes = [
            self.belts.len(),
            self.pipework.len(),
            self.routers.len(),
            self.processors.len(),
            self.miners.len(),
            self.storages.len(),
            self.generators.len(),
            self.labs.len(),
            self.quarries.len(),
            self.poles.len(),
            self.nodes.len(),
        ];
        Some(sizes[..list].iter().sum::<usize>() + i as usize)
    }

    fn joins(&self) -> Joins {
        let mut pos: Vec<IVec3> = self.belts.iter().map(|m| m.pos).collect();
        pos.extend(self.pipework.iter().map(|m| m.pos));
        pos.extend(self.routers.iter().map(|m| m.pos));
        pos.extend(self.processors.iter().map(|m| m.pos));
        pos.extend(self.miners.iter().map(|m| m.pos));
        pos.extend(self.storages.iter().map(|m| m.pos));
        pos.extend(self.generators.iter().map(|m| m.pos));
        pos.extend(self.labs.iter().map(|m| m.pos));
        pos.extend(self.quarries.iter().map(|m| m.pos));
        let ends = pos.len();
        pos.extend(self.poles.iter().map(|m| m.pos));
        pos.extend(self.nodes.iter().map(|m| m.pos));
        pos.extend(self.sensors.iter().map(|m| m.pos));

        let mut pairs: Vec<(usize, usize)> = Vec::new();
        let mut join = |a: Slot, b: Slot| pairs.extend(self.joint(a).zip(self.joint(b)));
        let slot = |l: &Link| match *l {
            Link::None => None,
            Link::Belt { belt, .. } => Some(Slot::Belt(belt)),
            Link::Machine(s) => Some(s),
        };
        for (i, b) in (0..).zip(&self.belts) {
            slot(&b.out).into_iter().for_each(|to| join(Slot::Belt(i), to));
        }
        for (i, m) in (0..).zip(&self.miners) {
            m.outs.iter().filter_map(slot).for_each(|to| join(Slot::Miner(i), to));
        }
        for (i, q) in (0..).zip(&self.quarries) {
            q.outs.iter().filter_map(slot).for_each(|to| join(Slot::Quarry(i), to));
        }
        for (i, s) in (0..).zip(&self.storages) {
            s.outs.iter().for_each(|&b| join(Slot::Storage(i), Slot::Belt(b)));
        }
        for (i, r) in (0..).zip(&self.routers) {
            r.outs.iter().flatten().for_each(|&b| join(Slot::Router(i), Slot::Belt(b)));
        }
        for (i, p) in (0..).zip(&self.processors) {
            p.outs.iter().chain(&p.side_outs).for_each(|&b| join(Slot::Process(i), Slot::Belt(b)));
        }
        let mut join_cell = |a: Slot, cell: IVec3| self.at.get(&cell).into_iter().for_each(|&b| join(a, b));
        for (i, p) in (0..).zip(&self.pipework) {
            (0..FACES.len()).filter(|f| p.arms & 1 << f != 0).for_each(|f| join_cell(Slot::Pipe(i), p.pos + FACES[f]));
        }
        for (i, s) in (0..).zip(&self.sensors) {
            [s.front(), s.behind()].into_iter().for_each(|c| join_cell(Slot::Sensor(i), c));
        }
        for h in &self.hooks {
            self.at.get(&h.pole).into_iter().for_each(|&pole| join_cell(pole, h.to));
        }
        for (i, node) in (0..).zip(&self.data.process_node) {
            node.iter().for_each(|&n| join_cell(Slot::Process(i), self.nodes[n as usize].pos));
        }

        let mut first = vec![0u32; pos.len() + 1];
        for &(a, b) in &pairs {
            first[a + 1] += 1;
            first[b + 1] += 1;
        }
        (1..first.len()).for_each(|n| first[n] += first[n - 1]);
        let (mut at, mut to) = (first.clone(), vec![0; pairs.len() * 2]);
        for (a, b) in pairs {
            for (from, dest) in [(a, b), (b, a)] {
                to[at[from] as usize] = dest as u32;
                at[from] += 1;
            }
        }
        Joins { pos, ends, first, to }
    }
}

#[cfg(test)]
mod tests;
