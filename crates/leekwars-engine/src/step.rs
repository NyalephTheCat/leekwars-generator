//! The step API: a turn's choices as values, for search and learning (`docs/step.md`).
//!
//! - [`Action`]: one choice of the entity whose turn it is — move along a path, equip a
//!   weapon, use the weapon or a chip on a cell (summon chips summon), resurrect, end the turn;
//! - [`Fight::legal_actions`]: every legal action of an entity, in a fixed order;
//! - [`Fight::apply`]: plays an action through the same action functions an AI calls
//!   ([`Fight::move_entity`], [`Fight::use_weapon`], …), so the rules, random draws and log are
//!   those of a fight played by a [`Controller`];
//! - [`Fight::advance`]: runs the turn loop until an entity whose turn should be stepped starts
//!   its turn, other entities' turns being played by a given controller (opponent models);
//! - [`Fight::snapshot`] / [`Fight::copy_from`]: copies of the fight state without its log,
//!   the second reusing the destination's buffers.
//!
//! The two drivers mix: a [`Controller`] may take a snapshot of the fight it is given in
//! [`Controller::play_turn`], step it across any number of turns (the snapshot can be stepped),
//! then play its choice on the real fight with [`Fight::apply`]. In that case
//! [`Action::EndTurn`] only means "done": the turn loop ends the turn when the controller
//! returns.

use leekwars_data::{EffectModifiers, EffectType, EntityState, UseResult};
use smallvec::SmallVec;

use crate::actions::{FightRoster, SUMMON_LIMIT, geometry_of};
use crate::catalog::Attack;
use crate::fight::Fight;
use crate::geometry;
use crate::grid::{CELL_COUNT, CellId};
use crate::map::EntityId;
use crate::turn::{Controller, TurnStart};

/// A walk: the cells after the start, each next to the previous one.
pub type Path = SmallVec<[CellId; 8]>;

/// One choice of an entity during its turn.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Action {
    /// Walk along a path ([`Fight::move_entity`]).
    Move {
        /// The cells after the start.
        path: Path,
    },
    /// Equip an owned weapon (item id) for 1 TP ([`Fight::set_weapon`]).
    SetWeapon {
        /// Weapon item id.
        weapon: i32,
    },
    /// Use the equipped weapon on a cell ([`Fight::use_weapon`]).
    UseWeapon {
        /// Target cell.
        cell: CellId,
    },
    /// Use an owned chip on a cell; a summon chip summons ([`Fight::use_chip`]).
    UseChip {
        /// Chip id.
        chip: i32,
        /// Target cell.
        cell: CellId,
    },
    /// Resurrect a dead entity on a cell with an owned chip ([`Fight::resurrect`]).
    Resurrect {
        /// Chip id.
        chip: i32,
        /// The dead entity.
        target: EntityId,
        /// Where it comes back.
        cell: CellId,
    },
    /// End the turn.
    EndTurn,
}

impl Action {
    /// The walk's destination, for a move.
    pub fn destination(&self) -> Option<CellId> {
        match self {
            Action::Move { path } => path.last().copied(),
            _ => None,
        }
    }
}

/// What [`Fight::apply`] did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Applied {
    /// Done.
    Done,
    /// Done, with a critical hit.
    Critical,
    /// The turn ended (stepped turns), or the controller is done (inside
    /// [`Controller::play_turn`]).
    TurnEnded,
    /// Refused: nothing happened. The action function's code (`USE_*`, 0 for a refused move
    /// or weapon change).
    Refused(i32),
}

impl Applied {
    /// Whether the action took place.
    pub fn is_done(self) -> bool {
        matches!(self, Applied::Done | Applied::Critical)
    }
}

/// Which legal actions [`Fight::legal_actions_with`] lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Legal {
    /// List moves.
    pub moves: bool,
    /// Prune casts that cannot change anything but the caster's TP: weapon and chip uses whose
    /// area holds no living entity (unless the item teleports, summons or has an effect on
    /// the caster), and for areas that do not depend on the target cell (all enemies, all
    /// allies) every target cell but the first.
    pub prune_casts: bool,
}

impl Legal {
    /// Every legal action.
    pub const ALL: Legal = Legal {
        moves: true,
        prune_casts: false,
    };

    /// Every legal action but the casts that change nothing (see [`Legal::prune_casts`]).
    pub const PRUNED: Legal = Legal {
        moves: true,
        prune_casts: true,
    };
}

fn code(r: UseResult) -> i32 {
    i64::from(r) as i32
}

fn applied(code: i32) -> Applied {
    match code {
        2 => Applied::Critical,
        c if c > 0 => Applied::Done,
        c => Applied::Refused(c),
    }
}

fn push_unique(seen: &mut SmallVec<[i32; 16]>, item: i32) -> bool {
    if seen.contains(&item) {
        return false;
    }
    seen.push(item);
    true
}

impl<'c> Fight<'c> {
    /// The entity whose turn the step API is waiting on: set by [`Fight::advance`], or in a
    /// [`Fight::snapshot`] taken during a turn.
    pub fn stepped_entity(&self) -> Option<EntityId> {
        self.in_turn.filter(|_| self.stepping)
    }

    /// The entity whose AI part of the turn is in progress, whoever drives it.
    pub fn turn_in_progress(&self) -> Option<EntityId> {
        self.in_turn
    }

    /// Runs the turn loop until an entity for which `stop` answers true starts its turn, and
    /// returns it, its turn in progress (turn start done: effects ticked, cooldowns reduced);
    /// [`Fight::apply`] then plays its actions, [`Action::EndTurn`] last. The other entities'
    /// turns are played by `others`. `None` once the fight is over (turn limit included).
    ///
    /// When a stepped turn is already in progress, returns its entity at once.
    pub fn advance(
        &mut self,
        others: &mut dyn Controller,
        stop: &mut dyn FnMut(&Fight<'c>, EntityId) -> bool,
    ) -> Option<EntityId> {
        if let Some(entity) = self.stepped_entity() {
            return Some(entity);
        }
        while !self.finished && self.order.turn() <= self.max_turns {
            let Some(entity) = self.order.current() else {
                self.finished = true;
                break;
            };
            match self.begin_entity_turn(entity) {
                TurnStart::Dead => {}
                TurnStart::Asleep => self.finish_entity_turn(entity),
                TurnStart::Play => {
                    self.in_turn = Some(entity);
                    if stop(self, entity) {
                        self.stepping = true;
                        return Some(entity);
                    }
                    self.stepping = false;
                    others.play_turn(self, entity);
                    self.in_turn = None;
                    self.finish_entity_turn(entity);
                }
            }
            self.end_entity_turn();
        }
        self.finished = true;
        self.stepping = true;
        None
    }

    /// Every legal action of `entity` now ([`Legal::ALL`]), appended to `out` in a fixed order
    /// (see [`Fight::legal_actions_with`]).
    pub fn legal_actions(&self, entity: EntityId, out: &mut Vec<Action>) {
        self.legal_actions_with(entity, Legal::ALL, out);
    }

    /// The legal actions of `entity` now, appended to `out`; empty when it cannot act
    /// (not its turn, dead), otherwise [`Action::EndTurn`] last. Legal means: the action
    /// function would act, with the checks of the fight functions (owned items, no weapon
    /// use on one's own cell). Order:
    ///
    /// 1. [`Action::SetWeapon`] for each owned weapon other than the held one (equipment
    ///    order; changing to the held weapon is left out: it only spends 1 TP);
    /// 2. [`Action::UseWeapon`], target cells by increasing number;
    /// 3. per owned chip (equipment order): [`Action::UseChip`] (summons included) by target
    ///    cell, or for a resurrection chip [`Action::Resurrect`] by dead entity (fid order)
    ///    then cell (using a resurrection chip as a plain chip is left out: it does nothing);
    /// 4. [`Action::Move`] to each cell reachable within the MP left, by increasing cell
    ///    number, along one shortest path (breadth first, neighbours in the path-search order:
    ///    south, west, north, east). Other paths to the same cell are left out: they end in
    ///    the same state, except for which awakening plant zones they cross;
    /// 5. [`Action::EndTurn`].
    ///
    /// `say`, `show` and `lama` are not actions here: they spend TP and only log.
    pub fn legal_actions_with(&self, entity: EntityId, legal: Legal, out: &mut Vec<Action>) {
        if self.in_turn != Some(entity) && self.awakening != Some(entity) {
            return;
        }
        if !self.can_act(entity) {
            out.push(Action::EndTurn);
            return;
        }
        let me = self.entity(entity);
        let Some(from) = me.cell else {
            out.push(Action::EndTurn);
            return;
        };
        let catalog = self.catalog;
        let mut seen: SmallVec<[i32; 16]> = SmallVec::new();
        let mut cells: Vec<CellId> = Vec::new();
        // 1. Weapon changes.
        if !self.has_state(entity, EntityState::Amputated) && me.tp() > 0 {
            for &w in &me.weapons {
                if Some(w) != me.weapon && catalog.weapon(w).is_some() && push_unique(&mut seen, w)
                {
                    out.push(Action::SetWeapon { weapon: w });
                }
            }
        }
        // 2. Weapon uses.
        if !self.has_state(entity, EntityState::Amputated)
            && let Some(attack) = me.weapon.and_then(|w| catalog.weapon(w))
            && attack.cost <= me.tp()
            && (attack.max_uses == -1 || me.uses(attack.item) < attack.max_uses)
        {
            self.cast_cells(attack, from, &mut cells);
            let mut first = true;
            for &cell in &cells {
                if cell == from || !self.can_target(attack, from, cell) {
                    continue;
                }
                if legal.prune_casts && !self.cast_matters(entity, attack, from, cell, &mut first) {
                    continue;
                }
                out.push(Action::UseWeapon { cell });
            }
        }
        // 3. Chips.
        seen.clear();
        for &chip in &me.chips {
            let Some(attack) = catalog.chip(chip) else {
                continue;
            };
            if !push_unique(&mut seen, chip) {
                continue;
            }
            if attack.has_effect(EffectType::Summon) {
                self.summon_actions(entity, attack, from, out, &mut cells);
            } else if attack.has_effect(EffectType::Resurrect) {
                self.resurrect_actions(entity, attack, from, out, &mut cells);
            } else {
                self.chip_actions(entity, attack, from, legal, out, &mut cells);
            }
        }
        // 4. Moves.
        if legal.moves {
            self.move_actions(entity, from, out);
        }
        out.push(Action::EndTurn);
    }

    fn can_target(&self, attack: &Attack, from: CellId, to: CellId) -> bool {
        geometry::can_target(&self.map, &geometry_of(attack), from, to)
    }

    /// Candidate target cells of an item from `from`: every cell within its maximum range,
    /// by increasing number.
    fn cast_cells(&self, attack: &Attack, from: CellId, out: &mut Vec<CellId>) {
        out.clear();
        let grid = self.map.grid();
        let r = i32::from(attack.max_range);
        for dx in -r..=r {
            let span = r - dx.abs();
            for dy in -span..=span {
                if let Some(c) = grid.offset(from, dx, dy) {
                    out.push(c);
                }
            }
        }
        out.sort_unstable();
    }

    /// Whether a cast can change more than the caster's TP ([`Legal::prune_casts`]); `first`
    /// tracks the first cell of target-independent areas.
    fn cast_matters(
        &self,
        caster: EntityId,
        attack: &Attack,
        from: CellId,
        cell: CellId,
        first: &mut bool,
    ) -> bool {
        use leekwars_data::Area;
        if matches!(attack.area, Area::Enemies | Area::Allies) {
            return std::mem::take(first);
        }
        if attack.has_effect(EffectType::Teleport)
            || attack
                .effects
                .iter()
                .any(|e| e.modifiers.contains(EffectModifiers::ON_CASTER))
        {
            return true;
        }
        geometry::area_cells(
            &self.map,
            &geometry_of(attack),
            from,
            cell,
            Some(caster),
            &FightRoster(&self.entities),
        )
        .into_iter()
        .any(|c| {
            self.map
                .occupant(c)
                .is_some_and(|e| self.entity(e).is_alive())
        })
    }

    fn chip_actions(
        &self,
        id: EntityId,
        attack: &Attack,
        from: CellId,
        legal: Legal,
        out: &mut Vec<Action>,
        cells: &mut Vec<CellId>,
    ) {
        let me = self.entity(id);
        if (attack.cost > 0 && attack.cost > me.tp())
            || self.on_cooldown(id, attack)
            || (attack.max_uses != -1 && me.uses(attack.item) >= attack.max_uses)
        {
            return;
        }
        let teleport = attack.has_effect(EffectType::Teleport);
        self.cast_cells(attack, from, cells);
        let mut first = true;
        for &cell in cells.iter() {
            if !self.map.is_walkable(cell)
                || !self.can_target(attack, from, cell)
                || (teleport && !self.map.is_available(cell))
                || self.density_blocked(id, attack, cell)
            {
                continue;
            }
            if legal.prune_casts && !self.cast_matters(id, attack, from, cell, &mut first) {
                continue;
            }
            out.push(Action::UseChip {
                chip: attack.item,
                cell,
            });
        }
    }

    fn summon_actions(
        &self,
        id: EntityId,
        attack: &Attack,
        from: CellId,
        out: &mut Vec<Action>,
        cells: &mut Vec<CellId>,
    ) {
        let me = self.entity(id);
        if attack.cost > me.tp()
            || self.on_cooldown(id, attack)
            || self.has_state(id, EntityState::Sterile)
            || self.living_summons(me.team) >= SUMMON_LIMIT
        {
            return;
        }
        self.cast_cells(attack, from, cells);
        for &cell in cells.iter() {
            if self.can_target(attack, from, cell) && self.map.is_available(cell) {
                out.push(Action::UseChip {
                    chip: attack.item,
                    cell,
                });
            }
        }
    }

    fn living_summons(&self, team: usize) -> usize {
        self.teams[team]
            .members
            .iter()
            .filter(|&&m| self.entity(m).summon && self.entity(m).is_alive())
            .count()
    }

    fn resurrect_actions(
        &self,
        id: EntityId,
        attack: &Attack,
        from: CellId,
        out: &mut Vec<Action>,
        cells: &mut Vec<CellId>,
    ) {
        let me = self.entity(id);
        if attack.cost > me.tp() || me.cooldown(attack.item).is_some() {
            return;
        }
        self.cast_cells(attack, from, cells);
        cells.retain(|&c| self.can_target(attack, from, c) && self.map.is_available(c));
        if cells.is_empty() {
            return;
        }
        for target in &self.entities {
            if target.is_alive()
                || (target.summon && self.living_summons(target.team) >= SUMMON_LIMIT)
            {
                continue;
            }
            for &cell in cells.iter() {
                out.push(Action::Resurrect {
                    chip: attack.item,
                    target: target.id,
                    cell,
                });
            }
        }
    }

    /// A shortest walk to every cell reachable with the MP left (see
    /// [`Fight::legal_actions_with`]).
    fn move_actions(&self, id: EntityId, from: CellId, out: &mut Vec<Action>) {
        let mp = self.entity(id).mp();
        if mp <= 0
            || self.has_state(id, EntityState::Static)
            || self.has_state(id, EntityState::Rooted)
        {
            return;
        }
        let grid = self.map.grid();
        const NONE: u16 = u16::MAX;
        let mut parent = [NONE; CELL_COUNT];
        let mut reached: SmallVec<[CellId; 128]> = SmallVec::new();
        parent[from.index()] = from.0;
        let mut frontier: SmallVec<[CellId; 64]> = SmallVec::from_slice(&[from]);
        let mut next: SmallVec<[CellId; 64]> = SmallVec::new();
        for _ in 0..mp {
            for &u in &frontier {
                for c in grid.search_neighbours(u).iter().flatten().copied() {
                    if parent[c.index()] != NONE
                        || !self.map.is_walkable(c)
                        || self.map.occupant(c).is_some()
                    {
                        continue;
                    }
                    parent[c.index()] = u.0;
                    reached.push(c);
                    next.push(c);
                }
            }
            if next.is_empty() {
                break;
            }
            std::mem::swap(&mut frontier, &mut next);
            next.clear();
        }
        reached.sort_unstable();
        for &end in &reached {
            let mut path = Path::new();
            let mut c = end;
            while c != from {
                path.push(c);
                c = CellId(parent[c.index()]);
            }
            path.reverse();
            out.push(Action::Move { path });
        }
    }

    /// Whether a walk is valid for `id` now: within its MP, each cell next to the previous
    /// one, walkable and free (the action function trusts its caller on that).
    fn valid_walk(&self, id: EntityId, path: &[CellId]) -> bool {
        let e = self.entity(id);
        let Some(mut at) = e.cell else {
            return false;
        };
        if path.is_empty() || path.len() as i32 > e.mp() {
            return false;
        }
        let grid = self.map.grid();
        for &c in path {
            if c.index() >= grid.len()
                || grid.distance(at, c) != 1
                || !self.map.is_walkable(c)
                || self.map.occupant(c).is_some()
            {
                return false;
            }
            at = c;
        }
        true
    }

    /// Plays an action of `entity` with the action functions (same rules, draws and log as a
    /// controller calling them); `ctl` runs the AIs of plants the action wakes.
    ///
    /// [`Action::EndTurn`] ends a stepped turn ([`Fight::advance`], or a snapshot taken during
    /// a turn): end of turn, next entity; [`Fight::advance`] then goes on. On a fight driven by
    /// [`Fight::run`] it does nothing (the controller returns, the loop ends the turn).
    pub fn apply(
        &mut self,
        entity: EntityId,
        action: &Action,
        ctl: &mut dyn Controller,
    ) -> Applied {
        let me = self.entity(entity);
        match action {
            Action::Move { path } => {
                if !self.valid_walk(entity, path) {
                    return Applied::Refused(0);
                }
                if self.move_entity(entity, path, ctl) > 0 {
                    Applied::Done
                } else {
                    Applied::Refused(0)
                }
            }
            Action::SetWeapon { weapon } => {
                if me.weapons.contains(weapon) && self.set_weapon(entity, *weapon) {
                    Applied::Done
                } else {
                    Applied::Refused(0)
                }
            }
            Action::UseWeapon { cell } => {
                if me.cell == Some(*cell) {
                    return Applied::Refused(code(UseResult::InvalidTarget));
                }
                applied(self.use_weapon(entity, *cell, ctl))
            }
            Action::UseChip { chip, cell } => {
                if !me.chips.contains(chip) {
                    return Applied::Refused(code(UseResult::InvalidTarget));
                }
                applied(self.use_chip(entity, *chip, *cell, ctl))
            }
            Action::Resurrect { chip, target, cell } => {
                if !me.chips.contains(chip) || usize::from(target.0) >= self.entities.len() {
                    return Applied::Refused(code(UseResult::InvalidTarget));
                }
                applied(self.resurrect(entity, *target, *cell, *chip, ctl))
            }
            Action::EndTurn => {
                if self.stepped_entity() == Some(entity) {
                    self.in_turn = None;
                    self.finish_entity_turn(entity);
                    self.end_entity_turn();
                }
                Applied::TurnEnded
            }
        }
    }
}
