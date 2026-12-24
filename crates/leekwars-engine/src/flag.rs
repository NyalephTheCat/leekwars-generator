//! Capture the flag (Leek Wars 3.07): two invincible flags that only pushes, pulls and swaps move.
//! A team wins as soon as the enemy flag stands in its zone (the cells within [`ZONE_RADIUS`] of
//! its own flag's start cell); a dead leek comes back there [`RESPAWN_TURNS`] turns later with
//! half its life. Observed on 12 real fights (2026-12-24), not from the official source.

use leekwars_data::{EntityType, FightType};
use leekwars_fightlog::Action;

use crate::fight::Fight;
use crate::grid::CellId;
use crate::map::EntityId;

/// `FIGHT_TYPE_CAPTURE_FLAG`.
pub const CAPTURE_FLAG: FightType = FightType::Other(8);
/// `ENTITY_FLAG`.
pub const FLAG: EntityType = EntityType::Other(7);
/// Start cells of the flags, by engine team.
pub const HOMES: [CellId; 2] = [CellId(317), CellId(295)];
/// Radius of a zone, in cells.
pub const ZONE_RADIUS: u32 = 2;
/// Turns between a leek's death and its return.
pub const RESPAWN_TURNS: i32 = 3;

impl Fight<'_> {
    /// The flag of a team.
    pub fn flag_of(&self, team: usize) -> Option<EntityId> {
        self.teams
            .get(team)?
            .members
            .iter()
            .copied()
            .find(|&m| self.entity(m).kind == FLAG)
    }

    /// The cells of a team's zone (empty outside capture the flag).
    pub fn flag_zone(&self, team: usize) -> Vec<CellId> {
        if self.fight_type != CAPTURE_FLAG || team > 1 {
            return Vec::new();
        }
        let grid = self.map.grid();
        grid.cells()
            .filter(|&c| grid.distance(c, HOMES[team]) <= ZONE_RADIUS)
            .collect()
    }

    /// Ends the fight when a flag stands in the other team's zone.
    pub(crate) fn check_capture(&mut self) {
        if self.fight_type != CAPTURE_FLAG || self.captured.is_some() {
            return;
        }
        for (team, &home) in HOMES.iter().enumerate() {
            let cell = self.flag_of(1 - team).and_then(|f| self.entity(f).cell);
            if cell.is_some_and(|c| self.map.grid().distance(c, home) <= ZONE_RADIUS) {
                self.captured = Some(team);
            }
        }
    }

    /// Brings back the leeks dead for [`RESPAWN_TURNS`] turns, on the free cell nearest home.
    pub(crate) fn respawn(&mut self, turn: i32) {
        let due: Vec<EntityId> = self
            .fallen
            .iter()
            .filter(|&&(_, t)| t + RESPAWN_TURNS <= turn)
            .map(|&(e, _)| e)
            .collect();
        self.fallen.retain(|&(_, t)| t + RESPAWN_TURNS > turn);
        for id in due {
            if self.entity(id).is_alive() {
                continue;
            }
            let home = HOMES[self.entity(id).team.min(1)];
            let grid = self.map.grid();
            let Some(cell) = grid
                .cells()
                .filter(|&c| self.map.is_available(c))
                .min_by_key(|&c| grid.distance(c, home))
            else {
                continue;
            };
            let index = self
                .initial_order
                .iter()
                .skip_while(|&&e| e != id)
                .skip(1)
                .find(|&&e| self.entity(e).is_alive())
                .and_then(|&e| self.order.index_of(e))
                .unwrap_or(self.order.entities().len());
            self.order.insert_at(index, id);
            let entity = self.entity_mut(id);
            entity.life = (entity.max_life / 2).max(1);
            entity.used_tp = 0;
            entity.used_mp = 0;
            entity.item_uses.clear();
            entity.cell = Some(cell);
            let (life, max_life) = (entity.life, entity.max_life);
            self.map.place(id, cell);
            let fid = i32::from(id.0);
            self.log(Action::Resurrection {
                caster: fid,
                target: fid,
                cell: i32::from(cell.0),
                life: life.into(),
                max_life: max_life.into(),
            });
        }
    }
}
