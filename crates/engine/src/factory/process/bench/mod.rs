//! The Logic Bench (`LOGIC-BENCH`, `block::LOGIC_BENCH`): a desk five blocks wide that sets small logic puzzles and tries
//! the circuit the player wired between its posts. A, B and C give signals, X and Y take them (`factory/signal.rs`).
//! It needs no power and holds no items.
//!
//! A run clears what the circuit remembers, lets it settle, then drives the posts through the puzzle's steps and looks at
//! X and Y at the end of each (`puzzles.rs`). At the first wrong step it stops with the posts as they are, so the
//! player can walk along the wires and see what is off. Between runs the posts can be switched by hand.
//!
//! Invariants: core state, saved; stepped by `Factory::step_logic` before the sensors, so posts and sensors keep the same
//! one-tick order in every game. What is solved belongs to the world, not the bench (`codex/puzzles.rs`).

use crate::block::{tex, LOGIC_BENCH};
use crate::bytes::{ByteReader, ByteWriter};
use crate::math::{IVec3, Vec3};
use crate::sim::SimEvent;

use super::super::footprint::Footprint;
use super::super::links::Slot;
use super::super::sensor::{LogicOp, Nets, Src};
use super::super::Factory;
use super::model::{part, Look, Part};
use super::{Energy, Extra, Pick, ProcessSpec, ProcessTier, Processor, Status};

mod examples;
pub mod puzzles;
mod view;

use puzzles::{Puzzle, INPUTS, OUTPUTS, PUZZLES};
pub(super) use view::draw_bench;

#[cfg(test)]
mod tests;

/// Ticks each step lasts.
pub const STEP_TICKS: u16 = 30;
/// Ticks a circuit gets before the first step: to settle, then again with its toggles and delays held at rest.
const SETTLE_TICKS: u16 = 20;
/// Where wires hang on a post, from its cell's centre.
pub const POST_TOP: Vec3 = Vec3::new(0.0, 0.34, 0.0);

/// The bench: five cells wide, unpowered, no ports.
pub(super) const BENCH_SPEC: ProcessSpec = ProcessSpec {
    block: LOGIC_BENCH,
    categories: &[],
    pick: Pick::Bench,
    buffers: [0, 0, 0],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Recipe, speed: 1000, fuel: 0, power: 0 }],
    footprint: Footprint { size: [5, 1, 1], ports: &[] },
    verb: "Testing",
    products: "answers",
    waiting: "Pick a puzzle",
    map_colour: 0xd9a441,
    compute: 0,
    parts: &PARTS,
};

const PARTS: [Part; 9] = [
    part([0.0, -0.02, 0.0], [4.90, 0.10, 0.84], Look::Tex([tex::PLANKS; 3])),
    part([0.0, -0.11, 0.0], [4.70, 0.08, 0.70], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([-2.25, -0.32, 0.0], [0.12, 0.36, 0.64], Look::Tex([tex::STEEL; 3])),
    part([2.25, -0.32, 0.0], [0.12, 0.36, 0.64], Look::Tex([tex::STEEL; 3])),
    part([0.0, -0.32, 0.0], [0.12, 0.36, 0.64], Look::Tex([tex::STEEL; 3])),
    part([0.0, 0.0, 0.0], [4.9, 1.0, 1.0], Look::Bench),
    part([0.0, 0.048, 0.0], [4.74, 0.036, 0.51], Look::Tex([tex::MAT_RUBBER; 3])),
    part([-1.0, 0.056, 0.245], [2.65, 0.035, 0.032], Look::Tex([tex::MAT_BRASS; 3])),
    part([1.5, 0.056, 0.245], [1.65, 0.035, 0.032], Look::Tex([tex::MAT_AETHER; 3])),
];

/// Where a run stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Run {
    /// The posts are the player's.
    #[default]
    Idle = 0,
    Settling = 1,
    Running = 2,
    /// Stopped at `step`, the outputs in `wrong` not what they should be.
    Wrong = 3,
    Solved = 4,
}

/// A bench's puzzle and how far its run is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bench {
    pub puzzle: u8,
    pub run: Run,
    /// The input posts that are on, a bit each.
    pub posts: u8,
    pub step: u8,
    clock: u16,
    /// The output posts that were wrong, and what each gave at every step so far (a bit per step).
    pub wrong: u8,
    pub seen: [u32; OUTPUTS],
    /// What reached the output posts last tick, a bit each (derived, not saved).
    pub got: u8,
}

impl Bench {
    pub fn puzzle(&self) -> &'static Puzzle {
        &PUZZLES[usize::from(self.puzzle) % PUZZLES.len()]
    }

    /// Thousandths of the puzzle's steps the run has gone through (the panel's moving line).
    pub fn progress(&self) -> u32 {
        let done = u32::from(self.step) * 1000 + u32::from(self.clock) * 1000 / u32::from(STEP_TICKS);
        match self.run {
            Run::Running => done / self.puzzle().steps() as u32,
            Run::Wrong => (u32::from(self.step) + 1) * 1000 / self.puzzle().steps() as u32,
            Run::Solved => 1000,
            Run::Idle | Run::Settling => 0,
        }
    }

    pub(super) fn write_state(&self, w: &mut ByteWriter) {
        [self.puzzle, self.run as u8, self.posts, self.step, self.wrong].iter().for_each(|&b| w.u8(b));
        w.u16(self.clock);
        self.seen.iter().for_each(|&s| w.u32(s));
    }

    pub(super) fn read_state(r: &mut ByteReader) -> Option<Bench> {
        let puzzle = r.u8().filter(|&p| usize::from(p) < PUZZLES.len())?;
        let run = match r.u8()? {
            0 => Run::Idle,
            1 => Run::Settling,
            2 => Run::Running,
            3 => Run::Wrong,
            4 => Run::Solved,
            _ => return None,
        };
        let (posts, step, wrong) = (r.u8()?, r.u8()?, r.u8()?);
        let clock = r.u16()?;
        let mut seen = [0; OUTPUTS];
        for s in &mut seen {
            *s = r.u32()?;
        }
        Some(Bench { puzzle, run, posts, step, clock, wrong, seen, got: 0 })
    }

    fn stop(&mut self) {
        *self = Bench { puzzle: self.puzzle, posts: self.posts, ..Bench::default() };
    }
}

impl Processor {
    pub fn bench(&self) -> Option<&Bench> {
        match &self.extra {
            Extra::Bench(b) => Some(b),
            _ => None,
        }
    }

    fn bench_mut(&mut self) -> Option<&mut Bench> {
        match &mut self.extra {
            Extra::Bench(b) => Some(b),
            _ => None,
        }
    }

    pub(in crate::factory) fn is_bench(&self) -> bool {
        self.spec.pick == Pick::Bench
    }

    /// Which post stands on `cell`.
    fn post(&self, cell: IVec3) -> Option<u8> {
        self.bench()?;
        self.cells().iter().position(|&c| c == cell).map(|i| i as u8)
    }

    pub(in crate::factory) fn input_post(&self, cell: IVec3) -> Option<u8> {
        self.post(cell).filter(|&p| usize::from(p) < INPUTS)
    }

    pub(in crate::factory) fn output_post(&self, cell: IVec3) -> Option<u8> {
        self.post(cell)?.checked_sub(INPUTS as u8)
    }

    /// Whether input post `post` is on.
    pub(in crate::factory) fn post_on(&self, post: u8) -> bool {
        self.bench().is_some_and(|b| b.posts >> post & 1 == 1)
    }

    /// The status line of a bench (`None`: another processor).
    pub(super) fn bench_text(&self) -> Option<String> {
        let b = self.bench()?;
        let name = b.puzzle().name;
        Some(match b.run {
            Run::Idle => name.to_string(),
            Run::Settling | Run::Running => format!("{name} · step {} of {}", b.step + 1, b.puzzle().steps()),
            Run::Wrong => format!("{name} · step {} is wrong", b.step + 1),
            Run::Solved => format!("{name} · solved"),
        })
    }
}

impl Factory {
    pub(crate) fn bench_example(i: usize) -> String {
        examples::instructions(i)
    }

    /// Return only the physical terminals of this bench. Leave shared gates and their wires intact.
    pub(crate) fn bench_terminals(&self, cell: IVec3) -> Vec<IVec3> {
        let Some(&Slot::Process(i)) = self.at.get(&cell) else { return Vec::new() };
        let p = &self.processors[i as usize];
        if p.is_bench() {
            p.cells()
        } else {
            Vec::new()
        }
    }

    /// The bench with a cell at `cell`.
    pub fn bench_at(&self, cell: IVec3) -> Option<&Bench> {
        match self.at.get(&cell) {
            Some(&Slot::Process(i)) => self.processors[i as usize].bench(),
            _ => None,
        }
    }

    fn bench_at_mut(&mut self, cell: IVec3) -> Option<&mut Bench> {
        match self.at.get(&cell) {
            Some(&Slot::Process(i)) => self.processors[i as usize].bench_mut(),
            _ => None,
        }
    }

    /// Puts puzzle `puzzle` on the bench (`Action::BenchPick`).
    pub fn pick_puzzle(&mut self, cell: IVec3, puzzle: u8) {
        if let Some(b) = self.bench_at_mut(cell).filter(|_| usize::from(puzzle) < PUZZLES.len()) {
            *b = Bench { puzzle, ..Bench::default() };
        }
    }

    /// Starts a run, or stops the one under way (`Action::BenchRun`).
    pub fn run_bench(&mut self, cell: IVec3) {
        if let Some(b) = self.bench_at_mut(cell) {
            let under_way = matches!(b.run, Run::Settling | Run::Running);
            b.stop();
            b.posts = 0;
            if !under_way {
                b.run = Run::Settling;
            }
        }
    }

    /// Flips input post `post` by hand, which ends a run (`Action::BenchPost`).
    pub fn flip_post(&mut self, cell: IVec3, post: u8) {
        if let Some(b) = self.bench_at_mut(cell).filter(|b| usize::from(post) < b.puzzle().ins.len()) {
            b.stop();
            b.posts ^= 1 << post;
        }
    }

    /// The input post the player points at on a bench, if its puzzle uses it.
    pub fn bench_post(&self, cell: IVec3) -> Option<u8> {
        let &Slot::Process(i) = self.at.get(&cell)? else { return None };
        let p = &self.processors[i as usize];
        p.input_post(cell).filter(|&post| p.bench().is_some_and(|b| usize::from(post) < b.puzzle().ins.len()))
    }

    /// The post at `cell` of a bench and what its puzzle has it stand for: "A · Dry".
    pub fn post_name(&self, cell: IVec3) -> Option<String> {
        let &Slot::Process(i) = self.at.get(&cell)? else { return None };
        let p = &self.processors[i as usize];
        let (post, puzzle) = (usize::from(p.post(cell)?), p.bench()?.puzzle());
        let row = match post.checked_sub(INPUTS) {
            Some(out) => puzzle.outs.get(out),
            None => puzzle.ins.get(post),
        };
        let letter = puzzles::POSTS[post];
        Some(row.map_or_else(|| letter.to_string(), |r| format!("{letter} · {}", r.0)))
    }

    /// One tick of every bench (`step_logic`).
    pub(in crate::factory) fn step_benches(&mut self, nets: &Nets, events: &mut Vec<SimEvent>) {
        for (i, wires) in &nets.benches {
            let got = wires.iter().filter(|w| self.src_on(w.1)).fold(0u8, |g, w| g | 1 << w.0);
            let Some(mut b) = self.processors[*i as usize].bench().copied() else { continue };
            b.got = got;
            match b.run {
                Run::Idle | Run::Wrong | Run::Solved => {}
                Run::Settling => {
                    self.rest_circuit(nets, *i, wires, b.clock);
                    b.clock += 1;
                    if b.clock >= 2 * SETTLE_TICKS {
                        (b.run, b.clock, b.posts) = (Run::Running, 0, b.puzzle().drive(0));
                    }
                }
                Run::Running => {
                    b.clock += 1;
                    if b.clock >= STEP_TICKS {
                        let step = usize::from(b.step);
                        b.seen.iter_mut().enumerate().for_each(|(o, s)| *s |= u32::from(got >> o & 1) << step);
                        b.wrong = b.puzzle().wrong(step, got);
                        if b.wrong != 0 {
                            b.run = Run::Wrong;
                        } else if step + 1 == b.puzzle().steps() {
                            (b.run, b.posts) = (Run::Solved, 0);
                            let parts = nets.behind(self, wires.iter().map(|w| w.1)).len().min(250) as u8;
                            events.push(SimEvent::PuzzleSolved { puzzle: b.puzzle, parts });
                        } else {
                            (b.step, b.clock) = (b.step + 1, 0);
                            b.posts = b.puzzle().drive(usize::from(b.step));
                        }
                    }
                }
            }
            let p = &mut self.processors[*i as usize];
            p.status = if matches!(b.run, Run::Settling | Run::Running) { Status::Working } else { Status::NoInput };
            p.extra = Extra::Bench(b);
        }
    }

    /// Brings the circuit between bench `i`'s posts to rest while it settles (`clock` ticks in): first everything it
    /// holds is off, then its toggles and delays stay as their inputs left them, so every run starts the same.
    fn rest_circuit(&mut self, nets: &Nets, i: u32, wires: &[(u8, Src)], clock: u16) {
        if clock > 0 && clock < SETTLE_TICKS {
            return;
        }
        let mut circuit = nets.behind(self, wires.iter().map(|w| w.1));
        circuit.extend(nets.ahead(self, i));
        for k in circuit {
            let s = &mut self.sensors[k as usize];
            let on = match s.op {
                _ if !s.op.listens() => continue,
                _ if clock == 0 => false,
                LogicOp::Toggle => false,
                LogicOp::Delay => s.heard,
                _ => s.on,
            };
            self.dirty |= s.on != on && nets.switches(k);
            (s.on, s.held) = (on, 0);
            s.heard &= clock > 0;
        }
    }
}
