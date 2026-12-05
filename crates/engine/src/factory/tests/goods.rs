//! What machines hold and have under way, swapped between the same machines of two worlds: how they are set up stays.
//! For tests that rebuild a running factory and compare (`src/tests/copy_proof.rs`).

use std::mem::swap;

use super::super::*;

impl Factory {
    /// The anchor of every machine, belts and poles too.
    pub(crate) fn anchors(&self) -> Vec<IVec3> {
        let mut all: Vec<IVec3> = self.at.keys().copied().filter(|&p| self.placed_as(p).is_some()).collect();
        all.sort_by_key(|p| (p.y, p.x, p.z));
        all
    }

    /// Swaps what the machines at `anchors` hold with what they hold in `other`.
    pub(crate) fn swap_goods(&mut self, other: &mut Factory, anchors: &[IVec3]) {
        for pos in anchors {
            let (Some(&a), Some(&b)) = (self.at.get(pos), other.at.get(pos)) else { continue };
            match (a, b) {
                (Slot::Belt(a), Slot::Belt(b)) => {
                    swap(&mut self.belts[a as usize].items, &mut other.belts[b as usize].items)
                }
                (Slot::Storage(a), Slot::Storage(b)) => {
                    let (a, b) = (&mut self.storages[a as usize], &mut other.storages[b as usize]);
                    swap(&mut a.buf, &mut b.buf);
                    swap(&mut a.next_out, &mut b.next_out);
                }
                (Slot::Process(a), Slot::Process(b)) => {
                    let (a, b) = (&mut self.processors[a as usize], &mut other.processors[b as usize]);
                    swap(&mut a.input, &mut b.input);
                    swap(&mut a.fuel, &mut b.fuel);
                    swap(&mut a.out, &mut b.out);
                    swap(&mut a.side, &mut b.side);
                    swap(&mut a.steam, &mut b.steam);
                    swap(&mut a.store, &mut b.store);
                    (a.batch, a.progress, a.burn) = (b.batch, b.progress, b.burn);
                    (a.next_out, a.next_side) = (b.next_out, b.next_side);
                    if !matches!(a.spec.block, crate::block::SITE_GRADER) && a.spec.pick != process::Pick::Pods {
                        swap(&mut a.extra, &mut b.extra);
                    }
                }
                (Slot::Router(a), Slot::Router(b)) => {
                    let (a, b) = (&mut self.routers[a as usize], &other.routers[b as usize]);
                    (a.held, a.held_n, a.held_tag, a.turn) = (b.held, b.held_n, b.held_tag, b.turn);
                }
                (Slot::Generator(a), Slot::Generator(b)) => {
                    let (a, b) = (&mut self.generators[a as usize], &mut other.generators[b as usize]);
                    swap(&mut a.fuel, &mut b.fuel);
                    swap(&mut a.energy, &mut b.energy);
                }
                (Slot::Miner(a), Slot::Miner(b)) => {
                    let (a, b) = (&mut self.miners[a as usize], &mut other.miners[b as usize]);
                    swap(&mut a.out, &mut b.out);
                    swap(&mut a.burner, &mut b.burner);
                    (a.carry, a.pulse) = (b.carry, b.pulse);
                }
                (Slot::Lab(a), Slot::Lab(b)) => {
                    let (a, b) = (&mut self.labs[a as usize], &mut other.labs[b as usize]);
                    swap(&mut a.packs, &mut b.packs);
                    (a.unit, a.progress) = (b.unit, b.progress);
                }
                _ => {}
            }
        }
    }

    /// Where the machine at `pos` hands its goods, and what stands round it.
    pub(crate) fn links_at(&self, pos: IVec3) -> String {
        let Some(&Slot::Process(i)) = self.at.get(&pos) else { return String::new() };
        let p = &self.processors[i as usize];
        let to = |o: &Vec<u32>| o.iter().map(|&b| self.belts[b as usize].pos).collect::<Vec<_>>();
        format!("out {:?} side {:?} linked {:b}", to(&p.outs), to(&p.side_outs), p.linked)
    }

    /// Gives every machine the place in its list it has in `other`: what is built first is served first when water,
    /// power or room on a belt is short, and a machine built again is the last.
    pub(crate) fn order_like(&mut self, other: &Factory) {
        macro_rules! order {
            ($($list:ident $slot:ident),*) => {$(
                let place: FxHashMap<IVec3, usize> = other.$list.iter().enumerate().map(|(i, m)| (m.pos, i)).collect();
                let mut order: Vec<u32> = (0..self.$list.len() as u32).collect();
                order.sort_by_key(|&i| place.get(&self.$list[i as usize].pos).copied().unwrap_or(usize::MAX));
                let mut new = vec![0; order.len()];
                order.iter().enumerate().for_each(|(n, &old)| new[old as usize] = n as u32);
                let mut old: Vec<Option<_>> = self.$list.drain(..).map(Some).collect();
                self.$list = order.iter().map(|&i| old[i as usize].take().unwrap()).collect();
                for slot in self.at.values_mut() {
                    if let Slot::$slot(i) = slot {
                        *i = new[*i as usize];
                    }
                }
            )*};
        }
        order!(belts Belt, miners Miner, processors Process, routers Router, generators Generator, pipework Pipe, poles Pole);
        self.dirty = true;
    }

    /// The work each machine at `anchors` did this tick: its speed, or 0 while it waits for anything.
    pub(crate) fn work_now(&self, anchors: &[IVec3]) -> Vec<u32> {
        let work = |pos: &IVec3| match self.at.get(pos) {
            Some(&Slot::Process(i)) => {
                let p = &self.processors[i as usize];
                // A turbine with no steam can still say it is working (its power shows in what the rest makes).
                if p.status == process::Status::Working && p.energy() != process::Energy::Turbine {
                    p.speed.max(1)
                } else {
                    0
                }
            }
            Some(&Slot::Miner(i)) => (self.miners[i as usize].draw_rate * 1e4) as u32,
            _ => 0,
        };
        anchors.iter().map(work).collect()
    }
}
