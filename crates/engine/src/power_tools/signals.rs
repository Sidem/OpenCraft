//! The signal-wire hand, part of `power_tools.rs`: active with Copper Wire in hand (it is the tool, none is used up).
//!
//! - Right-click what gives a signal (a sensor, a post of a logic bench) to take up a wire there, then what should hear
//!   it to string the wire; the same wire again takes it off. Shift keeps the end in hand, to lead one signal to many.
//! - Crouch-click takes off every wire at the thing aimed at; a click on nothing drops the wire.
//! - What a click does is `Factory::signal_hookup`; the effect is a `ConnectSignal` or `CutSignal` action.
//!
//! Here too: what a bare right-click does to a switch and to a bench's posts ([`Game::use_signal_block`]).

use crate::action::Action;
use crate::block::{self, tex};
use crate::factory::{hud_keys, push_signal, LogicOp, SignalHookup, SIGNAL_INPUTS, SIGNAL_REACH};
use crate::item::COPPER_WIRE;
use crate::math::{IVec3, Vec3};
use crate::sound;
use crate::Game;

use super::{ANCHOR_BLUE, BLOCKED_RED, CUT_AMBER, GHOST_GREEN};

/// A wire in hand is dropped when the player is further than this from where it starts, in blocks.
const KEEP: f64 = 48.0;
/// How far ahead of the eye the loose end of a wire hangs.
const LOOSE: f64 = 2.2;

/// What a click with a wire in hand would do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Click {
    /// Take up a wire at this cell.
    Start(IVec3),
    /// Put the wire in hand back.
    Drop,
    Connect(IVec3, IVec3),
    Cut(IVec3, IVec3),
    /// Take off every wire at this cell.
    CutAll(IVec3),
    /// It does not fit, and why.
    Refuse(IVec3, SignalHookup),
}

impl Game {
    fn holds_signal_wire(&self) -> bool {
        let stack = self.inventory().selected_stack();
        !self.ghost_mode && !stack.is_empty() && stack.item == COPPER_WIRE
    }

    /// Where the wire in hand starts, while that stands near the player.
    fn signal_from(&self) -> Option<IVec3> {
        let from = self.tools.signal_from.filter(|_| self.holds_signal_wire())?;
        let near = (from.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - self.body().eye()).length() <= KEEP;
        (near && self.sim.factory.gives_signal(from)).then_some(from)
    }

    /// What a click does now; `None` leaves it to whatever else the block does.
    fn signal_click(&self) -> Option<Click> {
        if !self.holds_signal_wire() {
            return None;
        }
        let f = &self.sim.factory;
        let from = self.signal_from();
        let Some(cell) = self.target.and_then(|h| f.signal_cell(h.block)) else {
            return from.map(|_| Click::Drop);
        };
        if self.body().input.crouch {
            return (f.signals_at(cell) != (0, 0)).then_some(Click::CutAll(cell));
        }
        let gives = f.gives_signal(cell);
        let Some(from) = from else { return gives.then_some(Click::Start(cell)) };
        Some(match f.signal_hookup(from, cell) {
            _ if from == cell => Click::Drop,
            SignalHookup::Connect => Click::Connect(from, cell),
            SignalHookup::Cut => Click::Cut(from, cell),
            SignalHookup::Deaf | SignalHookup::Nothing if gives => Click::Start(cell),
            SignalHookup::Nothing => Click::Drop,
            why => Click::Refuse(cell, why),
        })
    }

    /// Handles a press of the use button with a wire in hand. True when the press is used up.
    pub(super) fn update_signal_hand(&mut self) -> bool {
        if !self.using {
            return false;
        }
        let Some(click) = self.signal_click() else { return false };
        self.spend_use();
        let keep = self.body().input.sprint;
        let at = match click {
            Click::Start(cell) => {
                self.tools.signal_from = Some(cell);
                cell
            }
            Click::Drop => return self.tools.signal_from.take().is_some(),
            Click::Connect(from, to) => {
                self.act(Action::ConnectSignal { from, to });
                self.tools.signal_from = keep.then_some(from);
                to
            }
            Click::Cut(from, to) => {
                self.act(Action::CutSignal { from, to });
                self.tools.signal_from = keep.then_some(from);
                to
            }
            Click::CutAll(cell) => {
                self.act(Action::CutSignal { from: cell, to: cell });
                cell
            }
            Click::Refuse(cell, _) => {
                self.play(sound::DENIED, 0, middle(cell), 0.8);
                return true;
            }
        };
        self.play(sound::PLACE, block::sound::METAL, middle(at), 0.4);
        true
    }

    /// Outline boxes for the wire in hand: its start (blue) and what is aimed at.
    pub(super) fn signal_boxes(&self) -> Vec<i32> {
        let mut out = Vec::new();
        let mut boxed = |cell: IVec3, colour: i32| {
            let cells = if self.sim.factory.bench_at(cell).is_some() {
                vec![cell]
            } else {
                self.sim.factory.machine_cells(cell)
            };
            let Some(&first) = cells.first() else { return };
            let lo = cells.iter().fold(first, |m, c| IVec3::new(m.x.min(c.x), m.y.min(c.y), m.z.min(c.z)));
            let hi = cells.iter().fold(first, |m, c| IVec3::new(m.x.max(c.x), m.y.max(c.y), m.z.max(c.z)));
            out.extend([lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, colour]);
        };
        if let Some(from) = self.signal_from() {
            boxed(from, ANCHOR_BLUE);
        }
        match self.signal_click() {
            Some(Click::Start(c)) => boxed(c, ANCHOR_BLUE),
            Some(Click::Connect(_, c)) => boxed(c, GHOST_GREEN),
            Some(Click::Cut(_, c) | Click::CutAll(c)) => boxed(c, CUT_AMBER),
            Some(Click::Refuse(c, _)) => boxed(c, BLOCKED_RED),
            Some(Click::Drop) | None => {}
        }
        out
    }

    /// The HUD lines of the wire in hand: what is aimed at, then what the buttons do.
    pub(super) fn signal_label(&self) -> Option<String> {
        if !self.holds_signal_wire() {
            return None;
        }
        let f = &self.sim.factory;
        let click = self.signal_click();
        let name = |c: IVec3| f.signal_name(c).unwrap_or_default();
        let led = self.signal_from().map(name);
        let title = |c: IVec3| led.as_ref().map_or_else(|| name(c), |from| format!("{from} → {}", name(c)));
        let (title, status, keys) = match click? {
            Click::Start(c) => {
                let wires = f.signals_at(c) != (0, 0);
                let all = ("Ctrl+RMB", "Cut all");
                let keys =
                    if wires { hud_keys(&[("RMB", "Lead wire"), all]) } else { hud_keys(&[("RMB", "Lead wire")]) };
                (name(c), String::new(), keys)
            }
            Click::Drop => (format!("{} → ?", led?), String::new(), hud_keys(&[("RMB", "Let go")])),
            Click::Connect(_, c) => {
                let keep = if self.body().input.sprint { "Release Shift" } else { "Hold Shift" };
                let keys = hud_keys(&[("RMB", "Connect"), (keep, "Lead to several")]);
                let fresh = f.sensor(c).is_some_and(|s| !s.op.listens());
                (title(c), if fresh { "Becomes an OR".to_string() } else { String::new() }, keys)
            }
            Click::Cut(_, c) => (title(c), "Connected".to_string(), hud_keys(&[("RMB", "Take off")])),
            Click::CutAll(c) => (name(c), String::new(), hud_keys(&[("Ctrl+RMB", "Cut all")])),
            Click::Refuse(c, SignalHookup::TooFar) => {
                (title(c), format!("Further than {SIGNAL_REACH} blocks"), String::new())
            }
            Click::Refuse(c, _) => (title(c), format!("{SIGNAL_INPUTS} wires end there already"), String::new()),
        };
        Some([title, status, keys].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"))
    }

    /// The wire in hand: to what is aimed at when it would fit there, else its loose end in front of the player.
    pub(super) fn write_signal_preview(&mut self, eye: Vec3) {
        let Some(from) = self.signal_from() else { return };
        let (to, layer) = match self.signal_click() {
            Some(Click::Connect(_, c)) => (self.sim.factory.signal_point(c, false), tex::LAMP_GREEN),
            Some(Click::Cut(_, c)) => (self.sim.factory.signal_point(c, false), tex::LAMP_RED),
            Some(Click::Refuse(c, _)) => (self.sim.factory.signal_point(c, false), tex::LAMP_RED),
            _ => (eye + self.body().look_dir() * LOOSE - Vec3::new(0.0, 0.35, 0.0), tex::COPPER_WIRE),
        };
        let start = self.sim.factory.signal_point(from, true);
        push_signal(&mut self.instances, start - eye, to - eye, layer);
    }

    /// A right-click on a switch flips it, and a crouch-click opens what any other sensor opens on a plain one. On a
    /// logic bench a crouch-click flips the input post aimed at. True when the press was one of these.
    pub(crate) fn use_signal_block(&mut self) -> bool {
        let Some(hit) = self.target else { return false };
        let crouch = self.body().input.crouch;
        if self.sim.factory.sensor(hit.block).is_some_and(|s| s.op == LogicOp::Switch) {
            if crouch {
                self.panel_request = Some(hit.block);
            } else {
                self.act(Action::FlipSwitch { pos: hit.block });
                self.play(sound::PLACE, block::sound::METAL, middle(hit.block), 0.5);
            }
            self.spend_use();
            return true;
        }
        let Some(post) = self.sim.factory.bench_post(hit.block).filter(|_| crouch) else { return false };
        self.act(Action::BenchPost { pos: hit.block, post });
        self.play(sound::PLACE, block::sound::METAL, middle(hit.block), 0.5);
        self.spend_use();
        true
    }
}

fn middle(cell: IVec3) -> Vec3 {
    cell.as_vec3() + Vec3::new(0.5, 0.5, 0.5)
}
