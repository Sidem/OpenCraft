//! One tick of signals (`Factory::step_logic`): the benches drive their posts, then every sensor works out its output from
//! what the others said last tick, then the breakers follow. Reading only last tick's outputs makes the result the same
//! in any order, gives each gate a delay of one tick, and lets a ring of gates remember or ring like a bell.
//!
//! [`Nets`] holds the signal wires as indices. It is derived: rebuilt here whenever the wires or the machines changed
//! (`Factory::layout_gen`), before anything reads it. Only a sensor that switches something marks the factory dirty
//! when it flips, so a computer made of gates costs no relinking.

use crate::math::IVec3;
use crate::sim::SimEvent;
use crate::TICK_RATE;

use super::super::links::Slot;
use super::super::Factory;
use super::logic::{eval_threshold, eval_timer, read_stat};
use super::{LogicOp, LogicWorld, Sensor, CHANNEL_COUNT};

/// What gives a signal: a sensor, or an input post of a logic bench.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::factory) enum Src {
    Sensor(u32),
    Post(u32, u8),
}

/// The signal wires as indices, by what they end at.
#[derive(Default)]
pub(in crate::factory) struct Nets {
    /// The `layout_gen` these were built for (`None`: never).
    built: Option<u64>,
    /// Per sensor: what its wires bring, and whether something with power hangs on its output.
    feeds: Vec<Vec<Src>>,
    switches: Vec<bool>,
    /// The breakers that have signal wires, and the benches with what reaches each output post.
    breakers: Vec<(u32, Vec<Src>)>,
    pub benches: Vec<(u32, Vec<(u8, Src)>)>,
}

impl Nets {
    /// Whether something with power hangs on the output of sensor `k`.
    pub fn switches(&self, k: u32) -> bool {
        self.switches.get(k as usize).is_some_and(|&s| s)
    }

    /// Every sensor that has a say in the signals `ends`, over wires and channels.
    pub fn behind(&self, f: &Factory, ends: impl Iterator<Item = Src>) -> Vec<u32> {
        let sensor = |s: Src| if let Src::Sensor(k) = s { Some(k) } else { None };
        let mut seen: Vec<u32> = Vec::new();
        let mut todo: Vec<u32> = ends.filter_map(sensor).collect();
        while let Some(k) = todo.pop() {
            let Some(s) = f.sensors.get(k as usize).filter(|_| !seen.contains(&k)) else { continue };
            seen.push(k);
            if s.op.listens() {
                todo.extend(self.feeds[k as usize].iter().copied().filter_map(sensor));
                let senders = f.sensors.iter().enumerate().filter(|(_, o)| o.out_ch > 0);
                todo.extend(senders.filter(|(_, o)| s.channels_in().any(|c| c == o.out_ch)).map(|(i, _)| i as u32));
            }
        }
        seen
    }

    /// Every sensor the input posts of bench `i` have a say in.
    pub fn ahead(&self, f: &Factory, i: u32) -> Vec<u32> {
        let mut seen: Vec<u32> = Vec::new();
        loop {
            let hears = |k: &u32| {
                let s = &f.sensors[*k as usize];
                let from = |src: &Src| match *src {
                    Src::Post(b, _) => b == i,
                    Src::Sensor(o) => seen.contains(&o),
                };
                let radio = || seen.iter().any(|&o| s.channels_in().any(|c| c == f.sensors[o as usize].out_ch));
                s.op.listens() && (self.feeds[*k as usize].iter().any(from) || radio())
            };
            let more: Vec<u32> = (0..f.sensors.len() as u32).filter(|k| !seen.contains(k)).filter(hears).collect();
            if more.is_empty() {
                return seen;
            }
            seen.extend(more);
        }
    }
}

/// A sensor's next state.
struct Next {
    on: bool,
    val: Option<i16>,
    heard: bool,
    held: u16,
}

impl Sensor {
    /// The radio channels it listens to.
    pub(super) fn channels_in(&self) -> impl Iterator<Item = u8> {
        [self.in_a, self.in_b].into_iter().filter(|&c| c > 0)
    }

    fn next(&self, f: &Factory, ctx: &LogicWorld<'_>, feeds: &[Src], prev_ch: &[bool; 9]) -> Next {
        let still = Next { on: self.on, val: None, heard: self.heard, held: 0 };
        match self.op {
            LogicOp::Switch => {
                let held = if self.on && self.off_at > 0 { self.held.saturating_add(1) } else { 0 };
                let sprung = held > 0 && u32::from(held) >= self.off_at as u32 * TICK_RATE;
                return if sprung { Next { on: false, ..still } } else { Next { held, ..still } };
            }
            LogicOp::Timer => {
                let cycle = u64::from(self.on_at.max(1) as u16) + u64::from(self.off_at.max(1) as u16);
                let sec = (ctx.tick / u64::from(TICK_RATE)) % cycle;
                return Next { on: eval_timer(ctx.tick, self.on_at, self.off_at), val: Some(sec as i16), ..still };
            }
            LogicOp::Threshold => {
                let val = read_stat(f, ctx, self.stat, self.pos, self.behind());
                let on = val.is_some_and(|v| eval_threshold(self.stat, v, self.on_at, self.off_at, self.on));
                return Next { on, val, ..still };
            }
            _ => {}
        }
        let lit = feeds.iter().filter(|&&s| f.src_on(s)).count()
            + self.channels_in().filter(|&c| prev_ch[usize::from(c)]).count();
        let heard = lit > 0;
        if let Some(on) = self.op.gate(lit, feeds.len() + self.channels_in().count()) {
            return Next { on, heard, ..still };
        }
        if self.op == LogicOp::Toggle {
            return Next { on: self.on ^ (heard && !self.heard), heard, ..still };
        }
        // A delay: the input must hold for the whole wait, so anything shorter never gets through.
        if heard == self.on {
            return Next { heard, ..still };
        }
        let wait = if heard { self.on_at } else { self.off_at }.max(0) as u32 * TICK_RATE;
        let held = self.held.saturating_add(1);
        if u32::from(held) >= wait {
            Next { on: heard, heard, ..still }
        } else {
            Next { heard, held, ..still }
        }
    }
}

impl Factory {
    /// Evaluates all benches, sensors, gates, channels and Power Breakers (`Sim::step`).
    pub fn step_logic(&mut self, ctx: &LogicWorld<'_>, events: &mut Vec<SimEvent>) {
        self.logic_tick = Some(ctx.tick);
        if self.nets.built != Some(self.layout_gen) {
            self.nets = self.build_nets();
        }
        let nets = std::mem::take(&mut self.nets);
        self.step_benches(&nets, events);
        let prev_ch = self.channel_states();
        let next: Vec<Next> =
            self.sensors.iter().zip(&nets.feeds).map(|(s, feeds)| s.next(self, ctx, feeds, &prev_ch)).collect();
        let (mut rose, mut switched) = (false, false);
        for ((s, n), &switches) in self.sensors.iter_mut().zip(next).zip(&nets.switches) {
            self.dirty |= switches && n.on != s.on;
            // A new sensor starts on, so only coming back on tells that it works.
            let up = n.on && !s.on && s.op != LogicOp::Switch;
            (rose, switched) = (rose || up, switched || up && switches);
            (s.on, s.last_val, s.heard, s.held) = (n.on, n.val, n.heard, n.held);
        }
        self.channels = self.channel_states();
        let closed = self.step_breakers(&nets);
        if switched || rose && closed {
            events.push(SimEvent::SensorSwitched);
        }
        self.nets = nets;
    }

    /// The radio channels as the sensors now drive them: on while any of them is.
    fn channel_states(&self) -> [bool; 9] {
        let mut ch = [false; CHANNEL_COUNT as usize + 1];
        self.sensors.iter().filter(|s| s.on && s.out_ch > 0).for_each(|s| ch[usize::from(s.out_ch)] = true);
        ch
    }

    /// Closes and opens the breakers that something drives: signal wires and a channel, else a sensor facing them.
    /// Returns whether one closed.
    fn step_breakers(&mut self, nets: &Nets) -> bool {
        let mut closed = false;
        for i in 0..self.poles.len() {
            let p = &self.poles[i];
            if !p.is_breaker() {
                continue;
            }
            let wires = nets.breakers.iter().find(|b| b.0 == i as u32).map(|b| &b.1);
            let desired = match (wires, p.breaker_ch) {
                (None, 0) => self.sensors.iter().find(|s| s.front() == p.pos).map_or(p.breaker_closed, |s| s.on),
                (wires, ch) => {
                    (ch > 0 && self.channels[usize::from(ch)])
                        || wires.is_some_and(|w| w.iter().any(|&s| self.src_on(s)))
                }
            };
            if p.breaker_closed != desired {
                self.poles[i].breaker_closed = desired;
                self.dirty = true;
                closed |= desired;
            }
        }
        closed
    }

    /// Whether `src` is on now.
    pub(in crate::factory) fn src_on(&self, src: Src) -> bool {
        match src {
            Src::Sensor(i) => self.sensors.get(i as usize).is_some_and(|s| s.on),
            Src::Post(i, post) => self.processors.get(i as usize).is_some_and(|p| p.post_on(post)),
        }
    }

    /// What gives a signal at `cell`, if anything does.
    pub(in crate::factory) fn src_at(&self, cell: IVec3) -> Option<Src> {
        match *self.at.get(&cell)? {
            Slot::Sensor(i) => Some(Src::Sensor(i)),
            Slot::Process(i) => self.processors[i as usize].input_post(cell).map(|post| Src::Post(i, post)),
            _ => None,
        }
    }

    fn build_nets(&self) -> Nets {
        let mut nets = Nets {
            built: Some(self.layout_gen),
            feeds: vec![Vec::new(); self.sensors.len()],
            switches: self.sensors.iter().map(|s| self.controlled(s.front()).is_some()).collect(),
            ..Nets::default()
        };
        let is_bench = |i: &usize| self.processors[*i].is_bench();
        nets.benches = (0..self.processors.len()).filter(is_bench).map(|i| (i as u32, Vec::new())).collect();
        for w in &self.signals {
            let (Some(src), Some(&to)) = (self.src_at(w.from), self.at.get(&w.to)) else { continue };
            match to {
                Slot::Sensor(i) => nets.feeds[i as usize].push(src),
                Slot::Pole(i) => match nets.breakers.iter_mut().find(|b| b.0 == i) {
                    Some(b) => b.1.push(src),
                    None => nets.breakers.push((i, vec![src])),
                },
                Slot::Process(i) if self.processors[i as usize].is_bench() => {
                    let post = self.processors[i as usize].output_post(w.to);
                    if let (Some(b), Some(post)) = (nets.benches.iter_mut().find(|b| b.0 == i), post) {
                        b.1.push((post, src));
                    }
                }
                _ => {
                    if let Src::Sensor(i) = src {
                        nets.switches[i as usize] = true;
                    }
                }
            }
        }
        nets
    }
}
