//! Replays real fight records through `leekwars-engine` and reports the first divergence.
//!
//! A fight record (`fight/get`) holds the seed, the entities and the full action log. Replaying
//! it means feeding the engine the decisions found in the log and checking that everything the
//! engine decides on its own matches. The checks grow with the engine:
//!
//! 1. [`check_setup`]: map generation, initial cells, map theme and start order from the seed.
//! 2. [`replay`]: the whole fight; the engine plays every turn, the log provides each AI's
//!    decisions, and every action the engine logs is compared with the record.
//!
//! Unofficial: not affiliated with Leek Wars.

use std::collections::BTreeMap;

use leekwars_engine::grid::CellId;
use leekwars_engine::map::EntityId;
use leekwars_engine::mapgen::{self, FixedMap, MapRequest, Placement};
use leekwars_engine::rng::FightRng;
use leekwars_engine::start_order::{self, Contender};
use leekwars_fightlog::{Entity, FightRecord};
use thiserror::Error;

mod fight;

pub use fight::{ActionMismatch, Observer, ReplayReport, fight_spec, replay, replay_observed};

/// Why a replay stopped.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Divergence {
    /// The record needs something the engine does not support yet.
    #[error("unsupported: {0}")]
    Unsupported(String),
    /// The record itself is inconsistent.
    #[error("invalid record: {0}")]
    InvalidRecord(String),
    /// Different obstacles.
    #[error("obstacles differ: {0}")]
    Obstacles(String),
    /// An entity starts on another cell.
    #[error("entity {entity} starts on {actual:?}, log says {expected:?}")]
    StartCell {
        /// Entity (fight id).
        entity: u16,
        /// Logged cell.
        expected: Option<u32>,
        /// Generated cell.
        actual: Option<u32>,
    },
    /// Different map theme.
    #[error("map theme {actual}, log says {expected}")]
    Theme {
        /// Logged theme.
        expected: i32,
        /// Generated theme.
        actual: i32,
    },
    /// The engine refused a logged decision, or the log holds something it cannot feed.
    #[error("refused: {0}")]
    Refused(String),
    /// The engine logged a different action.
    #[error("{0}")]
    Action(ActionMismatch),
    /// Different start order.
    #[error("start order {actual:?}, log says {expected:?}")]
    StartOrder {
        /// Logged order (fight ids).
        expected: Vec<u16>,
        /// Computed order.
        actual: Vec<u16>,
    },
}

/// Facts about a successful setup check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupReport {
    /// Map attempts needed.
    pub attempts: u32,
    /// Obstacles drawn per attempt.
    pub obstacle_count: i32,
    /// RNG values drawn by the setup.
    pub draws: u64,
    /// The start order was drawn a second time (a `beforeFight()` hook changed a frequency).
    pub start_order_redrawn: bool,
}

/// Entities present when the fight starts (summons appear later), in fight-id order.
fn initial_entities(record: &FightRecord) -> Vec<&Entity> {
    let mut entities: Vec<&Entity> = record.data.leeks.iter().filter(|e| !e.summon).collect();
    entities.sort_by_key(|e| e.id);
    entities
}

fn entity_id(e: &Entity) -> Result<EntityId, Divergence> {
    u16::try_from(e.id)
        .map(EntityId)
        .map_err(|_| Divergence::InvalidRecord(format!("entity id {}", e.id)))
}

/// The fixed map of a record, if it uses one.
pub fn fixed_map(record: &FightRecord) -> Option<FixedMap> {
    let map = &record.data.map;
    let id = u32::try_from(map.id?).ok()?;
    let grid = leekwars_engine::grid::Grid::standard();
    Some(FixedMap {
        id,
        obstacles: map
            .obstacle_cells()
            .filter_map(|(cell, obstacle)| Some((grid.cell(cell as i32)?, obstacle)))
            .collect(),
        theme: map.kind,
    })
}

/// Regenerates the map, the initial cells, the map theme and the start order from the record's
/// seed, and compares them with the log.
pub fn check_setup(record: &FightRecord) -> Result<SetupReport, Divergence> {
    let seed = i32::try_from(record.seed)
        .map_err(|_| Divergence::InvalidRecord(format!("seed {}", record.seed)))?;
    let entities = initial_entities(record);

    // Teams in order (log teams are 1-based), entities in insertion (fight id) order.
    let mut teams: BTreeMap<i32, Vec<Placement>> = BTreeMap::new();
    for e in &entities {
        teams.entry(e.team).or_default().push(Placement {
            entity: entity_id(e)?,
            kind: e.entity_type(),
            // Chests have no start cell on fixed maps: the generator draws one.
            cell: e
                .cell
                .filter(|_| e.entity_type() != leekwars_data::EntityType::Chest)
                .and_then(|c| leekwars_engine::grid::Grid::standard().cell(c as i32)),
            dead: e.life <= 0,
        });
    }
    let team_numbers: Vec<i32> = teams.keys().copied().collect();
    let teams: Vec<Vec<Placement>> = teams.into_values().collect();

    let mut rng = FightRng::new(seed);
    let request = MapRequest {
        fight_type: record.fight_type,
        context: record.context,
        teams: &teams,
    };
    let fixed = fixed_map(record);
    let generated = match &fixed {
        Some(fixed) => mapgen::generate_fixed(&mut rng, &request, fixed),
        None => mapgen::generate(&mut rng, &request),
    };

    // Obstacles: anchors with their size (random maps) or obstacle id (fixed maps).
    let expected: BTreeMap<u32, i32> = record.data.map.obstacle_cells().collect();
    let actual: BTreeMap<u32, i32> = generated
        .map
        .obstacle_anchors()
        .map(|(c, size)| {
            let value = if fixed.is_some() {
                i32::from(generated.map.obstacle(c).kind)
            } else {
                i32::from(size)
            };
            (u32::from(c.0), value)
        })
        .collect();
    if expected != actual {
        let missing: Vec<_> = expected
            .iter()
            .filter(|(c, s)| actual.get(c) != Some(s))
            .take(5)
            .collect();
        let extra: Vec<_> = actual
            .iter()
            .filter(|(c, s)| expected.get(c) != Some(s))
            .take(5)
            .collect();
        return Err(Divergence::Obstacles(format!(
            "{} logged, {} generated; logged only {missing:?}; generated only {extra:?}",
            expected.len(),
            actual.len()
        )));
    }

    // Start cells.
    for (id, cell) in &generated.cells {
        let logged = entities
            .iter()
            .find(|e| e.id == i32::from(id.0))
            .and_then(|e| e.cell);
        let actual = cell.map(|c: CellId| u32::from(c.0));
        if logged != actual {
            return Err(Divergence::StartCell {
                entity: id.0,
                expected: logged,
                actual,
            });
        }
    }

    // Theme.
    if generated.map.theme != record.data.map.kind {
        return Err(Divergence::Theme {
            expected: record.data.map.kind,
            actual: generated.map.theme,
        });
    }

    // Start order: the log lists the initial entities in start order.
    let contenders: Vec<Contender> = entities
        .iter()
        .map(|e| {
            Ok(Contender {
                entity: entity_id(e)?,
                team: team_numbers
                    .iter()
                    .position(|&t| t == e.team)
                    .unwrap_or_default(),
                frequency: e.frequency,
            })
        })
        .collect::<Result<_, Divergence>>()?;
    let logged: Vec<u16> = record
        .data
        .leeks
        .iter()
        .filter(|e| !e.summon)
        .filter_map(|e| u16::try_from(e.id).ok())
        .collect();
    let draw = |rng: &mut FightRng| -> Vec<u16> {
        start_order::compute(rng, &contenders)
            .into_iter()
            .map(|e| e.0)
            .collect()
    };
    // The log shows frequencies after `beforeFight()` hooks. When a hook changed one, the
    // order was drawn twice: first with the old frequencies (one draw per team, result
    // discarded), then with the logged ones. Try the plain draw, then the redrawn one.
    let mut plain = rng;
    let order = draw(&mut plain);
    let (rng, redrawn) = if order == logged {
        (plain, false)
    } else {
        let mut twice = rng;
        for _ in 0..team_numbers.len() {
            twice.next_f64();
        }
        if draw(&mut twice) != logged {
            return Err(Divergence::StartOrder {
                expected: logged,
                actual: order,
            });
        }
        (twice, true)
    };

    Ok(SetupReport {
        attempts: generated.attempts,
        obstacle_count: generated.obstacle_count,
        draws: rng.draws(),
        start_order_redrawn: redrawn,
    })
}
