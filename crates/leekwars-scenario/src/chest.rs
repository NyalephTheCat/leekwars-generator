//! Chests: the three kinds the site puts in fights, with their characteristics and chips as
//! real fight records show them, and the LeekScript AI that plays them.
//!
//! The site's server decides whether a fight has chests and gives them to the generator with
//! their characteristics and AI; the generator only places them (equally far from the nearest
//! leek of each side) and rewards their killer (`leekwars-engine`). A scenario asks for one
//! with an entity of type `chest` ([`crate::Entity::kind`]).

use leekwars_engine::stat::{FightStat, StatVec};

/// Chest kinds by name, from code 1 (`CHEST_WOOD`, `CHEST_IRON`, `CHEST_DIAMOND`).
pub(crate) const KIND_NAMES: [&str; 3] = ["wood", "iron", "diamond"];

/// The AI chests play unless the scenario gives one (`chest.ls`): heal and shield itself once
/// hurt, hit the nearest entity in reach.
pub const CHEST_AI: &str = include_str!("chest.ls");

/// Entry file name of [`CHEST_AI`].
pub const CHEST_AI_ENTRY: &str = "chest.leek";

/// A kind of chest: what every chest of that kind has, in every fight type and at every
/// level (identical in all 256 chest records read).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestKind {
    /// Code (`getChestType`, the record's `skin`): 1 wood, 2 iron, 3 diamond.
    pub code: i64,
    /// Name in records (`wood_chest`, …), also the name of the chest item.
    pub name: &'static str,
    /// Level (100, 200, 300): the killer's power reward follows from it.
    pub level: i32,
    /// Life.
    pub life: i32,
    /// Strength.
    pub strength: i32,
    /// Wisdom.
    pub wisdom: i32,
    /// Resistance.
    pub resistance: i32,
    /// Agility.
    pub agility: i32,
    /// Chips seen used (chip ids).
    pub chips: &'static [i32],
}

/// Turn points, movement points, frequency, cores and RAM of every chest.
const TP: i32 = 20;
const MP: i32 = 0;
const FREQUENCY: i32 = 100;
const CORES: i32 = 20;
const RAM: i32 = 10;

/// The chest kinds, by code − 1. Chips: cure 4, rock 7, shield 20, fortress 29, rockfall 32,
/// regeneration 35, remission 80.
pub const CHEST_KINDS: [ChestKind; 3] = [
    ChestKind {
        code: 1,
        name: "wood_chest",
        level: 100,
        life: 2000,
        strength: 500,
        wisdom: 200,
        resistance: 0,
        agility: 200,
        chips: &[4, 7],
    },
    ChestKind {
        code: 2,
        name: "iron_chest",
        level: 200,
        life: 5000,
        strength: 1000,
        wisdom: 500,
        resistance: 500,
        agility: 200,
        chips: &[80, 7, 32, 20],
    },
    ChestKind {
        code: 3,
        name: "diamond_chest",
        level: 300,
        life: 20000,
        strength: 2000,
        wisdom: 1000,
        resistance: 1000,
        agility: 200,
        chips: &[80, 7, 32, 29, 35],
    },
];

impl ChestKind {
    /// The kind of code `code` (1 to 3).
    pub fn from_code(code: i64) -> Option<&'static ChestKind> {
        usize::try_from(code - 1)
            .ok()
            .and_then(|i| CHEST_KINDS.get(i))
    }

    /// The kind named `name` (`wood`, `iron`, `diamond`, or the record name `wood_chest`, …).
    pub fn from_name(name: &str) -> Option<&'static ChestKind> {
        let short = name.strip_suffix("_chest").unwrap_or(name);
        KIND_NAMES
            .iter()
            .position(|n| *n == short)
            .map(|i| &CHEST_KINDS[i])
    }

    /// Its characteristics.
    pub fn stats(&self) -> StatVec {
        let mut base = StatVec::ZERO;
        for (stat, value) in [
            (FightStat::Life, self.life),
            (FightStat::Tp, TP),
            (FightStat::Mp, MP),
            (FightStat::Frequency, FREQUENCY),
            (FightStat::Cores, CORES),
            (FightStat::Ram, RAM),
            (FightStat::Strength, self.strength),
            (FightStat::Wisdom, self.wisdom),
            (FightStat::Agility, self.agility),
            (FightStat::Resistance, self.resistance),
        ] {
            base[stat] = value;
        }
        base
    }
}

/// [`CHEST_AI`] as the controller compiles it.
pub(crate) fn chest_ai() -> leekwars_ls::AiSource {
    leekwars_ls::AiSource {
        files: [(CHEST_AI_ENTRY.to_owned(), CHEST_AI.to_owned())]
            .into_iter()
            .collect(),
        entry: CHEST_AI_ENTRY.to_owned(),
        version: 4,
        strict: false,
    }
}
