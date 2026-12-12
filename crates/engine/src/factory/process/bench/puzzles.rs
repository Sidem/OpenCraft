//! The logic bench's puzzles as data: sixteen, in four rows of four, each a job a factory really has. A puzzle is what
//! comes in at the posts A, B and C step by step and what has to come out at X and Y by the end of each step
//! (`0` off, `1` on, `.` either way).
//!
//! Invariants: every row is as long as the puzzle's others and at most [`MAX_STEPS`] (tested); `par` is what a reference
//! circuit needs, and `bench/tests.rs` wires that circuit and runs it. The row's place is the puzzle's number in saves:
//! append, never reorder. To add a puzzle: a row here and its circuit in the tests.

/// The posts of a bench, in the order its cells run from the placer's left.
pub const INPUTS: usize = 3;
pub const OUTPUTS: usize = 2;
pub const POSTS: [&str; INPUTS + OUTPUTS] = ["A", "B", "C", "X", "Y"];
pub const MAX_STEPS: usize = 24;
/// The rows the puzzles come in.
pub const ROWS: [&str; 4] = ["Signals", "Decisions", "Memory and time", "Computing"];

/// A run notes each output's steps as bits (`Bench::seen`).
const _: () = assert!(MAX_STEPS <= u32::BITS as usize);

pub struct Puzzle {
    pub name: &'static str,
    /// The job, in one sentence.
    pub job: &'static str,
    /// What helps when stuck, shown on asking.
    pub hint: &'static str,
    /// What each post it uses stands for, and the post's level at each step.
    pub ins: &'static [(&'static str, &'static str)],
    pub outs: &'static [(&'static str, &'static str)],
    /// The sensors its reference circuit takes.
    pub par: u8,
}

impl Puzzle {
    pub fn steps(&self) -> usize {
        self.ins[0].1.len()
    }

    /// The input posts that are on at `step`, a bit each.
    pub fn drive(&self, step: usize) -> u8 {
        bits(self.ins, step, b'1')
    }

    /// Whether the outputs in `got` (a bit each) are what `step` asks for; the bits that are wrong.
    pub fn wrong(&self, step: usize, got: u8) -> u8 {
        let care = !bits(self.outs, step, b'.') & ((1 << self.outs.len()) - 1);
        (got ^ bits(self.outs, step, b'1')) & care
    }
}

fn bits(rows: &[(&str, &str)], step: usize, level: u8) -> u8 {
    rows.iter().enumerate().map(|(i, r)| u8::from(r.1.as_bytes().get(step) == Some(&level)) << i).sum()
}

pub const PUZZLES: [Puzzle; 16] = [
    Puzzle {
        name: "Straight through",
        job: "Start a machine from across the room.",
        hint: "Close this panel. Hold Copper Wire. Right-click A, then X. Put the wire away, reopen the bench and press Run.",
        ins: &[("Switch", "0101")],
        outs: &[("Machine", "0101")],
        par: 0,
    },
    Puzzle {
        name: "Room for more",
        job: "Stop the miner while its box is full.",
        hint: "Disconnect the old leads. Place a Sensor, select NOT, then wire A to the Sensor and the Sensor to X.",
        ins: &[("Box full", "01101")],
        outs: &[("Miner", "10010")],
        par: 1,
    },
    Puzzle {
        name: "Only when ready",
        job: "Smelt only with ore waiting and power to spare.",
        hint: "AND is on while all of its inputs are on.",
        ins: &[("Ore waiting", "010110"), ("Power to spare", "001101")],
        outs: &[("Smelter", "000100")],
        par: 1,
    },
    Puzzle {
        name: "Either end",
        job: "Start the pump from the well or from the house.",
        hint: "OR passes any active signal. Try both leads directly into X for a shortcut.",
        ins: &[("At the well", "010110"), ("At the house", "001101")],
        outs: &[("Pump", "011111")],
        par: 1,
    },
    Puzzle {
        name: "Dry and no rain",
        job: "Water the field when it is dry, but never in the rain.",
        hint: "Turn the rain around with NOT first, then both have to be on.",
        ins: &[("Dry", "010110"), ("Rain", "001101")],
        outs: &[("Sprinkler", "010010")],
        par: 2,
    },
    Puzzle {
        name: "Two switches, one light",
        job: "Light a tunnel from both ends: either switch changes it.",
        hint: "XOR is on while an odd number of its inputs is on.",
        ins: &[("Near end", "0110010"), ("Far end", "0011001")],
        outs: &[("Light", "0101011")],
        par: 1,
    },
    Puzzle {
        name: "Two of three",
        job: "Start the backup generator when two of three gauges are low.",
        hint: "There are three pairs. One AND for each pair, and an OR that hears all three.",
        ins: &[("Gauge 1", "01001101"), ("Gauge 2", "00101011"), ("Gauge 3", "00010111")],
        outs: &[("Generator", "00001111")],
        par: 4,
    },
    Puzzle {
        name: "This one or that one",
        job: "Follow the day gauge, or the night gauge once it is dark.",
        hint: "Let each gauge through an AND: one with Dark, the other with the opposite of Dark.",
        ins: &[("Day gauge", "01010011"), ("Night gauge", "00110101"), ("Dark", "00001111")],
        outs: &[("Machine", "01010101")],
        par: 4,
    },
    Puzzle {
        name: "Start and stop",
        job: "One button starts the line, another stops it.",
        hint: "Two NOTs that hear each other remember. Give one of them Start and the other Stop.",
        ins: &[("Start", "00100000100"), ("Stop", "10000101001")],
        outs: &[("Line", "00111000110")],
        par: 2,
    },
    Puzzle {
        name: "One button",
        job: "The same button turns the light on, and off again.",
        hint: "A Toggle flips each time its input comes on.",
        ins: &[("Button", "0101101000")],
        outs: &[("Light", "0110001111")],
        par: 1,
    },
    Puzzle {
        name: "Ignore the flicker",
        job: "Act on the gauge only once it has been on for a second.",
        hint: "A Delay of 1 s to come on lets nothing shorter through. Give it 0 s to go off.",
        ins: &[("Gauge", "01001011110000")],
        outs: &[("Alarm", "0000000.11.000")],
        par: 1,
    },
    Puzzle {
        name: "Run on a little",
        job: "Keep the fan on for a second after the furnace stops.",
        hint: "A Delay can also come on at once and go off late: 0 s, then 1 s.",
        ins: &[("Furnace", "0100000110000")],
        outs: &[("Fan", "011.000111.00")],
        par: 1,
    },
    Puzzle {
        name: "Add two",
        job: "Add two digits: X is the ones, Y is the twos.",
        hint: "One and one is two: X off, Y on. Which two gates do you already know that do this?",
        ins: &[("First", "01010"), ("Second", "00110")],
        outs: &[("Ones", "01100"), ("Twos", "00010")],
        par: 2,
    },
    Puzzle {
        name: "Add three",
        job: "Add three digits. A row of these adds numbers of any size.",
        hint: "X is on for an odd number of inputs. Y is on for two or more, and you have built that.",
        ins: &[("First", "01001101"), ("Second", "00101011"), ("Carried", "00010111")],
        outs: &[("Ones", "01110001"), ("Twos", "00001111")],
        par: 5,
    },
    Puzzle {
        name: "Count the boxes",
        job: "Count pulses from 0 to 3, then repeat. X is ones, Y is twos.",
        hint: "A Toggle halves the beat. When X goes off, the second one has to flip.",
        ins: &[("Box", "01010101010")],
        outs: &[("Ones", "01100110011"), ("Twos", "00011110000")],
        par: 3,
    },
    Puzzle {
        name: "In the right order",
        job: "Start the reactor only for A and then B. C locks it again.",
        hint: "Remember that A came. B then counts only while that is remembered, and has to be remembered too.",
        ins: &[("First", "0000100000010"), ("Second", "0010001000100"), ("Lock", "1000000010000")],
        outs: &[("Reactor", "0000001100000")],
        par: 5,
    },
];
