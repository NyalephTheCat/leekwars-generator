//! Fight entities.

use leekwars_data::{EntityState, EntityType};

use crate::effect::EffectKey;
use crate::grid::CellId;
use crate::map::EntityId;
use crate::stat::{FightStat, StatVec};

/// A set of entity states (bit `n` = `EntityState` code `n`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct States(pub u32);

impl States {
    /// Whether the state is set.
    pub fn has(self, state: EntityState) -> bool {
        let code = i64::from(state);
        (0..32).contains(&code) && self.0 & (1 << code) != 0
    }

    /// Sets a state (codes outside 0..32 are ignored).
    pub fn insert(&mut self, state: EntityState) {
        let code = i64::from(state);
        if (0..32).contains(&code) {
            self.0 |= 1 << code;
        }
    }
}

/// An entity of the fight: leek, summon, turret, chest or mob.
#[derive(Clone, Debug)]
pub struct Entity {
    /// Fight id.
    pub id: EntityId,
    /// Database id (`−fid` for summons).
    pub real_id: i64,
    /// Kind.
    pub kind: EntityType,
    /// Engine team (0-based).
    pub team: usize,
    /// Level.
    pub level: i32,
    /// Name.
    pub name: String,
    /// Owner farmer id.
    pub farmer: i64,
    /// Is a summon.
    pub summon: bool,
    /// Summoner, for summons.
    pub owner: Option<EntityId>,
    /// Summon template, for summons.
    pub summon_template: Option<i32>,
    /// Base characteristics.
    pub base: StatVec,
    /// Sum of the stat deltas of the effects on the entity.
    pub buff: StatVec,
    /// Current life.
    pub life: i32,
    /// Maximum life.
    pub max_life: i32,
    /// TP spent this turn.
    pub used_tp: i32,
    /// MP spent this turn.
    pub used_mp: i32,
    /// Current cell (`None` when dead or not placed).
    pub cell: Option<CellId>,
    /// Weapons owned (item ids), in equipment order.
    pub weapons: Vec<i32>,
    /// Equipped weapon (item id).
    pub weapon: Option<i32>,
    /// Chips owned (chip ids), in equipment order.
    pub chips: Vec<i32>,
    /// Chip cooldowns (chip id → remaining), sorted by chip id.
    pub cooldowns: Vec<(i32, i32)>,
    /// Effects on the entity, in application order.
    pub effects: Vec<EffectKey>,
    /// Effects the entity cast and that are still stored, in application order.
    pub launched: Vec<EffectKey>,
    /// States derived from the effects.
    pub states: States,
    /// Uses of each item this turn (item id → count).
    pub item_uses: Vec<(i32, i32)>,
    /// `say` calls this turn.
    pub says: i32,
    /// `show` calls this turn.
    pub shows: i32,
    /// Times resurrected.
    pub resurrections: i32,
    /// Summoned on a critical.
    pub critical_summon: bool,
    /// Turn of creation (1 for the starting entities).
    pub birth_turn: i32,
}

impl Entity {
    /// A characteristic (`base + buff`, unclamped).
    pub fn stat(&self, stat: FightStat) -> i32 {
        self.base[stat].wrapping_add(self.buff[stat])
    }

    /// TP available.
    pub fn tp(&self) -> i32 {
        self.stat(FightStat::Tp) - self.used_tp
    }

    /// MP available.
    pub fn mp(&self) -> i32 {
        self.stat(FightStat::Mp) - self.used_mp
    }

    /// Whether the entity is alive.
    pub fn is_alive(&self) -> bool {
        self.life > 0
    }

    /// Whether the entity has a state.
    pub fn has_state(&self, state: EntityState) -> bool {
        self.states.has(state)
    }

    /// Remaining cooldown of a chip.
    pub fn cooldown(&self, chip: i32) -> Option<i32> {
        self.cooldowns
            .iter()
            .find(|&&(c, _)| c == chip)
            .map(|&(_, n)| n)
    }

    /// Sets a chip cooldown (`−1` stores 66, i.e. the rest of the fight).
    pub fn set_cooldown(&mut self, chip: i32, turns: i32) {
        let value = if turns == -1 { 66 } else { turns };
        match self.cooldowns.binary_search_by_key(&chip, |&(c, _)| c) {
            Ok(i) => self.cooldowns[i].1 = value,
            Err(i) => self.cooldowns.insert(i, (chip, value)),
        }
    }

    /// Start-of-turn tick: entries ≤ 1 are removed, others decrease.
    pub fn tick_cooldowns(&mut self) {
        self.cooldowns.retain_mut(|(_, n)| {
            if *n <= 1 {
                false
            } else {
                *n -= 1;
                true
            }
        });
    }

    /// Uses of an item this turn.
    pub fn uses(&self, item: i32) -> i32 {
        self.item_uses
            .iter()
            .find(|&&(i, _)| i == item)
            .map_or(0, |&(_, n)| n)
    }

    /// Records one use of an item.
    pub fn add_use(&mut self, item: i32) {
        match self.item_uses.iter_mut().find(|(i, _)| *i == item) {
            Some((_, n)) => *n += 1,
            None => self.item_uses.push((item, 1)),
        }
    }

    /// Adds life, clamped to `[0, max_life − life]`.
    pub fn add_life(&mut self, amount: i32) {
        let amount = amount.clamp(0, (self.max_life - self.life).max(0));
        self.life += amount;
    }
}
