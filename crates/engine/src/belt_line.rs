//! Laying belts in lines, part of the local player's hands (`interaction.rs`). With a belt selected,
//! holding the use button on a surface starts a line at the cell in front of that face; the pointer
//! (up to `LINE_REACH` away) sets the far end; releasing builds it, a few cells per tick, as ordinary
//! `PlaceBlock` actions, so the core, co-op and saves see plain placements. A left click cancels.
//!
//! The path ([`plan`]) runs along the longer horizontal axis first and turns once. It follows the
//! ground one block up or down at a time; the factory turns those steps into ramps by itself
//! (`factory::belt_shape::derive_slopes`). It stops before anything in the way, so a line ending at a
//! machine feeds it. Planning reads the loaded world (the render cache), never core state. Where something
//! is in the way (a belt, a machine, a wall) the line dives under it with an underpass pair, if one can
//! cover the width (`pass.rs`: which underpass, what the inventory pays for, the red marks).
//!
//! With upgrade kits selected the same drag upgrades belts instead (`factory/upgrades.rs`): the path
//! ([`plan_upgrade`]) follows existing belts, the cells are the belts one tier below the kit, and
//! releasing sends `Upgrade` actions as far as the kits last. Shift-clicking a belt upgrades every belt
//! joined to it of the same tier, underpass pairs included (`Factory::belt_chain`). Clicking another tiered
//! machine (a miner) with kits upgrades it at once. Each `Upgrade` names the kit's tier, so a held button
//! (the host sends `using` every frame) never climbs past it with other kits. Before the click, `upgrade_aim.rs` outlines what the kit would upgrade.
//!
//! Belts and kits are paid for from the whole inventory, not just the held stack: a line takes belts from
//! the held stack first, then from the other stacks (each placement names the slot it comes from).
//!
//! With Auto-Routing researched, a line whose pointer rests on a machine routes itself there (`route.rs`: an A* over
//! the voxels, round walls and over steps), and in ghost mode (B) a dragged line is planted as ghosts for drones.
//!
//! A cliff more than a block high is climbed on Belt Lifts, or gone down on them towards a lower end, as far as the
//! lifts in the inventory last (`path.rs`).
//!
//! To change the path: `plan` / `plan_upgrade` (`path.rs`), or a route (`route.rs`). The preview: ghost belts (`preview.rs`) and the
//! host's outline boxes and label (`api/hud.rs` `line_cells`, `line_label`), in the kit's colour when
//! upgrading.

use crate::action::Action;
use crate::block::{self, BlockId, BELT, FAST_BELT, LIFT, POWER_BELT, RAMP_DOWN, RAMP_UP, UNDERPASS_IN};
use crate::factory::{self, tiers, upgrades, Shape};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::raycast::{raycast, RayHit};
use crate::research::Unlock;
use crate::upgrade_aim::{Aim, MAX_CHAIN};
use crate::Game;

#[cfg(test)]
pub use path::plan;
pub use path::plan_upgrade;

/// The longest line one drag builds, in cells.
pub const MAX_LINE: usize = 64;
/// How far away the pointer can set the line's end.
const LINE_REACH: f64 = 48.0;
/// Cells placed per tick while a line is built (fast, but the placing sounds don't all land at once).
const BUILD_PER_TICK: usize = 3;
/// Ticks RMB must be held before a 1-cell aim jitter turns a single belt click into a drag.
const DRAG_HOLD_TICKS: u8 = 8;
/// Look-angle sweep (radians) that enters drag mode immediately when aiming >= 2 cells away.
const DRAG_SWEEP_RAD: f64 = 0.06;
const UP: IVec3 = IVec3::new(0, 1, 0);

/// What a planned cell is: a belt, or one end of a tunnel under an obstacle (`pass.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Belt,
    /// The underpass that dives in, with the blocks it passes under.
    Entry(u8),
    Exit,
    /// A Belt Lift up or down a cliff (`path.rs`; its shape says which way).
    Lift,
}

/// One cell of a planned line: where, which way it runs, and how it will slope. An underpass has its
/// `tier` (which one of the family) and is `short` when the inventory has no pair of it to place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LineCell {
    pub pos: IVec3,
    pub dir: u8,
    pub shape: Shape,
    pub piece: Piece,
    pub tier: u8,
    pub short: bool,
}

impl LineCell {
    pub fn belt(pos: IVec3, dir: u8, shape: Shape) -> LineCell {
        LineCell { pos, dir, shape, piece: Piece::Belt, tier: 0, short: false }
    }

    /// The facing byte passed to `PlaceBlock` / `PlaceGhost` (`LIFT_DROP` set on downward lifts).
    pub(super) fn build_facing(&self) -> u8 {
        if self.piece == Piece::Lift && self.shape == Shape::Drop {
            (self.dir % 4) | factory::LIFT_DROP
        } else {
            self.dir
        }
    }
}

/// One placement (or upgrade) of a line being built: the cell, the way it runs, the item it uses and the
/// inventory slot that item comes from.
#[derive(Clone, Copy)]
struct Build {
    pos: IVec3,
    dir: u8,
    item: ItemId,
    slot: u8,
    pass: Option<(IVec3, u8)>,
}

/// What auto-routing (`route.rs`) made of the dragged line.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route {
    /// The pointer is not on a machine, or Auto-Routing is not researched: the plain path.
    #[default]
    Off,
    Found,
    /// The pointer is on a machine and no route reaches it.
    Blocked,
}

/// A line being dragged out, or being built.
#[derive(Default)]
pub struct BeltLine {
    /// The cell the drag started in, and the direction a single click lays a belt.
    start: Option<(IVec3, u8)>,
    pass_mark: Option<(IVec3, u8)>,
    /// Horizontal wall direction clicked to start the drag (if any), to mount vertical lift columns flush against it.
    start_wall: Option<u8>,
    /// Ticks held since `start` was set, initial `(yaw, pitch)`, and whether the click has become a drag.
    hold_ticks: u8,
    start_look: (f64, f64),
    dragging: bool,
    pub cells: Vec<LineCell>,
    /// Placements still to send (the next one last), and the item their slots must hold.
    building: Vec<Build>,
    /// The kit an upgrade line spends.
    build_item: ItemId,
    /// Where the line was stopped by something too wide to go under (red in the preview).
    pub blocked: Option<IVec3>,
    /// The cells being built are upgrades (kits), not placements.
    upgrading: bool,
    /// The cells being built are ghosts (ghost mode), not blocks.
    ghosting: bool,
    pub route: Route,
    /// What a held kit would upgrade at the crosshair (`upgrade_aim.rs`); empty while dragging.
    pub aim: Aim,
}

/// Whether block `b` is a belt (`FAST_BELT` is a legacy block of old worlds).
pub(crate) fn is_belt(b: BlockId) -> bool {
    matches!(b, BELT | FAST_BELT | RAMP_UP | RAMP_DOWN)
}

impl Game {
    /// Runs the line tool for one tick. True while it owns the use button (a belt is selected and the
    /// button went down on a surface, or a line is being built).
    pub(crate) fn update_belt_line(&mut self) -> bool {
        self.line.aim = Aim::default();
        if self.line.start.is_none() {
            self.line.blocked = None;
            self.line.route = Route::Off;
        }
        if self.send_line_placements() {
            return true;
        }
        let stack = self.inventory().selected_stack();
        let kit = upgrades::kit_tier(stack.item).filter(|_| !stack.is_empty());
        if kit.is_none() && (!stack.item.places().is_some_and(is_belt) || stack.is_empty()) {
            self.line.start = None;
            self.line.cells.clear();
            return false;
        }
        if kit.is_some() && self.line.start.is_none() {
            self.line.aim = self.upgrade_aim(stack.item);
        }
        match (self.line.start, self.using) {
            (None, false) => false,
            (None, true) => match kit {
                Some(tier) => self.start_upgrade(tier),
                None => self.start_line(),
            },
            (Some(_), _) if self.mining => {
                self.cancel_belt_line();
                true
            }
            (Some((start, facing)), true) => {
                self.line.hold_ticks = self.line.hold_ticks.saturating_add(1);
                let end = self.line_end(start).unwrap_or_else(|| self.line.cells.last().map_or(start, |c| c.pos));
                if !self.line.dragging {
                    let dist = (end.x - start.x).abs() + (end.y - start.y).abs() + (end.z - start.z).abs();
                    let dyaw = (self.body().yaw - self.line.start_look.0).rem_euclid(std::f64::consts::TAU);
                    let moved =
                        dyaw.min(std::f64::consts::TAU - dyaw) + (self.body().pitch - self.line.start_look.1).abs();
                    if self.line.hold_ticks >= DRAG_HOLD_TICKS || (dist >= 2 && moved >= DRAG_SWEEP_RAD) {
                        self.line.dragging = true;
                    }
                }
                if self.line.dragging {
                    self.line.cells = match kit {
                        Some(tier) => {
                            let belt_tier = |p| {
                                self.sim
                                    .factory
                                    .tiered_at(p)
                                    .filter(|t| matches!(t.0, BELT | LIFT | UNDERPASS_IN | POWER_BELT))
                                    .map(|t| t.1)
                            };
                            plan_upgrade(belt_tier, start, end, tier - 1)
                        }
                        None => match self.auto_route_known().then(|| self.plan_route(start, end)).flatten() {
                            Some(route) => {
                                (self.line.route, self.line.blocked) = (Route::Found, None);
                                route.unwrap_or_else(|| {
                                    (self.line.route, self.line.blocked) = (Route::Blocked, Some(end));
                                    Vec::new()
                                })
                            }
                            None => {
                                let lifts = self.stocked_lifts(stack.item);
                                let belt_dir = |p| self.sim.factory.flat_out_dir(p);
                                let lift_at = |p| self.sim.factory.lift_at(p);
                                let ctx = path::Context {
                                    start_wall: self.line.start_wall,
                                    belt_dir: &belt_dir,
                                    lift_at: &lift_at,
                                };
                                let (cells, blocked) =
                                    path::plan_with(|p| self.sim.world.get_block(p), &ctx, start, end, facing, lifts);
                                (self.line.route, self.line.blocked) = (Route::Off, blocked);
                                cells
                            }
                        },
                    };
                    self.assign_passes();
                }
                self.bend_line_start();
                true
            }
            (Some(_), false) => {
                self.line.start = None;
                self.line.start_wall = None;
                self.line.dragging = false;
                self.line.hold_ticks = 0;
                self.line.route = Route::Off;
                self.held_bend = factory::BEND_STRAIGHT; // the bend was for this line only
                let cells = std::mem::take(&mut self.line.cells);
                if self.ghost_mode && kit.is_none() {
                    self.queue_ghosts(&cells);
                } else {
                    self.queue_build(&cells, kit.is_some());
                }
                true
            }
        }
    }

    /// Queues `cells` to be built, as far as the inventory pays for (`line_budget`): belts placed from the
    /// held stack and then the other stacks (underpasses from their own stacks, left out when there is no
    /// pair), or, with `upgrading`, upgrades paid with kits.
    pub(crate) fn queue_build(&mut self, cells: &[LineCell], upgrading: bool) {
        let item = self.inventory().selected_stack().item;
        let mut queue = Vec::with_capacity(cells.len());
        if upgrading {
            // As far as the kits go, nearest first: an underpass takes more than a belt.
            let (slot, have, budget) =
                (self.inventory().selected as u8, self.inventory().count(item), self.line_budget());
            let mut spent = 0;
            let mut seen = Vec::new();
            for c in cells.iter().take(budget) {
                let key = self.sim.factory.upgrade_key(c.pos);
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                spent += self.sim.factory.upgrade_kits([c.pos]);
                if spent > have {
                    break;
                }
                queue.push(Build { pos: c.pos, dir: c.dir, item, slot, pass: None });
            }
        } else {
            let mut sim_inv = self.inventory().clone();
            for (i, (c, paid)) in cells.iter().zip(pass::affordable(cells, self.line_budget())).enumerate() {
                if !paid || c.piece == Piece::Exit {
                    continue;
                }
                let pass = pass::exit_for(cells, i);
                if matches!(c.piece, Piece::Entry(_)) && pass.is_none() {
                    continue;
                }
                let it = c.item(item);
                if let Some(slot) = take_simulated_slot(&mut sim_inv, it) {
                    queue.push(Build { pos: c.pos, dir: c.build_facing(), item: it, slot, pass });
                }
            }
        }
        queue.reverse();
        self.line.upgrading = upgrading;
        self.line.ghosting = false;
        self.line.build_item = item;
        self.line.building = queue;
    }

    /// Drops the line being dragged (the pointer was freed, or a left click).
    pub(crate) fn cancel_belt_line(&mut self) {
        self.held_bend = factory::BEND_STRAIGHT;
        self.line.start = None;
        self.line.pass_mark = None;
        self.line.start_wall = None;
        self.line.dragging = false;
        self.line.hold_ticks = 0;
        self.line.route = Route::Off;
        self.line.cells.clear();
    }

    /// Cells the inventory pays for (none while research locks the kit's upgrade): all the belts of the
    /// held kind it holds, or the belt upgrades all the held kits cover.
    pub(crate) fn line_budget(&self) -> usize {
        let held = self.inventory().selected_stack().item;
        match upgrades::kit_tier(held) {
            None if self.ghost_mode => usize::MAX / 2, // ghosts cost nothing
            Some(tier) if !self.sim.factory.research.has(Unlock::Upgrade(BELT, tier)) => 0,
            Some(_) => {
                let per = tiers::family(BELT).map_or(1, |f| f.kits);
                (self.inventory().count(held) / per) as usize
            }
            None => self.inventory().count(held) as usize,
        }
    }

    /// With kits: start an upgrade line at the targeted belt, or upgrade another tiered machine at once.
    fn start_upgrade(&mut self, tier: u8) -> bool {
        let Some(hit) = self.target else { return false };
        match self.sim.factory.tiered_at(hit.block) {
            Some((BELT | LIFT | UNDERPASS_IN | POWER_BELT, t)) if t + 1 == tier && self.body().input.sprint => {
                // Shift: the whole line of belts joined to this one, lifts and underpasses included.
                let chain = self.sim.factory.belt_chain(hit.block, MAX_CHAIN);
                let cells: Vec<_> = chain.iter().map(|&pos| LineCell::belt(pos, 0, Shape::Flat)).collect();
                self.queue_build(&cells, true);
                self.using = false;
            }
            Some((BELT | LIFT | UNDERPASS_IN | POWER_BELT, t)) => {
                self.line.start = Some((hit.block, 0));
                self.line.hold_ticks = 0;
                self.line.dragging = false;
                self.line.start_look = (self.body().yaw, self.body().pitch);
                let cell = LineCell::belt(hit.block, 0, Shape::Flat);
                self.line.cells = if t + 1 == tier { vec![cell] } else { Vec::new() };
            }
            Some(_) => {
                self.act(Action::Upgrade { pos: hit.block, tier });
                self.using = false;
            }
            None => return false,
        }
        true
    }

    /// The use button went down: start a line at the cell in front of the targeted face. Boxes and
    /// machine panels keep their right-click (unless crouching).
    fn start_line(&mut self) -> bool {
        let Some(hit) = self.target else { return false };
        let machine = factory::machine(hit.id).is_some_and(|m| m.panel || m.slots > 0);
        if (machine && !self.body().input.crouch) || hit.normal == IVec3::ZERO {
            return false;
        }
        let start = hit.block + hit.normal;
        if self.sim.world.get_block(start).is_some_and(block::replaceable) {
            let facing = factory::dir_from_yaw(self.body().yaw);
            self.line.start = Some((start, facing));
            self.line.start_wall = (0..4u8).find(|&d| factory::DIRS[d as usize] == IVec3::ZERO - hit.normal);
            self.line.hold_ticks = 0;
            self.line.dragging = false;
            self.line.start_look = (self.body().yaw, self.body().pitch);
            self.line.cells = vec![LineCell::belt(start, facing, Shape::Flat)];
            self.bend_line_start();
        }
        true
    }

    /// The cell the pointer picks as the line's end: in front of the face it points at, or where it
    /// crosses the start's level when it points at the sky.
    fn line_end(&self, start: IVec3) -> Option<IVec3> {
        let (eye, dir) = (self.body().eye(), self.body().look_dir());
        if let Some(hit) = self.line_hit() {
            return (hit.normal != IVec3::ZERO).then_some(hit.block + hit.normal);
        }
        let t = (start.y as f64 + 0.5 - eye.y) / dir.y;
        (dir.y < -1e-3 && t < LINE_REACH).then(|| (eye + dir * t).floor())
    }

    /// The block the pointer rests on, up to `LINE_REACH` away (ignoring a ladder or lift the body stands in).
    fn line_hit(&self) -> Option<RayHit> {
        let (eye, world) = (self.body().eye(), &self.sim.world);
        let (feet, head) = (self.body().pos.floor(), eye.floor());
        let inside = |p: IVec3| p.x == feet.x && p.z == feet.z && p.y >= feet.y && p.y <= head.y;
        raycast(eye, self.body().look_dir(), LINE_REACH, |p| {
            world.get_block(p).filter(|&b| !block::replaceable(b) && !(inside(p) && crate::player::climbable(b)))
        })
    }

    /// Sends the next few placements of a line being built. False when there are none. Stops if a slot
    /// no longer holds the belts it was to give (or the kits ran out).
    fn send_line_placements(&mut self) -> bool {
        if self.line.building.is_empty() {
            return false;
        }
        // Simulate `consume_slot` (including hotbar auto-refill) across the batch sent this tick so a stack
        // boundary mid-tick never sends two placements to a slot that empties on the first one.
        let mut sim_inv = self.inventory().clone();
        for _ in 0..BUILD_PER_TICK {
            let Some(Build { pos, dir, item, slot, pass }) = self.line.building.last().copied() else { break };
            let live_slot = if self.line.upgrading {
                (sim_inv.count(item) > 0).then_some(slot)
            } else if self.line.ghosting {
                let has = |s: usize| sim_inv.slots[s].item == item && !sim_inv.slots[s].is_empty();
                has(slot as usize)
                    .then_some(slot)
                    .or_else(|| {
                        (sim_inv.selected < crate::inventory::HOTBAR_SLOTS && has(sim_inv.selected))
                            .then_some(sim_inv.selected as u8)
                    })
                    .or_else(|| (0..sim_inv.capacity()).find(|&s| has(s)).map(|s| s as u8))
            } else {
                take_simulated_slot_prefer(&mut sim_inv, item, slot as usize)
            };
            let Some(slot) = live_slot else {
                self.line.building.clear();
                return false;
            };
            self.line.building.pop();
            if self.line.upgrading {
                let Some(tier) = upgrades::kit_tier(item) else { continue };
                self.act(Action::Upgrade { pos, tier });
            } else if let Some((exit, exit_facing)) = pass {
                let plan = factory::PassPlan { entry: pos, exit, slot, facing: dir, exit_facing };
                if self.line.ghosting {
                    self.queue_pass_ghosts(plan);
                } else {
                    self.act(Action::PlacePass(plan));
                }
            } else if self.line.ghosting {
                self.act(Action::PlaceGhost { pos, slot, facing: dir });
            } else {
                self.act(Action::PlaceBlock { pos, slot, facing: dir, against: pos - UP });
            }
        }
        true
    }
}

/// Picks a slot holding `item` (selected first, then slot order) and simulates `consume_slot` (with hotbar
/// auto-refill) so multi-tick line placements target the exact slots the core will see at execution time.
fn take_simulated_slot(inv: &mut crate::inventory::Inventory, item: ItemId) -> Option<u8> {
    take_simulated_slot_prefer(inv, item, inv.selected)
}

/// Like [`take_simulated_slot`], preferring `preferred` first, then `inv.selected`, then any matching slot.
fn take_simulated_slot_prefer(inv: &mut crate::inventory::Inventory, item: ItemId, preferred: usize) -> Option<u8> {
    let has = |s: usize| s < inv.capacity() && inv.slots[s].item == item && !inv.slots[s].is_empty();
    let slot = if has(preferred) {
        preferred
    } else if inv.selected < crate::inventory::HOTBAR_SLOTS && has(inv.selected) {
        inv.selected
    } else {
        (0..inv.capacity()).find(|&s| has(s))?
    };
    inv.consume_slot(slot, 1)?;
    Some(slot as u8)
}

mod pair;
mod pass;
mod path;
mod preview;
mod route;
#[cfg(test)]
mod tests;
