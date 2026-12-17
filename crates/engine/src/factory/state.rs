//! The factory's core state bytes: every machine list in `Vec` order, kind by kind, the terraforming
//! sites, then the deposits, the research, the satellites in orbit (save 45) and the drop pods in flight (save 46).
//! Derived data (`at` is rebuilt while reading; links, order and power at the first `update`) is not
//! saved. To add a kind: append its list to both functions, read behind a `r.version` check.

use rustc_hash::FxHashMap;

use super::process::{read_constructor, read_smelter};
use super::rail::Track;
use super::wiring::Hook;
use super::{add_to, Factory, Machine, Sites, Slot};
use crate::bytes::{ByteReader, ByteWriter};
use crate::math::IVec3;
use crate::pods::Pods;
use crate::research::Research;
use crate::satellites::Satellites;
use crate::world::World;

impl Factory {
    /// Core state: every machine in `Vec` order, kind by kind, then the deposits. `at`, `order` and
    /// the links are derived from these.
    pub fn write_state(&self, w: &mut ByteWriter) {
        write_list(w, &self.belts);
        write_list(w, &self.miners);
        write_list(w, &self.storages);
        write_list(w, &self.processors);
        write_list(w, &self.routers);
        write_list(w, &self.generators);
        write_list(w, &self.poles);
        write_list(w, &self.labs);
        write_list(w, &self.pipework);
        write_list(w, &self.quarries);
        write_list(w, &self.sensors);
        write_list(w, &self.rails);
        write_list(w, &self.nodes);
        w.count(self.tracks.len());
        for t in &self.tracks {
            w.ivec3(t.a);
            w.ivec3(t.b);
        }
        self.write_trains(w);
        w.count(self.hooks.len());
        for h in &self.hooks {
            w.ivec3(h.pole);
            w.ivec3(h.to);
        }
        self.sites.write_state(w);
        self.deposits.write_state(w);
        self.research.write_state(w);
        self.orbit.write_state(w);
        self.pods.write_state(w);
    }

    /// Reads what `write_state` wrote; `world` must already hold the saved edits (deposits survey it).
    /// Links are rebuilt at the first `update`. Two machines in one place is damage. Saves before
    /// version 3 have no smelters, before 4 no constructors, before 5 no routers, before 7 no power,
    /// before 8 no labs or research, before 14 no pipework, before 15 no quarries, before 17 no sites, before 30 no rails, before 40 no fibre nodes (31: headings and tracks; 32: trains; 33: their wagons and cargo; 34: schedules; 35: signals);
    /// before 18 smelters and constructors had lists of their own (`process/legacy.rs`); before 24 poles
    /// linked and machines hung on poles by range, so those saves are wired that way once (`hook_by_reach`); before 61
    /// long-distance poles stood three high (`raise_old_towers`); before 64 docks stood 2×2 beside the track (`shrink_old_docks`);
    /// before 128 underpasses paired by position (`pair_old_passes`).
    pub fn read_state(world: &mut World, r: &mut ByteReader) -> Option<Factory> {
        let mut f = Factory { dirty: true, ..Factory::default() };
        read_list(r, &mut f.belts, &mut f.at, Slot::Belt)?;
        read_list(r, &mut f.miners, &mut f.at, Slot::Miner)?;
        read_list(r, &mut f.storages, &mut f.at, Slot::Storage)?;
        if r.version >= 18 {
            read_list(r, &mut f.processors, &mut f.at, Slot::Process)?;
        } else {
            if r.version >= 3 {
                read_with(r, &mut f.processors, &mut f.at, Slot::Process, read_smelter)?;
            }
            if r.version >= 4 {
                read_with(r, &mut f.processors, &mut f.at, Slot::Process, read_constructor)?;
            }
        }
        if r.version >= 5 {
            read_list(r, &mut f.routers, &mut f.at, Slot::Router)?;
        }
        if r.version >= 7 {
            read_list(r, &mut f.generators, &mut f.at, Slot::Generator)?;
            read_list(r, &mut f.poles, &mut f.at, Slot::Pole)?;
        }
        if r.version >= 8 {
            read_list(r, &mut f.labs, &mut f.at, Slot::Lab)?;
        }
        if r.version >= 14 {
            read_list(r, &mut f.pipework, &mut f.at, Slot::Pipe)?;
        }
        if r.version >= 15 {
            read_list(r, &mut f.quarries, &mut f.at, Slot::Quarry)?;
        }
        if r.version >= 25 {
            read_list(r, &mut f.sensors, &mut f.at, Slot::Sensor)?;
        }
        if r.version >= 30 {
            read_list(r, &mut f.rails, &mut f.at, Slot::Rail)?;
        }
        if r.version >= 40 {
            read_list(r, &mut f.nodes, &mut f.at, Slot::Node)?;
        }
        if r.version >= 31 {
            for _ in 0..r.count()? {
                f.tracks.push(Track { a: r.ivec3()?, b: r.ivec3()? });
            }
            f.prune_tracks();
        }
        if r.version >= 32 {
            f.read_trains(r)?;
        }
        if r.version >= 24 {
            for _ in 0..r.count()? {
                f.hooks.push(Hook { pole: r.ivec3()?, to: r.ivec3()? });
            }
            f.prune_hooks();
        } else {
            f.hook_by_reach();
        }
        if r.version >= 17 {
            f.sites = Sites::read_state(r)?;
        }
        f.deposits.read_state(world, r)?;
        if r.version >= 8 {
            f.research = Research::read_state(r)?;
        }
        if r.version >= 45 {
            f.orbit = Satellites::read_state(r)?;
        }
        if r.version >= 46 {
            f.pods = Pods::read_state(r)?;
        }
        if r.version < 86 {
            use crate::research::{ids::BELT_ROUTING, Ring, BELT_DEED_TARGET};
            if f.orbit.launched() > 0 {
                f.research.open_ring(Ring::Sky);
            }
            let laid = (f.belts.len() as u32).min(BELT_DEED_TARGET);
            f.research.belts_laid = laid;
            if laid >= BELT_DEED_TARGET {
                f.research.complete_deed(BELT_ROUTING);
            }
        }
        if r.version < 61 {
            f.raise_old_towers(world);
        }
        if r.version < 64 {
            f.shrink_old_docks(world);
        }
        if r.version < 99 {
            f.shrink_old_washers(world);
        }
        Some(f)
    }
}

fn write_list<T: Machine>(w: &mut ByteWriter, list: &[T]) {
    w.count(list.len());
    list.iter().for_each(|m| m.write_state(w));
}

/// Reads one kind's list; a cell already taken is damage.
fn read_list<T: Machine>(
    r: &mut ByteReader,
    list: &mut Vec<T>,
    at: &mut FxHashMap<IVec3, Slot>,
    slot: fn(u32) -> Slot,
) -> Option<()> {
    read_with(r, list, at, slot, T::read_state)
}

/// Reads a list written in an older layout with `read`.
fn read_with<T: Machine>(
    r: &mut ByteReader,
    list: &mut Vec<T>,
    at: &mut FxHashMap<IVec3, Slot>,
    slot: fn(u32) -> Slot,
    read: fn(&mut ByteReader) -> Option<T>,
) -> Option<()> {
    for _ in 0..r.count()? {
        let m = read(r)?;
        if m.cells().iter().any(|c| at.contains_key(c)) {
            return None;
        }
        add_to(list, m, at, slot);
    }
    Some(())
}
