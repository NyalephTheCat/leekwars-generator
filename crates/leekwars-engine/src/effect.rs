//! Effect instances and their store.
//!
//! An effect is shared by two lists — its target's `effects` and its caster's `launched` — so
//! instances live in a fight-level store and the lists hold [`EffectKey`]s.

use leekwars_data::{EffectModifiers, EffectType, EntityState};

use crate::map::EntityId;
use crate::stat::StatVec;

/// Key of an effect in the fight's store.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct EffectKey(pub u32);

/// The item an effect comes from.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemRef {
    /// Item id (weapon item id or chip id).
    pub id: i32,
    /// From a weapon (logged as `ADD_WEAPON_EFFECT`) rather than a chip.
    pub weapon: bool,
}

/// An effect applied to an entity.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectInstance {
    /// Type.
    pub kind: EffectType,
    /// Remaining turns (−1 infinite).
    pub turns: i32,
    /// Area factor.
    pub aoe: f64,
    /// Base value.
    pub v1: f64,
    /// Random extra value.
    pub v2: f64,
    /// Cast on a critical.
    pub critical: bool,
    /// Caster.
    pub caster: EntityId,
    /// Target.
    pub target: EntityId,
    /// Source item (none for engine-made effects).
    pub item: Option<ItemRef>,
    /// The cast's roll.
    pub jet: f64,
    /// Erosion rate.
    pub erosion_rate: f64,
    /// Total value of the previous effect parameter of the cast.
    pub previous_total: i32,
    /// Number of targets (or 1).
    pub target_count: i32,
    /// Propagation distance.
    pub propagate: i32,
    /// Modifiers.
    pub modifiers: EffectModifiers,
    /// Computed value.
    pub value: i32,
    /// Stat deltas this effect contributes.
    pub stats: StatVec,
    /// State this effect gives (ADD_STATE).
    pub state: Option<EntityState>,
    /// Id in the log (assigned when the add action is logged).
    pub log_id: i32,
}

impl EffectInstance {
    /// Critical multiplier (1.3 or 1.0).
    pub fn critical_power(&self) -> f64 {
        if self.critical { 1.3 } else { 1.0 }
    }

    /// Whether both effects come from the same item (or both from none).
    pub fn same_item(&self, other: Option<ItemRef>) -> bool {
        self.item.map(|i| i.id) == other.map(|i| i.id)
    }

    /// Heal, poison and aftereffect tick on their target's turns.
    pub fn is_periodic(&self) -> bool {
        matches!(
            self.kind,
            EffectType::Heal | EffectType::Poison | EffectType::Aftereffect
        )
    }
}

/// Store of the fight's effects. Keys are never reused.
#[derive(Clone, Debug, Default)]
pub struct EffectStore {
    slots: Vec<Option<EffectInstance>>,
}

impl EffectStore {
    /// An empty store with room for `n` effects.
    pub fn with_capacity(n: usize) -> Self {
        EffectStore {
            slots: Vec::with_capacity(n),
        }
    }

    /// Stores an effect.
    pub fn insert(&mut self, effect: EffectInstance) -> EffectKey {
        self.slots.push(Some(effect));
        EffectKey(self.slots.len() as u32 - 1)
    }

    /// An effect.
    pub fn get(&self, key: EffectKey) -> Option<&EffectInstance> {
        self.slots.get(key.0 as usize).and_then(Option::as_ref)
    }

    /// An effect, mutably.
    pub fn get_mut(&mut self, key: EffectKey) -> Option<&mut EffectInstance> {
        self.slots.get_mut(key.0 as usize).and_then(Option::as_mut)
    }

    /// Drops an effect.
    pub fn remove(&mut self, key: EffectKey) -> Option<EffectInstance> {
        self.slots.get_mut(key.0 as usize).and_then(Option::take)
    }
}
