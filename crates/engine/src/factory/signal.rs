//! Signal wires (`LOGIC-WIRE`): what one sensor says, led to another sensor, a Power Breaker, a machine with power or a
//! post of a logic bench. A wire has a direction and carries on or off; any number may leave a sensor, `MAX_INPUTS` may
//! end at one, and they cross and share cells freely, so a circuit can be any size (`sensor/step.rs` runs them).
//!
//! Invariants: core state, saved (`write_signals`); both ends are cells, so a wire survives the machine lists being
//! reordered, and `prune_signals` (in `relink`) drops it when either end is gone. A wire from a bench keeps the cell of
//! its post. Wires are free, as power wires are; the hand that strings them is `power_tools/signals.rs`.

use crate::block::tex;
use crate::bytes::{ByteReader, ByteWriter};
use crate::math::{IVec3, Vec3};
use crate::view_cone::ViewCone;

use super::lines::sag_point;
use super::links::Slot;
use super::render::{push_box, push_strand};
use super::sensor::{LogicOp, SensorConfig};
use super::Factory;

/// How far a signal wire reaches, in blocks (further off: the radio channels, or a sensor between).
pub const SIGNAL_REACH: i32 = 32;
/// The most wires that may end at one thing.
pub const MAX_INPUTS: usize = 8;
/// How far off signal wires are drawn, in blocks.
const DRAWN: f64 = 72.0;
const THICK: f32 = 0.045;

/// A wire from the output at `from` to the input at `to`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Signal {
    pub from: IVec3,
    pub to: IVec3,
}

/// What a click on a cell would do with a signal wire started at an output.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignalHookup {
    Connect,
    /// That wire is there: take it off.
    Cut,
    TooFar,
    /// `MAX_INPUTS` wires end there already.
    Full,
    /// A sensor set to something of its own, which hears no signals.
    Deaf,
    /// Nothing there takes a signal.
    Nothing,
}

impl Factory {
    /// The cell a wire to or from what stands at `cell` ends at: the cell itself for a sensor and a bench's post, else
    /// the machine's anchor.
    pub fn signal_cell(&self, cell: IVec3) -> Option<IVec3> {
        match *self.at.get(&cell)? {
            Slot::Process(i) if self.processors[i as usize].is_bench() => Some(cell),
            _ => self.anchor_of(cell),
        }
    }

    /// Whether any signal wire hangs anywhere.
    pub fn has_signals(&self) -> bool {
        !self.signals.is_empty()
    }

    /// Whether a wire can start at `cell`.
    pub fn gives_signal(&self, cell: IVec3) -> bool {
        self.src_at(cell).is_some()
    }

    /// What a click on `cell` would do with a wire started at `from`.
    pub fn signal_hookup(&self, from: IVec3, cell: IVec3) -> SignalHookup {
        let (Some(to), true) = (self.signal_cell(cell), self.gives_signal(from)) else { return SignalHookup::Nothing };
        if to == from {
            return SignalHookup::Nothing;
        }
        if self.signals.contains(&Signal { from, to }) {
            return SignalHookup::Cut;
        }
        let takes = match self.at.get(&to) {
            Some(&Slot::Sensor(i)) => {
                let s = &self.sensors[i as usize];
                if !s.op.listens() && !s.config().is_fresh() {
                    return SignalHookup::Deaf;
                }
                true
            }
            Some(&Slot::Pole(i)) => self.poles[i as usize].is_breaker(),
            Some(&Slot::Process(i)) if self.processors[i as usize].is_bench() => {
                self.processors[i as usize].output_post(to).is_some()
            }
            // A bench is for trying circuits: its posts switch no machines.
            _ => self.controlled(to).is_some() && self.bench_at(from).is_none(),
        };
        let d = to - from;
        if !takes {
            SignalHookup::Nothing
        } else if d.x * d.x + d.y * d.y + d.z * d.z > SIGNAL_REACH * SIGNAL_REACH {
            SignalHookup::TooFar
        } else if self.signals.iter().filter(|s| s.to == to).count() >= MAX_INPUTS {
            SignalHookup::Full
        } else {
            SignalHookup::Connect
        }
    }

    /// Strings the wire a click would (`Action::ConnectSignal`); quietly nothing when it does not fit. A sensor nobody has
    /// set up becomes an OR, so a fresh one passes on what it hears.
    pub fn connect_signal(&mut self, from: IVec3, cell: IVec3) {
        if self.signal_hookup(from, cell) != SignalHookup::Connect {
            return;
        }
        let Some(to) = self.signal_cell(cell) else { return };
        if let Some(&Slot::Sensor(i)) = self.at.get(&to) {
            let s = &mut self.sensors[i as usize];
            if !s.op.listens() {
                s.apply_config(SensorConfig { op: LogicOp::Or, ..s.config() });
            }
        }
        self.signals.push(Signal { from, to });
        self.signals_changed();
    }

    /// Takes off the wire from `from` to `cell`, or every wire there when both name one place (`Action::CutSignal`).
    pub fn cut_signal(&mut self, from: IVec3, cell: IVec3) {
        let Some(to) = self.signal_cell(cell) else { return };
        let before = self.signals.len();
        self.signals.retain(|s| if from == to { s.from != to && s.to != to } else { *s != Signal { from, to } });
        if self.signals.len() != before {
            self.signals_changed();
        }
    }

    fn signals_changed(&mut self) {
        self.dirty = true;
        self.layout_gen = self.layout_gen.wrapping_add(1);
    }

    /// Drops wires whose ends are gone or no longer give or take a signal.
    pub(super) fn prune_signals(&mut self) {
        if self.signals.is_empty() {
            return;
        }
        let takes = |c: IVec3| match self.at.get(&c) {
            Some(Slot::Sensor(_)) => true,
            Some(&Slot::Pole(i)) => self.poles[i as usize].is_breaker(),
            Some(&Slot::Process(i)) if self.processors[i as usize].is_bench() => {
                self.processors[i as usize].output_post(c).is_some()
            }
            _ => self.controlled(c).is_some(),
        };
        let keep: Vec<bool> = self.signals.iter().map(|s| self.gives_signal(s.from) && takes(s.to)).collect();
        let mut keep = keep.into_iter();
        self.signals.retain(|_| keep.next().unwrap_or(false));
    }

    /// What a wire at `cell` is tied to, in a word or two: a sensor's mode, a bench's post, a machine's name.
    pub fn signal_name(&self, cell: IVec3) -> Option<String> {
        let s = self.sensor(cell).map(|s| s.op.label().to_string());
        s.or_else(|| self.post_name(cell)).or_else(|| self.name_at(cell))
    }

    /// How many signal wires end and start at `cell`.
    pub fn signals_at(&self, cell: IVec3) -> (usize, usize) {
        let count = |f: fn(&Signal) -> IVec3| self.signals.iter().filter(|s| f(s) == cell).count();
        (count(|s| s.to), count(|s| s.from))
    }

    /// Where the signal wires of what stands at `pos` lead, and where its inputs come from; those on a bench's posts are
    /// left out (a blueprint copies a circuit, not its test).
    pub fn signals_of(&self, pos: IVec3) -> (Vec<IVec3>, Vec<IVec3>) {
        let here = |c: IVec3| self.bench_at(c).is_none();
        let of = |s: &&Signal| here(s.from) && here(s.to);
        let wires = || self.signals.iter().filter(of);
        (
            wires().filter(|s| s.from == pos).map(|s| s.to).collect(),
            wires().filter(|s| s.to == pos).map(|s| s.from).collect(),
        )
    }

    /// Whether any signal wire that ends at `cell` is on.
    pub(super) fn signal_into(&self, cell: IVec3) -> bool {
        self.signals.iter().any(|s| s.to == cell && self.src_at(s.from).is_some_and(|src| self.src_on(src)))
    }

    /// How many inputs of the sensor at `cell` are on, wires and channels together.
    pub fn inputs_on(&self, cell: IVec3) -> usize {
        let Some(s) = self.sensor(cell) else { return 0 };
        let wires = self.signals.iter().filter(|w| w.to == cell);
        wires.filter(|w| self.src_at(w.from).is_some_and(|src| self.src_on(src))).count()
            + [s.in_a, s.in_b].iter().filter(|&&c| c > 0 && self.channels[usize::from(c)]).count()
    }

    /// Whether the output at `cell` is on.
    pub fn signal_out_on(&self, cell: IVec3) -> bool {
        self.src_at(cell).is_some_and(|src| self.src_on(src))
    }

    pub fn write_signals(&self, w: &mut ByteWriter) {
        w.count(self.signals.len());
        for s in &self.signals {
            w.ivec3(s.from);
            w.ivec3(s.to);
        }
    }

    pub fn read_signals(&mut self, r: &mut ByteReader) -> Option<()> {
        for _ in 0..r.count()? {
            self.signals.push(Signal { from: r.ivec3()?, to: r.ivec3()? });
        }
        self.prune_signals();
        Some(())
    }

    /// Where a wire hangs on what stands at `cell`, in the world: the front nose of the sensor it leaves, the back nose of
    /// the one it reaches, a bench's post, else the middle of the machine's top.
    pub fn signal_point(&self, cell: IVec3, leaves: bool) -> Vec3 {
        let mid = cell.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
        match self.at.get(&cell) {
            Some(&Slot::Sensor(i)) => {
                let s = &self.sensors[i as usize];
                mid + if leaves { s.signal_out() } else { s.signal_in() }
            }
            Some(&Slot::Process(i)) if self.processors[i as usize].is_bench() => mid + super::process::POST_TOP,
            _ => mid + Vec3::new(0.0, 0.45, 0.0),
        }
    }

    /// The signal wires near `eye`: glowing while on, bare copper while off, with a plug at the end they feed.
    pub(super) fn write_signal_wires(&self, out: &mut Vec<f32>, eye: Vec3, range: f64, cone: Option<&ViewCone>) {
        let range = range.min(DRAWN);
        for s in &self.signals {
            let (a, b) = (self.signal_point(s.from, true) - eye, self.signal_point(s.to, false) - eye);
            let mid = (a + b) * 0.5;
            let reach = (b - a).length() * 0.5 + 1.0;
            if mid.length() - reach > range || cone.is_some_and(|c| !c.sees(mid, reach)) {
                continue;
            }
            push_signal(out, a, b, if self.signal_out_on(s.from) { tex::LAMP_YELLOW } else { tex::COPPER_WIRE });
        }
    }
}

/// One signal wire from `a` to `b` (camera-relative): a slack strand in two or more pieces, and its plug.
pub fn push_signal(out: &mut Vec<f32>, a: Vec3, b: Vec3, layer: u16) {
    let n = (((b - a).length() * 0.4).ceil() as usize).clamp(2, 6);
    let mut from = a;
    for i in 1..=n {
        let to = sag_point(a, b, i as f64 / n as f64);
        push_strand(out, from, to, THICK, layer);
        from = to;
    }
    push_box(out, b, 0.0, [0.11, 0.11, 0.11], 0.0, [layer; 3], false);
}

#[cfg(test)]
mod tests;
