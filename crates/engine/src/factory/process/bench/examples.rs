//! One working circuit per lesson. The panel and the in-engine solution tests use exactly the same netlist.
use super::PUZZLES;
use crate::factory::LogicOp;
use LogicOp::{And, Delay, Not, Or, Toggle, Xor};

/// One sensor of a circuit: its mode, its dials and what it hears (`A`.. or the number of another sensor).
type Gate = (LogicOp, (i16, i16), &'static str);
/// A puzzle's reference circuit, and what each output post hears.
pub(super) type Circuit = (&'static [Gate], &'static [&'static str]);

const PLAIN: (i16, i16) = (0, 0);

/// A circuit a puzzle, in the puzzles' order.
pub(super) const REFERENCE: [Circuit; PUZZLES.len()] = [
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

/// Each comma-separated source gets a separate lead. Numbers name sensors, including feedback links.
pub(super) fn instructions(i: usize) -> String {
    let Some(&(nodes, outs)) = REFERENCE.get(i) else { return String::new() };
    let inputs = |s: &str| {
        s.chars()
            .map(|c| match c.to_digit(10) {
                Some(k) => format!("#{}", k + 1),
                None => c.to_string(),
            })
            .collect::<Vec<_>>()
            .join(" + ")
    };
    let mut rows = Vec::new();
    for (k, &(op, (on, off), from)) in nodes.iter().enumerate() {
        let timing = if op == Delay { format!(" · on {on}s / off {off}s") } else { String::new() };
        rows.push(format!("{} → #{} {}{timing}", inputs(from), k + 1, op.label()));
    }
    for (o, from) in outs.iter().enumerate() {
        rows.push(format!("{} → {}", inputs(from), super::puzzles::POSTS[super::INPUTS + o]));
    }
    rows.join("\n")
}
