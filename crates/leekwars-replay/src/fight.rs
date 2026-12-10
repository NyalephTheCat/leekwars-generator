//! Full replay: the engine plays the fight, the log provides the AI decisions.

use std::collections::BTreeSet;

use leekwars_engine::catalog::Catalog;
use leekwars_engine::fight::Fight;
use leekwars_engine::grid::{CellId, Grid};
use leekwars_engine::map::EntityId;
use leekwars_engine::setup::{EntitySpec, FightSpec};
use leekwars_engine::stat::{FightStat, StatVec};
use leekwars_engine::turn::Controller;
use leekwars_fightlog::{Action, FightRecord};

use crate::{Divergence, check_setup, fixed_map};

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

/// Weapons (item ids) an entity is seen with in a log, first seen first: weapon effects it
/// casts on itself (passives) and weapons it equips during its turns.
fn weapons_seen(record: &FightRecord, catalog: &Catalog, entity: i32) -> Vec<i32> {
    let mut weapons = Vec::new();
    let mut current = None;
    for action in &record.data.actions {
        let item = match action {
            Action::EntityTurn { entity } => {
                current = Some(*entity);
                None
            }
            Action::AddEffect {
                source: leekwars_fightlog::EffectSource::Weapon,
                item,
                caster,
                target,
                ..
            } if *caster == entity && *target == entity => Some(*item),
            Action::SetWeapon { weapon } if current == Some(entity) => {
                catalog.weapon_by_template(*weapon)
            }
            _ => None,
        };
        if let Some(item) = item
            && catalog.weapon(item).is_some()
            && !weapons.contains(&item)
        {
            weapons.push(item);
        }
    }
    weapons
}

/// The fight described by a record, ready to start.
pub fn fight_spec<'c>(
    record: &FightRecord,
    catalog: &'c Catalog,
    redraw_start_order: bool,
) -> Result<FightSpec<'c>, Divergence> {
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
            // A dead-at-start entity's max life is host data the snapshot does not show; its
            // resurrection, if any, reveals it.
            base[FightStat::Life] = if e.life > 0 {
                e.life
            } else {
                record
                    .data
                    .actions
                    .iter()
                    .find_map(|a| match a {
                        Action::Resurrection {
                            target, max_life, ..
                        } if *target == e.id => i32::try_from(*max_life).ok(),
                        _ => None,
                    })
                    .unwrap_or(0)
            };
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
            let (weapons, chips) = e.equipment.as_ref().map_or_else(
                // Mobs, turrets and chests come without equipment in records: their weapons
                // are learned from the log (needed for weapon passives).
                || (weapons_seen(record, catalog, e.id), Vec::new()),
                |eq| {
                    (
                        eq.weapons.iter().map(|w| i32::from(w.raw())).collect(),
                        eq.chips.iter().map(|c| i32::from(c.raw())).collect(),
                    )
                },
            );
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
                dead: e.life <= 0,
                loot: loot(e.id),
                // Chests have no start cell on fixed maps: the generator draws one.
                cell: e
                    .cell
                    .filter(|_| e.entity_type() != leekwars_data::EntityType::Chest)
                    .and_then(|c| Grid::standard().cell(c as i32)),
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
        fixed_map: fixed_map(record),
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
fn consume_censorship(
    rng: &mut leekwars_engine::rng::FightRng,
    message: &str,
    at: usize,
    flips: &BTreeSet<(usize, usize)>,
    choices: &mut Vec<(usize, usize)>,
) {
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
            // A run that the generator reproduces is a guess: record it so that a divergence
            // later can be retried with the other reading (genuine punctuation).
            choices.push((at, start));
            if !flips.contains(&(at, start)) {
                *rng = trial;
            }
        }
    }
}

/// Watches a replay: called before and after every AI turn (the board as the AI saw it, and
/// as it left it), for studies of how entities decide (for instance mobs, whose AIs are not
/// public).
pub trait Observer {
    /// A new attempt starts (another start-order or censorship reading): forget what was seen.
    fn restart(&mut self) {}
    /// `entity`'s AI is about to play (its turn start is done).
    fn before_turn(&mut self, fight: &Fight<'_>, entity: EntityId) {
        let _ = (fight, entity);
    }
    /// `entity`'s AI has played.
    fn after_turn(&mut self, fight: &Fight<'_>, entity: EntityId) {
        let _ = (fight, entity);
    }
}

/// An observer that watches nothing.
struct NoObserver;

impl Observer for NoObserver {}

/// Feeds the logged decisions of each entity to the engine.
struct LogController<'a> {
    observer: &'a mut dyn Observer,
    record: &'a [Action],
    stopped: Option<Divergence>,
    /// Censorship guesses to read the other way: (log index of the say, run start).
    flips: &'a BTreeSet<(usize, usize)>,
    /// Censorship guesses made.
    choices: Vec<(usize, usize)>,
}

impl LogController<'_> {
    fn cell(n: i32) -> Option<CellId> {
        Grid::standard().cell(n)
    }

    /// Applies one logged decision; `false` when the next logged action is not a decision of
    /// this entity (end of its AI).
    fn decide(&mut self, fight: &mut Fight<'_>, entity: EntityId) -> bool {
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
                    // `resurrect()` names its target in the RESURRECT action that follows the
                    // chip use (after any critical heal); without one, the AI used the chip as a
                    // plain chip, which spends it for nothing.
                    let target = self.record[before + 1..]
                        .iter()
                        .find(|a| !matches!(a, Action::Care { .. }))
                        .and_then(|a| match a {
                            Action::Resurrection { target, .. } => Some(*target),
                            _ => None,
                        });
                    match target {
                        Some(target) => {
                            fight.resurrect(entity, EntityId(target as u16), cell, id, self);
                        }
                        None => {
                            fight.use_chip(entity, id, cell, self);
                        }
                    }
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
                    let at = fight.log.len();
                    consume_censorship(&mut fight.rng, &message, at, self.flips, &mut self.choices);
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
    fn awaken(&mut self, fight: &mut Fight<'_>, plant: EntityId, _trigger: EntityId) {
        self.play_logged(fight, plant);
    }

    fn play_turn(&mut self, fight: &mut Fight<'_>, entity: EntityId) {
        self.observer.before_turn(fight, entity);
        self.play_logged(fight, entity);
        self.observer.after_turn(fight, entity);
    }
}

impl LogController<'_> {
    fn play_logged(&mut self, fight: &mut Fight<'_>, entity: EntityId) {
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
/// Two things the log hides are searched: whether a `beforeFight()` hook redrew the start
/// order *to the same order*, and which symbol runs of `say()` messages were censored (each
/// censored character costs a random draw). Variants are tried until one replays exactly.
pub fn replay(record: &FightRecord, catalog: &Catalog) -> Result<ReplayReport, Divergence> {
    replay_observed(record, catalog, &mut NoObserver)
}

/// [`replay`], with `observer` watching every AI turn of each attempt.
pub fn replay_observed(
    record: &FightRecord,
    catalog: &Catalog,
    observer: &mut dyn Observer,
) -> Result<ReplayReport, Divergence> {
    let setup = check_setup(record)?;
    let mut variants = vec![setup.start_order_redrawn];
    if !setup.start_order_redrawn {
        let plain = Fight::setup(&fight_spec(record, catalog, false)?).initial_order;
        let redrawn = Fight::setup(&fight_spec(record, catalog, true)?).initial_order;
        if plain == redrawn {
            variants.push(true);
        }
    }
    let mut best: Option<Divergence> = None;
    for redraw in variants {
        match replay_with_choices(record, catalog, redraw, observer) {
            Ok(report) => return Ok(report),
            Err(e) => best = Some(best.map_or(e.clone(), |b| further(b, e))),
        }
    }
    Err(best.expect("at least one variant"))
}

/// Maximum censorship re-readings tried per start-order variant.
const MAX_CENSORSHIP_RETRIES: usize = 8;

fn replay_with_choices(
    record: &FightRecord,
    catalog: &Catalog,
    redraw: bool,
    observer: &mut dyn Observer,
) -> Result<ReplayReport, Divergence> {
    let mut flips = BTreeSet::new();
    let mut best: Option<Divergence> = None;
    for _ in 0..=MAX_CENSORSHIP_RETRIES {
        observer.restart();
        let (result, choices) = replay_variant(record, catalog, redraw, &flips, observer);
        let error = match result {
            Ok(report) => return Ok(report),
            Err(e) => e,
        };
        let index = match &error {
            Divergence::Action(m) => Some(m.index),
            _ => None,
        };
        best = Some(best.map_or(error.clone(), |b| further(b, error.clone())));
        let Some(index) = index else { break };
        let Some(&choice) = choices
            .iter()
            .rev()
            .find(|c| c.0 < index && !flips.contains(*c))
        else {
            break;
        };
        flips.insert(choice);
    }
    Err(best.expect("at least one attempt"))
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
    catalog: &Catalog,
    redraw: bool,
    flips: &BTreeSet<(usize, usize)>,
    observer: &mut dyn Observer,
) -> (Result<ReplayReport, Divergence>, Vec<(usize, usize)>) {
    let spec = match fight_spec(record, catalog, redraw) {
        Ok(spec) => spec,
        Err(e) => return (Err(e), Vec::new()),
    };
    let actions = &record.data.actions;
    let mut fight = Fight::setup(&spec);
    // `beforeFight()` errors come before START_FIGHT.
    let Some(start) = actions.iter().position(|a| matches!(a, Action::StartFight)) else {
        return (
            Err(Divergence::InvalidRecord("no START_FIGHT".into())),
            Vec::new(),
        );
    };
    for action in &actions[..start] {
        if let Action::Bug { entity } = action {
            fight.ai_error(EntityId(*entity as u16));
        }
    }
    fight.start();
    let mut controller = LogController {
        observer,
        record: actions,
        stopped: None,
        flips,
        choices: Vec::new(),
    };
    fight.run(&mut controller);
    let result = match first_mismatch(actions, &fight.log) {
        Some(mismatch) => {
            // Trailing afterFight() errors are not replayed yet.
            let only_trailing_bugs = mismatch.index == fight.log.len()
                && actions[mismatch.index..]
                    .iter()
                    .all(|a| matches!(a, Action::Bug { .. }));
            if only_trailing_bugs {
                Ok(ReplayReport {
                    actions: actions.len(),
                })
            } else {
                Err(controller
                    .stopped
                    .clone()
                    .filter(|_| mismatch.index >= fight.log.len())
                    .unwrap_or(Divergence::Action(mismatch)))
            }
        }
        None => Ok(ReplayReport {
            actions: actions.len(),
        }),
    };
    (result, controller.choices)
}
