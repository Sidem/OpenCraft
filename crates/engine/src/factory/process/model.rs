//! Processor models as data: a spec's `parts` are boxes (centre and size in block units, relative to
//! the footprint's centre, front towards +z) turned with the machine, each with a `Look`. The tier band (with the
//! Mk studs of `tier_mark.rs` round it), the product display (`display.rs`), the status lamp, a fire that glows while working, a press that pumps and a chimney's smoke are looks, so a new
//! processor is rows, not drawing code. Round bodies are real ones (`round`, `round_x`, `tapered`: `push_round`); `leaned` tilts a box (an arm, a hood). A multi-block
//! machine's ports are openings drawn from its footprint (`port_mouth.rs`).

use crate::block::tex;
use crate::math::{anim_sin, Vec3};
use crate::TICK;

use super::super::footprint::Role;
use super::super::render::{push_box, push_shape, Axis, Form, UPRIGHT};
use super::super::{smoke, ticks, tier_mark};
use super::{steam_view, Energy, Processor, Status};

#[cfg(test)]
mod tests;

/// How a part is textured, and whether it moves.
#[derive(Clone, Copy)]
pub enum Look {
    /// Top, side and bottom layers.
    Tex([u16; 3]),
    /// The tier band: its top layer, sides in the tier's stripe (`tex::stripe`).
    Band(u16),
    /// Lit while working, else this layer.
    Fire(u16),
    /// The status lamp: green working, yellow output full, red for a missing recipe, fuel or power.
    Lamp,
    /// Moves down by this share of the press stroke while working.
    Press(f32, [u16; 3]),
    /// The mouth of a chimney or exhaust: no box, but smoke while working (`factory/smoke.rs`), puffs scaled by
    /// the part's width.
    Smoke,
    /// Where the rocket stands (`rocket.rs`, the part's centre on the mount): drawn only while a batch runs, its engines
    /// lighting at `IGNITE_AT` and lifting it off at `LIFT_AT`.
    Rocket,
    /// A solid mark in the machine's channel colour (a pod launcher or pad: `pods/channels.rs`).
    Channel,
    /// The product display (`display.rs`): the part is its slot (square, on a roof), a turning plate at its floor and
    /// the product standing on it. Every machine that makes items has one (tested).
    Product,
    /// A dock's stream of goods (`docks.rs`): no box, but while it trades with a train its first stored item falls
    /// from the part's top to its bottom, `POUR_ITEMS` at a time, the part's width across.
    Pour,
    /// The assembler's work cell in motion (`assembly_view.rs`): its arms, the batch's inputs, the work cloud, the
    /// hammer and the product. No box; the part only marks the fixture's top.
    Work,
    /// A forester's crane (`forester/view.rs`): no box, but the crane from the part's centre (its pivot), its head, and the fence round its patch.
    Crane,
    /// A pumpjack (`pump/view.rs`): no box, but the whole machine, its beam rocking with its turning crank.
    Jack,
    /// A seismic thumper's hydraulic drop-hammer and impact shock ring (`thumper.rs`).
    Thumper,
    /// A water wheel's rotating wooden wheel, water-filled buckets and splash spray (`hydro/view.rs`).
    WaterWheel,
    /// A site grader's slewing turret, 3-stage telescoping boom, spinning bucket wheel and site guides (`grader/view.rs`).
    Grader,
    /// An electric arc furnace's 3-phase regulating electrodes, plasma arcs and pulsing molten glow (`furnace_view.rs`).
    ArcFurnace,
    /// A blast furnace's reciprocating skip car, cycling charging bell, glowing tuyeres and flowing tap (`furnace_view.rs`).
    BlastFurnace,
    /// A research center's counter-rotating gyroscopic analysis rings and glowing holographic prism (`furnace_view.rs`).
    ResearchCenter,
    /// A smelter's roaring firebox, spinning air blower, molten metal pour, and cast ingot (`furnace_view.rs`).
    Smelter,
    /// A constructor's reciprocating hydraulic ram, clamping jaws, live workpiece, and impact sparks (`press_view.rs`).
    Constructor,
    /// A farm depot's mobile articulated tractor / combine harvester and 16×16 field markers (`farm_depot/view.rs`).
    FarmRig,
    /// A piped sprinkler's rotating twin-arm brass nozzle and water spray droplets (`sprinkler.rs`).
    Sprinkler,
    /// A horticultural Grow Light's emissive full-spectrum LED diode bar (`grow_light.rs`).
    GrowLight,
    /// A Greenhouse Heater's glowing ceramic radiant coil bars (`heater.rs`).
    Heater,
    /// A fishing platform's pilings and its net, going down and up (`fishing/view.rs`).
    Net,
    /// Feed in a pasture gate's trough: only drawn while there is some (`pasture_gate.rs`).
    Feed,
    /// Moving fittings use their own local pivot and stay seated when powered down.
    Instrument(super::instruments::Drive),
    /// A logic bench's lettered posts, their lamps and the strip of lights that follows a run (`bench/view.rs`).
    Bench,
}

#[derive(Clone, Copy)]
pub struct Part {
    pub at: [f32; 3],
    pub size: [f32; 3],
    pub look: Look,
    /// Extra turn about its own centre, in quarter turns (a mirror's plate stands at 45°).
    pub turn: f32,
    /// A box, or a round body filling the box (`push_round`).
    pub form: Form,
}

pub const fn part(at: [f32; 3], size: [f32; 3], look: Look) -> Part {
    Part { at, size, look, turn: 0.0, form: Form::Box }
}

/// A part turned `turn` quarter turns more than its machine.
pub const fn turned(at: [f32; 3], size: [f32; 3], look: Look, turn: f32) -> Part {
    Part { at, size, look, turn, form: Form::Box }
}

/// A part turned `turn` quarter turns more than its machine, then leaned by `pitch` about its own x (`Form::Lean`):
/// with no turn its top goes towards +z, a quarter turn more towards -x (a robot's arm, a sloped hood).
pub const fn leaned(at: [f32; 3], size: [f32; 3], look: Look, turn: f32, pitch: f32) -> Part {
    Part { at, size, look, turn, form: Form::Lean(pitch) }
}

/// An upright round body (a tank, column or drum) `size` across, high and deep.
pub const fn round(at: [f32; 3], size: [f32; 3], look: Look) -> Part {
    Part { at, size, look, turn: 0.0, form: UPRIGHT }
}

/// An upright round body whose top is `taper` times as wide as its foot (a furnace's stack, a dome).
pub const fn tapered(at: [f32; 3], size: [f32; 3], look: Look, taper: f32) -> Part {
    Part { at, size, look, turn: 0.0, form: Form::Round(Axis::Up, taper) }
}

/// A round body lying along x (a boiler drum), `size` long, high and deep.
pub const fn round_x(at: [f32; 3], size: [f32; 3], look: Look) -> Part {
    Part { at, size, look, turn: 0.0, form: Form::Round(Axis::X, 1.0) }
}

/// Deepest press stroke, in blocks.
const STROKE: f64 = 0.12;
/// A rocket lights its engines when its batch is this far along (thousandths), starts to rise at the next and climbs this
/// many blocks by the end, accelerating all the way.
const IGNITE_AT: f64 = 895.0;
const LIFT_AT: f64 = 905.0;
const LIFT_HEIGHT: f64 = 160.0;
/// Items in a dock's stream at once, and streams a second.
const POUR_ITEMS: usize = 5;
/// The space between a Sculta body's top and the product display's plate, in blocks.
const DISPLAY_GAP: f64 = 0.04;
const POUR_RATE: f64 = 1.6;

/// Draws `p`'s parts at `rel` (its anchor cell's centre relative to the camera), port openings last.
pub fn draw(p: &Processor, out: &mut Vec<f32>, rel: Vec3, time: f64) {
    let ports = draw_static_body(p, out, rel);
    draw_dynamic_body(p, out, rel, time);
    if ports {
        super::port_mouth::draw(p, out, rel);
    }
}

impl Processor {
    /// Camera- and time-independent processor geometry, at offset-relative `rel`.
    pub(in crate::factory) fn write_static(&self, out: &mut Vec<f32>, rel: Vec3) {
        draw_static(self, out, rel);
    }

    /// Animated, status-dependent and near-camera processor parts, at camera-relative `rel`.
    pub(in crate::factory) fn write_dynamic(&self, out: &mut Vec<f32>, rel: Vec3, time: f64) {
        draw_dynamic(self, out, rel, time);
    }

    /// Whether this processor has any smoke- or rocket-exhaust-emitting parts (`static_view.rs`).
    pub(in crate::factory) fn has_smoke(&self) -> bool {
        self.spec.parts.iter().any(|p| matches!(p.look, Look::Smoke | Look::Rocket))
            || super::sculta::smokes(self.spec.block)
    }

    /// Records active smoke sources for this processor into `track` (`factory/smoke.rs`). `in_chimney_range` gates
    /// standard chimneys while allowing distant rocket launches to stay visible across the full view distance.
    pub(in crate::factory) fn record_smoke(
        &self,
        track: &mut smoke::SmokeTrack,
        world_centre: Vec3,
        time: f64,
        in_chimney_range: bool,
    ) {
        let working = self.status == Status::Working;
        let yaw = self.dir as f32 * std::f32::consts::FRAC_PI_2;
        let centre = world_centre + self.footprint().centre(self.dir);
        let sculta = super::hybrid::record_smoke(self, track, centre, yaw, working && in_chimney_range);
        for (idx, part) in self.spec.parts.iter().enumerate() {
            match part.look {
                Look::Smoke if working && in_chimney_range && !sculta => {
                    let at = local(centre, yaw, part.at.map(f64::from));
                    track.record(
                        smoke::source_key(smoke::TAG_PROCESSOR, self.pos, idx as u8),
                        at,
                        part.size[0],
                        smoke::seed(self.pos),
                        1.0,
                        smoke::KIND_CHIMNEY,
                    );
                }
                Look::Rocket => {
                    if let Some(share) = batch_share(self, time) {
                        let done = share * 1000.0;
                        let lift = ((done - LIFT_AT) / (1000.0 - LIFT_AT)).clamp(0.0, 1.0);
                        let thrust = ((done - IGNITE_AT) / (LIFT_AT - IGNITE_AT)).clamp(0.0, 1.0) as f32;
                        let at = local(centre, yaw, part.at.map(f64::from));
                        let base = at - Vec3::new(0.0, f64::from(part.size[1]) / 2.0, 0.0);
                        super::rocket::record_smoke(track, self.pos, base, yaw, lift * lift * LIFT_HEIGHT, thrust);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Static parts of `p` at offset-relative `rel`: hull parts, tier band box, channel mark, pipe fittings and lintels.
pub fn draw_static(p: &Processor, out: &mut Vec<f32>, rel: Vec3) {
    if draw_static_body(p, out, rel) {
        super::port_mouth::draw_static(p, out, rel);
    }
}

/// Static parts except port lintels; returns whether `p` has multi-block port openings.
fn draw_static_body(p: &Processor, out: &mut Vec<f32>, rel: Vec3) -> bool {
    let yaw = p.dir as f32 * std::f32::consts::FRAC_PI_2;
    let (sy, cy) = DIR_SC[p.dir as usize & 3];
    let centre = rel + p.footprint().centre(p.dir);
    let hybrid = super::hybrid::draw_static(p, out, centre, yaw);
    for part in p.spec.parts {
        let texture = match part.look {
            Look::Tex(_) if hybrid => continue,
            Look::Tex(t) => t,
            Look::Band(top) => {
                if p.is_compact() {
                    continue;
                }
                [top, tex::stripe(p.tier_colour()), tex::FRAME]
            }
            Look::Channel => [tex::GRID_FIRST + u16::from(p.channel()); 3],
            _ => continue,
        };
        let at = local_sc(centre, sy, cy, part.at.map(f64::from));
        push_shape(out, part.form, at, yaw + part.turn * std::f32::consts::FRAC_PI_2, part.size, texture, false);
    }
    match p.energy() {
        Energy::Boiler => {
            steam_view::draw_boiler_static(p, out, rel, centre, yaw);
            return false;
        }
        Energy::Turbine => {
            steam_view::draw_turbine(p, out, rel);
            return false;
        }
        _ => {}
    }
    if !p.footprint().has_ports() {
        return false;
    }
    steam_view::fittings(p, out, rel, Role::Water, tex::PIPE_WATER, steam_view::WATER_WIDE);
    true
}

/// Dynamic and near-camera parts of `p` at camera-relative `rel`.
pub fn draw_dynamic(p: &Processor, out: &mut Vec<f32>, rel: Vec3, time: f64) {
    if draw_dynamic_body(p, out, rel, time) {
        super::port_mouth::draw_dynamic(p, out, rel);
    }
}

/// Dynamic parts except port mouths; returns whether `p` has multi-block port openings.
fn draw_dynamic_body(p: &Processor, out: &mut Vec<f32>, rel: Vec3, time: f64) -> bool {
    let working = p.status == Status::Working;
    let stroke = if working { anim_sin(time * 6.0).abs() * STROKE } else { 0.0 };
    let yaw = p.dir as f32 * std::f32::consts::FRAC_PI_2;
    let (sy, cy) = DIR_SC[p.dir as usize & 3];
    let centre = rel + p.footprint().centre(p.dir);
    super::hybrid::draw_dynamic(p, out, centre, yaw, time);
    for part in p.spec.parts {
        let mut at = local_sc(centre, sy, cy, part.at.map(f64::from));
        let texture = match part.look {
            Look::Tex(_) | Look::Channel => continue,
            Look::Band(_) => {
                if !p.is_compact() && p.spec.tiers.len() > 1 {
                    let half = [part.size[0] / 2.0, part.size[2] / 2.0];
                    tier_mark::ring_coloured(out, at, yaw, half, p.tier, p.tier_colour());
                }
                continue;
            }
            Look::Smoke => continue,
            Look::Feed if p.progress == 0 => continue,
            Look::Feed => [tex::WHEAT_GRAIN; 3],
            Look::Product => {
                at.y += display_lift(p, part);
                super::display::draw(p, out, at, yaw, part.size, time);
                continue;
            }
            Look::Pour => {
                if working {
                    pour(p, out, at, part.size, time);
                }
                continue;
            }
            Look::Work => {
                super::assembly_view::draw(p, out, centre, yaw, time);
                continue;
            }
            Look::Crane => {
                super::forester::draw_crane(p, out, rel, at, time);
                continue;
            }
            Look::Jack => {
                super::pump::draw_jack(p, out, centre, yaw, time);
                continue;
            }
            Look::Thumper => {
                super::thumper::draw_dynamic(p, out, centre, yaw, time);
                continue;
            }
            Look::WaterWheel => {
                super::hydro::draw_wheel(p, out, centre, yaw, time);
                continue;
            }
            Look::Grader => {
                super::grader::draw_grader(p, out, rel, at, time);
                continue;
            }
            Look::ArcFurnace => {
                super::furnace_view::draw_arc(p, out, centre, yaw, time);
                continue;
            }
            Look::BlastFurnace => {
                super::furnace_view::draw_blast(p, out, centre, yaw, time);
                continue;
            }
            Look::ResearchCenter => {
                super::furnace_view::draw_center(p, out, centre, yaw, time);
                continue;
            }
            Look::Smelter => {
                super::furnace_view::draw_smelter(p, out, centre, yaw, time);
                continue;
            }
            Look::Constructor => {
                super::press_view::draw_constructor(p, out, centre, yaw, time);
                continue;
            }
            Look::FarmRig => {
                super::farm_depot::draw_farm_rig(p, out, rel, time);
                continue;
            }
            Look::Sprinkler => {
                super::sprinkler::draw_sprinkler(p, out, at, time);
                continue;
            }
            Look::GrowLight => {
                super::grow_light::draw_grow_light(p, out, at);
                continue;
            }
            Look::Heater => {
                super::heater::draw_heater(p, out, at);
                continue;
            }
            Look::Net => {
                super::fishing::draw_net(p, out, centre, yaw, time);
                continue;
            }
            Look::Instrument(drive) => {
                drive.draw(p, out, at, yaw, time);
                continue;
            }
            Look::Bench => {
                super::bench::draw_bench(p, out, centre, yaw);
                continue;
            }
            Look::Fire(idle) => [if working { tex::LAMP_YELLOW } else { idle }; 3],
            Look::Lamp => [lamp(p.status); 3],
            Look::Press(share, t) => {
                at.y -= stroke * share as f64;
                t
            }
            Look::Rocket => {
                if let Some(share) = batch_share(p, time) {
                    let done = share * 1000.0;
                    let lift = ((done - LIFT_AT) / (1000.0 - LIFT_AT)).clamp(0.0, 1.0);
                    let thrust = ((done - IGNITE_AT) / (LIFT_AT - IGNITE_AT)).clamp(0.0, 1.0) as f32;
                    let base = at - Vec3::new(0.0, f64::from(part.size[1]) / 2.0, 0.0);
                    super::rocket::draw(out, base, yaw, lift * lift * LIFT_HEIGHT, thrust, time);
                }
                continue;
            }
        };
        push_shape(out, part.form, at, yaw + part.turn * std::f32::consts::FRAC_PI_2, part.size, texture, false);
    }
    match p.energy() {
        Energy::Boiler => {
            steam_view::draw_boiler_dynamic(p, out, centre, yaw);
            false
        }
        Energy::Turbine => {
            steam_view::draw_turbine_dynamic(p, out, centre, yaw, time);
            false
        }
        _ => p.footprint().has_ports(),
    }
}

/// How far the product display of `p` (its slot `part`) is raised so its floor clears the Sculta body drawn at its Mk,
/// by `DISPLAY_GAP`; 0 for a machine drawn from its parts, or one whose body stays under the slot.
fn display_lift(p: &Processor, part: &Part) -> f64 {
    lift_over(super::hybrid::body_top(p), part)
}

/// How far slot `part` is raised to clear a body whose top is at `top` (machine-local height).
fn lift_over(top: Option<f64>, part: &Part) -> f64 {
    let floor = f64::from(part.at[1]) - f64::from(part.size[1]) / 2.0;
    top.map_or(0.0, |top| (top + DISPLAY_GAP - floor).max(0.0))
}

/// Items falling through the pour part centred at camera-relative `at`, `size` across and high: the first item the
/// machine stores, `POUR_ITEMS` evenly apart, each falling the height in `1 / POUR_RATE` seconds.
fn pour(p: &Processor, out: &mut Vec<f32>, at: Vec3, size: [f32; 3], time: f64) {
    let Some(item) = p.out.slots.iter().find(|s| !s.is_empty()).map(|s| s.item) else { return };
    let Some(def) = crate::item::def(item) else { return };
    let (unit, fall) = (f64::from(size[0]), f64::from(size[1]));
    for k in 0..POUR_ITEMS {
        let share = (time * POUR_RATE + k as f64 / POUR_ITEMS as f64).fract();
        let wobble = Vec3::new((k as f64 * 2.4).sin() * unit * 0.3, 0.0, (k as f64 * 1.7).cos() * unit * 0.3);
        let spot = at + wobble + Vec3::new(0.0, fall * (0.5 - share), 0.0);
        let yaw = (k as f64 * 1.3 + time * 3.0) as f32;
        push_box(out, spot, yaw, def.size.map(|s| s * unit as f32), 0.0, def.tex, false);
    }
}

/// How much of its batch `p` has done at render `time` (0 to 1), or None with no batch: blended into the tick like
/// the drones, at last tick's speed, so what follows it (a rocket's climb, an arm) moves smoothly.
pub(super) fn batch_share(p: &Processor, time: f64) -> Option<f64> {
    let r = p.batch_recipe()?;
    let ahead = if p.status == Status::Working { (time / TICK).fract() * rate(p) } else { 0.0 };
    // Progress counts thousandths of a Mk1 tick.
    Some(((f64::from(p.progress) + ahead) / f64::from(ticks(r.seconds)) / 1000.0).min(1.0))
}

/// How many seconds `p`'s batch takes at last tick's speed, or None with no batch.
pub(super) fn batch_seconds(p: &Processor) -> Option<f64> {
    let r = p.batch_recipe()?;
    Some(f64::from(ticks(r.seconds)) * 1000.0 / rate(p).max(1.0) * TICK)
}

/// Progress a tick at last tick's speed: thousandths of a Mk1 tick.
fn rate(p: &Processor) -> f64 {
    f64::from(p.stats().speed) * f64::from(p.speed) / 1e3 * f64::from(p.boost) / 1e3
}

/// Exact `(sin, cos)` for cardinal machine facings (`dir * FRAC_PI_2`), avoiding per-part trig in hot loops.
pub(super) const DIR_SC: [(f64, f64); 4] = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];

/// Like [`local`], using precomputed `(s, c) = (yaw.sin(), yaw.cos())`.
#[inline]
pub(super) fn local_sc(centre: Vec3, s: f64, c: f64, at: [f64; 3]) -> Vec3 {
    let [x, y, z] = at;
    centre + Vec3::new(c * x - s * z, y, s * x + c * z)
}

/// A point `at` of a part, in the machine's own frame (front towards +z), turned by `yaw` about `centre`.
pub(super) fn local(centre: Vec3, yaw: f32, at: [f64; 3]) -> Vec3 {
    let (s, c) = (yaw.sin() as f64, yaw.cos() as f64);
    local_sc(centre, s, c, at)
}

pub(super) fn lamp(status: Status) -> u16 {
    match status {
        Status::Working => tex::LAMP_GREEN,
        Status::OutputFull => tex::LAMP_YELLOW,
        Status::NoRecipe | Status::NoPower | Status::NoFuel | Status::NoWater => tex::LAMP_RED,
        Status::NoDeposit | Status::Exhausted | Status::Overheated => tex::LAMP_RED,
        Status::NoInput | Status::Off => tex::FRAME,
    }
}
