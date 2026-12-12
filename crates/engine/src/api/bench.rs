//! Host API of the Logic Bench (`web/src/ui/bench-panel.ts`): its puzzles as they are written, what this world has solved,
//! and the live run of the bench the player opened. The puzzles and the run are `factory/process/bench/`.

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::factory::{BENCH_INPUTS, BENCH_POSTS, BENCH_STEP_TICKS, PUZZLES, PUZZLE_ROWS};
use crate::math::IVec3;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// The puzzles' rows, one name a line; the puzzles fill them in order, as many in each.
    pub fn bench_rows(&self) -> String {
        PUZZLE_ROWS.join("\n")
    }

    pub fn bench_puzzle_count(&self) -> u32 {
        PUZZLES.len() as u32
    }

    /// Puzzle `i` as lines: name, job, hint, par, then a line for each post it uses, the inputs first:
    /// `in|A|Dry|0110` or `out|X|Pump|01.0` (a level a step, `.` either way).
    pub fn bench_puzzle(&self, i: u32) -> String {
        let Some(p) = PUZZLES.get(i as usize) else { return String::new() };
        let mut lines = vec![p.name.to_string(), p.job.to_string(), p.hint.to_string(), p.par.to_string()];
        let outs = BENCH_POSTS.iter().skip(BENCH_INPUTS);
        lines.extend(p.ins.iter().zip(BENCH_POSTS).map(|(r, post)| format!("in|{post}|{}|{}", r.0, r.1)));
        lines.extend(p.outs.iter().zip(outs).map(|(r, post)| format!("out|{post}|{}|{}", r.0, r.1)));
        lines.join("\n")
    }

    /// How many of a run's steps a second goes through.
    pub fn bench_steps_a_second(&self) -> f64 {
        f64::from(crate::TICK_RATE) / f64::from(BENCH_STEP_TICKS)
    }

    /// The fewest sensors this world solved puzzle `i` with, -1 while it has not.
    pub fn bench_best(&self, i: u32) -> i32 {
        self.sim.codex.puzzles.best(i as usize).map_or(-1, i32::from)
    }

    /// The bench with a cell at `(x, y, z)` as `[puzzle, run, posts, step, progress, wrong, got, seen X, seen Y]`: `run` 0
    /// idle, 1 settling, 2 running, 3 wrong, 4 solved; `progress` in thousandths of the steps; the rest are bits, a post
    /// or a step each. Empty when no bench stands there.
    pub fn bench_state(&self, x: i32, y: i32, z: i32) -> Vec<u32> {
        let Some(b) = self.sim.factory.bench_at(IVec3::new(x, y, z)) else { return Vec::new() };
        let mut out = vec![u32::from(b.puzzle), b.run as u32, u32::from(b.posts), u32::from(b.step), b.progress()];
        out.extend([u32::from(b.wrong), u32::from(b.got)]);
        out.extend(b.seen);
        out
    }

    /// Optional wiring help, generated from the same circuits as the simulation tests.
    pub fn bench_example(&self, puzzle: u32) -> String {
        crate::factory::Factory::bench_example(puzzle as usize)
    }

    /// Disconnect only this bench via regular replicated wire actions.
    pub fn bench_disconnect(&mut self, x: i32, y: i32, z: i32) {
        for cell in self.sim.factory.bench_terminals(IVec3::new(x, y, z)) {
            self.act(Action::CutSignal { from: cell, to: cell });
        }
    }

    pub fn bench_pick(&mut self, x: i32, y: i32, z: i32, puzzle: u8) {
        self.act(Action::BenchPick { pos: IVec3::new(x, y, z), puzzle });
    }

    /// Starts a run, or stops the one under way.
    pub fn bench_run(&mut self, x: i32, y: i32, z: i32) {
        self.act(Action::BenchRun { pos: IVec3::new(x, y, z) });
    }

    /// Flips input post `post` by hand.
    pub fn bench_flip(&mut self, x: i32, y: i32, z: i32, post: u8) {
        self.act(Action::BenchPost { pos: IVec3::new(x, y, z), post });
    }
}
