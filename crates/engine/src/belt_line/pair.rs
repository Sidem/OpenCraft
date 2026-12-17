//! Two-click underpass tool. The first click is a local preview only; the second sends the whole pair.
use crate::action::Action;
use crate::block::UNDERPASS_IN;
use crate::factory::{self, tiers, PassPlan, Setup, Shape};
use crate::math::IVec3;
use crate::Game;

use super::{LineCell, Piece};

impl Game {
    pub(crate) fn update_pass_pair(&mut self) -> bool {
        if self.ghost_mode && self.library.held.is_some() {
            if self.line.pass_mark.is_some() {
                self.cancel_belt_line();
            }
            return false;
        }
        let held = self.inventory().selected_stack();
        let Some((UNDERPASS_IN, tier)) = tiers::placed_by(held.item).filter(|_| !held.is_empty()) else {
            if self.line.pass_mark.is_some() {
                self.cancel_belt_line();
            }
            return false;
        };
        if self.mining {
            self.cancel_belt_line();
            return true;
        }
        let free = |p| {
            self.sim.world.get_block(p).is_some_and(|b| factory::cell_free_for(UNDERPASS_IN, b))
                && !self.sim.factory.has_machine_at(p)
                && !self.body_blocks(UNDERPASS_IN, p)
        };
        if let Some((entry, facing)) = self.line.pass_mark {
            let aim = self.line_end(entry);
            let dir = factory::DIRS[facing as usize];
            let exit = aim.map(|p| {
                let off = p - entry;
                let k = off.x * dir.x + off.z * dir.z;
                entry + IVec3::new(dir.x * k, 0, dir.z * k)
            });
            let slot = self.inventory().selected as u8;
            let plan = exit.map(|exit| PassPlan { entry, exit, slot, facing, exit_facing: facing });
            let valid = plan.is_some_and(|p| factory::pass_fits(&p, tier) && free(p.entry) && free(p.exit));
            self.line.cells = vec![LineCell {
                pos: entry,
                dir: facing,
                shape: Shape::Entry,
                piece: Piece::Entry(0),
                tier,
                short: !valid,
            }];
            if let Some(exit) = exit.filter(|&p| p != entry) {
                self.line.cells.push(LineCell {
                    pos: exit,
                    dir: facing,
                    shape: Shape::Exit,
                    piece: Piece::Exit,
                    tier,
                    short: !valid,
                });
            }
            if self.using {
                if let Some(p) = plan.filter(|_| valid) {
                    if self.ghost_mode {
                        self.queue_pass_ghosts(p);
                    } else {
                        self.act(Action::PlacePass(p));
                    }
                }
                self.cancel_belt_line();
                self.spend_use();
            }
            return true;
        }
        if self.using {
            if let Some(hit) = self.target {
                let entry = hit.block + hit.normal;
                if hit.normal != IVec3::ZERO && free(entry) {
                    let facing = factory::dir_from_yaw(self.body().yaw);
                    self.line.pass_mark = Some((entry, facing));
                    self.line.cells = vec![LineCell {
                        pos: entry,
                        dir: facing,
                        shape: Shape::Entry,
                        piece: Piece::Entry(0),
                        tier,
                        short: false,
                    }];
                }
            }
            self.spend_use();
        }
        true
    }

    pub(crate) fn pass_label(&self) -> Option<String> {
        let held = self.inventory().selected_stack();
        let (UNDERPASS_IN, tier) = tiers::placed_by(held.item).filter(|_| !held.is_empty())? else { return None };
        let label = if self.line.pass_mark.is_some() {
            format!("Underpass — place the exit, up to {} blocks ahead\nRMB: place pair / cancel if blocked · LMB or Esc: cancel", factory::pass_span(tier) + 1)
        } else {
            "Underpass — mark the entry\nRMB: mark entry".to_string()
        };
        Some(label)
    }

    pub(super) fn queue_pass_ghosts(&mut self, p: PassPlan) {
        self.act(Action::PlaceGhost { pos: p.entry, slot: p.slot, facing: p.facing });
        self.act(Action::PlaceGhost { pos: p.exit, slot: p.slot, facing: p.exit_facing });
        self.act(Action::SetGhost { pos: p.entry, setup: Setup::PassTo(p.exit - p.entry) });
    }
}
