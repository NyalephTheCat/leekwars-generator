//! Full replay: the engine plays the fight, the log provides the AI decisions.

use std::sync::Arc;

use leekwars_engine::catalog::Catalog;
use leekwars_engine::fight::Fight;
use leekwars_engine::grid::{CellId, Grid};
use leekwars_engine::map::EntityId;
use leekwars_engine::setup::{EntitySpec, FightSpec};
use leekwars_engine::stat::{FightStat, StatVec};
use leekwars_engine::turn::Controller;
use leekwars_fightlog::{Action, FightRecord};

use crate::{Divergence, check_setup};

/// How far a replay went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayReport {
    /// Actions of the record.
    pub actions: usize,
}

/// Where the engine's log first differs from the record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionMismatch {
    /// Index in the action list.
    pub index: usize,
    /// Logged action (or none if the engine logged more).
    pub expected: Option<String>,
    /// Engine action (or none if the engine stopped early).
    pub actual: Option<String>,
    /// A few actions before the mismatch, for context.
    pub before: Vec<String>,
}

impl std::fmt::Display for ActionMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "action #{}: log {} vs engine {} (after {})",
            self.index,
            self.expected.as_deref().unwrap_or("<end>"),
            self.actual.as_deref().unwrap_or("<end>"),
            self.before.join(" ")
        )
    }
}

fn show(action: &Action) -> String {
    serde_json::to_string(&action.encode()).unwrap_or_default()
}

fn first_mismatch(expected: &[Action], actual: &[Action]) -> Option<ActionMismatch> {
    let index = expected
        .iter()
        .zip(actual)
        .position(|(e, a)| e != a)
        .or_else(|| (expected.len() != actual.len()).then(|| expected.len().min(actual.len())))?;
    Some(ActionMismatch {
        index,
        expected: expected.get(index).map(show),
        actual: actual.get(index).map(show),
        before: expected[index.saturating_sub(4)..index]
            .iter()
            .map(show)
            .collect(),
    })
}

/// The fight described by a record, ready to start.
pub fn fight_spec(
    record: &FightRecord,
    catalog: Arc<Catalog>,
    redraw_start_order: bool,
) -> Result<FightSpec, Divergence> {
    let seed = i32::try_from(record.seed)
        .map_err(|_| Divergence::InvalidRecord(format!("seed {}", record.seed)))?;
    let mut initial: Vec<_> = record.data.leeks.iter().filter(|e| !e.summon).collect();
    initial.sort_by_key(|e| e.id);
    for (i, e) in initial.iter().enumerate() {
        if e.id != i as i32 {
            return Err(Divergence::InvalidRecord(format!(
                "fight ids not dense at {}",
                e.id
            )));
        }
    }
    let mut teams: Vec<i32> = initial.iter().map(|e| e.team).collect();
    teams.sort_unstable();
    teams.dedup();
    let loot = |id: i32| {
        record.data.actions.iter().find_map(|a| match a {
            Action::OpenChest { chest, loot, .. } if *chest == id => Some(loot.clone()),
            _ => None,
        })
    };
    let entities = initial
        .iter()
        .map(|e| {
            let mut base = StatVec::ZERO;
            base[FightStat::Life] = e.life;
            base[FightStat::Strength] = e.strength;
            base[FightStat::Wisdom] = e.wisdom;
            base[FightStat::Agility] = e.agility;
            base[FightStat::Resistance] = e.resistance;
            base[FightStat::Science] = e.science;
            base[FightStat::Magic] = e.magic;
            base[FightStat::Frequency] = e.frequency;
            base[FightStat::Cores] = e.cores;
            base[FightStat::Ram] = e.ram;
            base[FightStat::Tp] = e.tp;
            base[FightStat::Mp] = e.mp;
            let (weapons, chips) = e.equipment.as_ref().map_or((Vec::new(), Vec::new()), |eq| {
                (
                    eq.weapons.iter().map(|w| i32::from(w.raw())).collect(),
                    eq.chips.iter().map(|c| i32::from(c.raw())).collect(),
                )
            });
            EntitySpec {
                real_id: 0,
                kind: e.entity_type(),
                team: teams.iter().position(|&t| t == e.team).unwrap_or_default(),
                level: i32::from(e.level),
                name: e.name.clone(),
                farmer: e.farmer,
                base,
                weapons,
                chips,
                dead: false,
                loot: loot(e.id),
            }
        })
        .collect();
    Ok(FightSpec {
        catalog,
        seed,
        fight_type: record.fight_type,
        context: record.context,
        entities,
        redraw_start_order,
    })
}

/// Censorship symbols, in draw order (`int(0, 4)` per replaced character).
const CENSOR_SYMBOLS: [u16; 5] = [
    b'*' as u16,
    b'&' as u16,
    b'@' as u16,
    b'#' as u16,
    b'!' as u16,
];

/// Shortest symbol run treated as a censored word (a lone `!` is punctuation far more often
/// than a censored one- or two-letter word).
const MIN_CENSORED_RUN: usize = 3;

/// Replays the RNG draws of `say()` censorship from the censored text: production replaces
/// each forbidden word (a maximal run of letters) by one random symbol per UTF-16 unit. The
/// original words are unknown, so a maximal run of symbols counts as censored when it is not
/// glued to a letter, is at least [`MIN_CENSORED_RUN`] long, and drawing that many values
/// reproduces it exactly.
fn consume_censorship(rng: &mut leekwars_engine::rng::FightRng, message: &str) {
    let units: Vec<u16> = message.encode_utf16().collect();
    let is_letter = |u: Option<&u16>| {
        u.and_then(|&u| char::from_u32(u32::from(u)))
            .is_some_and(char::is_alphabetic)
    };
    let mut i = 0;
    while i < units.len() {
        if !CENSOR_SYMBOLS.contains(&units[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < units.len() && CENSOR_SYMBOLS.contains(&units[i]) {
            i += 1;
        }
        if i - start < MIN_CENSORED_RUN
            || is_letter(start.checked_sub(1).and_then(|p| units.get(p)))
            || is_letter(units.get(i))
        {
            continue;
        }
        let mut trial = *rng;
        let reproduced = units[start..i]
            .iter()
            .all(|&u| CENSOR_SYMBOLS[trial.int(0, 4) as usize] == u);
        if reproduced {
            *rng = trial;
        }
    }
}

/// Feeds the logged decisions of each entity to the engine.
struct LogController<'a> {
    record: &'a [Action],
    stopped: Option<Divergence>,
}

impl LogController<'_> {
    fn cell(n: i32) -> Option<CellId> {
        Grid::standard().cell(n)
    }

    /// Applies one logged decision; `false` when the next logged action is not a decision of
    /// this entity (end of its AI).
    fn decide(&mut self, fight: &mut Fight, entity: EntityId) -> bool {
        let Some(next) = self.record.get(fight.log.len()).cloned() else {
            return false;
        };
        let before = fight.log.len();
        let fid = i32::from(entity.0);
        match next.clone() {
            Action::Move {
                entity: e, path, ..
            } if e == fid => {
                let cells: Option<Vec<CellId>> = path.iter().map(|&c| Self::cell(c)).collect();
                match cells {
                    Some(cells) => {
                        fight.move_entity(entity, &cells, self);
                    }
                    None => return self.stop("invalid move path"),
                }
            }
            Action::UseWeapon { cell, .. } => match Self::cell(cell) {
                Some(cell) => {
                    fight.use_weapon(entity, cell, self);
                }
                None => return self.stop("invalid weapon cell"),
            },
            Action::UseChip { chip, cell, .. } => {
                let Some(id) = fight.catalog.chip_by_template(chip) else {
                    return self.stop(&format!("unknown chip template {chip}"));
                };
                let Some(cell) = Self::cell(cell) else {
                    return self.stop("invalid chip cell");
                };
                if fight
                    .catalog
                    .chip(id)
                    .is_some_and(|c| c.has_effect(leekwars_data::EffectType::Resurrect))
                {
                    // The target is only named by the RESURRECT action that follows.
                    let target = self.record[before..].iter().find_map(|a| match a {
                        Action::Resurrection { target, .. } => Some(*target),
                        _ => None,
                    });
                    let Some(target) = target else {
                        return self.stop("resurrection without a RESURRECT action");
                    };
                    fight.resurrect(entity, EntityId(target as u16), cell, id, self);
                } else {
                    fight.use_chip(entity, id, cell, self);
                }
            }
            Action::SetWeapon { weapon } => {
                let Some(item) = fight.catalog.weapon_by_template(weapon) else {
                    return self.stop(&format!("unknown weapon template {weapon}"));
                };
                fight.set_weapon(entity, item);
            }
            Action::Say { message } => {
                if fight.can_act(entity)
                    && fight.entity(entity).tp() >= 1
                    && fight.entity(entity).says < 2
                {
                    consume_censorship(&mut fight.rng, &message);
                }
                fight.say(entity, &message);
            }
            Action::ShowCell { cell, color } => match Self::cell(cell) {
                Some(cell) => {
                    fight.show(entity, cell, &color);
                }
                None => return self.stop("invalid show cell"),
            },
            Action::Lama => {
                fight.lama(entity);
            }
            Action::Bug { entity: e } if e == fid => fight.ai_error(entity),
            _ => return false,
        }
        if fight.log.len() == before {
            return self.stop(&format!(
                "the engine refused the logged decision {}",
                show(&next)
            ));
        }
        true
    }

    fn stop(&mut self, why: &str) -> bool {
        self.stopped
            .get_or_insert(Divergence::Refused(why.to_owned()));
        false
    }
}

impl Controller for LogController<'_> {
    fn awaken(&mut self, fight: &mut Fight, plant: EntityId, _trigger: EntityId) {
        self.play_turn(fight, plant);
    }

    fn play_turn(&mut self, fight: &mut Fight, entity: EntityId) {
        loop {
            if self.stopped.is_some() {
                fight.finished = true;
                return;
            }
            let n = fight.log.len();
            if fight.log[..] != self.record[..n.min(self.record.len())] || n > self.record.len() {
                fight.finished = true;
                return;
            }
            if !self.decide(fight, entity) {
                if self.stopped.is_some() {
                    fight.finished = true;
                }
                return;
            }
        }
    }
}

/// Replays a whole fight and compares every action with the record.
///
/// The log cannot tell whether a `beforeFight()` hook redrew the start order *to the same
/// order*; when the plain variant diverges, the redrawn one is tried too.
pub fn replay(record: &FightRecord, catalog: Arc<Catalog>) -> Result<ReplayReport, Divergence> {
    let setup = check_setup(record)?;
    let first = replay_variant(record, catalog.clone(), setup.start_order_redrawn);
    if first.is_ok() || setup.start_order_redrawn {
        return first;
    }
    let spec = fight_spec(record, catalog.clone(), true)?;
    let plain_order = Fight::setup(&fight_spec(record, catalog.clone(), false)?).initial_order;
    if Fight::setup(&spec).initial_order != plain_order {
        return first;
    }
    match replay_variant(record, catalog, true) {
        Ok(report) => Ok(report),
        Err(second) => Err(further(first.unwrap_err(), second)),
    }
}

/// The divergence that got further into the log.
fn further(a: Divergence, b: Divergence) -> Divergence {
    match (&a, &b) {
        (Divergence::Action(x), Divergence::Action(y)) if y.index > x.index => b,
        _ => a,
    }
}

fn replay_variant(
    record: &FightRecord,
    catalog: Arc<Catalog>,
    redraw: bool,
) -> Result<ReplayReport, Divergence> {
    let spec = fight_spec(record, catalog, redraw)?;
    let actions = &record.data.actions;
    let mut fight = Fight::setup(&spec);
    // `beforeFight()` errors come before START_FIGHT.
    let start = actions
        .iter()
        .position(|a| matches!(a, Action::StartFight))
        .ok_or_else(|| Divergence::InvalidRecord("no START_FIGHT".into()))?;
    for action in &actions[..start] {
        if let Action::Bug { entity } = action {
            fight.ai_error(EntityId(*entity as u16));
        }
    }
    fight.start();
    let mut controller = LogController {
        record: actions,
        stopped: None,
    };
    fight.run(&mut controller);
    if let Some(mismatch) = first_mismatch(actions, &fight.log) {
        // Trailing afterFight() errors are not replayed yet.
        let only_trailing_bugs = mismatch.index == fight.log.len()
            && actions[mismatch.index..]
                .iter()
                .all(|a| matches!(a, Action::Bug { .. }));
        if !only_trailing_bugs {
            return Err(controller
                .stopped
                .filter(|_| mismatch.index >= fight.log.len())
                .unwrap_or(Divergence::Action(mismatch)));
        }
    }
    Ok(ReplayReport {
        actions: actions.len(),
    })
}
