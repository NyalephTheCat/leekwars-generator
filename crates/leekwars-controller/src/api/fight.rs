//! Fight functions (fight functions §7): entity lists, nearest/farthest, play order, fight
//! information, cast-cell searches, movement, bulb templates.

use leekwars_data::{EffectType, EntityType, FightType};
use leekwars_engine::catalog::Attack;
use leekwars_engine::grid::CellId;
use leekwars_engine::map::EntityId;
use leekwars_engine::stat::FightStat;

use super::items::Target;
use super::{Api, Env, Interrupt, Meter, fid};
use crate::search;

/// Fixed cost of a move; the searched-cell charge is billed beyond it.
pub const MOVE_COST: i64 = 500;
/// Fixed cost of a cast-cell search (and the cap of a move's search charge).
pub const FULL_SEARCH_COST: i64 = 38_080;

/// Which list of entities.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    /// Self's team.
    Allies,
    /// Every other team.
    Enemies,
}

/// Filter on life.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Life {
    /// Dead or alive.
    All,
    /// Alive.
    Alive,
    /// Dead.
    Dead,
}

/// What a move goes toward or away from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveGoal {
    /// `moveToward(entity)`.
    Toward(i32),
    /// `moveTowardCell(cell)`.
    TowardCell(i32),
    /// `moveTowardEntities(list)`.
    TowardEntities(Vec<i32>),
    /// `moveTowardCells(list)`.
    TowardCells(Vec<i32>),
    /// `moveTowardLine(c1, c2)`.
    TowardLine(i32, i32),
    /// `moveAwayFrom(entity)`.
    AwayFrom(i32),
    /// `moveAwayFromCell(cell)`.
    AwayFromCell(i32),
    /// `moveAwayFromEntities(list)`.
    AwayFromEntities(Vec<i32>),
    /// `moveAwayFromCells(list)`.
    AwayFromCells(Vec<i32>),
    /// `moveAwayFromLine(c1, c2)`.
    AwayFromLine(i32, i32),
}

impl MoveGoal {
    /// The function's name (for the hook warning).
    pub fn name(&self) -> &'static str {
        match self {
            MoveGoal::Toward(_) => "moveToward",
            MoveGoal::TowardCell(_) => "moveTowardCell",
            MoveGoal::TowardEntities(_) => "moveTowardLeeks",
            MoveGoal::TowardCells(_) => "moveTowardCells",
            MoveGoal::TowardLine(..) => "moveTowardLine",
            MoveGoal::AwayFrom(_) => "moveAwayFrom",
            MoveGoal::AwayFromCell(_) => "moveAwayFromCell",
            MoveGoal::AwayFromEntities(_) => "moveAwayFromEntities",
            MoveGoal::AwayFromCells(_) => "moveAwayFromCells",
            MoveGoal::AwayFromLine(..) => "moveAwayFromLine",
        }
    }
}

/// A bulb template's characteristic ranges, `getBulbStats` key order.
pub const BULB_STATS: [FightStat; 9] = [
    FightStat::Life,
    FightStat::Strength,
    FightStat::Wisdom,
    FightStat::Agility,
    FightStat::Resistance,
    FightStat::Science,
    FightStat::Magic,
    FightStat::Tp,
    FightStat::Mp,
];

impl Api<'_, '_> {
    fn alive(&self, e: EntityId) -> bool {
        self.fight.entity(e).is_alive()
    }

    /// `getAllies`, `getAliveAllies`, `getDeadAllies`, `getEnemies`… in team-list order.
    pub fn entities(&self, side: Side, life: Life) -> Vec<i32> {
        let mine = self.my_team();
        self.fight
            .teams
            .iter()
            .enumerate()
            .filter(|&(t, _)| (t == mine) == (side == Side::Allies))
            .flat_map(|(_, team)| team.members.iter().copied())
            .filter(|&e| match life {
                Life::All => true,
                Life::Alive => self.alive(e),
                Life::Dead => !self.alive(e),
            })
            .map(fid)
            .collect()
    }

    /// `getAlliesLife` / `getEnemiesLife` (masked in `beforeFight`).
    pub fn team_life(&self, side: Side) -> i32 {
        if self.actor.phase == super::Phase::BeforeFight {
            return match side {
                Side::Allies => self.fight.entity(self.actor.me).life,
                Side::Enemies => 0,
            };
        }
        self.entities(side, Life::Alive)
            .into_iter()
            .fold(0i32, |sum, e| {
                sum.wrapping_add(self.fight.entity(EntityId(e as u16)).life)
            })
    }

    /// `getAlliedFlag` / `getEnemyFlag`: capture the flag only.
    pub fn flag(&self, side: Side) -> Option<i32> {
        self.fight.flag_of(self.flag_team(side)).map(fid)
    }

    /// `getAlliedFlagZone` / `getEnemyFlagZone`: the cells of a team's zone.
    pub fn flag_zone(&self, side: Side) -> Vec<i32> {
        self.fight
            .flag_zone(self.flag_team(side))
            .into_iter()
            .map(|c| i32::from(c.0))
            .collect()
    }

    fn flag_team(&self, side: Side) -> usize {
        match side {
            Side::Allies => self.my_team(),
            Side::Enemies => 1 - self.my_team().min(1),
        }
    }

    /// `getAlliedTurret` / `getEnemyTurret`: team fights only, dead or alive.
    pub fn turret(&self, side: Side) -> Option<i32> {
        if self.fight.fight_type != FightType::Team {
            return None;
        }
        self.entities(side, Life::All)
            .into_iter()
            .find(|&e| self.fight.entity(EntityId(e as u16)).kind == EntityType::Turret)
    }

    fn distance2(&self, a: CellId, b: CellId) -> i64 {
        let ((ax, ay), (bx, by)) = (
            search::xy(&self.fight.map, a),
            search::xy(&self.fight.map, b),
        );
        i64::from((ax - bx) * (ax - bx) + (ay - by) * (ay - by))
    }

    /// Nearest or farthest of `candidates` to `cell`, strict improvement (first wins ties).
    fn pick(&self, cell: CellId, candidates: &[i32], farthest: bool) -> Option<i32> {
        let mut best: Option<(i32, i64)> = None;
        for &e in candidates {
            let Some(c) = self.fight.entity(EntityId(e as u16)).cell else {
                continue;
            };
            let d = self.distance2(cell, c);
            let better = match best {
                None => true,
                Some((_, b)) => {
                    if farthest {
                        d > b
                    } else {
                        d < b
                    }
                }
            };
            if better {
                best = Some((e, d));
            }
        }
        best.map(|(e, _)| e)
    }

    /// `getNearestEnemy`, `getFarthestEnemy`, `getNearestAlly`, `getFarthestAlly`: −1 if none.
    pub fn nearest(&self, side: Side, farthest: bool) -> i32 {
        let Some(cell) = self.fight.entity(self.actor.me).cell else {
            return -1;
        };
        let me = fid(self.actor.me);
        let candidates: Vec<i32> = self
            .entities(side, Life::Alive)
            .into_iter()
            .filter(|&e| e != me)
            .collect();
        self.pick(cell, &candidates, farthest).unwrap_or(-1)
    }

    /// `getNearestEnemyTo(entity)` / `getNearestAllyTo(entity)`.
    pub fn nearest_to_entity(&self, side: Side, e: i32) -> Option<i32> {
        let id = self.entity_id(e)?;
        let cell = self.fight.entity(id).cell?;
        let me = fid(self.actor.me);
        let candidates: Vec<i32> = self
            .entities(side, Life::Alive)
            .into_iter()
            .filter(|&x| x != e && (side == Side::Enemies || x != me))
            .collect();
        self.pick(cell, &candidates, false)
    }

    /// `getNearestEnemyToCell(cell)` / `getNearestAllyToCell(cell)`.
    pub fn nearest_to_cell(&self, side: Side, c: i32) -> Option<i32> {
        let cell = self.cell(c)?;
        let me = fid(self.actor.me);
        let candidates: Vec<i32> = self
            .entities(side, Life::Alive)
            .into_iter()
            .filter(|&x| side == Side::Enemies || x != me)
            .collect();
        self.pick(cell, &candidates, false)
    }

    /// `getTurn`.
    pub fn get_turn(&self) -> i32 {
        self.fight.order.turn()
    }

    /// `getNextPlayer` / `getPreviousPlayer`: `None` argument = the order's cursor.
    pub fn neighbour_player(&self, e: Option<i32>, next: bool) -> Option<i32> {
        let order = self.fight.order.entities();
        if order.is_empty() {
            return None;
        }
        let n = order.len();
        let index = match e {
            None => {
                let cursor = self
                    .fight
                    .order
                    .current()
                    .and_then(|c| self.fight.order.index_of(c));
                cursor.unwrap_or(0)
            }
            Some(e) => {
                let id = self.entity_id(e)?;
                self.fight.order.index_of(id)?
            }
        };
        let i = if next {
            (index + 1) % n
        } else {
            (index + n - 1) % n
        };
        Some(fid(order[i]))
    }

    fn ignored_cells(
        &self,
        ignore: Option<&[i32]>,
        meter: &mut dyn Meter,
    ) -> Result<Vec<CellId>, Interrupt> {
        Ok(match ignore {
            Some(list) => {
                meter.charge(list.len() as i64)?;
                list.iter().filter_map(|&c| self.cell(c)).collect()
            }
            None => self.fight.entity(self.actor.me).cell.into_iter().collect(),
        })
    }

    /// `getCellToUse{Weapon,Chip}[OnCell]`: −1 when none. `chip` selects the chip forms'
    /// answer for an empty path; `astar_ignore = false` for `getCellToUseChipOnCell`.
    pub fn cell_to_use(
        &mut self,
        attack: Option<&Attack>,
        target: Target,
        ignore: Option<&[i32]>,
        chip: bool,
        astar_ignore: bool,
        meter: &mut dyn Meter,
    ) -> Result<i32, Interrupt> {
        let Some(attack) = attack else { return Ok(-1) };
        let Some(target) = self.target_cell(target) else {
            return Ok(-1);
        };
        let ignored = self.ignored_cells(ignore, meter)?;
        let possible = search::possible_cast_cells(
            &self.fight.map,
            &search::geometry_of(attack),
            target,
            &ignored,
        );
        let Some(me) = self.fight.entity(self.actor.me).cell else {
            return Ok(-1);
        };
        if possible.is_empty() {
            return Ok(-1);
        }
        if possible.contains(&me) {
            return Ok(i32::from(me.0));
        }
        let mut searched = 0;
        let path = search::astar(
            &self.fight.map,
            me,
            &possible,
            if astar_ignore { &ignored } else { &[] },
            &mut searched,
        );
        self.fight.searched_cells += searched;
        Ok(match path {
            None => -1,
            Some(p) => match p.last() {
                Some(c) => i32::from(c.0),
                None if chip => i32::from(me.0),
                None => -1,
            },
        })
    }

    /// `getCellsToUse{Weapon,Chip}[OnCell]`: `None` when no item, target or own cell.
    pub fn cells_to_use(
        &mut self,
        attack: Option<&Attack>,
        target: Target,
        ignore: Option<&[i32]>,
        meter: &mut dyn Meter,
    ) -> Result<Option<Vec<i32>>, Interrupt> {
        let Some(attack) = attack else {
            return Ok(None);
        };
        let Some(target) = self.target_cell(target) else {
            return Ok(None);
        };
        if self.fight.entity(self.actor.me).cell.is_none() {
            return Ok(None);
        }
        let ignored = self.ignored_cells(ignore, meter)?;
        Ok(Some(
            search::possible_cast_cells(
                &self.fight.map,
                &search::geometry_of(attack),
                target,
                &ignored,
            )
            .into_iter()
            .map(|c| i32::from(c.0))
            .collect(),
        ))
    }

    /// The movement functions (fight functions §7.7). `mp`: `None` or −1 = all available.
    pub fn move_to(
        &mut self,
        goal: &MoveGoal,
        mp: Option<i64>,
        env: &mut dyn Env,
    ) -> Result<i32, Interrupt> {
        if self.deny_in_hook(goal.name(), env)? {
            return Ok(0);
        }
        let mark = self.fight.searched_cells;
        if matches!(goal, MoveGoal::Toward(_)) {
            env.charge(2000)?;
        }
        let used = self.walk(goal, mp, env)?;
        let cells = (self.fight.searched_cells - mark) as i64;
        env.charge((cells * 20 - MOVE_COST).clamp(0, FULL_SEARCH_COST - MOVE_COST))?;
        Ok(used)
    }

    fn walk(
        &mut self,
        goal: &MoveGoal,
        mp: Option<i64>,
        env: &mut dyn Env,
    ) -> Result<i32, Interrupt> {
        let me = self.actor.me;
        let available = self.fight.entity(me).mp();
        let mut pm = match mp {
            None | Some(-1) => available,
            Some(n) => n as i32,
        };
        if pm > available {
            pm = available;
        }
        if pm <= 0 {
            return Ok(0);
        }
        // Oracle: reading each element of a list argument costs C(1).
        if let MoveGoal::TowardEntities(l)
        | MoveGoal::TowardCells(l)
        | MoveGoal::AwayFromEntities(l)
        | MoveGoal::AwayFromCells(l) = goal
        {
            env.charge(l.len() as i64)?;
        }
        let Some(start) = self.fight.entity(me).cell else {
            return Ok(0);
        };
        let mut searched = 0u64;
        let map = &self.fight.map;
        let alive_cells = |list: &[i32]| -> Vec<CellId> {
            list.iter()
                .filter_map(|&e| self.entity_id(e))
                .filter(|&id| self.fight.entity(id).is_alive())
                .filter_map(|id| self.fight.entity(id).cell)
                .collect()
        };
        let valid_cells =
            |list: &[i32]| -> Vec<CellId> { list.iter().filter_map(|&c| self.cell(c)).collect() };
        let truncate = |p: Vec<CellId>| -> Vec<CellId> {
            let n = p.len().min(pm as usize);
            p[..n].to_vec()
        };
        let path: Option<Vec<CellId>> = match goal {
            MoveGoal::Toward(e) => self
                .entity_id(*e)
                .filter(|&id| self.fight.entity(id).is_alive())
                .and_then(|id| self.fight.entity(id).cell)
                .and_then(|c| search::astar(map, start, &[c], &[], &mut searched))
                .map(truncate),
            MoveGoal::TowardCell(c) => self.cell(*c).filter(|&c| c != start).and_then(|c| {
                if map.is_walkable(c) {
                    search::astar(map, start, &[c], &[], &mut searched)
                } else {
                    search::closest_reachable_path(map, start, c, &mut searched)
                }
                .map(truncate)
            }),
            MoveGoal::TowardEntities(list) => {
                let ends = alive_cells(list);
                if ends.is_empty() {
                    None
                } else {
                    search::astar(map, start, &ends, &[], &mut searched).map(truncate)
                }
            }
            MoveGoal::TowardCells(list) => {
                let ends = valid_cells(list);
                if ends.is_empty() {
                    None
                } else {
                    search::astar(map, start, &ends, &[], &mut searched).map(truncate)
                }
            }
            MoveGoal::TowardLine(a, b) => match (self.cell(*a), self.cell(*b)) {
                (Some(a), Some(b)) => search::line_cells(map, a, b)
                    .and_then(|line| search::astar(map, start, &line, &[], &mut searched))
                    .map(truncate),
                _ => None,
            },
            MoveGoal::AwayFrom(e) => self
                .entity_id(*e)
                .and_then(|id| self.fight.entity(id).cell)
                .and_then(|c| search::path_away(map, start, &[c], pm, &mut searched)),
            MoveGoal::AwayFromCell(c) => self
                .cell(*c)
                .and_then(|c| search::path_away(map, start, &[c], pm, &mut searched)),
            MoveGoal::AwayFromEntities(list) => {
                let bad = alive_cells(list);
                if bad.is_empty() {
                    None
                } else {
                    search::path_away(map, start, &bad, pm, &mut searched)
                }
            }
            MoveGoal::AwayFromCells(list) => {
                let bad = valid_cells(list);
                if bad.is_empty() {
                    None
                } else {
                    search::path_away(map, start, &bad, pm, &mut searched)
                }
            }
            MoveGoal::AwayFromLine(a, b) => match (self.cell(*a), self.cell(*b)) {
                (Some(a), Some(b)) => search::line_cells(map, a, b)
                    .and_then(|line| search::path_away(map, start, &line, pm, &mut searched)),
                _ => None,
            },
        };
        self.fight.searched_cells += searched;
        Ok(match path {
            Some(p) => self.fight.move_entity(me, &p, env),
            None => 0,
        })
    }

    /// The summon template of a chip whose first effect is SUMMON.
    pub fn bulb_template(&self, chip: i32) -> Option<&leekwars_engine::catalog::SummonTemplate> {
        if chip <= 0 {
            return None;
        }
        let attack = self.fight.catalog.chip(chip)?;
        let first = attack
            .effects
            .first()
            .filter(|e| e.kind == EffectType::Summon)?;
        self.fight.catalog.summon(first.value1 as i32)
    }

    /// `getBulbChips`.
    pub fn get_bulb_chips(&self, chip: i32) -> Option<Vec<i32>> {
        Some(self.bulb_template(chip)?.chips.clone())
    }

    /// `getBulbStats`: `(stat id, min, max)` in key order.
    pub fn get_bulb_stats(&self, chip: i32) -> Option<Vec<(i32, i32, i32)>> {
        let t = self.bulb_template(chip)?;
        Some(
            BULB_STATS
                .iter()
                .map(|&s| (s as i32, t.min[s], t.max[s]))
                .collect(),
        )
    }
}
