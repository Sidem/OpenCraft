//! Building ghosts from the pack with one key (the local player's hands, presentation only). A tap of X builds the ghost
//! under the crosshair (in or out of ghost mode), or the nearest one when none is. Holding it builds everything within
//! [`REACH`], piece by piece and faster the longer it is held: the lowest first, nearest first, with whatever the pack
//! has, selected or not (`Action::BuildGhost`, `ghosts/build.rs`). Pieces in the player's own way wait until they step
//! aside; what the core did not build (a torch before its wall) is tried again after [`RETRY`].
//!
//! The aimed ghost is found by a ray through the cells each ghost covers, nearest first and not behind the block the
//! crosshair is on, so a ghost standing in the air (a belt, a pole) is aimed at as it looks. Whether it can be built
//! (free cells, ground under a pole) is the core's call, as for a drone. Never touches the core directly.

use crate::action::Action;
use crate::block::{self, AIR};
use crate::factory::pole_mount;
use crate::ghosts::Ghost;
use crate::item::{self, ItemId};
use crate::math::{IVec3, Vec3};
use crate::{sound, Game};

/// How far held X builds, in blocks from the eye.
const REACH: f64 = 16.0;
/// Ticks X is held before it builds more than the aimed ghost.
const HOLD: u32 = 15;
/// Ticks between pieces at first and at full speed, and how many pieces it takes to get there. From then on several go up
/// at a time (one more per [`RAMP`]), which costs a big factory no more than one: its belts are linked once a tick.
const SLOW: u32 = 7;
const FAST: u32 = 3;
const RAMP: u32 = 12;
const MOST: u32 = 6;
/// Ticks until a piece that was not built is tried again.
const RETRY: u64 = 60;

/// X held down.
#[derive(Default)]
pub(crate) struct Builder {
    pub held: bool,
    ticks: u32,
    wait: u32,
    /// Pieces sent since X went down.
    pub sent: u32,
    /// The pieces sent lately and when.
    tried: Vec<(IVec3, u64)>,
}

/// What came of looking for the next ghost to build.
enum Next {
    Sent,
    /// Only pieces that can't go up yet are left.
    Waiting,
    Lacking(ItemId),
    Done,
}

impl Game {
    /// X, told each frame.
    pub(crate) fn hold_build(&mut self, on: bool) {
        if on != self.builder.held {
            self.builder = Builder { held: on, ..Default::default() };
        }
    }

    /// A press of X: builds the aimed ghost, else the nearest. Returns a line for the player when nothing can be tried
    /// ("" when the build was queued).
    pub(crate) fn build_aimed_ghost(&mut self) -> String {
        let aimed = self.aimed_ghost().and_then(|at| self.sim.ghosts.covering(at).copied());
        let Some(g) = aimed else {
            return match self.build_next() {
                Next::Lacking(i) => format!("You have no {}", item::name(i)),
                Next::Done => "No ghosts in reach".into(),
                Next::Sent | Next::Waiting => String::new(),
            };
        };
        if !self.carries_for(&g) {
            return format!("You have no {} for that ghost", item::name(g.item()));
        }
        if let Some(why) = self.refuses(&g) {
            self.sounds.push(sound::DENIED, 0, Vec3::new(0.0, -0.4, 0.0), 0.8);
            return why.into();
        }
        self.act(Action::BuildGhost { pos: g.pos });
        String::new()
    }

    /// Why `g` can't go up now, as far as the loaded world knows (the core checks again).
    fn refuses(&self, g: &Ghost) -> Option<&'static str> {
        let solid = |c| self.sim.world.get_block(c).is_some_and(|b| block::SOLID[b as usize]);
        let hangs_on = self.sim.ghosts.plan_for(g.pos, g.block).and_then(|p| p.1).filter(|_| g.block != block::MINER);
        if g.cells().iter().any(|&c| self.body_blocks(g.block, c)) {
            Some("You are standing in the way: step aside")
        } else if !self.clear_for(g) {
            Some("Something stands in the way")
        } else if hangs_on.is_some_and(|c| self.sim.ghosts.covering(c).is_some_and(|w| w.block != AIR)) {
            Some("Build the wall it hangs on first")
        } else if g.block == block::POLE && !pole_mount::is_held_up(solid, g.pos) {
            Some("A pole needs ground under it or a wall beside it")
        } else {
            None
        }
    }

    /// Once a tick while X is held: the next piece, when it is time.
    pub(crate) fn update_building(&mut self) {
        let b = &mut self.builder;
        if !b.held {
            return;
        }
        b.ticks += 1;
        if b.ticks < HOLD || b.wait > 0 {
            b.wait = b.wait.saturating_sub(1);
            return;
        }
        b.wait = SLOW - (SLOW - FAST) * b.sent.min(RAMP) / RAMP;
        let at_once = (self.builder.sent / RAMP).clamp(1, MOST);
        let left = (0..at_once).map(|_| self.build_next()).find(|n| !matches!(n, Next::Sent));
        // Everything in reach stands: a sound says so, once.
        if matches!(left, Some(Next::Done)) && self.builder.sent > 1 {
            self.builder.sent = 0;
            self.sounds.push(sound::ALL_BUILT, 0, Vec3::new(0.0, -0.4, 0.0), 1.0);
        }
    }

    /// Builds the next ghost within reach: the lowest, then the nearest.
    fn build_next(&mut self) -> Next {
        let (eye, now) = (self.body().eye(), self.sim.tick);
        self.builder.tried.retain(|t| t.1 + RETRY > now);
        let mut best: Option<((i32, f64), IVec3)> = None;
        let mut none = Next::Done;
        for g in self.sim.ghosts.iter().filter(|g| g.block != AIR) {
            let far = (g.pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - eye).length();
            let key = (g.pos.y, far);
            if far > REACH || best.is_some_and(|b| b.0 <= key) {
                continue;
            }
            if !self.carries_for(g) {
                none = Next::Lacking(g.item());
            } else if self.builder.tried.iter().any(|t| t.0 == g.pos) || !self.clear_for(g) {
                if matches!(none, Next::Done) {
                    none = Next::Waiting;
                }
            } else {
                best = Some((key, g.pos));
            }
        }
        let Some((_, pos)) = best else { return none };
        self.builder.tried.push((pos, now));
        self.builder.sent += 1;
        self.act(Action::BuildGhost { pos });
        Next::Sent
    }

    fn carries_for(&self, g: &Ghost) -> bool {
        self.sim.ghosts.items_for(g).iter().any(|&i| self.inventory().count(i) > 0)
    }

    /// Whether nothing stands where `g` goes, the player included.
    fn clear_for(&self, g: &Ghost) -> bool {
        let dock = crate::factory::is_dock(g.block);
        (dock || self.spot_for(g) == crate::blueprint::stamp::Spot::Free)
            && !g.cells().iter().any(|&c| self.body_blocks(g.block, c))
    }

    /// The anchor of the nearest build ghost the crosshair is on within reach, if any.
    pub(crate) fn aimed_ghost(&self) -> Option<IVec3> {
        let eye = self.body().eye();
        let dir = self.body().look_dir();
        let origin = self.third_person.aim_eye(eye, dir);
        let reach = self.reach() + (origin - eye).length();
        // A ghost behind the block the crosshair is on is out of sight.
        let wall = self.target.map_or(reach, |h| (h.block.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - origin).length());
        let mut best: Option<(f64, IVec3)> = None;
        for g in self.sim.ghosts.iter().filter(|g| g.block != crate::block::AIR) {
            if (g.pos.as_vec3() - origin).length() > reach + 6.0 {
                continue;
            }
            for c in g.cells() {
                let hit = ray_cell(origin, dir, c).filter(|&t| t <= reach.min(wall));
                if let Some(t) = hit.filter(|&t| best.is_none_or(|(b, _)| t < b)) {
                    best = Some((t, g.pos));
                }
            }
        }
        best.map(|b| b.1)
    }
}

/// Where a ray from `origin` along `dir` first enters the unit cell `cell` (0 if it starts inside), if it does.
fn ray_cell(origin: Vec3, dir: Vec3, cell: IVec3) -> Option<f64> {
    let (lo, hi) = (cell.as_vec3(), cell.as_vec3() + Vec3::new(1.0, 1.0, 1.0));
    let (mut near, mut far) = (0.0_f64, f64::MAX);
    for (o, d, l, h) in [(origin.x, dir.x, lo.x, hi.x), (origin.y, dir.y, lo.y, hi.y), (origin.z, dir.z, lo.z, hi.z)] {
        if d.abs() < 1e-12 {
            if o < l || o > h {
                return None;
            }
            continue;
        }
        let (a, b) = ((l - o) / d, (h - o) / d);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some(near)
}

#[cfg(test)]
mod tests;
