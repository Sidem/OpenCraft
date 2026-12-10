//! First-person character controller: walking, sprinting, crouching (no falling off edges),
//! jumping, swimming, climbing, flying, and collision through `physics`. `step` advances one physics
//! substep; the caller decides the substep size and answers which cells are solid and which block is in a cell.
//! Tuning constants sit at the top of the file.
//!
//! Swimming: a body whose feet are in water moves at half speed, sinks slowly (a tenth of gravity
//! against strong drag) and rises while jump is held until its chest is out, where it floats. Jump
//! with the chest out, pushing against a wall or standing on the bottom, leaps like a jump on land:
//! that is how a swimmer climbs out onto a bank. Flying ignores water.
//!
//! Belts: a body on the ground whose `conveyor` is set (the belt under its feet) is carried along at the
//! belt's speed, through the same collision as walking; it keeps its own velocity.
//!
//! Climbing: a body with a ladder, hoist shaft or belt lift (`climbable`) at its feet or waist doesn't fall; it rises
//! at `CLIMB_SPEED` (in a powered hoist shaft at `hoist`, `factory/process/hoist.rs`) with jump held and sinks with
//! crouch held. Climbing past the top ladder carries the feet just over it, so walking
//! on steps onto a ledge level with it.

use crate::block::{is_leaves, is_soft_ground, BlockId, HOIST, LADDER, LIFT, LIQUID};
use crate::bytes::{ByteReader, ByteWriter};
#[cfg(test)]
use crate::math::IVec3;
use crate::math::Vec3;
use crate::physics::{move_axis_boxes, move_walk_boxes, Aabb};
use crate::shape::CellBoxes;
use crate::up::gravity_at;

pub const HALF_WIDTH: f64 = 0.3;
pub const HEIGHT: f64 = 1.8;
const EYE_HEIGHT: f64 = 1.62;
const CROUCH_EYE_HEIGHT: f64 = 1.32;
/// How much lower the eye sits when crouched.
pub const CROUCH_DIP: f64 = EYE_HEIGHT - CROUCH_EYE_HEIGHT;
const GRAVITY: f64 = 28.0;
const TERMINAL_VELOCITY: f64 = 60.0;
const JUMP_VELOCITY: f64 = 8.6;
const WALK_SPEED: f64 = 4.3;
const SPRINT_SPEED: f64 = 6.6;
const CROUCH_SPEED: f64 = 1.9;
const FLY_SPEED: f64 = 11.0;
/// Jetpack: upward acceleration against gravity, and the climb rate it settles at.
const JET_ACCEL: f64 = 40.0;
const JET_CLIMB: f64 = 6.0;
/// Hover pack: horizontal speed (walking and sprinting), the rate it rises and sinks at, and how fast it eases there.
const HOVER_SPEED: f64 = 8.0;
const HOVER_SPRINT_SPEED: f64 = 13.0;
const HOVER_VERTICAL: f64 = 4.0;
const HOVER_EASE: f64 = 8.0;
/// Fastest fall while gliding: a flight pack with nothing left to burn and jump held (GEAR-SLOTS).
pub const GLIDE_FALL: f64 = 2.5;
const FLY_SPRINT_SPEED: f64 = 24.0;
/// Horizontal speed in water, as a share of the speed on land.
const SWIM_SPEED_FACTOR: f64 = 0.5;
/// Horizontal speed while pushing through tree leaves, as a share of normal speed.
const LEAF_SPEED_FACTOR: f64 = 0.65;
/// Vertical drag in water (per second): slows a dive and caps sinking at `GRAVITY / 10 / WATER_DRAG`.
const WATER_DRAG: f64 = 4.0;
/// Rising speed with jump held under water.
const SWIM_UP_SPEED: f64 = 2.5;
/// Height above the feet that must be out of water to float, and to leap out.
const CHEST_HEIGHT: f64 = 1.2;
/// Speed up and down a ladder.
const CLIMB_SPEED: f64 = 3.0;
/// Heights above the feet that hold on to a ladder or lift.
const GRIP_HEIGHTS: [f64; 2] = [0.1, 0.9];
/// Maximum vertical riser a walking body steps up smoothly without jumping (clears ¼ and ½ steps, not ¾ or full blocks).
pub const STEP_HEIGHT: f64 = 0.55;
/// Maximum drop snapped smoothly when walking down stairs, slabs or slopes without bouncing.
const STEP_DOWN: f64 = 0.55;
/// Maximum riser/drop walked smoothly on smoothed soft terrain (grass, dirt, clay, sand) with a 1-block step.
pub const SOFT_STEP_HEIGHT: f64 = 1.05;

/// What worn gear does to a body (`equipment.rs`): multipliers on walking, sprinting (already including walking) and
/// the jump, the tallest riser walked up without jumping, and whether a held jump glides. Set from the core each tick like
/// `thrust`; never saved.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Boost {
    pub walk: f64,
    pub sprint: f64,
    pub jump: f64,
    pub step: f64,
    pub glide: bool,
}

impl Default for Boost {
    fn default() -> Boost {
        Boost { walk: 1.0, sprint: 1.0, jump: 1.0, step: STEP_HEIGHT, glide: false }
    }
}

/// Wheeled lifter driving profile (`lifters/`, set each tick by `authority.rs`; never saved): overrides speed,
/// disables jumping/flight/climbing, enforces flat-ground edge guard, and caps ramp step-up (`0.0` for Pallet Jack,
/// `STEP_HEIGHT` for Electric Forklift).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Drive {
    pub speed: f64,
    pub step_height: f64,
}

#[derive(Clone, Copy, Default)]
pub struct PlayerInput {
    /// -1..1, positive = forward.
    pub forward: f64,
    /// -1..1, positive = right.
    pub strafe: f64,
    pub jump: bool,
    pub sprint: bool,
    pub crouch: bool,
}

pub struct Player {
    /// Bottom-centre of the collision box.
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub on_ground: bool,
    /// The feet are in water (swimming), as of the last step.
    pub in_water: bool,
    pub flying: bool,
    /// The jetpack is burning (set from the core each tick: `helpers/`); never saved.
    pub thrust: bool,
    /// The hover pack is hovering (set from the core each tick like `thrust`); never saved.
    pub hover: bool,
    /// Worn gear's effect on walking and jumping (`equipment.rs`).
    pub boost: Boost,
    pub input: PlayerInput,
    /// Presentation-only hands: bit 0 mining, bit 1 using. Relayed to co-op peers, never saved.
    pub gesture: u8,
    /// Downward speed at the most recent touchdown; the game consumes and resets it (landing sound).
    pub landing_speed: f64,
    /// Downward speed when the body last entered water; the game consumes and resets it (splash).
    pub splash_speed: f64,
    /// A sideways move was blocked in the last step (for climbing out of water).
    against_wall: bool,
    /// How fast the ground under the feet moves (a belt), in blocks per second; set before each tick's
    /// steps by `authority.rs`, never saved.
    pub conveyor: Vec3,
    /// How fast a powered hoist shaft at the body carries it, in blocks per second (0 elsewhere); set each tick like
    /// `conveyor`, never saved.
    pub hoist: f64,
    /// The velocity a line hook drags the body at, in place of walking and falling (line_hook.rs); set each tick like
    /// `conveyor`, never saved.
    pub pull: Option<Vec3>,
    /// Wheeled lifter profile while operating a Pallet Jack or Electric Forklift (`lifters/`); never saved.
    pub drive: Option<Drive>,
    /// How far belts carried the body since the game last took it (for footsteps).
    pub carried: Vec3,
    /// Vertical step-up/step-down shift accumulated since the game last took it (for camera `StepGlide`).
    pub step_delta: f64,
}

impl Player {
    pub fn new(pos: Vec3) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            in_water: false,
            flying: false,
            thrust: false,
            hover: false,
            boost: Boost::default(),
            input: PlayerInput::default(),
            gesture: 0,
            landing_speed: 0.0,
            splash_speed: 0.0,
            against_wall: false,
            conveyor: Vec3::ZERO,
            hoist: 0.0,
            pull: None,
            drive: None,
            carried: Vec3::ZERO,
            step_delta: 0.0,
        }
    }

    /// What a save keeps of a body: position, velocity, view and flying (input and ground contact
    /// are live and come back by themselves).
    pub fn write_state(&self, w: &mut ByteWriter) {
        w.vec3(self.pos);
        w.vec3(self.vel);
        w.f64(self.yaw);
        w.f64(self.pitch);
        w.bool(self.flying);
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Player> {
        let mut p = Player::new(r.vec3()?);
        p.vel = r.vec3()?;
        p.yaw = r.f64()?;
        p.pitch = r.f64()?;
        p.flying = r.bool()?;
        Some(p)
    }

    pub fn aabb(&self) -> Aabb {
        Aabb::from_feet(self.pos, HALF_WIDTH, HEIGHT)
    }

    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::new(0.0, self.eye_height(), 0.0)
    }

    /// How far the eye is above the feet.
    pub fn eye_height(&self) -> f64 {
        if self.crouched() {
            CROUCH_EYE_HEIGHT
        } else {
            EYE_HEIGHT
        }
    }

    /// Whether the eye is at crouching height (`eye`), which the camera eases (camera.rs).
    pub fn crouched(&self) -> bool {
        self.input.crouch && !self.flying && self.drive.is_none()
    }

    /// Unit view direction. yaw = 0 looks towards -Z, positive yaw turns right.
    pub fn look_dir(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, -cy * cp)
    }

    #[cfg(test)]
    pub fn step(
        &mut self,
        dt: f64,
        solid: &mut impl FnMut(i32, i32, i32) -> bool,
        block: &mut impl FnMut(i32, i32, i32) -> BlockId,
    ) {
        let mut boxes = |x, y, z| if solid(x, y, z) { CellBoxes::full(IVec3::new(x, y, z)) } else { CellBoxes::EMPTY };
        self.step_boxes(dt, &mut boxes, block);
    }

    /// Advances one physics substep against exact sub-voxel collision boxes, with smooth auto step-up and
    /// step-down on slabs, stairs and pitched slopes.
    #[cfg(test)]
    pub fn step_boxes(
        &mut self,
        dt: f64,
        boxes: &mut impl FnMut(i32, i32, i32) -> CellBoxes,
        block: &mut impl FnMut(i32, i32, i32) -> BlockId,
    ) {
        self.step_boxes_water(dt, boxes, block, &mut |_, _, _, b| LIQUID[b as usize]);
    }

    /// Like [`Self::step_boxes`], with an explicit water predicate so bodies also swim in waterlogged cells.
    pub fn step_boxes_water(
        &mut self,
        dt: f64,
        boxes: &mut impl FnMut(i32, i32, i32) -> CellBoxes,
        block: &mut impl FnMut(i32, i32, i32) -> BlockId,
        is_water: &mut impl FnMut(i32, i32, i32, BlockId) -> bool,
    ) {
        let inp = self.input;
        let (sy, cy) = self.yaw.sin_cos();
        let (fwd, right) = (Vec3::new(sy, 0.0, -cy), Vec3::new(cy, 0.0, sy));
        let mut wish = fwd * inp.forward + right * inp.strafe;
        let len = wish.length();
        if len > 1.0 {
            wish = wish * (1.0 / len);
        }

        let feet = self.pos;
        let in_foliage = !self.flying && in_leaves(&self.aabb(), block);
        let mut water_at = |height: f64| {
            let p = (feet + Vec3::new(0.0, height, 0.0)).floor();
            let b = block(p.x, p.y, p.z);
            is_water(p.x, p.y, p.z, b)
        };
        let was_in_water = self.in_water;
        self.in_water = !self.flying && water_at(0.1);
        if self.in_water && !was_in_water {
            self.splash_speed = self.splash_speed.max(-self.vel.y);
        }
        let driving = self.drive;
        if driving.is_some() {
            self.flying = false;
        }
        let swimming = self.in_water && driving.is_none();
        let chest_out = swimming && !water_at(CHEST_HEIGHT);
        let mut block_at = |height: f64| {
            let p = (feet + Vec3::new(0.0, height, 0.0)).floor();
            block(p.x, p.y, p.z)
        };
        let climbing =
            driving.is_none() && !self.flying && !swimming && GRIP_HEIGHTS.iter().any(|&h| climbable(block_at(h)));

        let mut speed = if let Some(d) = driving {
            d.speed
        } else {
            match (self.flying, inp.sprint, inp.crouch) {
                (true, true, _) => FLY_SPRINT_SPEED,
                (true, false, _) => FLY_SPEED,
                (false, _, true) => CROUCH_SPEED,
                (false, true, false) => SPRINT_SPEED * self.boost.sprint,
                (false, false, false) => WALK_SPEED * self.boost.walk,
            }
        };
        let hovering = driving.is_none() && self.hover && !self.flying && !swimming && !climbing;
        if hovering {
            speed = if inp.sprint { HOVER_SPRINT_SPEED } else { HOVER_SPEED };
        }
        if swimming {
            speed *= SWIM_SPEED_FACTOR;
        }
        if in_foliage {
            speed *= LEAF_SPEED_FACTOR;
        }
        // Exponential approach to the wished velocity: snappy on the ground, floaty in the air.
        let rate = if self.flying {
            10.0
        } else if hovering || swimming {
            6.0
        } else if self.on_ground {
            16.0
        } else {
            3.0
        };
        let k = 1.0 - (-rate * dt).exp();
        self.vel.x += (wish.x * speed - self.vel.x) * k;
        self.vel.z += (wish.z * speed - self.vel.z) * k;

        let jumped =
            driving.is_none() && !self.flying && !hovering && !swimming && !climbing && inp.jump && self.on_ground;
        if self.flying {
            let vy = (f64::from(u8::from(inp.jump)) - f64::from(u8::from(inp.crouch))) * speed * 0.8;
            self.vel.y += (vy - self.vel.y) * k;
        } else if hovering {
            let vy = (f64::from(u8::from(inp.jump)) - f64::from(u8::from(inp.crouch))) * HOVER_VERTICAL;
            self.vel.y += (vy - self.vel.y) * (1.0 - (-HOVER_EASE * dt).exp());
        } else if swimming {
            self.swim_vertical(dt, chest_out);
        } else if climbing {
            let rate = if GRIP_HEIGHTS.iter().any(|&h| block_at(h) == HOIST) {
                CLIMB_SPEED.max(self.hoist)
            } else {
                CLIMB_SPEED
            };
            self.vel.y = (f64::from(u8::from(inp.jump)) - f64::from(u8::from(inp.crouch))) * rate;
        } else {
            // Physics runs in the grid, whose y is up (`up.rs`); a round world bends the picture, not this.
            self.vel.y = (self.vel.y + gravity_at(self.pos, GRAVITY).y * dt).max(-TERMINAL_VELOCITY);
            if self.thrust {
                self.vel.y = (self.vel.y + JET_ACCEL * dt).min(self.vel.y.max(JET_CLIMB));
            } else if self.boost.glide && inp.jump {
                self.vel.y = self.vel.y.max(-GLIDE_FALL);
            }
            if jumped {
                self.vel.y = JUMP_VELOCITY * self.boost.jump;
            }
        }

        if let Some(v) = self.pull {
            self.vel = v;
        }
        let mut bb = self.aabb();
        let want_y = self.vel.y * dt;
        let dy = move_axis_boxes(&mut bb, 1, want_y, boxes);
        if (dy - want_y).abs() > 1e-9 {
            if want_y < 0.0 {
                if !self.on_ground {
                    self.landing_speed = self.landing_speed.max(-self.vel.y);
                }
                self.on_ground = true;
            }
            self.vel.y = 0.0;
        } else {
            self.on_ground = false;
        }

        // Crouching or driving a strict-flat lifter never rolls off an edge; slabs, stairs and slopes auto-step smoothly.
        let strict_flat = driving.is_some_and(|d| d.step_height <= 0.0);
        let edge_guard = (inp.crouch || strict_flat) && self.on_ground && !self.flying;
        let can_step = self.on_ground && !self.flying && !hovering && !swimming && !climbing && !jumped;
        let step_h = driving.map_or(self.boost.step, |d| d.step_height);
        let before_walk = bb;
        let was_on_soft = can_step && driving.is_none() && has_soft_support(&before_walk, block);
        let mut walk = move_walk_boxes(
            &mut bb,
            self.vel.x * dt,
            self.vel.z * dt,
            if can_step { step_h } else { 0.0 },
            edge_guard,
            boxes,
        );
        // Smoothed soft hills (grass, dirt, clay, sand) with a 1-block height step are walkable like stairs.
        if can_step
            && driving.is_none()
            && !edge_guard
            && step_h < SOFT_STEP_HEIGHT
            && (walk.blocked_x || walk.blocked_z)
        {
            let mut soft_bb = before_walk;
            let soft_walk =
                move_walk_boxes(&mut soft_bb, self.vel.x * dt, self.vel.z * dt, SOFT_STEP_HEIGHT, false, boxes);
            if soft_walk.step_dy > step_h && has_soft_support(&soft_bb, block) {
                bb = soft_bb;
                walk = soft_walk;
            }
        }
        self.against_wall = walk.blocked_x || walk.blocked_z;
        if walk.blocked_x {
            self.vel.x = 0.0;
        }
        if walk.blocked_z {
            self.vel.z = 0.0;
        }
        if walk.step_dy > 0.0 {
            self.step_delta += walk.step_dy;
            self.on_ground = true;
        }

        // A belt under the feet carries the body on top of its own walking (collision still applies).
        if self.on_ground && driving.is_none() && !self.flying && !swimming && !climbing {
            for axis in [0, 2] {
                let before = bb;
                let moved = move_axis_boxes(&mut bb, axis, self.conveyor.get(axis) * dt, boxes);
                if edge_guard && !bb.has_support_boxes(boxes) {
                    bb = before;
                } else {
                    self.carried.set(axis, self.carried.get(axis) + moved);
                }
            }
        }

        // Smooth step-down ground snapping: walking or rolling down ramps stays grounded; a ramp-capable lifter still
        // refuses drop-offs deeper than `STEP_DOWN` or rolling into water.
        let ramp_drive = driving.is_some_and(|d| d.step_height > 0.0);
        if can_step && !edge_guard && !bb.has_support_boxes(boxes) {
            let mut down = bb;
            let drop = move_axis_boxes(&mut down, 1, -STEP_DOWN, boxes);
            if drop < -1e-5 && (-drop) < STEP_DOWN - 1e-5 {
                bb = down;
                self.step_delta += drop;
                self.on_ground = true;
                self.vel.y = 0.0;
            } else if was_on_soft {
                let mut soft_down = bb;
                let sdrop = move_axis_boxes(&mut soft_down, 1, -SOFT_STEP_HEIGHT, boxes);
                if sdrop < -1e-5 && (-sdrop) < SOFT_STEP_HEIGHT - 1e-5 && has_soft_support(&soft_down, block) {
                    bb = soft_down;
                    self.step_delta += sdrop;
                    self.on_ground = true;
                    self.vel.y = 0.0;
                }
            } else if ramp_drive {
                bb = before_walk;
                self.vel.x = 0.0;
                self.vel.z = 0.0;
            }
        }
        if driving.is_some() {
            let next_cell = Vec3::new((bb.min.x + bb.max.x) * 0.5, bb.min.y + 0.1, (bb.min.z + bb.max.z) * 0.5).floor();
            if LIQUID[block(next_cell.x, next_cell.y, next_cell.z) as usize] {
                bb = before_walk;
                self.vel.x = 0.0;
                self.vel.z = 0.0;
            }
        }

        self.pos = Vec3::new((bb.min.x + bb.max.x) * 0.5, bb.min.y, (bb.min.z + bb.max.z) * 0.5);
    }

    /// Vertical speed for one substep in water: a leap out, rising with jump held, or sinking.
    fn swim_vertical(&mut self, dt: f64, chest_out: bool) {
        let jump = self.input.jump;
        if jump && chest_out && (self.on_ground || self.against_wall) {
            self.vel.y = JUMP_VELOCITY;
        } else if self.vel.y > SWIM_UP_SPEED {
            // A leap carries on through the water's surface.
            self.vel.y += gravity_at(self.pos, GRAVITY * 0.1).y * dt;
        } else if jump && !chest_out {
            self.vel.y += (SWIM_UP_SPEED - self.vel.y) * (1.0 - (-WATER_DRAG * dt).exp());
        } else {
            // Sinking; with jump held the chest bobs at the surface.
            self.vel.y = (self.vel.y + gravity_at(self.pos, GRAVITY * 0.1).y * dt) * (-WATER_DRAG * dt).exp();
        }
    }
}

/// True if any voxel overlapped by `bb` holds tree leaves (slows walking while pushing through foliage).
fn in_leaves(bb: &Aabb, block: &mut impl FnMut(i32, i32, i32) -> BlockId) -> bool {
    let x0 = (bb.min.x + 1e-7).floor() as i32;
    let x1 = (bb.max.x - 1e-7).ceil() as i32 - 1;
    let y0 = (bb.min.y + 1e-7).floor() as i32;
    let y1 = (bb.max.y - 1e-7).ceil() as i32 - 1;
    let z0 = (bb.min.z + 1e-7).floor() as i32;
    let z1 = (bb.max.z - 1e-7).ceil() as i32 - 1;
    (x0..=x1).any(|x| (y0..=y1).any(|y| (z0..=z1).any(|z| is_leaves(block(x, y, z)))))
}

/// True if any cell directly beneath `bb`'s footprint is soft natural terrain (grass, dirt, clay, sand).
fn has_soft_support(bb: &Aabb, block: &mut impl FnMut(i32, i32, i32) -> BlockId) -> bool {
    let y = (bb.min.y - 0.05).floor() as i32;
    let x0 = (bb.min.x + 1e-7).floor() as i32;
    let x1 = (bb.max.x - 1e-7).ceil() as i32 - 1;
    let z0 = (bb.min.z + 1e-7).floor() as i32;
    let z1 = (bb.max.z - 1e-7).ceil() as i32 - 1;
    (x0..=x1).any(|x| (z0..=z1).any(|z| is_soft_ground(block(x, y, z))))
}

/// Blocks a body climbs by standing in them: ladders, hoist shafts, and belt lifts so a lift stack is easy to build.
pub(crate) fn climbable(b: BlockId) -> bool {
    b == LADDER || b == LIFT || b == HOIST || b == crate::block::ROPE
}

#[cfg(test)]
mod tests;
