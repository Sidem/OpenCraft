//! How a built piece is set up: everything a player chose after (or while) placing it, so that a copy runs as the
//! original does. A blueprint piece and a ghost carry a list of [`Setup`]s (`blueprint/capture.rs` reads them off the
//! world, `ghosts/build.rs` gives them to what is built); this file owns the list's kinds, their bytes (saves, co-op
//! and shared blueprints use the same ones), how each turns with the blueprint, and the machine half of reading and
//! applying them (`Factory::setup_of`, `Factory::set_up`).
//!
//! Invariants: the order of `setup_of` is the order to apply in (a filter's rest before its picks). Tags are saved:
//! append, never renumber. `apply` checks a value against the machine, so an odd one does nothing.
//! To copy more of a machine: a variant, its tag in `write` and `read`, and its arms in `setup_of` and `set_up`.

use crate::block::BlockId;
use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::Stack;
use crate::item::ItemId;
use crate::math::IVec3;
use crate::research::Unlock;
use crate::{colour, shape};

use super::box_label::AUTO;
use super::filter_rules::FilterRules;
use super::links::Slot;
use super::process::{FloorStack, Pick};
use super::sensor::SensorConfig;
use super::{Factory, FACES};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setup {
    /// The side it was placed against (a `FACES` index): a miner's drill, a wall torch, ladder or pole.
    Against(u8),
    /// What a machine makes (a `MACHINE_RECIPES` index).
    Recipe(u16),
    /// The outputs of a filter that take everything not picked (a bit each), then each item picked for an output.
    Rest(u8),
    Pick {
        item: ItemId,
        out: u8,
    },
    /// A sensor's rule.
    Sensor(u8),
    /// Switched off in its panel.
    Off,
    /// A storage box's label, and what each locked slot keeps.
    Label(u8),
    Keep {
        slot: u8,
        item: ItemId,
        count: u16,
    },
    /// A pod launcher's or pad's channel.
    Channel(u8),
    /// An LED lamp's brightness step and colour.
    Led {
        step: u8,
        rgb: u32,
    },
    Quarry {
        width: u8,
        depth: u8,
        mode: u8,
    },
    Grader {
        spare: bool,
        floor: BlockId,
        width: u8,
        depth: u8,
        offset: i8,
    },
    /// A building block's slab, stair or slope shape, and the paint on its faces.
    Shape(u8),
    Paint(u32),
    /// A power wire to the piece whose anchor is this far away (both ends carry it).
    Wire(IVec3),
    /// This pole brought the power in: it joins the nearest powered pole when it is built.
    Feed,
    /// Layered flooring strata for a Site Grader (`factory/process/grader/floors.rs`), sent after `Setup::Grader`.
    GraderFloors(FloorStack),
    /// A sensor's whole setup, when it is not one of the old rules.
    Logic(SensorConfig),
    /// A signal wire that leads to the piece this far away, and one that comes from there (each end carries it).
    SignalTo(IVec3),
    SignalFrom(IVec3),
    /// A paired underpass entry points to its exit.
    PassTo(IVec3),
}

impl Setup {
    /// The same setup after a quarter turn clockwise (seen from above).
    pub fn turned(self) -> Setup {
        match self {
            Setup::Against(f) => Setup::Against(turn_face(f)),
            Setup::Shape(s) => Setup::Shape(shape::rotate_cw(s)),
            Setup::Paint(p) => {
                let face = |f: usize| colour::get_face(p, f);
                Setup::Paint((0..6).fold(0, |out, f| colour::set_face(out, turn_face(f as u8) as usize, face(f))))
            }
            Setup::Wire(to) => Setup::Wire(turn(to)),
            Setup::PassTo(to) => Setup::PassTo(turn(to)),
            Setup::SignalTo(to) => Setup::SignalTo(turn(to)),
            Setup::SignalFrom(from) => Setup::SignalFrom(turn(from)),
            other => other,
        }
    }

    pub fn write(&self, w: &mut ByteWriter) {
        match *self {
            Setup::Against(f) => two(w, 0, f),
            Setup::Recipe(r) => {
                w.u8(1);
                w.u16(r);
            }
            Setup::Rest(m) => two(w, 2, m),
            Setup::Pick { item, out } => {
                two(w, 3, out);
                w.item(item);
            }
            Setup::Sensor(r) => two(w, 4, r),
            Setup::Off => w.u8(5),
            Setup::Label(l) => two(w, 6, l),
            Setup::Keep { slot, item, count } => {
                two(w, 7, slot);
                w.item(item);
                w.u16(count);
            }
            Setup::Channel(c) => two(w, 8, c),
            Setup::Led { step, rgb } => {
                two(w, 9, step);
                w.u32(rgb);
            }
            Setup::Quarry { width, depth, mode } => {
                if mode == 0 {
                    two(w, 10, width);
                    w.u8(depth);
                } else {
                    two(w, 20, width);
                    w.u8(depth);
                    w.u8(mode);
                }
            }
            Setup::Grader { spare, floor, width, depth, offset } => {
                two(w, 11, u8::from(spare));
                w.block(floor);
                [width, depth, offset as u8].iter().for_each(|&b| w.u8(b));
            }
            Setup::Shape(s) => two(w, 12, s),
            Setup::Paint(p) => {
                w.u8(13);
                w.u32(p);
            }
            Setup::Wire(to) => far(w, 14, to),
            Setup::Feed => w.u8(15),
            Setup::GraderFloors(floors) => {
                w.u8(16);
                floors.write_state(w);
            }
            Setup::Logic(config) => {
                w.u8(17);
                config.write(w);
            }
            Setup::SignalTo(to) => far(w, 18, to),
            Setup::SignalFrom(from) => far(w, 19, from),
            Setup::PassTo(to) => far(w, 21, to),
        }
    }

    /// Reads what `write` wrote; `None` for an unknown tag or a value no piece can have.
    pub fn read(r: &mut ByteReader) -> Option<Setup> {
        Some(match r.u8()? {
            0 => Setup::Against(r.u8().filter(|&f| (f as usize) < FACES.len())?),
            1 => Setup::Recipe(r.u16()?),
            2 => Setup::Rest(r.u8().filter(|m| (1..8).contains(m))?),
            3 => {
                let out = r.u8().filter(|&o| o < 3)?;
                Setup::Pick { item: r.item().filter(|&i| i != ItemId::NONE)?, out }
            }
            4 => Setup::Sensor(r.u8()?),
            5 => Setup::Off,
            6 => Setup::Label(r.u8()?),
            7 => {
                let (slot, item, count) = (r.u8()?, r.item()?, r.u16()?);
                (item != ItemId::NONE && count > 0).then_some(Setup::Keep { slot, item, count })?
            }
            8 => Setup::Channel(r.u8()?),
            9 => Setup::Led { step: r.u8()?, rgb: r.u32().filter(|&c| c <= 0xff_ffff)? },
            10 => Setup::Quarry { width: r.u8()?, depth: r.u8()?, mode: 0 },
            11 => Setup::Grader {
                spare: r.u8()? != 0,
                floor: r.block()?,
                width: r.u8()?,
                depth: r.u8()?,
                offset: r.u8()? as i8,
            },
            12 => Setup::Shape(r.u8().filter(|&s| shape::is_valid(s))?),
            13 => {
                let p = r.u32()?;
                let ok = p >> 30 == 0 && (0..6).all(|f| colour::get_face(p, f) as usize <= colour::COUNT);
                ok.then_some(Setup::Paint(p))?
            }
            14 => Setup::Wire(read_far(r)?),
            15 => Setup::Feed,
            16 => Setup::GraderFloors(FloorStack::read_state(r)?),
            17 => Setup::Logic(SensorConfig::read(r)?),
            18 => Setup::SignalTo(read_far(r)?),
            19 => Setup::SignalFrom(read_far(r)?),
            21 => Setup::PassTo(read_far(r)?),
            20 => Setup::Quarry {
                width: r.u8()?,
                depth: r.u8()?,
                mode: r.u8().filter(|&m| super::QuarryMode::from_u8(m).is_some())?,
            },
            _ => return None,
        })
    }
}

impl Factory {
    /// How the machine anchored at `pos` is set up, in the order to apply it. Wires are not in it (`wires_of`).
    pub fn setup_of(&self, pos: IVec3) -> Vec<Setup> {
        let mut out = Vec::new();
        match self.at.get(&pos) {
            Some(&Slot::Belt(i)) => {
                let b = &self.belts[i as usize];
                if b.shape == super::Shape::Entry {
                    out.extend(b.partner.map(|p| Setup::PassTo(p - pos)));
                }
            }
            Some(&Slot::Miner(i)) => out.push(Setup::Against(self.miners[i as usize].drill)),
            Some(&Slot::Pole(i)) => {
                let wall = self.poles[i as usize].wall;
                let side = super::pole_mount::SIDES.get((wall as usize).wrapping_sub(1));
                out.extend(side.and_then(|&s| super::face_of(s)).map(Setup::Against));
            }
            Some(&Slot::Process(i)) => {
                let p = &self.processors[i as usize];
                out.extend(p.recipe.filter(|_| p.spec.pick == Pick::Chosen).map(Setup::Recipe));
                out.extend(self.channel_at(pos).map(Setup::Channel));
                if let Some(g) = self.grader_info(pos) {
                    out.push(Setup::Grader {
                        spare: g.spare_ores,
                        floor: g.floors.top_block(),
                        width: g.width,
                        depth: g.depth,
                        offset: g.offset,
                    });
                    if !g.floors.is_legacy_unit() {
                        out.push(Setup::GraderFloors(g.floors));
                    }
                }
            }
            Some(&Slot::Router(i)) => {
                let r = &self.routers[i as usize];
                if r.is_filter() && r.rules != FilterRules::default() {
                    out.push(Setup::Rest(r.rules.rest));
                    for (o, list) in r.rules.picks.iter().enumerate() {
                        out.extend(list.iter().map(|&item| Setup::Pick { item, out: o as u8 }));
                    }
                }
            }
            Some(&Slot::Sensor(i)) => {
                let s = &self.sensors[i as usize];
                let old = s.config() == SensorConfig::from_legacy_rule(s.rule);
                out.push(if old { Setup::Sensor(s.rule) } else { Setup::Logic(s.config()) });
            }
            Some(&Slot::Quarry(i)) => {
                let q = &self.quarries[i as usize];
                out.push(Setup::Quarry { width: q.width, depth: q.depth, mode: q.mode as u8 });
            }
            Some(&Slot::Storage(_)) => {
                out.extend(self.box_label(pos).filter(|&l| l != AUTO).map(Setup::Label));
                for (slot, s) in self.box_locks(pos).unwrap_or_default().into_iter().enumerate() {
                    if !s.is_empty() {
                        out.push(Setup::Keep { slot: slot as u8, item: s.item, count: s.count as u16 });
                    }
                }
            }
            _ => {}
        }
        if self.is_off(pos) {
            out.push(Setup::Off);
        }
        out
    }

    /// Sets the machine at `pos` up as `setup` says; nothing when that is not a machine's or does not fit this one.
    pub fn set_up(&mut self, pos: IVec3, setup: Setup) {
        match setup {
            Setup::Recipe(r) if self.research.has(Unlock::MachineRecipe(r)) => {
                self.set_recipe(pos, Some(r));
            }
            Setup::Rest(mask) => {
                if let Some(&Slot::Router(i)) = self.at.get(&pos) {
                    self.routers[i as usize].rules = FilterRules { picks: Default::default(), rest: mask };
                }
            }
            Setup::Pick { item, out } => self.filter_pick(pos, item, out),
            Setup::Sensor(rule) => self.set_sensor(pos, rule),
            Setup::Logic(config) => self.configure_sensor(pos, config),
            Setup::SignalTo(to) => self.connect_signal(pos, pos + to),
            Setup::SignalFrom(from) => self.connect_signal(pos + from, pos),
            Setup::Off => self.set_enabled(pos, false),
            Setup::Label(label) => self.set_box_label(pos, label),
            Setup::Keep { slot, item, count } => {
                self.keep_in_slot(pos, slot as usize, Stack { item, count: u32::from(count) })
            }
            Setup::Channel(c) => self.set_channel(pos, c),
            Setup::Quarry { width, depth, mode } => self.set_quarry(pos, width, depth, false, mode),
            Setup::Grader { spare, floor, width, depth, offset } => {
                self.set_grader(pos, spare, FloorStack::single(floor, 1), width, depth, offset)
            }
            Setup::GraderFloors(floors) => self.set_grader_floors(pos, floors),
            _ => {}
        }
    }

    /// The anchors of what is wired to the pole or machine anchored at `pos`.
    pub fn wires_of(&self, pos: IVec3) -> Vec<IVec3> {
        self.hooks
            .iter()
            .filter_map(|h| if h.pole == pos { Some(h.to) } else { (h.to == pos).then_some(h.pole) })
            .collect()
    }
}

fn two(w: &mut ByteWriter, tag: u8, value: u8) {
    w.u8(tag);
    w.u8(value);
}

fn far(w: &mut ByteWriter, tag: u8, to: IVec3) {
    w.u8(tag);
    [to.x, to.y, to.z].iter().for_each(|&d| w.u8(d as i8 as u8));
}

/// What `far` wrote after its tag, never zero.
fn read_far(r: &mut ByteReader) -> Option<IVec3> {
    let mut d = || r.u8().map(|b| i32::from(b as i8));
    Some(IVec3::new(d()?, d()?, d()?)).filter(|&to| to != IVec3::ZERO)
}

fn turn(to: IVec3) -> IVec3 {
    IVec3::new(-to.z, to.y, to.x)
}

/// Face `f` after a quarter turn clockwise.
fn turn_face(f: u8) -> u8 {
    let n = FACES[f as usize % FACES.len()];
    super::face_of(IVec3::new(-n.z, n.y, n.x)).unwrap_or(f)
}

#[cfg(test)]
mod tests;
