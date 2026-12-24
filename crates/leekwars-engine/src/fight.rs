//! The fight state and its core operations: logging, the effect lifecycle, life and death.
//!
//! Rules: `docs/rules/effects.md` (§2, §3, §5, §7) and `docs/rules/turns.md` (§5).

use leekwars_data::{
    EffectModifiers, EffectType, EntityState, EntityType, FightContext, FightType,
};
use leekwars_fightlog::{Action, EffectSource};

use crate::catalog::Catalog;
use crate::effect::{EffectInstance, EffectKey, EffectStore, ItemRef};
use crate::entity::{Entity, States};
use crate::map::{EntityId, Map};
use crate::order::Order;
use crate::rng::FightRng;
use crate::stat::{FightStat, StatVec};

/// A team.
#[derive(Debug, Default)]
pub struct Team {
    /// Members in insertion order (summons appended when created).
    pub members: Vec<EntityId>,
    /// Team chip cooldowns (chip id → remaining), sorted.
    pub cooldowns: Vec<(i32, i32)>,
}

impl Clone for Team {
    fn clone(&self) -> Self {
        Team {
            members: self.members.clone(),
            cooldowns: self.cooldowns.clone(),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.members.clone_from(&source.members);
        self.cooldowns.clone_from(&source.cooldowns);
    }
}

/// Parameters of an effect to create (the inputs of the generator's `createEffect`).
#[derive(Clone, Copy, Debug)]
pub struct NewEffect {
    /// Type.
    pub kind: EffectType,
    /// Duration (0 instant, −1 infinite).
    pub turns: i32,
    /// Area factor.
    pub aoe: f64,
    /// Base value.
    pub v1: f64,
    /// Random extra value.
    pub v2: f64,
    /// Critical cast.
    pub critical: bool,
    /// Target.
    pub target: EntityId,
    /// Caster.
    pub caster: EntityId,
    /// Source item.
    pub item: Option<ItemRef>,
    /// The cast's roll.
    pub jet: f64,
    /// Merge into an existing equivalent effect instead of replacing it.
    pub stackable: bool,
    /// Total of the previous parameter of the cast.
    pub previous_total: i32,
    /// Target count (MULTIPLIED_BY_TARGETS) or 1.
    pub target_count: i32,
    /// Propagation distance.
    pub propagate: i32,
    /// Modifiers.
    pub modifiers: EffectModifiers,
}

impl NewEffect {
    /// An engine-made effect cast by an entity on itself: no item, infinite, irreducible.
    pub fn engine(kind: EffectType, entity: EntityId, v1: f64, stackable: bool) -> Self {
        NewEffect {
            kind,
            turns: -1,
            aoe: 1.0,
            v1,
            v2: 0.0,
            critical: false,
            target: entity,
            caster: entity,
            item: None,
            jet: 0.0,
            stackable,
            previous_total: 0,
            target_count: 1,
            propagate: 0,
            modifiers: EffectModifiers::IRREDUCTIBLE,
        }
    }
}

/// Kinds of life loss (they decide the logged action and who is credited).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DamageKind {
    /// Direct damage.
    Direct,
    /// Erosion only.
    Nova,
    /// Damage return.
    Return,
    /// Life damage.
    Life,
    /// Poison.
    Poison,
    /// Aftereffect.
    Aftereffect,
}

/// A fight in progress.
#[derive(Clone, Debug)]
pub struct Fight<'c> {
    /// Items of the game (shared, read-only).
    pub catalog: &'c Catalog,
    /// The fight's random generator.
    pub rng: FightRng,
    /// The map.
    pub map: Map,
    /// Entities, indexed by fight id.
    pub entities: Vec<Entity>,
    /// Teams, by engine team number.
    pub teams: Vec<Team>,
    /// Play order.
    pub order: Order,
    /// Start order (living and dead starting entities).
    pub initial_order: Vec<EntityId>,
    /// Fight type.
    pub fight_type: FightType,
    /// Fight context.
    pub context: FightContext,
    /// Effects.
    pub effects: EffectStore,
    /// The action log.
    pub log: Vec<Action>,
    /// Record actions in [`Fight::log`] (off for fast simulation: same rules and draws, no
    /// log).
    pub log_enabled: bool,
    /// Last `NEW_TURN` logged (1 before any).
    pub last_turn_logged: i32,
    /// Turn limit.
    pub max_turns: i32,
    /// The awakening plant whose AI is running, if any.
    pub awakening: Option<EntityId>,
    /// The fight is over.
    pub finished: bool,
    /// Colossus multiplier (0 outside colossus fights).
    pub colossus: i32,
    /// Capture the flag: the engine team that brought the enemy flag into its zone.
    pub captured: Option<usize>,
    /// Capture the flag: dead leeks and the turn they died.
    pub fallen: Vec<(EntityId, i32)>,
    /// Plants each entity woke since its last turn start (mover, plant).
    pub woken: Vec<(EntityId, EntityId)>,
    /// Loot of chests (chest → loot object), supplied by the host.
    pub chest_loot: Vec<(EntityId, serde_json::Value)>,
    /// Moves made inside an effect (permutation) whose plant triggers run after the effect.
    /// Cells closed by path searches so far (map-wide, never reset): LeekScript bills path
    /// searches by its growth (attacks spec §11.2).
    pub searched_cells: u64,
    pub(crate) deferred_moves: Vec<(EntityId, Option<crate::grid::CellId>, crate::grid::CellId)>,
    next_log_effect: i32,
    /// The entity whose AI part of the turn is in progress (between its turn start and its
    /// turn end), if any.
    pub(crate) in_turn: Option<EntityId>,
    /// Turns are driven by the step API ([`crate::step`]): `EndTurn` ends them.
    pub(crate) stepping: bool,
}

impl<'c> Fight<'c> {
    /// An empty fight shell; [`crate::setup`] fills it.
    pub fn new(
        catalog: &'c Catalog,
        seed: i32,
        fight_type: FightType,
        context: FightContext,
    ) -> Self {
        Fight {
            catalog,
            rng: FightRng::new(seed),
            map: Map::new(),
            entities: Vec::new(),
            teams: Vec::new(),
            order: Order::new(Vec::new()),
            initial_order: Vec::new(),
            fight_type,
            context,
            effects: EffectStore::with_capacity(8),
            log: Vec::new(),
            log_enabled: true,
            last_turn_logged: 1,
            max_turns: 64,
            awakening: None,
            finished: false,
            colossus: 0,
            captured: None,
            fallen: Vec::new(),
            woken: Vec::new(),
            chest_loot: Vec::new(),
            deferred_moves: Vec::new(),
            searched_cells: 0,
            next_log_effect: 0,
            in_turn: None,
            stepping: false,
        }
    }

    /// A copy of the fight state for search: everything but the log (empty, logging off).
    /// The copy can be stepped ([`crate::step`]): a turn in progress when it is taken —
    /// including the one a [`crate::turn::Controller`] is playing — continues in the copy and
    /// [`crate::step::Action::EndTurn`] ends it there.
    pub fn snapshot(&self) -> Fight<'c> {
        let mut copy = Fight::new(self.catalog, 0, self.fight_type, self.context);
        copy.copy_from(self);
        copy
    }

    /// Makes `self` a [`Fight::snapshot`] of `source`, reusing `self`'s buffers (entities'
    /// lists, effects, order, teams): no allocation once the buffers are large enough.
    pub fn copy_from(&mut self, source: &Fight<'c>) {
        // Exhaustive: a new field must be copied here too.
        let Fight {
            catalog,
            rng,
            map,
            entities,
            teams,
            order,
            initial_order,
            fight_type,
            context,
            effects,
            log: _,
            log_enabled: _,
            last_turn_logged,
            max_turns,
            awakening,
            finished,
            colossus,
            captured,
            fallen,
            woken,
            chest_loot,
            searched_cells,
            deferred_moves,
            next_log_effect,
            in_turn,
            stepping: _,
        } = source;
        self.catalog = catalog;
        self.rng = *rng;
        self.map.clone_from(map);
        self.entities.clone_from(entities);
        self.teams.clone_from(teams);
        self.order.clone_from(order);
        self.initial_order.clone_from(initial_order);
        self.fight_type = *fight_type;
        self.context = *context;
        self.effects.clone_from(effects);
        self.log.clear();
        self.log_enabled = false;
        self.last_turn_logged = *last_turn_logged;
        self.max_turns = *max_turns;
        self.awakening = *awakening;
        self.finished = *finished;
        self.colossus = *colossus;
        self.captured = *captured;
        self.fallen.clone_from(fallen);
        self.woken.clone_from(woken);
        self.chest_loot.clone_from(chest_loot);
        self.searched_cells = *searched_cells;
        self.deferred_moves.clone_from(deferred_moves);
        self.next_log_effect = *next_log_effect;
        self.in_turn = *in_turn;
        self.stepping = true;
    }

    /// An entity.
    pub fn entity(&self, id: EntityId) -> &Entity {
        &self.entities[usize::from(id.0)]
    }

    /// An entity, mutably.
    pub fn entity_mut(&mut self, id: EntityId) -> &mut Entity {
        &mut self.entities[usize::from(id.0)]
    }

    /// Logs an action.
    pub fn log(&mut self, action: Action) {
        if self.log_enabled {
            self.log.push(action);
        }
    }

    fn fid(id: EntityId) -> i32 {
        i32::from(id.0)
    }

    /// An effect.
    pub fn effect(&self, key: EffectKey) -> &EffectInstance {
        self.effects.get(key).expect("live effect key")
    }

    // ----------------------------------------------------------------------------------------
    // Effect lifecycle (effects spec §3)
    // ----------------------------------------------------------------------------------------

    /// Creates an effect: replacement, apply, merge or store. Returns the effect total value.
    pub fn create_effect(&mut self, new: NewEffect) -> i32 {
        let code = i64::from(new.kind);
        if code <= 0 || code > 65 || matches!(code, 33..=36 | 43 | 50 | 55 | 56 | 58 | 63) {
            return 0;
        }
        let mut erosion_rate = if new.kind == EffectType::Poison {
            0.10
        } else {
            0.05
        };
        if new.critical {
            erosion_rate += 0.10;
        }
        let stacks = new.stackable && new.kind != EffectType::AddState;

        // Replacement before apply.
        if new.turns != 0 && !stacks {
            let found = self.entity(new.target).effects.iter().copied().find(|&k| {
                let e = self.effect(k);
                e.kind == new.kind && e.same_item(new.item)
            });
            if let Some(old) = found {
                let caster = self.effect(old).caster;
                self.entity_mut(caster).launched.retain(|&k| k != old);
                self.remove_effect(new.target, old);
            }
        }

        let mut effect = EffectInstance {
            kind: new.kind,
            turns: new.turns,
            aoe: new.aoe,
            v1: new.v1,
            v2: new.v2,
            critical: new.critical,
            caster: new.caster,
            target: new.target,
            item: new.item,
            jet: new.jet,
            erosion_rate,
            previous_total: new.previous_total,
            target_count: new.target_count,
            propagate: new.propagate,
            modifiers: new.modifiers,
            value: 0,
            stats: StatVec::ZERO,
            state: None,
            log_id: -1,
        };
        self.apply_effect(&mut effect);

        // Merge into an existing equivalent effect.
        if effect.value > 0 && effect.kind != EffectType::AddState {
            let found = self.entity(new.target).effects.iter().copied().find(|&k| {
                let e = self.effect(k);
                e.same_item(new.item)
                    && e.kind == new.kind
                    && e.turns == new.turns
                    && e.caster == new.caster
            });
            if let Some(existing) = found {
                let e = self.effects.get_mut(existing).expect("live effect");
                e.value += effect.value;
                for slot in 0..e.stats.0.len() {
                    let s = e.stats.0[slot];
                    if s != 0 {
                        e.stats.0[slot] += if s > 0 { effect.value } else { -effect.value };
                    }
                }
                let log_id = e.log_id;
                self.log(Action::StackEffect {
                    effect: log_id,
                    value: i64::from(effect.value),
                });
                return effect.value;
            }
        }

        // Store.
        let value = effect.value;
        if new.turns != 0 && value > 0 {
            effect.log_id = self.next_log_effect;
            self.next_log_effect += 1;
            let action = Action::AddEffect {
                source: match effect.item {
                    Some(ItemRef { weapon: true, .. }) => EffectSource::Weapon,
                    _ => EffectSource::Chip,
                },
                item: effect.item.map_or(0, |i| i.id),
                effect: effect.log_id,
                caster: Self::fid(new.caster),
                target: Self::fid(new.target),
                kind: effect.kind,
                value: i64::from(value),
                turns: new.turns,
                modifiers: (new.modifiers.bits() != 0).then(|| i32::from(new.modifiers.bits())),
            };
            let key = self.effects.insert(effect);
            self.entity_mut(new.target).effects.push(key);
            self.entity_mut(new.caster).launched.push(key);
            self.log(action);
        }
        value
    }

    /// Removes an effect from its target (logging `REMOVE_EFFECT`) and recomputes the target's
    /// buffs. The caster's launched list is the caller's business.
    pub fn remove_effect(&mut self, target: EntityId, key: EffectKey) {
        let entity = self.entity_mut(target);
        let before = entity.effects.len();
        entity.effects.retain(|&k| k != key);
        if entity.effects.len() != before {
            let log_id = self.effect(key).log_id;
            self.log(Action::RemoveEffect { effect: log_id });
            self.recompute_buffs(target);
        }
    }

    /// Removes an effect from its caster's launched list and from its target (with log).
    pub fn expire_effect(&mut self, key: EffectKey) {
        let (caster, target) = {
            let e = self.effect(key);
            (e.caster, e.target)
        };
        self.entity_mut(caster).launched.retain(|&k| k != key);
        self.remove_effect(target, key);
    }

    /// Rebuilds an entity's buffs and states from the effects on it.
    pub fn recompute_buffs(&mut self, id: EntityId) {
        let mut buff = StatVec::ZERO;
        let mut states = States::default();
        for &key in &self.entity(id).effects {
            let e = self.effect(key);
            buff.add(&e.stats);
            if let Some(state) = e.state {
                states.insert(state);
            }
        }
        let entity = self.entity_mut(id);
        entity.buff = buff;
        entity.states = states;
    }

    /// Pushes an incremental buff delta to an entity and records it in the effect.
    pub(crate) fn push_stat(&mut self, effect: &mut EffectInstance, stat: FightStat, delta: i32) {
        effect.stats[stat] += delta;
        let target = effect.target;
        let entity = self.entity_mut(target);
        entity.buff[stat] = entity.buff[stat].wrapping_add(delta);
    }

    // ----------------------------------------------------------------------------------------
    // Life and death (effects spec §7, turns spec §5)
    // ----------------------------------------------------------------------------------------

    /// Removes life and max life (erosion); kills the entity if its life reaches 0.
    pub fn remove_life(&mut self, id: EntityId, pv: i32, erosion: i32, attacker: Option<EntityId>) {
        let entity = self.entity_mut(id);
        if entity.life <= 0 {
            return;
        }
        let pv = pv.max(0).min(entity.life);
        let erosion = erosion.max(0);
        entity.life -= pv;
        entity.max_life = (entity.max_life - erosion).max(1);
        if entity.life <= 0 {
            self.on_player_die(id, attacker);
            self.die(id);
        }
    }

    fn on_player_die(&mut self, victim: EntityId, killer: Option<EntityId>) {
        self.order.remove(victim);
        if let Some(cell) = self.entity(victim).cell {
            self.map.vacate(cell);
        }
        self.entity_mut(victim).cell = None;
        self.log(Action::PlayerDead {
            entity: Self::fid(victim),
            killer: killer.map(Self::fid),
        });
        let victim_summon = self.entity(victim).summon;
        if let Some(killer) = killer {
            if self.fight_type == FightType::BattleRoyale {
                let base = if victim_summon { 2 } else { 10 };
                let victim_power = self
                    .entity(victim)
                    .effects
                    .iter()
                    .map(|&k| self.effect(k))
                    .find(|e| e.kind == EffectType::RawBuffPower && e.item.is_none())
                    .map_or(0, |e| e.value / 2);
                self.add_power(killer, base + victim_power);
            }
            if self.entity(victim).kind == EntityType::Chest
                && self.entity(victim).resurrections == 0
            {
                if self.context != FightContext::Challenge {
                    let loot = self
                        .chest_loot
                        .iter()
                        .find(|(c, _)| *c == victim)
                        .map_or_else(|| serde_json::json!({}), |(_, l)| l.clone());
                    self.log(Action::OpenChest {
                        entity: Self::fid(killer),
                        chest: Self::fid(victim),
                        loot,
                    });
                }
                let power = match self.entity(victim).level {
                    100 => 10,
                    200 => 50,
                    _ => 100,
                };
                self.add_power(killer, power);
            }
        }
        if !victim_summon {
            let team = self.entity(victim).team;
            let mates: Vec<EntityId> = self.teams[team]
                .members
                .iter()
                .copied()
                .filter(|&m| m != victim && self.entity(m).is_alive())
                .collect();
            for mate in mates {
                self.passive(mate, EffectType::AllyKilledToAgility, 0);
            }
        }
        if let Some(killer) = killer {
            self.passive(killer, EffectType::KillToTp, 0);
        }
    }

    fn add_power(&mut self, entity: EntityId, value: i32) {
        self.create_effect(NewEffect::engine(
            EffectType::RawBuffPower,
            entity,
            f64::from(value),
            true,
        ));
    }

    fn die(&mut self, id: EntityId) {
        self.entity_mut(id).life = 0;
        if self.fight_type == crate::flag::CAPTURE_FLAG && !self.entity(id).summon {
            let turn = self.order.turn();
            self.fallen.push((id, turn));
        }
        // Effects it cast are removed from their targets, front first.
        while let Some(&key) = self.entity(id).launched.first() {
            self.entity_mut(id).launched.remove(0);
            if let Some(target) = self.effects.get(key).map(|e| e.target) {
                self.remove_effect(target, key);
            }
        }
        // Effects on it are dropped silently.
        let on_it = std::mem::take(&mut self.entity_mut(id).effects);
        for key in on_it {
            if let Some(caster) = self.effects.get(key).map(|e| e.caster) {
                self.entity_mut(caster).launched.retain(|&k| k != key);
            }
        }
        self.recompute_buffs(id);
        // Its summons die with it.
        let team = self.entity(id).team;
        let summons: Vec<EntityId> = self.teams[team]
            .members
            .iter()
            .copied()
            .filter(|&m| {
                let e = self.entity(m);
                e.summon && e.owner == Some(id) && e.is_alive()
            })
            .collect();
        for summon in summons {
            if self.entity(summon).is_alive() {
                self.on_player_die(summon, None);
                self.die(summon);
            }
        }
    }

    // ----------------------------------------------------------------------------------------
    // Passive weapon effects (effects spec §5)
    // ----------------------------------------------------------------------------------------

    /// Runs an entity's passive weapon effects of one trigger kind with an input amount.
    pub fn passive(&mut self, owner: EntityId, trigger: EffectType, input: i32) {
        if !self.entity(owner).is_alive() {
            return;
        }
        let (created, uses_input, tc) = match trigger {
            EffectType::DamageToAbsoluteShield => (EffectType::RawAbsoluteShield, true, 0),
            EffectType::DamageToStrength => (EffectType::RawBuffStrength, true, 0),
            EffectType::DamageToResistance => (EffectType::RawBuffResistance, true, 0),
            EffectType::NovaDamageToMagic => (EffectType::RawBuffMagic, true, 0),
            EffectType::PoisonToScience => (EffectType::RawBuffScience, true, 0),
            EffectType::MovedToMp => (EffectType::RawBuffMp, false, 1),
            EffectType::AllyKilledToAgility => (EffectType::RawBuffAgility, false, 0),
            EffectType::KillToTp => (EffectType::RawBuffTp, false, 1),
            _ => return,
        };
        let catalog = self.catalog;
        for i in 0..self.entity(owner).weapons.len() {
            let weapon = self.entity(owner).weapons[i];
            let Some(attack) = catalog.weapon(weapon) else {
                continue;
            };
            for p in attack.passives.iter().filter(|p| p.kind == trigger) {
                let v1 = if uses_input {
                    f64::from(input) * (p.value1 / 100.0)
                } else {
                    p.value1
                };
                let v2 = if trigger == EffectType::KillToTp {
                    p.value1
                } else {
                    0.0
                };
                let stackable = trigger == EffectType::KillToTp
                    || p.modifiers.contains(EffectModifiers::STACKABLE);
                self.create_effect(NewEffect {
                    kind: created,
                    turns: p.turns,
                    aoe: 1.0,
                    v1,
                    v2,
                    critical: false,
                    target: owner,
                    caster: owner,
                    item: Some(ItemRef {
                        id: weapon,
                        weapon: true,
                    }),
                    jet: 0.0,
                    stackable,
                    previous_total: 0,
                    target_count: tc,
                    propagate: 0,
                    modifiers: p.modifiers,
                });
            }
        }
    }

    /// Critical-to-heal passives after a critical use (one RNG draw each while not at full
    /// life).
    pub fn critical_passives(&mut self, owner: EntityId) {
        if !self.entity(owner).is_alive() {
            return;
        }
        let catalog = self.catalog;
        for i in 0..self.entity(owner).weapons.len() {
            let weapon = self.entity(owner).weapons[i];
            let Some(attack) = catalog.weapon(weapon) else {
                continue;
            };
            for p in attack
                .passives
                .iter()
                .filter(|p| p.kind == EffectType::CriticalToHeal)
            {
                let e = self.entity(owner);
                if e.life >= e.max_life {
                    continue;
                }
                let jet = self.rng.next_f64();
                self.create_effect(NewEffect {
                    kind: EffectType::RawHeal,
                    turns: 0,
                    aoe: 1.0,
                    v1: p.value1,
                    v2: p.value2,
                    critical: false,
                    target: owner,
                    caster: owner,
                    item: Some(ItemRef {
                        id: weapon,
                        weapon: true,
                    }),
                    jet,
                    stackable: false,
                    previous_total: 0,
                    target_count: 1,
                    propagate: 0,
                    modifiers: p.modifiers,
                });
            }
        }
    }

    /// Whether an entity has a state.
    pub fn has_state(&self, id: EntityId, state: EntityState) -> bool {
        self.entity(id).has_state(state)
    }
}
