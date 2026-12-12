//! Every puzzle with its reference circuit wired up and run as a player would, and circuits that must not pass.

use super::puzzles::{Puzzle, INPUTS, MAX_STEPS, OUTPUTS, PUZZLES, ROWS};
use super::*;
use crate::action::Action;
use crate::block::{LOGIC_BENCH, SENSOR};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::{LogicOp, SensorConfig};
use crate::sim::{PlayerId, Sim};
use LogicOp::{And, Delay, Not, Or, Toggle, Xor};

const P: PlayerId = PlayerId(0);
const BENCH: IVec3 = IVec3::new(0, 100, 0);

/// One sensor of a circuit: its mode, its dials and what it hears (`A`.. or the number of another sensor).
type Gate = (LogicOp, (i16, i16), &'static str);
/// A puzzle's reference circuit, and what each output post hears.
type Circuit = (&'static [Gate], &'static [&'static str]);

const PLAIN: (i16, i16) = (0, 0);

/// A circuit a puzzle, in the puzzles' order.
const REFERENCE: [Circuit; PUZZLES.len()] = [
    (&[], &["A"]),
    (&[(Not, PLAIN, "A")], &["0"]),
    (&[(And, PLAIN, "AB")], &["0"]),
    (&[(Or, PLAIN, "AB")], &["0"]),
    (&[(Not, PLAIN, "B"), (And, PLAIN, "A0")], &["1"]),
    (&[(Xor, PLAIN, "AB")], &["0"]),
    (&[(And, PLAIN, "AB"), (And, PLAIN, "BC"), (And, PLAIN, "AC"), (Or, PLAIN, "012")], &["3"]),
    (&[(Not, PLAIN, "C"), (And, PLAIN, "A0"), (And, PLAIN, "BC"), (Or, PLAIN, "12")], &["3"]),
    (&[(Not, PLAIN, "B1"), (Not, PLAIN, "A0")], &["0"]),
    (&[(Toggle, PLAIN, "A")], &["0"]),
    (&[(Delay, (1, 0), "A")], &["0"]),
    (&[(Delay, (0, 1), "A")], &["0"]),
    (&[(Xor, PLAIN, "AB"), (And, PLAIN, "AB")], &["0", "1"]),
    (
        &[(Xor, PLAIN, "ABC"), (And, PLAIN, "AB"), (And, PLAIN, "BC"), (And, PLAIN, "AC"), (Or, PLAIN, "123")],
        &["0", "4"],
    ),
    (&[(Toggle, PLAIN, "A"), (Not, PLAIN, "0"), (Toggle, PLAIN, "1")], &["0", "2"]),
    (&[(Not, PLAIN, "C1"), (Not, PLAIN, "A0"), (And, PLAIN, "B0"), (Not, PLAIN, "C4"), (Not, PLAIN, "23")], &["3"]),
];

fn gate_cell(k: usize) -> IVec3 {
    BENCH + IVec3::new(k as i32 % 5, 0, 3 + 2 * (k as i32 / 5))
}

/// Where a letter (an input post) or a digit (a sensor) of a circuit gives its signal.
fn source(c: char) -> IVec3 {
    match c.to_digit(10) {
        Some(k) => gate_cell(k as usize),
        None => BENCH + IVec3::new(c as i32 - 'A' as i32, 0, 0),
    }
}

/// A world with a bench at `BENCH` and `circuit` wired to it, puzzle `puzzle` picked.
fn bench_with(puzzle: usize, (gates, outs): Circuit) -> Sim {
    let mut sim = Sim::new(1, 2);
    sim.factory.place(&mut sim.world, LOGIC_BENCH, BENCH, 0, BENCH, 0);
    for (k, &(op, (on_at, off_at), _)) in gates.iter().enumerate() {
        sim.factory.place(&mut sim.world, SENSOR, gate_cell(k), 0, gate_cell(k), 0);
        let config = SensorConfig { op, on_at, off_at, ..SensorConfig::from_legacy_rule(0) };
        sim.apply(P, Action::ConfigureSensor { pos: gate_cell(k), config });
    }
    let hears = gates.iter().enumerate().map(|(k, g)| (gate_cell(k), g.2));
    let posts = outs.iter().enumerate().map(|(o, from)| (BENCH + IVec3::new((INPUTS + o) as i32, 0, 0), *from));
    for (to, from) in hears.chain(posts) {
        for c in from.chars() {
            let before = sim.factory.signals.len();
            sim.apply(P, Action::ConnectSignal { from: source(c), to });
            assert_eq!(sim.factory.signals.len(), before + 1, "puzzle {puzzle}: {c} to {to:?}");
        }
    }
    sim.apply(P, Action::BenchPick { pos: BENCH, puzzle: puzzle as u8 });
    sim
}

/// Starts a run and steps until it ends.
fn run(sim: &mut Sim) -> Bench {
    sim.apply(P, Action::BenchRun { pos: BENCH });
    for _ in 0..2 * SETTLE_TICKS as usize + MAX_STEPS * STEP_TICKS as usize + 2 {
        sim.step();
        let b = *sim.factory.bench_at(BENCH).expect("the bench");
        if matches!(b.run, Run::Wrong | Run::Solved) {
            return b;
        }
    }
    panic!("the run never ended");
}

#[test]
fn every_puzzle_is_well_formed() {
    assert_eq!(PUZZLES.len() % ROWS.len(), 0);
    for p in &PUZZLES {
        let rows = || p.ins.iter().chain(p.outs);
        assert!((1..=INPUTS).contains(&p.ins.len()) && (1..=OUTPUTS).contains(&p.outs.len()), "{}", p.name);
        assert!(p.steps() <= MAX_STEPS && rows().all(|r| r.1.len() == p.steps()), "{}", p.name);
        assert!(p.ins.iter().all(|r| r.1.bytes().all(|b| b == b'0' || b == b'1')), "{}", p.name);
        assert!(
            p.outs.iter().all(|r| r.1.contains('1') && r.1.contains('0')),
            "{}: an output that never moves",
            p.name
        );
        assert!(!p.name.is_empty() && p.job.ends_with('.') && !p.hint.is_empty(), "{}", p.name);
    }
}

#[test]
fn the_reference_circuit_solves_each_puzzle_at_par_every_time() {
    for (k, (p, &circuit)) in PUZZLES.iter().zip(&REFERENCE).enumerate() {
        let mut sim = bench_with(k, circuit);
        // Whatever the posts and the circuit were left in, a run starts clean.
        sim.apply(P, Action::BenchPost { pos: BENCH, post: 0 });
        (0..90).for_each(|_| sim.step());
        for again in 0..3 {
            let b = run(&mut sim);
            assert_eq!(b.run, Run::Solved, "{} (run {again}): stopped at step {}, wrong {:b}", p.name, b.step, b.wrong);
        }
        assert_eq!(circuit.0.len(), usize::from(p.par), "{}", p.name);
        assert_eq!(sim.codex.puzzles.best(k), Some(p.par), "{}", p.name);
        assert_eq!(sim.codex.puzzles.solved(), 1);
    }
}

#[test]
fn no_circuit_and_a_plain_wire_solve_only_the_first() {
    for (k, p) in PUZZLES.iter().enumerate() {
        assert_eq!(run(&mut bench_with(k, (&[], &[]))).run, Run::Wrong, "{} with nothing wired", p.name);
        let straight = run(&mut bench_with(k, (&[], if p.outs.len() > 1 { &["A", "B"] } else { &["A"] })));
        assert_eq!(straight.run == Run::Solved, k == 0, "{} with a plain wire", p.name);
    }
}

/// Every circuit of one gate fails every puzzle whose par is higher: par is not padded where it is easiest to see.
#[test]
fn one_gate_never_beats_a_higher_par() {
    for (k, p) in PUZZLES.iter().enumerate().filter(|(_, p)| p.par > 1 && p.outs.len() == 1) {
        for op in [And, Or, Not, Xor, Toggle] {
            for from in ["A", "B", "C", "AB", "BC", "AC", "ABC"].iter().filter(|f| f.len() <= p.ins.len()) {
                let gates = [(op, PLAIN, *from)];
                // A `'static` circuit made on the spot (tests only).
                let circuit: Circuit = (Box::leak(Box::new(gates)), &["0"]);
                assert_eq!(run(&mut bench_with(k, circuit)).run, Run::Wrong, "{} by {op:?} of {from}", p.name);
            }
        }
    }
}

#[test]
fn a_run_stops_at_the_wrong_step_with_the_posts_as_they_are() {
    // "Dry and no rain" with the rain forgotten: right until it rains.
    let k = PUZZLES.iter().position(|p| p.name == "Dry and no rain").unwrap();
    let mut sim = bench_with(k, (&[], &["A"]));
    let b = run(&mut sim);
    assert_eq!((b.run, b.step, b.wrong), (Run::Wrong, 3, 1), "both on is the step that tells");
    assert_eq!(b.posts, 0b11);
    (0..200).for_each(|_| sim.step());
    assert_eq!(sim.factory.bench_at(BENCH).unwrap().posts, 0b11, "the posts wait for the player to look");
    assert_eq!(sim.codex.puzzles.solved(), 0);
    // Flipping a post by hand takes over from there.
    sim.apply(P, Action::BenchPost { pos: BENCH, post: 1 });
    let b = sim.factory.bench_at(BENCH).unwrap();
    assert_eq!((b.run, b.posts), (Run::Idle, 0b01));
    sim.apply(P, Action::BenchPost { pos: BENCH, post: 2 });
    assert_eq!(sim.factory.bench_at(BENCH).unwrap().posts, 0b01, "a post the puzzle does not use stays off");
}

#[test]
fn a_run_under_way_survives_a_save() {
    let k = PUZZLES.iter().position(|p| p.name == "Count the boxes").unwrap();
    let mut sim = bench_with(k, REFERENCE[k]);
    sim.apply(P, Action::BenchRun { pos: BENCH });
    (0..170).for_each(|_| sim.step());
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut back = Sim::new(1, 2);
    back.read_state(&mut ByteReader::new(&w.bytes)).expect("reads back");
    for _ in 0..400 {
        sim.step();
        back.step();
        assert_eq!(sim.state_hash(), back.state_hash());
    }
    assert_eq!(back.factory.bench_at(BENCH).unwrap().run, Run::Solved);
    assert_eq!(back.codex.puzzles.best(k), Some(3));
}

#[test]
fn the_steps_read_as_the_rows_are_written() {
    let p = Puzzle { ins: &[("a", "01"), ("b", "11")], outs: &[("x", ".1"), ("y", "0.")], ..PUZZLES[0] };
    assert_eq!((p.drive(0), p.drive(1)), (0b10, 0b11));
    assert_eq!((p.wrong(0, 0b11), p.wrong(0, 0b01), p.wrong(1, 0b10)), (0b10, 0, 0b01));
}
