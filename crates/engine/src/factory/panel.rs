//! What a player does to a machine by hand, and what its panel shows: `panel` (a read-only view of
//! a processor, filter, generator, lab, quarry or coal miner), `box_slots` (a box's screen), `set_recipe`, `filter_pick` and `filter_rest`,
//! `rotate` (belts and routers, the R key), `set_bend` (belts, Shift+R), `set_quarry`, `insert` (put items in from the inventory) and `take_contents` (right-click on a miner, the take
//! buttons). The actions that call these live in `action.rs`; the host draws the panels
//! (`web/src/ui/machine.ts`, and `ui/inventory.ts` for a box).
//!
//! To give a machine a panel: `panel: true` in its `MACHINES` row, a `panel()` method on it, and its
//! arms here.

use crate::block::{BlockId, LASER_EMITTER, LASER_MIRROR, OUTLET};
use crate::inventory::Stack;
use crate::item::ItemId;
use crate::math::IVec3;

use super::belt_shape::Shape;
use super::filter_rules::FilterRules;
use super::links::Slot;
use super::process::Pick;
use super::quarry::{valid_width, Quarry};
use super::{Factory, BENDS, BEND_STRAIGHT};

/// Buffer roles in `Panel::slots`.
pub const ROLE_INPUT: u8 = 0;
pub const ROLE_FUEL: u8 = 1;
pub const ROLE_OUTPUT: u8 = 2;
/// A town depot's store: its town's goods, which "take output" leaves alone.
pub const ROLE_STORE: u8 = 3;

/// Whether R turns a placed `block` (belts, routers and sensors do too; so does a laser emitter, mirror or outlet).
pub fn turns(block: BlockId) -> bool {
    matches!(block, LASER_EMITTER | LASER_MIRROR | OUTLET)
}

/// A machine's panel, as the host shows it.
pub struct Panel {
    pub block: BlockId,
    /// The chosen recipe (a constructor) or the batch in progress (a smelter), as a `MACHINE_RECIPES` index.
    pub recipe: Option<u16>,
    /// Whether the player chooses the recipe (constructor) or what it's given does (smelter).
    pub choosable: bool,
    /// Progress of the current batch, in thousandths.
    pub progress: u32,
    /// Seconds of fire left (0 for machines without fuel).
    pub fire: u32,
    /// Each buffer slot with its role (`ROLE_*`).
    pub slots: Vec<(u8, Stack)>,
    /// One line: what it's doing or what it needs.
    pub status: String,
    /// What a filter sends where (`filter_rules.rs`); `None` for machines that don't filter.
    pub filter: Option<FilterRules>,
}

impl Factory {
    /// The panel of the machine at `pos`, if it has one.
    pub fn panel(&self, pos: IVec3) -> Option<Panel> {
        match *self.at.get(&pos)? {
            Slot::Process(i) => Some(self.processors[i as usize].panel()),
            Slot::Router(i) => Some(&self.routers[i as usize]).filter(|r| r.is_filter()).map(|r| r.panel()),
            Slot::Generator(i) => {
                let g = &self.generators[i as usize];
                Some(g.panel(g.status_text(self)))
            }
            Slot::Lab(i) => Some(self.labs[i as usize].panel(&self.research)),
            Slot::Quarry(i) => Some(self.quarries[i as usize].panel(self)),
            Slot::Miner(i) => {
                let m = &self.miners[i as usize];
                Some(m.panel(m.status_line()))
            }
            Slot::Belt(_)
            | Slot::Storage(_)
            | Slot::Pole(_)
            | Slot::Pipe(_)
            | Slot::Sensor(_)
            | Slot::Rail(_)
            | Slot::Node(_) => None,
        }
    }

    /// The rows of the panel's rate table at full speed: `(is an output, item, tenths of an item a minute)`, inputs
    /// first. A processor's are its recipe's; a miner's is its one ore. Empty for anything else.
    pub fn rate_rows(&self, pos: IVec3) -> Vec<(bool, ItemId, u32)> {
        match self.at.get(&pos) {
            Some(&Slot::Process(i)) => {
                let (ins, outs) = self.processors[i as usize].rates().unwrap_or_default();
                let mut rows: Vec<_> = ins.into_iter().map(|(item, t)| (false, item, t)).collect();
                rows.extend(outs.into_iter().map(|(item, t)| (true, item, t)));
                rows
            }
            Some(&Slot::Miner(i)) => {
                let m = &self.miners[i as usize];
                vec![(true, m.ore, m.tenths_a_minute())]
            }
            _ => Vec::new(),
        }
    }

    /// A line or three of context under the rate table (a miner's recovery and deposit), if the machine has any.
    pub fn rate_notes(&self, pos: IVec3) -> Option<String> {
        match self.at.get(&pos)? {
            Slot::Miner(i) => Some(self.miners[*i as usize].notes(self)),
            _ => None,
        }
    }

    /// Seconds one batch of machine recipe `recipe` takes in the machine at `pos` at full power (its Mk and research's
    /// bonus counted), or `None` when it is not a recipe machine.
    pub fn recipe_seconds(&self, pos: IVec3, recipe: u16) -> Option<f64> {
        let Some(&Slot::Process(i)) = self.at.get(&pos) else { return None };
        Some(self.processors[i as usize].batch_seconds(crate::recipes::MACHINE_RECIPES.get(usize::from(recipe))?))
    }

    /// The slots of the box at `pos`, if there is one (its screen shows them, `ClickBox` edits them).
    pub fn box_slots(&self, pos: IVec3) -> Option<&[Stack]> {
        match self.at.get(&pos) {
            Some(Slot::Storage(i)) => Some(&self.storages[*i as usize].buf.slots),
            _ => self.car_slots(pos),
        }
    }

    pub(crate) fn box_slots_mut(&mut self, pos: IVec3) -> Option<&mut [Stack]> {
        match self.at.get(&pos) {
            Some(Slot::Storage(i)) => Some(&mut self.storages[*i as usize].buf.slots),
            _ => self.car_slots_mut(pos),
        }
    }

    /// Turns the belt, router, sensor, outlet, laser emitter or mirror at `pos` a quarter turn clockwise, carrying its
    /// items along. False when nothing there turns (an underpass end turns with Shift+R, keeping its pair's line).
    pub fn rotate(&mut self, pos: IVec3) -> bool {
        let dir = match self.at.get(&pos) {
            Some(&Slot::Belt(i)) if !self.belts[i as usize].shape.is_pass() => &mut self.belts[i as usize].dir,
            Some(&Slot::Router(i)) => &mut self.routers[i as usize].dir,
            Some(&Slot::Sensor(i)) => &mut self.sensors[i as usize].dir,
            Some(&Slot::Pipe(i)) if self.pipework[i as usize].part == super::pipes::Part::Outlet => {
                let p = &mut self.pipework[i as usize];
                p.pouring = 0;
                &mut p.facing
            }
            Some(&Slot::Process(i)) if turns(self.processors[i as usize].spec.block) => {
                &mut self.processors[i as usize].dir
            }
            _ => return false,
        };
        *dir = (*dir + 1) % 4;
        self.dirty = true;
        self.layout_gen = self.layout_gen.wrapping_add(1);
        true
    }

    /// The bend of the belt at `pos` if it can bend (a flat belt, a ramp that a bend would lay flat, or an underpass
    /// piece, which turns).
    pub fn bend_at(&self, pos: IVec3) -> Option<u8> {
        let Some(&Slot::Belt(i)) = self.at.get(&pos) else { return None };
        let b = &self.belts[i as usize];
        (b.shape.sloped_by_placement() || b.shape.is_pass()).then_some(b.bend)
    }

    /// Bends the flat belt (or ramp, which then lies flat) or underpass entry at `pos` to take items in from its back,
    /// left or right (`belt_curve.rs`); an underpass exit turns its heading instead and stays in its entry's line.
    /// False when no such belt is there or the bend does not exist.
    pub fn set_bend(&mut self, pos: IVec3, bend: u8) -> bool {
        let Some(&Slot::Belt(i)) = self.at.get(&pos) else { return false };
        let b = &mut self.belts[i as usize];
        if bend >= BENDS || !(b.shape.sloped_by_placement() || b.shape.is_pass()) {
            return false;
        }
        if b.shape == Shape::Exit {
            b.dir = super::belt_curve::turned_dir(b.line_dir(), bend);
        }
        b.bend = bend;
        if bend != BEND_STRAIGHT && b.shape.sloped_by_placement() {
            b.shape = Shape::Flat;
        }
        self.dirty = true;
        self.layout_gen = self.layout_gen.wrapping_add(1);
        true
    }

    /// Sends `item` out output `out` of the filter at `pos` too, or takes it off (`FilterRules::pick`).
    pub fn filter_pick(&mut self, pos: IVec3, item: ItemId, out: u8) {
        if let Some(rules) = self.filter_rules_mut(pos) {
            rules.pick(item, out);
        }
    }

    /// Makes output `out` of the filter at `pos` the one that takes everything else.
    pub fn filter_rest(&mut self, pos: IVec3, out: u8) {
        if let Some(rules) = self.filter_rules_mut(pos) {
            rules.set_rest(out);
        }
    }

    fn filter_rules_mut(&mut self, pos: IVec3) -> Option<&mut FilterRules> {
        match self.at.get(&pos) {
            Some(&Slot::Router(i)) if self.routers[i as usize].is_filter() => Some(&mut self.routers[i as usize].rules),
            _ => None,
        }
    }

    /// The quarry at `pos`, if there is one (its panel's box and choices).
    pub fn quarry(&self, pos: IVec3) -> Option<&Quarry> {
        match self.at.get(&pos) {
            Some(Slot::Quarry(i)) => Some(&self.quarries[*i as usize]),
            _ => None,
        }
    }

    /// Sets the quarry at `pos`'s box (`width`, `depth`, excavation `mode`) and pause; invalid widths/modes are ignored.
    pub fn set_quarry(&mut self, pos: IVec3, width: u8, depth: u8, paused: bool, mode: u8) {
        if let Some(&Slot::Quarry(i)) = self.at.get(&pos) {
            if let Some(m) = super::QuarryMode::from_u8(mode) {
                if valid_width(width) {
                    self.quarries[i as usize].set(width, depth, paused, m);
                }
            }
        }
    }

    /// Settings and live earthworks counts of the Site Grader at `pos`, if there is one.
    pub fn grader_info(&self, pos: IVec3) -> Option<super::GraderInfo> {
        let Some(&Slot::Process(i)) = self.at.get(&pos) else { return None };
        self.processors[i as usize].grader_info()
    }

    /// Configures the Site Grader at `pos` (ore sparing, layered floor profile, and customizable site width/depth/offset).
    pub fn set_grader(
        &mut self,
        pos: IVec3,
        spare_ores: bool,
        floors: super::FloorStack,
        width: u8,
        depth: u8,
        offset: i8,
    ) {
        if let Some(&Slot::Process(i)) = self.at.get(&pos) {
            self.processors[i as usize].set_grader(spare_ores, floors, width, depth, offset);
        }
    }

    /// Updates only the Site Grader's floor profile (used when applying a blueprint `Setup::GraderFloors`).
    pub fn set_grader_floors(&mut self, pos: IVec3, floors: super::FloorStack) {
        if let Some(&Slot::Process(i)) = self.at.get(&pos) {
            self.processors[i as usize].set_grader_floors(floors);
        }
    }

    /// Sets the recipe of the machine at `pos` if `recipe` is one it makes (or `None`), returning the
    /// inputs it held. `None` when nothing changed.
    pub fn set_recipe(&mut self, pos: IVec3, recipe: Option<u16>) -> Option<Vec<Stack>> {
        let Some(&Slot::Process(i)) = self.at.get(&pos) else { return None };
        let p = &mut self.processors[i as usize];
        let valid = p.spec.pick == Pick::Chosen && recipe.is_none_or(|r| p.spec.recipe(r).is_some());
        (valid && p.recipe != recipe).then(|| p.set_recipe(recipe))
    }

    /// Puts up to `n` of `item` into the machine at `pos`, where it belongs (ore or fuel, a recipe's
    /// input). Returns how many went in.
    pub fn insert(&mut self, pos: IVec3, item: ItemId, n: u32) -> u32 {
        match self.at.get(&pos) {
            Some(Slot::Process(i)) => {
                self.processors[*i as usize].insert(item, n, &self.research.machine_recipes_unlocked())
            }
            Some(Slot::Generator(i)) => {
                let g = &mut self.generators[*i as usize];
                let put = n.min(g.room_for(item));
                g.fuel.add(item, put);
                put
            }
            Some(Slot::Miner(i)) => {
                let burner = &mut self.miners[*i as usize].burner;
                let put = n.min(burner.room_for(item));
                burner.fuel.add(item, put);
                put
            }
            Some(Slot::Lab(i)) => n - self.labs[*i as usize].add(item, n),
            _ => 0,
        }
    }

    /// Whether `insert` would take any `item` at `pos` now.
    pub fn wants(&self, pos: IVec3, item: ItemId) -> bool {
        match self.at.get(&pos) {
            Some(Slot::Process(i)) => {
                self.processors[*i as usize].room_for(item, &self.research.machine_recipes_unlocked()) > 0
            }
            Some(Slot::Generator(i)) => self.generators[*i as usize].room_for(item) > 0,
            Some(Slot::Miner(i)) => self.miners[*i as usize].burner.room_for(item) > 0,
            Some(Slot::Lab(i)) => self.labs[*i as usize].room_for(item) > 0,
            _ => false,
        }
    }

    /// Takes the stack in slot `slot` of the processor or coal miner at `pos` (its panel's slot order): offers it to
    /// `take(item, count)`, which returns how many it accepted. Inputs and fuel too, so a stuck machine can be cleared by hand.
    pub fn take_slot(&mut self, pos: IVec3, slot: usize, take: impl FnMut(ItemId, u32) -> u32) {
        match self.at.get(&pos) {
            Some(&Slot::Process(i)) => self.processors[i as usize].take_slot(slot, take),
            Some(&Slot::Miner(i)) => {
                let m = &mut self.miners[i as usize];
                // Panel order: a coal miner's fuel then its output; an electric miner has the output alone.
                match (m.is_coal(), slot) {
                    (true, 0) => m.burner.fuel.drain(take),
                    (true, 1) | (false, 0) => m.out.drain(take),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Takes a machine's output (everything, for a box; only its perk's goods, for a town depot): offers it to
    /// `take(item, count)`, which returns how many it accepted. Returns false if there is no such machine at `pos`.
    pub fn take_contents(&mut self, pos: IVec3, take: impl FnMut(ItemId, u32) -> u32) -> bool {
        let mut take = take;
        let buf = match self.at.get(&pos) {
            Some(Slot::Miner(i)) => &mut self.miners[*i as usize].out,
            Some(Slot::Storage(i)) => &mut self.storages[*i as usize].buf,
            Some(Slot::Process(i)) => {
                let p = &mut self.processors[*i as usize];
                if p.spec.pick == Pick::Bulk {
                    p.bulk_drain(&mut take);
                    return true;
                }
                p.side.drain(&mut take);
                if p.spec.pick == Pick::Depot {
                    return true;
                }
                &mut p.out
            }
            Some(Slot::Quarry(i)) => &mut self.quarries[*i as usize].out,
            Some(
                Slot::Belt(_)
                | Slot::Router(_)
                | Slot::Generator(_)
                | Slot::Pole(_)
                | Slot::Lab(_)
                | Slot::Pipe(_)
                | Slot::Sensor(_)
                | Slot::Rail(_)
                | Slot::Node(_),
            )
            | None => return false,
        };
        buf.drain(take);
        true
    }
}
