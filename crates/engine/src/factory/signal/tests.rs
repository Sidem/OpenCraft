use super::*;
use crate::action::Action;
use crate::block::{GROW_LIGHT, POWER_BREAKER, SENSOR, STORAGE};
use crate::blueprint::Blueprint;
use crate::factory::Setup;
use crate::sim::{PlayerId, Sim};
use LogicOp::{And, Delay, Not, Or, Switch, Toggle, Xor};

const P: PlayerId = PlayerId(0);

fn at(x: i32, z: i32) -> IVec3 {
    IVec3::new(x, 100, z)
}

fn sensor(sim: &mut Sim, pos: IVec3, op: LogicOp, dials: (i16, i16)) {
    sim.factory.place(&mut sim.world, SENSOR, pos, 0, pos, 0);
    let config = SensorConfig { op, on_at: dials.0, off_at: dials.1, ..SensorConfig::from_legacy_rule(0) };
    sim.apply(P, Action::ConfigureSensor { pos, config });
}

/// A switch that is off.
fn switch(sim: &mut Sim, pos: IVec3) {
    sensor(sim, pos, Switch, (0, 0));
    sim.apply(P, Action::FlipSwitch { pos });
}

fn on(sim: &Sim, pos: IVec3) -> bool {
    sim.factory.sensor(pos).expect("a sensor").on
}

fn steps(sim: &mut Sim, n: usize) {
    (0..n).for_each(|_| sim.step());
}

#[test]
fn gates_decide_over_any_number_of_wires() {
    let mut sim = Sim::new(1, 2);
    let ins = [at(0, 0), at(2, 0), at(4, 0)];
    ins.iter().for_each(|&p| switch(&mut sim, p));
    let gates = [(And, at(0, 4)), (Or, at(2, 4)), (Not, at(4, 4)), (Xor, at(6, 4))];
    for (op, pos) in gates {
        sensor(&mut sim, pos, op, (0, 0));
        ins.iter().for_each(|&from| sim.apply(P, Action::ConnectSignal { from, to: pos }));
        assert_eq!(sim.factory.signals_at(pos), (3, 0));
    }
    for bits in 0..8u32 {
        for (i, &p) in ins.iter().enumerate() {
            if on(&sim, p) != (bits >> i & 1 == 1) {
                sim.apply(P, Action::FlipSwitch { pos: p });
            }
        }
        steps(&mut sim, 2);
        let n = bits.count_ones();
        let want = [n == 3, n > 0, n == 0, n % 2 == 1];
        assert_eq!(gates.map(|g| on(&sim, g.1)), want, "inputs {bits:03b}");
        assert_eq!(sim.factory.inputs_on(at(0, 4)), n as usize);
    }
}

#[test]
fn a_signal_takes_one_tick_a_gate() {
    let mut sim = Sim::new(1, 2);
    switch(&mut sim, at(0, 0));
    for k in 1..=5 {
        sensor(&mut sim, at(2 * k, 0), Or, (0, 0));
        sim.apply(P, Action::ConnectSignal { from: at(2 * k - 2, 0), to: at(2 * k, 0) });
    }
    steps(&mut sim, 10);
    sim.apply(P, Action::FlipSwitch { pos: at(0, 0) });
    for k in 1..=5 {
        assert!(!on(&sim, at(2 * k, 0)));
        steps(&mut sim, 1);
        assert!(on(&sim, at(2 * k, 0)), "gate {k} after {k} ticks");
    }
}

#[test]
fn two_gates_remember_and_three_ring() {
    let mut sim = Sim::new(1, 2);
    let (set, reset, q, nq) = (at(0, 0), at(2, 0), at(0, 4), at(2, 4));
    switch(&mut sim, set);
    switch(&mut sim, reset);
    sensor(&mut sim, q, Not, (0, 0));
    sensor(&mut sim, nq, Not, (0, 0));
    for (from, to) in [(reset, q), (nq, q), (set, nq), (q, nq)] {
        sim.apply(P, Action::ConnectSignal { from, to });
    }
    let tap = |sim: &mut Sim, pos| {
        for _ in 0..2 {
            sim.apply(P, Action::FlipSwitch { pos });
            steps(sim, 5);
        }
    };
    for _ in 0..2 {
        tap(&mut sim, set);
        assert!(on(&sim, q), "set, and it stays");
        tap(&mut sim, reset);
        assert!(!on(&sim, q), "reset, and it stays");
    }
    // A ring of one NOT is a clock: on every other tick.
    let bell = at(6, 0);
    sensor(&mut sim, bell, Not, (0, 0));
    sensor(&mut sim, at(8, 0), Or, (0, 0));
    sim.apply(P, Action::ConnectSignal { from: bell, to: at(8, 0) });
    sim.apply(P, Action::ConnectSignal { from: at(8, 0), to: bell });
    let beat: Vec<bool> = (0..12)
        .map(|_| {
            sim.step();
            on(&sim, bell)
        })
        .collect();
    assert_eq!(beat[..4], beat[4..8], "it rings with a beat of four ticks");
    assert!(beat.contains(&true) && beat.contains(&false));
}

#[test]
fn a_toggle_flips_on_each_press_and_a_delay_waits() {
    let mut sim = Sim::new(1, 2);
    let (s, t, d) = (at(0, 0), at(2, 0), at(4, 0));
    switch(&mut sim, s);
    sensor(&mut sim, t, Toggle, (0, 0));
    sensor(&mut sim, d, Delay, (1, 2));
    sim.apply(P, Action::ConnectSignal { from: s, to: t });
    sim.apply(P, Action::ConnectSignal { from: s, to: d });
    steps(&mut sim, 200);
    let start = on(&sim, t);
    assert!(!on(&sim, d));
    sim.apply(P, Action::FlipSwitch { pos: s });
    steps(&mut sim, 50);
    assert!(on(&sim, t) != start && !on(&sim, d), "flipped once; not a second yet");
    steps(&mut sim, 20);
    assert!(on(&sim, d), "a second on");
    sim.apply(P, Action::FlipSwitch { pos: s });
    steps(&mut sim, 100);
    assert!(on(&sim, t) != start, "going off flips nothing");
    assert!(on(&sim, d), "not two seconds off yet");
    steps(&mut sim, 30);
    assert!(!on(&sim, d));
}

#[test]
fn a_button_springs_back() {
    let mut sim = Sim::new(1, 2);
    sensor(&mut sim, at(0, 0), Switch, (0, 1));
    steps(&mut sim, 100);
    assert!(!on(&sim, at(0, 0)), "it was placed on, and sprang back");
    sim.apply(P, Action::FlipSwitch { pos: at(0, 0) });
    steps(&mut sim, 30);
    assert!(on(&sim, at(0, 0)));
    steps(&mut sim, 40);
    assert!(!on(&sim, at(0, 0)));
}

/// A four-bit adder out of 20 sensors, checked over all 256 sums: big circuits do arithmetic.
#[test]
fn sixteen_wires_and_twenty_gates_add_four_bit_numbers() {
    let mut sim = Sim::new(1, 2);
    let a: Vec<IVec3> = (0..4).map(|i| at(4 * i, 0)).collect();
    let b: Vec<IVec3> = (0..4).map(|i| at(4 * i + 2, 0)).collect();
    a.iter().chain(&b).for_each(|&p| switch(&mut sim, p));
    let mut carry: Option<IVec3> = None;
    let mut sum = Vec::new();
    for i in 0..4 {
        let x = 4 * i as i32;
        let parts = [(Xor, at(x, 4)), (And, at(x, 6)), (And, at(x, 8)), (And, at(x, 10)), (Or, at(x, 12))];
        parts.iter().for_each(|&(op, p)| sensor(&mut sim, p, op, (0, 0)));
        let [s, ab, ac, bc, c] = parts.map(|p| p.1);
        let mut wire = |from, to| sim.apply(P, Action::ConnectSignal { from, to });
        for (from, to) in [(a[i], s), (b[i], s), (a[i], ab), (b[i], ab), (a[i], ac), (b[i], bc)] {
            wire(from, to);
        }
        for g in [ab, ac, bc] {
            wire(g, c);
        }
        if let Some(carry) = carry {
            [s, ac, bc].into_iter().for_each(|to| wire(carry, to));
        } else {
            // The first place carries nothing in: those two pairs must not count one input as both.
            sim.apply(P, Action::CutSignal { from: ac, to: c });
            sim.apply(P, Action::CutSignal { from: bc, to: c });
        }
        sum.push(s);
        carry = Some(c);
    }
    sum.extend(carry);
    for (x, y) in (0..16u32).flat_map(|x| (0..16u32).map(move |y| (x, y))) {
        for (bits, switches) in [(x, &a), (y, &b)] {
            for (i, &pos) in switches.iter().enumerate() {
                if on(&sim, pos) != (bits >> i & 1 == 1) {
                    sim.apply(P, Action::FlipSwitch { pos });
                }
            }
        }
        steps(&mut sim, 12);
        let got: u32 = sum.iter().enumerate().map(|(i, &p)| u32::from(on(&sim, p)) << i).sum();
        assert_eq!(got, x + y, "{x} + {y}");
    }
}

#[test]
fn a_wire_switches_a_breaker_and_a_machine_across_the_room() {
    let mut sim = Sim::new(1, 2);
    let (s, breaker, light) = (at(0, 0), at(8, 0), at(8, 6));
    switch(&mut sim, s);
    sim.factory.place(&mut sim.world, POWER_BREAKER, breaker, 0, breaker, 0);
    sim.factory.place(&mut sim.world, GROW_LIGHT, light, 0, light, 0);
    for to in [breaker, light] {
        assert_eq!(sim.factory.signal_hookup(s, to), SignalHookup::Connect);
        sim.apply(P, Action::ConnectSignal { from: s, to });
        assert_eq!(sim.factory.signal_hookup(s, to), SignalHookup::Cut);
    }
    let closed = |sim: &Sim| sim.factory.breaker_state(breaker).unwrap().0;
    let is_off = |sim: &Sim| sim.factory.switched_off().contains(&light);
    steps(&mut sim, 3);
    assert!(!closed(&sim) && is_off(&sim));
    sim.apply(P, Action::FlipSwitch { pos: s });
    steps(&mut sim, 3);
    assert!(closed(&sim) && !is_off(&sim));
    // A second wire that is off changes nothing: any one of them keeps the machine on.
    switch(&mut sim, at(0, 4));
    sim.apply(P, Action::ConnectSignal { from: at(0, 4), to: light });
    steps(&mut sim, 3);
    assert!(!is_off(&sim));
    // Cut them all: the machine is its own master again.
    sim.apply(P, Action::CutSignal { from: light, to: light });
    sim.apply(P, Action::FlipSwitch { pos: s });
    steps(&mut sim, 3);
    assert!(!is_off(&sim));
    assert_eq!(sim.factory.signals.len(), 1, "the breaker's wire is left");
    sim.factory.remove(breaker);
    assert!(sim.factory.signals.is_empty(), "gone with the breaker");
}

#[test]
fn a_wire_goes_only_where_a_signal_makes_sense() {
    let mut sim = Sim::new(1, 2);
    let (s, fresh, set, far, chest) = (at(0, 0), at(2, 0), at(4, 0), at(40, 0), at(6, 0));
    switch(&mut sim, s);
    sim.factory.place(&mut sim.world, SENSOR, fresh, 0, fresh, 0);
    sensor(&mut sim, set, LogicOp::Timer, (1, 1));
    sensor(&mut sim, far, Or, (0, 0));
    sim.factory.place(&mut sim.world, STORAGE, chest, 0, chest, 0);
    let f = &sim.factory;
    assert_eq!(f.signal_hookup(s, s), SignalHookup::Nothing);
    assert_eq!(f.signal_hookup(s, chest), SignalHookup::Nothing);
    assert_eq!(f.signal_hookup(chest, s), SignalHookup::Nothing);
    assert_eq!(f.signal_hookup(s, set), SignalHookup::Deaf);
    assert_eq!(f.signal_hookup(s, far), SignalHookup::TooFar);
    assert_eq!(f.signal_hookup(s, fresh), SignalHookup::Connect);
    sim.apply(P, Action::ConnectSignal { from: s, to: fresh });
    assert_eq!(sim.factory.sensor(fresh).unwrap().op, Or, "a fresh sensor passes on what it hears");
    let gate = at(0, 20);
    sensor(&mut sim, gate, Or, (0, 0));
    for k in 0..MAX_INPUTS as i32 + 1 {
        switch(&mut sim, at(k * 2 - 8, 14));
        let room = if k < MAX_INPUTS as i32 { SignalHookup::Connect } else { SignalHookup::Full };
        assert_eq!(sim.factory.signal_hookup(at(k * 2 - 8, 14), gate), room);
        sim.apply(P, Action::ConnectSignal { from: at(k * 2 - 8, 14), to: gate });
    }
    assert_eq!(sim.factory.signals_at(gate).0, MAX_INPUTS);
}

#[test]
fn a_blueprint_copies_a_circuit_turned_and_all() {
    let mut sim = Sim::new(1, 2);
    let cells = [at(0, 0), at(2, 0), at(1, 3), at(1, 5)];
    for (pos, op, dials) in [(0, Switch, (0, 0)), (1, Not, (0, 0)), (2, And, (0, 0)), (3, Delay, (2, 1))]
        .map(|(i, op, d): (usize, _, _)| (cells[i], op, d))
    {
        sensor(&mut sim, pos, op, dials);
        sim.world.set_block_anywhere(pos, SENSOR);
    }
    for (from, to) in [(0, 1), (0, 2), (1, 2), (2, 3)] {
        sim.apply(P, Action::ConnectSignal { from: cells[from], to: cells[to] });
    }
    let print = Blueprint::copy(&sim, at(0, 0), at(2, 5), "gates".into()).unwrap();
    // Through the shared text and back, as a player would pass it on.
    let shared = Blueprint::from_text(&print.to_text()).unwrap_or_else(|_| panic!("reads its own text"));
    let wires = |b: &Blueprint| {
        let of = |f: fn(&Setup) -> bool| b.entries.iter().flat_map(|e| &e.setup).filter(|s| f(s)).count();
        (of(|s| matches!(s, Setup::SignalTo(_))), of(|s| matches!(s, Setup::SignalFrom(_))))
    };
    assert_eq!((wires(&print), wires(&shared)), ((4, 4), (4, 4)));
    // Built elsewhere, a quarter turn on, piece by piece in either order.
    for (k, backwards) in [(1, false), (2, true)] {
        let origin = at(20 * k, 20);
        let mut pieces: Vec<_> = shared.entries.iter().map(|e| (turn(e.off), e)).collect();
        if backwards {
            pieces.reverse();
        }
        for (off, e) in pieces {
            let pos = origin + off;
            sim.factory.place(&mut sim.world, e.block, pos, (e.facing + 1) % 4, pos, e.tier);
            e.setup.iter().for_each(|s| sim.factory.set_up(pos, s.turned()));
        }
        let built = |i: usize| origin + turn(cells[i] - cells[0]);
        let f = &sim.factory;
        for (from, to) in [(0, 1), (0, 2), (1, 2), (2, 3)] {
            assert!(f.signals.contains(&Signal { from: built(from), to: built(to) }), "copy {k}: {from} to {to}");
        }
        let delay = f.sensor(built(3)).unwrap();
        assert_eq!((delay.op, delay.on_at, delay.off_at), (Delay, 2, 1));
    }
}

fn turn(d: IVec3) -> IVec3 {
    IVec3::new(-d.z, d.y, d.x)
}

/// A world of gates that never rest costs no relinking, and a save of it runs on the same.
#[test]
fn flickering_gates_do_not_relink_the_factory() {
    let mut sim = Sim::new(1, 2);
    for k in 0..40 {
        sensor(&mut sim, at(2 * (k % 8), 2 * (k / 8)), Not, (0, 0));
    }
    for k in 0..40 {
        let cell = |k: i32| at(2 * (k % 8), 2 * (k / 8));
        sim.apply(P, Action::ConnectSignal { from: cell(k), to: cell((k + 1) % 39) });
    }
    steps(&mut sim, 5);
    let gen = sim.factory.layout_gen;
    steps(&mut sim, 200);
    assert_eq!(sim.factory.layout_gen, gen);
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut back = Sim::new(1, 2);
    back.read_state(&mut ByteReader::new(&w.bytes)).expect("reads back");
    for _ in 0..50 {
        sim.step();
        back.step();
        assert_eq!(sim.state_hash(), back.state_hash());
    }
}

/// What a computer of a thousand ringing gates costs a tick:
///   cargo test --release -q bench_a_thousand_gates -- --ignored --nocapture
#[test]
#[ignore]
fn bench_a_thousand_gates() {
    let time = |gates: i32| {
        let mut sim = Sim::new(1, 2);
        let cell = |k: i32| at(k % 32, 2 * (k / 32));
        (0..gates).for_each(|k| sensor(&mut sim, cell(k), Not, (0, 0)));
        for k in 0..gates {
            sim.apply(P, Action::ConnectSignal { from: cell(k), to: cell((k + 1) % gates) });
            sim.apply(P, Action::ConnectSignal { from: cell(k), to: cell((k + 33) % gates) });
        }
        steps(&mut sim, 60);
        let start = std::time::Instant::now();
        steps(&mut sim, 600);
        (start.elapsed().as_micros() / 600, sim.factory.signals.len())
    };
    println!("empty {:?} us a tick, 1000 gates {:?}", time(0), time(1000));
}

/// A stopped splitter holds the line. Pulses count successful departures, never blocked items.
#[test]
fn switched_splitter_and_delivery_pulses() {
    use crate::block::{BELT, SPLITTER};
    use crate::factory::StatKind;
    use crate::item::POTATO;
    let mut sim = Sim::new(1, 2);
    for (z, b) in [(4, STORAGE), (3, BELT), (2, SPLITTER), (1, BELT), (0, STORAGE)] {
        let p = at(0, z);
        sim.factory.place(&mut sim.world, b, p, 0, p, 0);
    }
    let (enable, read) = (at(-2, 2), at(1, 1));
    switch(&mut sim, enable);
    sim.apply(P, Action::ConnectSignal { from: enable, to: at(0, 2) });
    sim.factory.place(&mut sim.world, SENSOR, read, 1, read, 0);
    let config =
        SensorConfig { op: LogicOp::Threshold, stat: StatKind::BeltPulse, ..SensorConfig::from_legacy_rule(0) };
    sim.apply(P, Action::ConfigureSensor { pos: read, config });
    let Some(&Slot::Storage(i)) = sim.factory.at.get(&at(0, 4)) else { unreachable!() };
    sim.factory.storages[i as usize].buf.add(POTATO, 3);
    steps(&mut sim, 240);
    let received = |s: &Sim| s.factory.storage_at(at(0, 0)).unwrap().buf.count(POTATO);
    assert_eq!(received(&sim), 0);
    assert!(!on(&sim, read));
    sim.apply(P, Action::FlipSwitch { pos: enable });
    let mut pulses = 0;
    for _ in 0..360 {
        sim.step();
        pulses += u32::from(on(&sim, read));
    }
    assert_eq!(received(&sim), 3);
    assert_eq!(pulses, 3);
    assert!(!sim.codex.automatic, "a hand on the switch is not a sensor at work");
}

/// The first circuit that works by itself: a timer that turns a splitter on again. A new sensor starts on, so its first
/// going off says nothing yet.
#[test]
fn a_sensor_that_turns_a_machine_back_on_is_noted() {
    use crate::block::SPLITTER;
    let mut sim = Sim::new(1, 2);
    let (timer, splitter) = (at(-2, 2), at(0, 2));
    sim.factory.place(&mut sim.world, SPLITTER, splitter, 0, splitter, 0);
    sensor(&mut sim, timer, LogicOp::Timer, (1, 1));
    steps(&mut sim, 300);
    assert!(!sim.codex.automatic, "it switches nothing yet");
    sim.apply(P, Action::ConnectSignal { from: timer, to: splitter });
    steps(&mut sim, 300);
    assert!(sim.codex.automatic);
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut back = Sim::new(1, 2);
    let mut r = ByteReader::new(&w.bytes);
    r.version = crate::save::SAVE_VERSION;
    back.read_state(&mut r).expect("loads");
    assert!(back.codex.automatic, "a world keeps it");
}
