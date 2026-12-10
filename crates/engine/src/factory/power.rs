//! Electric power: poles, the grids they form, and how supply meets demand each tick.
//!
//! - Poles are wired by hand to poles and machines (`wiring.rs`); each connected group of poles is a grid,
//!   and a machine is on the grid of the pole it is wired to. Cables are the exception (`pole.rs`): they
//!   join poles and machines in reach by themselves, and a machine with no wire hangs on the nearest one.
//!   The grids are derived from the stored wires (`rebuild`, run by `relink`), never saved.
//! - Each tick `balance` adds up what each grid's machines need in kW (a miner while it drills, a
//!   electric processor (a constructor) while it works, a lab while it researches,
//!   a pump while it has room, a quarry while it digs), then takes it from the generators in list
//!   order, each up to its tier's power (`GENERATOR_TIERS`). A grid short of power runs its machines at
//!   `speed` = supply / demand.
//! - Energy: a generator holds the energy of the fuel it lit, in kW·ticks (1 kJ = `TICK_RATE`
//!   kW·ticks), and gives only what is drawn, so fuel lasts exactly as long as the load allows. It
//!   lights the next item (`recipes::fuel_energy`) when what it holds can't cover this tick.
//!
//! Sources: generators, then steam turbines (`process/steam.rs`), then diesel generators (`process/diesel.rs`). Consumers: miners, electric processors,
//! labs, pumps and quarries. Burner processors (the smelter) burn their own fuel, and belts, splitters and
//! filters need no power. To power a new machine: its `*_pole` list here (filled in `rebuild`), its
//! demand in `balance`, a speed argument to its `step`, and its arm in `wiring.rs` (`powered_cells`).

use rustc_hash::FxHashSet;

use crate::block::{BlockId, LAB, MINER, PUMP, QUARRY};
use crate::inventory::Stack;
use crate::math::{IVec3, Vec3};
use crate::recipes::fuel_energy;
use crate::research::Research;
use crate::TICK_RATE;

use super::belt::Belt;
use super::belt_power::{belt_bridges, tap_point};
use super::generator::Generator;
use super::lab::Lab;
use super::laser::LOSS_DIVISOR;
use super::miner::Miner;
use super::pipes::{Part, Pipework};
use super::pole::{dist2, hang_cable, linked, nearest_of, Pole};
use super::power_mix::{Mix, Source, SOURCES};
use super::process::{
    run_diesel, run_gas, run_hydro, run_reactor, run_rectenna, run_renewables, run_turbine, Kinds, Processor,
};
use super::quarry::Quarry;
use super::render::push_box;
use super::router::Router;
use super::wiring::{takes_pole, Hooked};
use super::Factory;

/// What a machine with no pole says (the readouts).
pub const NOT_WIRED: &str = "No power · wire to a power pole in reach";
/// Full speed, in thousandths.
pub const FULL_SPEED: u32 = 1000;

/// The machines that can ask for power, and what decides whether they do (`Power::each_demand`).
pub(super) struct Users<'a> {
    pub miners: &'a [Miner],
    pub processors: &'a [Processor],
    pub labs: &'a [Lab],
    pub pipework: &'a [Pipework],
    pub quarries: &'a [Quarry],
    pub research: &'a Research,
    pub unlocked: &'a [bool],
    pub manual_off: &'a [IVec3],
}

/// The grids, derived from positions by `rebuild`, plus last tick's supply and demand per grid.
#[derive(Default)]
pub(crate) struct Power {
    /// The grid of each pole.
    pub pole_grid: Vec<u32>,
    /// The grid each pole would be on without the laser links (a side), and the grid of each side.
    pub pole_side: Vec<u32>,
    pub side_grid: Vec<u32>,
    /// Active laser links as the poles of their emitter and receiver (laser.rs).
    pub beam_poles: Vec<(u32, u32)>,
    /// The accent colour (`grid_colour::PALETTE` index) of each grid.
    pub grid_colour: Vec<u8>,
    /// Pole pairs that are wired together (lower index first).
    pub wires: Vec<(u32, u32)>,
    /// The pole (or cable) each generator, miner, electric processor and lab is on, if it is wired.
    pub gen_pole: Vec<Option<u32>>,
    pub miner_pole: Vec<Option<u32>>,
    pub process_pole: Vec<Option<u32>>,
    pub lab_pole: Vec<Option<u32>>,
    /// Per piece of pipework: the pole of each pump (other pieces: `None`).
    pub pipe_pole: Vec<Option<u32>>,
    pub quarry_pole: Vec<Option<u32>>,
    /// Per belt: the pole of each Power Belt (`Shape::Power`; other belts: `None`).
    pub belt_pole: Vec<Option<u32>>,
    /// Per belt: `(wired_taps, belt_segments)` on that Power Belt's connected belt network.
    pub belt_stats: Vec<(u16, u32)>,
    /// Machines (by anchor) a sensor has switched off: left out of the lists above.
    pub off: FxHashSet<IVec3>,
    /// Per grid, last tick: kW supplied, kW wanted, and kW its fuelled generators could give.
    pub supply: Vec<u32>,
    pub demand: Vec<u32>,
    pub capacity: Vec<u32>,
    /// Last tick's kW per kind of source (`power_mix.rs`, for the analytics).
    pub mix: [Mix; SOURCES],
    /// Last tick's kW per kind of source on each grid (the analytics' per-grid view).
    pub grid_mix: Vec<[Mix; SOURCES]>,
    /// This tick's demand per side, before laser losses are added to the grids (scratch for `balance`).
    side_demand: Vec<u32>,
}

impl Power {
    /// Recomputes grids and hookups from the stored wires (`hooked`) and the cables' positions.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rebuild(
        poles: &[Pole],
        hooked: &Hooked,
        gens: &[Generator],
        miners: &[Miner],
        processors: &[Processor],
        labs: &[Lab],
        pipework: &[Pipework],
        quarries: &[Quarry],
        belts: &[Belt],
        routers: &[Router],
        beams: &[(u32, u32)],
    ) -> Power {
        let n = poles.len();
        let mut parent: Vec<u32> = (0..n as u32).collect();
        let mut wires = hooked.pairs.clone();
        for i in 0..n {
            for j in i + 1..n {
                if (poles[i].is_cable() || poles[j].is_cable()) && linked(&poles[i], &poles[j]) {
                    wires.push((i as u32, j as u32));
                }
            }
        }
        for &(i, j) in &wires {
            if poles[i as usize].is_conducting() && poles[j as usize].is_conducting() {
                join(&mut parent, i, j);
            }
        }
        // A wired machine is on its pole; one with no wire hangs on the nearest cable in reach.
        // An open Power Breaker isolates everything wired through it.
        let live = |pos: &IVec3| !hooked.off.contains(pos);
        let wired = |pos: IVec3| {
            hooked.by_target.get(&pos).copied().filter(|&p| live(&pos) && poles[p as usize].is_conducting())
        };
        let hang = |pos: IVec3| wired(pos).or_else(|| nearest_of(poles, pos, true).filter(|_| live(&pos)));
        let belt_pole: Vec<Option<u32>> =
            belts.iter().map(|b| b.shape.is_power().then(|| hang(b.pos)).flatten()).collect();
        let bp = belt_bridges(belts, routers, &belt_pole);
        // Contiguous belt networks bridge their wired Power Belts losslessly, like ordinary wires.
        for &(a, b) in &bp.bridges {
            join(&mut parent, a, b);
        }
        // The sides are the pole groups the wires (and lossless belt bridges) make; laser links join sides into grids.
        let (pole_side, sides) = number(&mut parent);
        let process_pole: Vec<Option<u32>> = processors
            .iter()
            .map(|p| match takes_pole(p) && live(&p.pos) {
                true => wired(p.pos).or_else(|| hang_cable(poles, &p.cells())),
                false => None,
            })
            .collect();
        let beam_poles: Vec<(u32, u32)> =
            beams.iter().filter_map(|&(e, r)| Some((process_pole[e as usize]?, process_pole[r as usize]?))).collect();
        for &(a, b) in &beam_poles {
            join(&mut parent, a, b);
        }
        let (pole_grid, grids) = number(&mut parent);
        let mut side_grid = vec![0; sides as usize];
        for (s, g) in pole_side.iter().zip(&pole_grid) {
            side_grid[*s as usize] = *g;
        }
        Power {
            grid_colour: super::grid_colour::assign(&pole_grid),
            pole_grid,
            pole_side,
            side_grid,
            beam_poles,
            wires,
            gen_pole: gens.iter().map(|g| hang(g.pos)).collect(),
            miner_pole: miners.iter().map(|m| hang(m.pos).filter(|_| !m.is_coal())).collect(),
            process_pole,
            lab_pole: labs.iter().map(|l| hang(l.pos)).collect(),
            pipe_pole: pipework.iter().map(|p| if p.part == Part::Pump { hang(p.pos) } else { None }).collect(),
            quarry_pole: quarries.iter().map(|q| hang(q.pos)).collect(),
            belt_pole,
            belt_stats: bp.stats,
            off: hooked.off.clone(),
            supply: vec![0; grids as usize],
            demand: vec![0; grids as usize],
            capacity: vec![0; grids as usize],
            mix: [Mix::default(); SOURCES],
            grid_mix: vec![[Mix::default(); SOURCES]; grids as usize],
            side_demand: vec![0; sides as usize],
        }
    }

    /// One tick of supply and demand: draws on generators as needed and records each grid's totals.
    #[allow(clippy::too_many_arguments)]
    pub fn balance(
        &mut self,
        gens: &mut [Generator],
        miners: &[Miner],
        processors: &mut [Processor],
        kinds: &Kinds,
        labs: &[Lab],
        pipework: &[Pipework],
        quarries: &[Quarry],
        research: &Research,
        unlocked: &[bool],
        manual_off: &[IVec3],
        tick: u64,
    ) {
        self.supply.iter_mut().for_each(|s| *s = 0);
        self.demand.iter_mut().for_each(|d| *d = 0);
        self.capacity.iter_mut().for_each(|c| *c = 0);
        self.side_demand.iter_mut().for_each(|d| *d = 0);
        self.clear_mix();
        let mut side_demand = std::mem::take(&mut self.side_demand);
        let users = Users { miners, processors, labs, pipework, quarries, research, unlocked, manual_off };
        self.each_demand(&users, |p, _, kw| side_demand[self.pole_side[p as usize] as usize] += kw);
        self.side_demand = side_demand;
        // Each side's demand joins its grid; a beam also costs its emitter's grid a tenth of what arrives.
        for (s, &d) in self.side_demand.iter().enumerate() {
            self.demand[self.side_grid[s] as usize] += d;
        }
        for &(from, to) in &self.beam_poles {
            let received = self.side_demand[self.pole_side[to as usize] as usize];
            self.demand[self.pole_grid[from as usize] as usize] += received / LOSS_DIVISOR;
        }
        // The sun and the accumulators come before any fuel is burned.
        run_renewables(self, processors, kinds, tick);
        run_hydro(self, processors, &kinds.hydro);
        run_rectenna(self, processors, &kinds.rectenna);
        run_reactor(self, processors, &kinds.reactor, manual_off);
        for (i, g) in gens.iter_mut().enumerate() {
            g.output = 0;
            let Some(p) = self.gen_pole[i].filter(|_| !super::switch::is_listed(manual_off, g.pos)) else { continue };
            let grid = self.pole_grid[p as usize] as usize;
            let tier = g.stats();
            let want = (self.demand[grid] - self.supply[grid].min(self.demand[grid])).min(tier.power);
            if want > g.energy {
                let s = g.fuel.slots[0];
                if let Some(kj) = fuel_energy(s.item).filter(|_| !s.is_empty()) {
                    g.fuel.take(0, 1);
                    g.used.push(Stack { item: s.item, count: 1 });
                    g.energy += kj * tier.yield_percent / 100 * TICK_RATE;
                }
            }
            let could = if g.energy > 0 || g.fuel.total() > 0 { tier.power } else { 0 };
            g.output = want.min(g.energy);
            g.energy -= g.output;
            self.give(Source::Generator, grid, g.output, could);
        }
        // Steam turbines fill what the generators left.
        for &t in &kinds.turbine {
            let t = t as usize;
            let Some(p) = self.process_pole[t] else { continue };
            let grid = self.pole_grid[p as usize] as usize;
            let want = self.demand[grid] - self.supply[grid].min(self.demand[grid]);
            let (given, could) = run_turbine(processors, t, want);
            self.give(Source::Turbine, grid, given, could);
        }
        run_gas(self, processors, &kinds.gas, manual_off);
        run_diesel(self, processors, &kinds.diesel, manual_off);
    }

    /// Calls `f` with the pole, block and kW of every wired machine that asks for power now: the one list of
    /// consumers, so the tick's balance and the analytics' per-grid view (`power_mix.rs`) cannot disagree.
    pub(super) fn each_demand(&self, u: &Users, mut f: impl FnMut(u32, BlockId, u32)) {
        let mut each = |pole: &Option<u32>, pos: IVec3, wants: bool, block: BlockId, kw: u32| {
            if let Some(&p) = pole.as_ref().filter(|_| wants && !super::switch::is_listed(u.manual_off, pos)) {
                f(p, block, kw);
            }
        };
        for (m, p) in u.miners.iter().zip(&self.miner_pole) {
            each(p, m.pos, m.wants_power(), MINER, m.stats().power);
        }
        for (m, p) in u.processors.iter().zip(&self.process_pole) {
            each(p, m.pos, m.wants_power(u.unlocked, u.research), m.spec.block, m.power());
        }
        for (l, p) in u.labs.iter().zip(&self.lab_pole) {
            each(p, l.pos, l.wants_power(u.research), LAB, l.stats().power);
        }
        for (m, p) in u.pipework.iter().zip(&self.pipe_pole) {
            each(p, m.pos, m.wants_power(), PUMP, m.power_kw());
        }
        for (q, p) in u.quarries.iter().zip(&self.quarry_pole) {
            each(p, q.pos, q.wants_power(), QUARRY, q.stats().power);
        }
    }

    /// Speed in thousandths for a machine hanging on `pole` (0 with no pole or no power).
    pub fn speed(&self, pole: Option<u32>) -> u32 {
        let Some(grid) = pole.map(|p| self.pole_grid[p as usize] as usize) else { return 0 };
        match (self.supply[grid], self.demand[grid]) {
            (_, 0) => FULL_SPEED,
            (s, d) => (s * FULL_SPEED / d).min(FULL_SPEED),
        }
    }

    /// One line about the grid `pole` is on, for readouts.
    pub fn grid_line(&self, pole: Option<u32>) -> String {
        let Some(grid) = pole.map(|p| self.pole_grid[p as usize] as usize) else {
            return NOT_WIRED.to_string();
        };
        let (s, d, c) = (self.supply[grid], self.demand[grid], self.capacity[grid]);
        if s < d {
            format!("Grid short: {s} of {d} kW needed · machines at {}%", self.speed(pole) / 10)
        } else {
            format!("Grid: {d} kW used of {c} kW")
        }
    }

    /// Visual power meter bar (`@bar|Power|...`) for the grid `pole` is on.
    pub fn grid_bar(&self, pole: Option<u32>) -> String {
        use super::describe::{fmt_int, hud_bar, hud_status};
        let Some(grid) = pole.map(|p| self.pole_grid[p as usize] as usize) else {
            return hud_status("err", "No power");
        };
        let (s, d, c) = (self.supply[grid], self.demand[grid], self.capacity[grid]);
        if s < d {
            let pct = self.speed(pole) / 10;
            let right = format!("{} / {} kW · {pct}%", fmt_int(u64::from(s)), fmt_int(u64::from(d)));
            hud_bar("Power", u64::from(s), u64::from(d.max(1)), &right, "err")
        } else {
            let tone = if c == 0 || d * 100 >= c * 90 { "warn" } else { "ok" };
            let right = format!("{} / {} kW", fmt_int(u64::from(d)), fmt_int(u64::from(c)));
            hud_bar("Power", u64::from(d), u64::from(c.max(1)), &right, tone)
        }
    }
}

impl Factory {
    /// Every wire whose middle is within `range` of `eye`: between linked poles and from each powered machine to its
    /// pole, as its two ends in the world, the texture layer of its grid's colour and whether it runs between two
    /// real poles (not cables), the only spans that may stand on props (`wire_props.rs` draws them all).
    pub fn for_each_wire(&self, eye: Vec3, range: f64, mut each: impl FnMut(Vec3, Vec3, u16, bool)) {
        let top = |pos: IVec3, h: f64| pos.as_vec3() + Vec3::new(0.5, h, 0.5);
        // A pole's middle (a wire's end is the insulator it hangs from: `pole_hang.rs`, a cable's its centre).
        let pole = |i: u32| self.poles[i as usize].wire_point();
        // Wires counted on each side of each pole, every one in the list's order, shown or not.
        let mut used = vec![[0u8; 2]; self.poles.len()];
        // A wire wears the colour of the grid it hangs from.
        let mut span = |a: Vec3, b: Vec3, from: u32, poles: bool| {
            let mid = (a + b) * 0.5 - eye;
            if mid.x * mid.x + mid.y * mid.y + mid.z * mid.z <= range * range {
                each(a, b, self.power.pole_layer(from), poles);
            }
        };
        // Cables touching each other need no wire: their models meet.
        let bare = |i: u32| self.poles[i as usize].is_cable();
        for &(i, j) in self.power.wires.iter().filter(|&&(i, j)| !(bare(i) && bare(j))) {
            let (a, b) = (self.hang_end(i, pole(j), &mut used), self.hang_end(j, pole(i), &mut used));
            span(a, b, i, !bare(i) && !bare(j));
        }
        // A multi-block processor's wire goes to its cell nearest the pole.
        let hook = |(p, pole): (&Processor, &Option<u32>)| {
            let d = |c: &IVec3| pole.map_or(0, |i| dist2(self.poles[i as usize].pos, *c));
            p.cells().into_iter().min_by_key(d).unwrap_or(p.pos)
        };
        let hookups = [
            (&self.power.gen_pole, self.generators.iter().map(|g| g.pos).collect::<Vec<_>>()),
            (&self.power.miner_pole, self.miners.iter().map(|m| m.pos).collect()),
            (&self.power.process_pole, self.processors.iter().zip(&self.power.process_pole).map(hook).collect()),
            (&self.power.lab_pole, self.labs.iter().map(|l| l.pos).collect()),
            (&self.power.pipe_pole, self.pipework.iter().map(|p| p.pos).collect()),
            (&self.power.quarry_pole, self.quarries.iter().map(|q| q.pos).collect()),
        ];
        for (poles, positions) in hookups {
            for (p, pos) in poles.iter().zip(positions) {
                if let Some(p) = *p {
                    let lead = top(pos, 0.7);
                    span(self.hang_end(p, lead, &mut used), lead, p, false);
                }
            }
        }
        for (p, b) in self.power.belt_pole.iter().zip(&self.belts) {
            if let Some(p) = *p {
                let lead = tap_point(b);
                span(self.hang_end(p, lead, &mut used), lead, p, false);
            }
        }
    }
}

/// Merges the groups of `i` and `j`.
fn join(parent: &mut [u32], i: u32, j: u32) {
    let (a, b) = (root(parent, i), root(parent, j));
    if a != b {
        parent[a as usize] = b;
    }
}

/// Numbers the groups 0, 1, ... in order of their first pole: each pole's group and the group count.
fn number(parent: &mut [u32]) -> (Vec<u32>, u32) {
    let mut ids = vec![u32::MAX; parent.len()];
    let mut count = 0;
    let mut out = Vec::with_capacity(parent.len());
    for i in 0..parent.len() as u32 {
        let r = root(parent, i) as usize;
        if ids[r] == u32::MAX {
            ids[r] = count;
            count += 1;
        }
        out.push(ids[r]);
    }
    (out, count)
}

/// Union-find root with path halving.
fn root(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        parent[i as usize] = parent[parent[i as usize] as usize];
        i = parent[i as usize];
    }
    i
}

/// The point a share `t` (0..1) of the way along the wire from `a` to `b`: the straight line dropped by a parabola
/// whose depth is a twenty-fifth of the span. Drawing (`wire`) and the props under wires (`wire_props.rs`) share it.
pub fn sag_point(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    let d = b - a;
    let sag = 0.04 * (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
    a + d * t - Vec3::new(0.0, sag * 4.0 * t * (1.0 - t), 0.0)
}

/// A wire from `a` to `b` (camera-relative) as one sagging string, drawn with texture `layer`: straight
/// pieces, each turned (yaw and pitch) to run from one point of the curve to the next, so the joints meet
/// however steep the span.
pub fn wire(out: &mut Vec<f32>, a: Vec3, b: Vec3, layer: u16) {
    let d = b - a;
    let len = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
    let n = ((len * 0.5).ceil() as usize).max(2);
    let point = |i: usize| sag_point(a, b, i as f64 / n as f64);
    let mut from = point(0);
    for i in 1..=n {
        let to = point(i);
        let s = to - from;
        let run = (s.x * s.x + s.z * s.z).sqrt();
        let piece = (run * run + s.y * s.y).sqrt();
        push_box(
            out,
            (from + to) * 0.5,
            s.x.atan2(-s.z) as f32,
            [0.035, 0.035, piece as f32 + 0.03],
            0.0,
            [layer; 3],
            false,
        );
        // A local -Z face rotates upward about +X: pitch is positive where the string climbs.
        let at = out.len() - 4;
        out[at] = s.y.atan2(run) as f32;
        from = to;
    }
}
