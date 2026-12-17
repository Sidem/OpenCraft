//! One factory tick (`Factory::update`), in a fixed order: sensors and trains, beams and links when stale, then power
//! (`power.rs`: supply and demand) and data, miners, quarries, boxes, processing machines, pods, routers, labs, pipework,
//! and last the belts (downstream first, see `links.rs`). Core state (DEV_PLAN section 3.4): it reports to the view only
//! through `SimEvent`s. To run a new kind each tick: its step goes here, in the place its inputs and outputs need.

use super::*;
use crate::research::Bonus;
use crate::satellites::COMMS;
use crate::TICK;
use belt::belt_step;
use lab::step_labs;
use links::Sinks;

impl Factory {
    /// Runs every machine for one tick (`TICK` seconds). `tick` must differ between calls: the
    /// deposits' shared draw budgets refill once per tick.
    pub fn update(&mut self, world: &mut World, tick: u64, events: &mut Vec<SimEvent>) {
        if self.logic_tick != Some(tick) {
            self.step_sensors();
        }
        self.step_trains();
        if self.dirty || self.beams.stale {
            self.aim_beams(world);
        }
        if self.dirty {
            self.relink();
        }
        let Factory {
            belts,
            miners,
            storages,
            processors,
            routers,
            generators,
            labs,
            pipework,
            quarries,
            poles,
            nodes,
            at,
            power,
            data,
            kinds,
            deposits,
            research,
            orbit,
            pods,
            order,
            changed,
            manual_off,
            dispatch,
            sun,
            ..
        } = self;
        orbit.now = tick;
        let kinds: &process::Kinds = kinds;
        let unlocked = research.machine_recipes_unlocked();
        process::sense_sources(processors, kinds, world, (orbit, sun), tick);
        power.balance(
            generators,
            miners,
            processors,
            kinds,
            labs,
            pipework,
            quarries,
            research,
            &unlocked,
            manual_off,
            (dispatch, tick),
        );
        data.balance((nodes, processors), power, &unlocked, research, (orbit, tick), manual_off);
        let mut sinks = Sinks { storages, processors, routers, generators, labs, miners: &mut [], unlocked: &unlocked };
        let (mining, machines) = (research.rate_permille(Bonus::Mining), research.rate_permille(Bonus::Machines));
        let tuned = process::optimizer_bonuses(sinks.processors, &kinds.optimizer, power, data, manual_off);
        let swarms = process::hub_bonuses(sinks.processors, &kinds.hub, power, data, manual_off);
        for (m, &p) in miners.iter_mut().zip(&power.miner_pole) {
            if switch::is_listed(manual_off, m.pos) {
                (m.speed, m.draw_rate, m.status) = (0, 0.0, miner::MinerStatus::Off);
                continue;
            }
            (m.speed, m.boost) =
                (power.speed(p), mining * process::optimizer_bonus_at(&tuned, m.pos) / power::FULL_SPEED);
            m.step(deposits, world, tick, belts, &mut sinks, events);
        }
        sinks.miners = miners;
        for (q, &p) in quarries.iter_mut().zip(&power.quarry_pole) {
            q.speed = power.speed(p);
            q.step(world, belts, &mut sinks, changed, events);
        }
        for s in sinks.storages.iter_mut() {
            s.step(belts);
        }
        for (i, (m, &p)) in sinks.processors.iter_mut().zip(&power.process_pole).enumerate() {
            if switch::is_listed(manual_off, m.pos) || (!m.draws_power() && power.off.contains(&m.pos)) {
                (m.speed, m.status) = (0, process::Status::Off);
                continue;
            }
            let mut share = if m.draws_power() { power.speed(p) } else { power::FULL_SPEED };
            if m.spec.compute < 0 {
                share = share * data.satisfaction(data.process_node[i]) / power::FULL_SPEED;
                // a data consumer
            }
            m.boost = machines * process::optimizer_bonus_at(&tuned, m.pos) / power::FULL_SPEED;
            let pos = m.pos;
            if let Some(port) = m.port_mut() {
                port.bonus = process::hub_bonus_at(&swarms, pos);
                port.linked = orbit.covering(COMMS, pos.x, pos.z, tick) > 0;
            }
            m.pump(deposits, world, tick, share);
            m.forest(world, share, changed, events);
            m.grade(world, share, changed, events);
            m.step(belts, share, &unlocked);
            m.report_made(events);
            if let Some(item) = m.take_lifted() {
                orbit.launch(item, m.pos, tick);
                events.push(SimEvent::Launched { pos: m.pos, item });
            }
        }
        process::run_pods(sinks.processors, kinds, pods, orbit, tick, events);
        // Logic has sampled the previous tick. Mergers can withdraw before the belts advance.
        for belt in belts.iter_mut() {
            belt.pulse = false;
        }
        for r in sinks.routers.iter_mut() {
            if !power.off.contains(&r.pos) {
                r.step(belts);
            }
        }
        step_labs(
            sinks.labs,
            sinks.processors,
            &kinds.center,
            (&power.lab_pole, &power.process_pole),
            power,
            data,
            research,
            manual_off,
        );
        let used = sinks.labs.iter_mut().flat_map(|l| l.used.drain(..));
        let burned = sinks.generators.iter_mut().flat_map(|g| g.used.drain(..));
        events.extend(used.chain(burned).map(|s| SimEvent::Consumed { item: s.item, count: s.count }));
        let part_wettable = |p: IVec3| match at.get(&p) {
            Some(&links::Slot::Process(i)) => crate::block::waterloggable(sinks.processors[i as usize].spec.block),
            Some(&links::Slot::Pole(i)) => poles[i as usize].is_long() && crate::block::waterloggable(LONG_POLE),
            _ => false,
        };
        pumping::step_pipework(pipework, &power.pipe_pole, power, world, &part_wettable, changed);
        process::draw_water(sinks.processors, &kinds.water, pipework);
        belt_step(belts, &mut sinks, order, TICK, tick);
    }

    /// Runs the machines that work on state outside the factory, right after `update`: Farm Depots, Sprinklers, Grow
    /// Lights and Heaters (`farms`), Pasture Gates (`stock`) and Fishing Platforms (`fish`).
    #[allow(clippy::too_many_arguments)]
    pub fn step_farm_machines(
        &mut self,
        world: &mut World,
        farms: &mut crate::farm::Farms,
        stock: &mut crate::stock::Stock,
        fish: &mut crate::fish::Fisheries,
        atmosphere: &crate::weather::Atmosphere,
        tick: u64,
        events: &mut Vec<SimEvent>,
    ) {
        let Factory { processors, changed, power, .. } = self;
        for m in processors.iter_mut() {
            m.step_farm_depot(world, farms, tick, changed, events);
            if !power.off.contains(&m.pos) {
                m.step_sprinkler(farms);
            }
            m.step_grow_light(world, farms, tick);
            m.step_heater(world, farms, tick);
            m.step_pasture_gate(world, stock, atmosphere, tick, events);
            m.step_net(world, fish, tick, events);
        }
    }

    /// World minimum corner of the 16×16 field owned by a Farm Depot at `pos`, if any.
    pub fn farm_patch_min_at(&self, pos: IVec3) -> Option<IVec3> {
        let &links::Slot::Process(i) = self.at.get(&pos)? else { return None };
        self.processors[i as usize].farm_patch_min()
    }
}
