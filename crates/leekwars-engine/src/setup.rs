//! Building a fight and running its start (turns spec §3).

use leekwars_data::{EntityType, FightContext, FightType};
use leekwars_fightlog::Action;

use crate::catalog::Catalog;
use crate::entity::{Entity, States};
use crate::fight::{Fight, Team};
use crate::grid::CellId;
use crate::map::EntityId;
use crate::mapgen::{self, FixedMap, MapRequest, Placement};
use crate::order::Order;
use crate::start_order::{self, Contender};
use crate::stat::{FightStat, StatVec};

/// An entity entering the fight.
#[derive(Clone, Debug)]
pub struct EntitySpec {
    /// Database id.
    pub real_id: i64,
    /// Kind.
    pub kind: EntityType,
    /// Engine team (0-based, numbered without gaps).
    pub team: usize,
    /// Level.
    pub level: i32,
    /// Name.
    pub name: String,
    /// Owner farmer.
    pub farmer: i64,
    /// Characteristics (life = starting life).
    pub base: StatVec,
    /// Weapons (item ids).
    pub weapons: Vec<i32>,
    /// Chips (chip ids).
    pub chips: Vec<i32>,
    /// Starts dead.
    pub dead: bool,
    /// Chest loot, as the host gives it.
    pub loot: Option<serde_json::Value>,
    /// Its own cell on a fixed map.
    pub cell: Option<CellId>,
}

/// Everything needed to start a fight.
#[derive(Clone, Debug)]
pub struct FightSpec<'c> {
    /// Items of the game.
    pub catalog: &'c Catalog,
    /// Seed.
    pub seed: i32,
    /// Fight type.
    pub fight_type: FightType,
    /// Context.
    pub context: FightContext,
    /// Entities, in fight-id order (team insertion order).
    pub entities: Vec<EntitySpec>,
    /// Draw the start order a second time (a `beforeFight()` hook changed a frequency).
    pub redraw_start_order: bool,
    /// A fixed map, or `None` for a random one.
    pub fixed_map: Option<FixedMap>,
}

impl<'c> Fight<'c> {
    /// Creates the fight and runs setup up to the `beforeFight()` hooks: map, placement, start
    /// order, initial cooldowns, permanent states (turns spec §3 steps 1-5).
    pub fn setup(spec: &FightSpec<'c>) -> Fight<'c> {
        Self::setup_seeded(spec, spec.seed)
    }

    /// [`Fight::setup`] with another seed (avoids cloning the spec for each fight).
    pub fn setup_seeded(spec: &FightSpec<'c>, seed: i32) -> Fight<'c> {
        let mut fight = Fight::new(spec.catalog, seed, spec.fight_type, spec.context);
        let team_count = spec.entities.iter().map(|e| e.team + 1).max().unwrap_or(0);
        fight.teams = vec![Team::default(); team_count];
        fight.entities.reserve(spec.entities.len() + 8);
        for (i, s) in spec.entities.iter().enumerate() {
            let id = EntityId(i as u16);
            let mut chips = Vec::new();
            for &chip in &s.chips {
                if (chips.len() as i32) < s.base[FightStat::Ram] && !chips.contains(&chip) {
                    chips.push(chip);
                }
            }
            let life = if s.dead { 0 } else { s.base[FightStat::Life] };
            fight.entities.push(Entity {
                id,
                real_id: s.real_id,
                kind: s.kind,
                team: s.team,
                level: s.level,
                name: s.name.clone(),
                farmer: s.farmer,
                summon: false,
                owner: None,
                summon_template: None,
                base: s.base,
                buff: StatVec::ZERO,
                life,
                max_life: s.base[FightStat::Life],
                used_tp: 0,
                used_mp: 0,
                cell: None,
                weapons: s.weapons.clone(),
                weapon: None,
                chips,
                cooldowns: Vec::new(),
                effects: Vec::new(),
                launched: Vec::new(),
                states: States::default(),
                item_uses: Vec::new(),
                says: 0,
                shows: 0,
                resurrections: 0,
                critical_summon: false,
                birth_turn: 1,
            });
            fight.teams[s.team].members.push(id);
            if let Some(loot) = &s.loot {
                fight.chest_loot.push((id, loot.clone()));
            }
        }

        // Map and placement.
        let teams: Vec<Vec<Placement>> = fight
            .teams
            .iter()
            .map(|t| {
                t.members
                    .iter()
                    .map(|&m| Placement {
                        entity: m,
                        kind: fight.entity(m).kind,
                        cell: spec.entities[usize::from(m.0)].cell,
                        dead: spec.entities[usize::from(m.0)].dead,
                    })
                    .collect()
            })
            .collect();
        let request = MapRequest {
            fight_type: spec.fight_type,
            context: spec.context,
            teams: &teams,
        };
        let generated = match &spec.fixed_map {
            Some(fixed) => mapgen::generate_fixed(&mut fight.rng, &request, fixed),
            None => mapgen::generate(&mut fight.rng, &request),
        };
        fight.map = generated.map;
        for (id, cell) in generated.cells {
            fight.entity_mut(id).cell = cell;
        }

        // Start order.
        let contenders: Vec<Contender> = fight
            .entities
            .iter()
            .filter(|e| e.kind != crate::flag::FLAG)
            .map(|e| Contender {
                entity: e.id,
                team: e.team,
                frequency: e.stat(FightStat::Frequency),
            })
            .collect();
        let mut order = start_order::compute(&mut fight.rng, &contenders);
        if spec.redraw_start_order {
            order = start_order::compute(&mut fight.rng, &contenders);
        }
        fight.initial_order = order.clone();
        fight.order = Order::new(
            order
                .into_iter()
                .filter(|&e| fight.entity(e).is_alive())
                .collect(),
        );

        // Initial cooldowns.
        let chips: Vec<(i32, i32, bool)> = fight
            .catalog
            .initial_cooldown_chips()
            .map(|c| (c.item, c.initial_cooldown + 1, c.team_cooldown))
            .collect();
        for (chip, value, team_cooldown) in chips {
            for t in 0..fight.teams.len() {
                if team_cooldown {
                    let cooldowns = &mut fight.teams[t].cooldowns;
                    match cooldowns.binary_search_by_key(&chip, |&(c, _)| c) {
                        Ok(i) => cooldowns[i].1 = value,
                        Err(i) => cooldowns.insert(i, (chip, value)),
                    }
                } else {
                    for m in fight.teams[t].members.clone() {
                        fight.entity_mut(m).set_cooldown(chip, value);
                    }
                }
            }
        }

        // Permanent states, ascending fight id (turrets).
        for i in 0..fight.entities.len() {
            let id = EntityId(i as u16);
            if matches!(
                fight.entity(id).kind,
                EntityType::Turret | crate::flag::FLAG
            ) {
                fight.apply_permanent_states(id);
            }
        }
        fight
    }

    /// After the `beforeFight()` hooks: logs `START_FIGHT` and the colossus multiplier (turns
    /// spec §3 step 9).
    pub fn start(&mut self) {
        self.log(Action::StartFight);
        if self.fight_type == FightType::Colossus && self.teams.len() > 1 {
            self.colossus = 3;
            for e in self.teams[1].members.clone() {
                self.apply_colossus(e);
            }
        }
    }
}
