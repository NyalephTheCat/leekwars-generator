// Generated from docs/rules/fight-functions.md §11 (values of the site list, plus the
// registry's older names the site does not list).

use super::Constant;
use super::ConstantValue::{Int, Real};

/// The fight constants (467).
pub static CONSTANTS: [Constant; 467] = [
    Constant {
        name: "EFFECT_MODIFIER_STACKABLE",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_MODIFIER_MULTIPLIED_BY_TARGETS",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_MODIFIER_ON_CASTER",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_MODIFIER_NOT_REPLACEABLE",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_MODIFIER_IRREDUCTIBLE",
        value: Int(16),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_TARGET_NOT_CASTER",
        value: Int(0),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_TARGET_ENEMIES",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_TARGET_ALLIES",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_TARGET_CASTER",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_TARGET_NON_SUMMONS",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_TARGET_SUMMONS",
        value: Int(16),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_TARGET_ALWAYS_CASTER",
        value: Int(32),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_DAMAGE",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_HEAL",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_BUFF_FORCE",
        value: Int(3),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_BUFF_STRENGTH",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_BUFF_AGILITY",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RELATIVE_SHIELD",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_ABSOLUTE_SHIELD",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_BUFF_MP",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_BUFF_TP",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_DEBUFF",
        value: Int(9),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_TELEPORT",
        value: Int(10),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_INVERT",
        value: Int(11),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_BOOST_MAX_LIFE",
        value: Int(12),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_POISON",
        value: Int(13),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_SUMMON",
        value: Int(14),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RESURRECT",
        value: Int(15),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_KILL",
        value: Int(16),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_SHACKLE_MP",
        value: Int(17),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_SHACKLE_TP",
        value: Int(18),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_SHACKLE_STRENGTH",
        value: Int(19),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_DAMAGE_RETURN",
        value: Int(20),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_BUFF_RESISTANCE",
        value: Int(21),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_BUFF_WISDOM",
        value: Int(22),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_ANTIDOTE",
        value: Int(23),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_SHACKLE_MAGIC",
        value: Int(24),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_AFTEREFFECT",
        value: Int(25),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_VULNERABILITY",
        value: Int(26),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_ABSOLUTE_VULNERABILITY",
        value: Int(27),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_LIFE_DAMAGE",
        value: Int(28),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_STEAL_ABSOLUTE_SHIELD",
        value: Int(29),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_NOVA_DAMAGE",
        value: Int(30),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_BUFF_MP",
        value: Int(31),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_BUFF_TP",
        value: Int(32),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_POISON_TO_SCIENCE",
        value: Int(33),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_DAMAGE_TO_ABSOLUTE_SHIELD",
        value: Int(34),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_DAMAGE_TO_STRENGTH",
        value: Int(35),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_NOVA_DAMAGE_TO_MAGIC",
        value: Int(36),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_ABSOLUTE_SHIELD",
        value: Int(37),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_BUFF_STRENGTH",
        value: Int(38),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_BUFF_MAGIC",
        value: Int(39),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_BUFF_SCIENCE",
        value: Int(40),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_BUFF_AGILITY",
        value: Int(41),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_BUFF_RESISTANCE",
        value: Int(42),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_PROPAGATION",
        value: Int(43),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_BUFF_WISDOM",
        value: Int(44),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_NOVA_VITALITY",
        value: Int(45),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_ATTRACT",
        value: Int(46),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_SLIDE_TO",
        value: Int(46),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_SHACKLE_AGILITY",
        value: Int(47),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_SHACKLE_WISDOM",
        value: Int(48),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_REMOVE_SHACKLES",
        value: Int(49),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_MOVED_TO_MP",
        value: Int(50),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_PUSH",
        value: Int(51),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_BUFF_POWER",
        value: Int(52),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_REPEL",
        value: Int(53),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_RELATIVE_SHIELD",
        value: Int(54),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_ALLY_KILLED_TO_AGILITY",
        value: Int(55),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_KILL_TO_TP",
        value: Int(56),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_HEAL",
        value: Int(57),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_CRITICAL_TO_HEAL",
        value: Int(58),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_ADD_STATE",
        value: Int(59),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_TOTAL_DEBUFF",
        value: Int(60),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_STEAL_LIFE",
        value: Int(61),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_MULTIPLY_STATS",
        value: Int(62),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_DAMAGE_TO_RESISTANCE",
        value: Int(63),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_SUPERINFECTION",
        value: Int(64),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_RAW_SHACKLE_STRENGTH",
        value: Int(65),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_DAMAGE_TO_VITALITY",
        value: Int(66),
        deprecated: false,
    },
    Constant {
        name: "STAT_LIFE",
        value: Int(0),
        deprecated: false,
    },
    Constant {
        name: "STAT_TP",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "STAT_MP",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "STAT_STRENGTH",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "STAT_AGILITY",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "STAT_FREQUENCY",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "STAT_WISDOM",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "STAT_ABSOLUTE_SHIELD",
        value: Int(9),
        deprecated: false,
    },
    Constant {
        name: "STAT_RELATIVE_SHIELD",
        value: Int(10),
        deprecated: false,
    },
    Constant {
        name: "STAT_RESISTANCE",
        value: Int(11),
        deprecated: false,
    },
    Constant {
        name: "STAT_SCIENCE",
        value: Int(12),
        deprecated: false,
    },
    Constant {
        name: "STAT_MAGIC",
        value: Int(13),
        deprecated: false,
    },
    Constant {
        name: "STAT_DAMAGE_RETURN",
        value: Int(14),
        deprecated: false,
    },
    Constant {
        name: "STAT_POWER",
        value: Int(15),
        deprecated: false,
    },
    Constant {
        name: "STAT_CORES",
        value: Int(16),
        deprecated: false,
    },
    Constant {
        name: "STAT_RAM",
        value: Int(17),
        deprecated: false,
    },
    Constant {
        name: "STATE_UNHEALABLE",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "STATE_INVINCIBLE",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "STATE_PACIFIST",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "STATE_DENSE",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "STATE_ROOTED",
        value: Int(9),
        deprecated: false,
    },
    Constant {
        name: "STATE_STATIC",
        value: Int(11),
        deprecated: false,
    },
    Constant {
        name: "STATE_STERILE",
        value: Int(12),
        deprecated: false,
    },
    Constant {
        name: "STATE_AMPUTATED",
        value: Int(13),
        deprecated: false,
    },
    Constant {
        name: "USE_INVALID_STATE",
        value: Int(-8),
        deprecated: false,
    },
    Constant {
        name: "USE_MAX_USES",
        value: Int(-7),
        deprecated: false,
    },
    Constant {
        name: "USE_RESURRECT_INVALID_ENTITY",
        value: Int(-6),
        deprecated: false,
    },
    Constant {
        name: "USE_TOO_MANY_SUMMONS",
        value: Int(-5),
        deprecated: false,
    },
    Constant {
        name: "USE_INVALID_POSITION",
        value: Int(-4),
        deprecated: false,
    },
    Constant {
        name: "USE_INVALID_COOLDOWN",
        value: Int(-3),
        deprecated: false,
    },
    Constant {
        name: "USE_NOT_ENOUGH_TP",
        value: Int(-2),
        deprecated: false,
    },
    Constant {
        name: "USE_INVALID_TARGET",
        value: Int(-1),
        deprecated: false,
    },
    Constant {
        name: "USE_FAILED",
        value: Int(0),
        deprecated: true,
    },
    Constant {
        name: "USE_SUCCESS",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "USE_CRITICAL",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "ENTITY_LEEK",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "ENTITY_BULB",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "ENTITY_TURRET",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "ENTITY_CHEST",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "ENTITY_MOB",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "ENTITY_PLANT",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "BULB_PUNY",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "BULB_FIRE",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "BULB_HEALER",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "BULB_ROCKY",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "BULB_ICED",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "BULB_LIGHTNING",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "BULB_METALLIC",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "BULB_WIZARD",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "BULB_TACTICIAN",
        value: Int(11),
        deprecated: false,
    },
    Constant {
        name: "BULB_SAVANT",
        value: Int(12),
        deprecated: false,
    },
    Constant {
        name: "PLANT_CORN",
        value: Int(9),
        deprecated: false,
    },
    Constant {
        name: "PLANT_CHILLI_PEPPER",
        value: Int(10),
        deprecated: false,
    },
    Constant {
        name: "PLANT_PROTOTAXITE",
        value: Int(13),
        deprecated: false,
    },
    Constant {
        name: "MOB_NASU_SAMURAI",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "MOB_FENNEL_KING",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "MOB_EVIL_PUMPKIN",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "MOB_GRAAL",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "MOB_RED_CRYSTAL",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "MOB_GREEN_CRYSTAL",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "MOB_BLUE_CRYSTAL",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "MOB_YELLOW_CRYSTAL",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "MOB_TURBAN",
        value: Int(9),
        deprecated: false,
    },
    Constant {
        name: "MOB_WARTY",
        value: Int(10),
        deprecated: false,
    },
    Constant {
        name: "MOB_HUBBARD",
        value: Int(11),
        deprecated: false,
    },
    Constant {
        name: "MOB_OFFSPRING",
        value: Int(12),
        deprecated: false,
    },
    Constant {
        name: "MOB_NASU_SEITO",
        value: Int(13),
        deprecated: false,
    },
    Constant {
        name: "MOB_NASU_WARRIOR",
        value: Int(14),
        deprecated: false,
    },
    Constant {
        name: "MOB_NASU_RONIN",
        value: Int(15),
        deprecated: false,
    },
    Constant {
        name: "MOB_FENNEL_KNIGHT",
        value: Int(16),
        deprecated: false,
    },
    Constant {
        name: "MOB_FENNEL_SQUIRE",
        value: Int(17),
        deprecated: false,
    },
    Constant {
        name: "MOB_FENNEL_SCRIBE",
        value: Int(18),
        deprecated: false,
    },
    Constant {
        name: "BOSS_NASU_SAMOURAI",
        value: Int(1),
        deprecated: true,
    },
    Constant {
        name: "BOSS_NASU_SAMURAI",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "BOSS_FENNEL_KING",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "BOSS_EVIL_PUMPKIN",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "BOSS_FENNEL_PUMPKIN",
        value: Int(1023),
        deprecated: false,
    },
    Constant {
        name: "CHEST_WOOD",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "CHEST_IRON",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "CHEST_DIAMOND",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "CELL_EMPTY",
        value: Int(0),
        deprecated: false,
    },
    Constant {
        name: "CELL_ENTITY",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "CELL_PLAYER",
        value: Int(1),
        deprecated: true,
    },
    Constant {
        name: "CELL_OBSTACLE",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "MAP_NEXUS",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "MAP_FACTORY",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "MAP_DESERT",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "MAP_FOREST",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "MAP_GLACIER",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "MAP_BEACH",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "MAP_TEMPLE",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "MAP_TEIEN",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "MAP_CASTLE",
        value: Int(9),
        deprecated: false,
    },
    Constant {
        name: "MAP_CEMETERY",
        value: Int(10),
        deprecated: false,
    },
    Constant {
        name: "MAP_CHESS",
        value: Int(11),
        deprecated: false,
    },
    Constant {
        name: "AREA_POINT",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "AREA_LASER_LINE",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "AREA_CIRCLE_1",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "AREA_PLUS_1",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "AREA_CIRCLE_2",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "AREA_CIRCLE_3",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "AREA_PLUS_2",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "AREA_PLUS_3",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "AREA_X_1",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "AREA_X_2",
        value: Int(9),
        deprecated: false,
    },
    Constant {
        name: "AREA_X_3",
        value: Int(10),
        deprecated: false,
    },
    Constant {
        name: "AREA_SQUARE_1",
        value: Int(11),
        deprecated: false,
    },
    Constant {
        name: "AREA_SQUARE_2",
        value: Int(12),
        deprecated: false,
    },
    Constant {
        name: "AREA_FIRST_INLINE",
        value: Int(13),
        deprecated: false,
    },
    Constant {
        name: "AREA_ENEMIES",
        value: Int(14),
        deprecated: false,
    },
    Constant {
        name: "AREA_ALLIES",
        value: Int(15),
        deprecated: false,
    },
    Constant {
        name: "AREA_PERPENDICULAR_LINE",
        value: Int(16),
        deprecated: false,
    },
    Constant {
        name: "LAUNCH_TYPE_LINE",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "LAUNCH_TYPE_DIAGONAL",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "LAUNCH_TYPE_STAR",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "LAUNCH_TYPE_STAR_INVERTED",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "LAUNCH_TYPE_DIAGONAL_INVERTED",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "LAUNCH_TYPE_LINE_INVERTED",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "LAUNCH_TYPE_CIRCLE",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_TYPE_CAPTURE_FLAG",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "ENTITY_FLAG",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_TYPE_SOLO",
        value: Int(0),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_TYPE_FARMER",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_TYPE_TEAM",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_TYPE_BATTLE_ROYALE",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_TYPE_BOSS",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_TYPE_WAR",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_TYPE_CHEST_HUNT",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_TYPE_COLOSSUS",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_CONTEXT_TEST",
        value: Int(0),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_CONTEXT_CHALLENGE",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_CONTEXT_GARDEN",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_CONTEXT_TOURNAMENT",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_CONTEXT_AI_TOURNAMENT",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "FIGHT_CONTEXT_BATTLE_ROYALE",
        value: Int(5),
        deprecated: true,
    },
    Constant {
        name: "MESSAGE_HEAL",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_ATTACK",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_DEBUFF",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_SHIELD",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_BUFF_MP",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_BUFF_TP",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_BUFF_STRENGTH",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_BUFF_AGILITY",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_MOVE_TOWARD",
        value: Int(9),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_MOVE_AWAY",
        value: Int(10),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_MOVE_TOWARD_CELL",
        value: Int(11),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_MOVE_AWAY_CELL",
        value: Int(12),
        deprecated: false,
    },
    Constant {
        name: "MESSAGE_CUSTOM",
        value: Int(13),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_PISTOL",
        value: Int(37),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_MACHINE_GUN",
        value: Int(38),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_DOUBLE_GUN",
        value: Int(39),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_DESTROYER",
        value: Int(40),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_SHOTGUN",
        value: Int(41),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_LASER",
        value: Int(42),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_GRENADE_LAUNCHER",
        value: Int(43),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_ELECTRISOR",
        value: Int(44),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_MAGNUM",
        value: Int(45),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_FLAME_THROWER",
        value: Int(46),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_M_LASER",
        value: Int(47),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_GAZOR",
        value: Int(48),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_B_LASER",
        value: Int(60),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_KATANA",
        value: Int(107),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_BROADSWORD",
        value: Int(108),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_AXE",
        value: Int(109),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_J_LASER",
        value: Int(115),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_ILLICIT_GRENADE_LAUNCHER",
        value: Int(116),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_MYSTERIOUS_ELECTRISOR",
        value: Int(117),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_UNBRIDLED_GAZOR",
        value: Int(118),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_REVOKED_M_LASER",
        value: Int(119),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_RIFLE",
        value: Int(151),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_RHINO",
        value: Int(153),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_EXPLORER_RIFLE",
        value: Int(175),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_LIGHTNINGER",
        value: Int(180),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_NEUTRINO",
        value: Int(182),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_BAZOOKA",
        value: Int(184),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_DARK_KATANA",
        value: Int(187),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_ENHANCED_LIGHTNINGER",
        value: Int(225),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_UNSTABLE_DESTROYER",
        value: Int(226),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_SWORD",
        value: Int(277),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_HEAVY_SWORD",
        value: Int(278),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_ODACHI",
        value: Int(408),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_EXCALIBUR",
        value: Int(409),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_SCYTHE",
        value: Int(410),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_QUANTUM_RIFLE",
        value: Int(428),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_DESERT_SABER",
        value: Int(429),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_SUN_SPEAR",
        value: Int(440),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_PLUTONIUM_BAZOOKA",
        value: Int(506),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_GLOWING_SABER",
        value: Int(609),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_FIREWORK",
        value: Int(626),
        deprecated: false,
    },
    Constant {
        name: "WEAPON_LEEK_SABER",
        value: Int(651),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SHOCK",
        value: Int(1),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ICE",
        value: Int(2),
        deprecated: false,
    },
    Constant {
        name: "CHIP_BANDAGE",
        value: Int(3),
        deprecated: false,
    },
    Constant {
        name: "CHIP_CURE",
        value: Int(4),
        deprecated: false,
    },
    Constant {
        name: "CHIP_FLAME",
        value: Int(5),
        deprecated: false,
    },
    Constant {
        name: "CHIP_FLASH",
        value: Int(6),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ROCK",
        value: Int(7),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PROTEIN",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "CHIP_STRETCHING",
        value: Int(9),
        deprecated: false,
    },
    Constant {
        name: "CHIP_DRIP",
        value: Int(10),
        deprecated: false,
    },
    Constant {
        name: "CHIP_VACCINE",
        value: Int(11),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SEVEN_LEAGUE_BOOTS",
        value: Int(12),
        deprecated: false,
    },
    Constant {
        name: "CHIP_WINGED_BOOTS",
        value: Int(13),
        deprecated: false,
    },
    Constant {
        name: "CHIP_LEATHER_BOOTS",
        value: Int(14),
        deprecated: false,
    },
    Constant {
        name: "CHIP_MOTIVATION",
        value: Int(15),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ADRENALINE",
        value: Int(16),
        deprecated: false,
    },
    Constant {
        name: "CHIP_RAGE",
        value: Int(17),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SPARK",
        value: Int(18),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PEBBLE",
        value: Int(19),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SHIELD",
        value: Int(20),
        deprecated: false,
    },
    Constant {
        name: "CHIP_HELMET",
        value: Int(21),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ARMOR",
        value: Int(22),
        deprecated: false,
    },
    Constant {
        name: "CHIP_WALL",
        value: Int(23),
        deprecated: false,
    },
    Constant {
        name: "CHIP_RAMPART",
        value: Int(24),
        deprecated: false,
    },
    Constant {
        name: "CHIP_STEROID",
        value: Int(25),
        deprecated: false,
    },
    Constant {
        name: "CHIP_DOPING",
        value: Int(26),
        deprecated: false,
    },
    Constant {
        name: "CHIP_REFLEXES",
        value: Int(27),
        deprecated: false,
    },
    Constant {
        name: "CHIP_WARM_UP",
        value: Int(28),
        deprecated: false,
    },
    Constant {
        name: "CHIP_FORTRESS",
        value: Int(29),
        deprecated: false,
    },
    Constant {
        name: "CHIP_STALACTITE",
        value: Int(30),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ICEBERG",
        value: Int(31),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ROCKFALL",
        value: Int(32),
        deprecated: false,
    },
    Constant {
        name: "CHIP_LIGHTNING",
        value: Int(33),
        deprecated: false,
    },
    Constant {
        name: "CHIP_LIBERATION",
        value: Int(34),
        deprecated: false,
    },
    Constant {
        name: "CHIP_REGENERATION",
        value: Int(35),
        deprecated: false,
    },
    Constant {
        name: "CHIP_METEORITE",
        value: Int(36),
        deprecated: false,
    },
    Constant {
        name: "CHIP_TELEPORTATION",
        value: Int(59),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ARMORING",
        value: Int(67),
        deprecated: false,
    },
    Constant {
        name: "CHIP_INVERSION",
        value: Int(68),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PUNY_BULB",
        value: Int(73),
        deprecated: false,
    },
    Constant {
        name: "CHIP_FIRE_BULB",
        value: Int(74),
        deprecated: false,
    },
    Constant {
        name: "CHIP_HEALER_BULB",
        value: Int(75),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ROCKY_BULB",
        value: Int(76),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ICED_BULB",
        value: Int(77),
        deprecated: false,
    },
    Constant {
        name: "CHIP_LIGHTNING_BULB",
        value: Int(78),
        deprecated: false,
    },
    Constant {
        name: "CHIP_METALLIC_BULB",
        value: Int(79),
        deprecated: false,
    },
    Constant {
        name: "CHIP_REMISSION",
        value: Int(80),
        deprecated: false,
    },
    Constant {
        name: "CHIP_CARAPACE",
        value: Int(81),
        deprecated: false,
    },
    Constant {
        name: "CHIP_RESURRECTION",
        value: Int(84),
        deprecated: false,
    },
    Constant {
        name: "CHIP_DEVIL_STRIKE",
        value: Int(85),
        deprecated: false,
    },
    Constant {
        name: "CHIP_WHIP",
        value: Int(88),
        deprecated: false,
    },
    Constant {
        name: "CHIP_LOAM",
        value: Int(89),
        deprecated: false,
    },
    Constant {
        name: "CHIP_FERTILIZER",
        value: Int(90),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ACCELERATION",
        value: Int(91),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SLOW_DOWN",
        value: Int(92),
        deprecated: false,
    },
    Constant {
        name: "CHIP_BALL_AND_CHAIN",
        value: Int(93),
        deprecated: false,
    },
    Constant {
        name: "CHIP_TRANQUILIZER",
        value: Int(94),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SOPORIFIC",
        value: Int(95),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SOLIDIFICATION",
        value: Int(96),
        deprecated: false,
    },
    Constant {
        name: "CHIP_VENOM",
        value: Int(97),
        deprecated: false,
    },
    Constant {
        name: "CHIP_TOXIN",
        value: Int(98),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PLAGUE",
        value: Int(99),
        deprecated: false,
    },
    Constant {
        name: "CHIP_THORN",
        value: Int(100),
        deprecated: false,
    },
    Constant {
        name: "CHIP_MIRROR",
        value: Int(101),
        deprecated: false,
    },
    Constant {
        name: "CHIP_FEROCITY",
        value: Int(102),
        deprecated: false,
    },
    Constant {
        name: "CHIP_COLLAR",
        value: Int(103),
        deprecated: false,
    },
    Constant {
        name: "CHIP_BARK",
        value: Int(104),
        deprecated: false,
    },
    Constant {
        name: "CHIP_BURNING",
        value: Int(105),
        deprecated: false,
    },
    Constant {
        name: "CHIP_FRACTURE",
        value: Int(106),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ANTIDOTE",
        value: Int(110),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PUNISHMENT",
        value: Int(114),
        deprecated: false,
    },
    Constant {
        name: "CHIP_COVETOUSNESS",
        value: Int(120),
        deprecated: false,
    },
    Constant {
        name: "CHIP_VAMPIRIZATION",
        value: Int(121),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PRECIPITATION",
        value: Int(122),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ALTERATION",
        value: Int(141),
        deprecated: false,
    },
    Constant {
        name: "CHIP_WIZARD_BULB",
        value: Int(142),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PLASMA",
        value: Int(143),
        deprecated: false,
    },
    Constant {
        name: "CHIP_JUMP",
        value: Int(144),
        deprecated: false,
    },
    Constant {
        name: "CHIP_COVID",
        value: Int(152),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ELEVATION",
        value: Int(154),
        deprecated: false,
    },
    Constant {
        name: "CHIP_KNOWLEDGE",
        value: Int(155),
        deprecated: false,
    },
    Constant {
        name: "CHIP_WIZARDRY",
        value: Int(156),
        deprecated: false,
    },
    Constant {
        name: "CHIP_REPOTTING",
        value: Int(157),
        deprecated: false,
    },
    Constant {
        name: "CHIP_THERAPY",
        value: Int(158),
        deprecated: false,
    },
    Constant {
        name: "CHIP_MUTATION",
        value: Int(159),
        deprecated: false,
    },
    Constant {
        name: "CHIP_DESINTEGRATION",
        value: Int(160),
        deprecated: false,
    },
    Constant {
        name: "CHIP_TRANSMUTATION",
        value: Int(161),
        deprecated: false,
    },
    Constant {
        name: "CHIP_GRAPPLE",
        value: Int(162),
        deprecated: false,
    },
    Constant {
        name: "CHIP_BOXING_GLOVE",
        value: Int(163),
        deprecated: false,
    },
    Constant {
        name: "CHIP_CORN",
        value: Int(164),
        deprecated: false,
    },
    Constant {
        name: "CHIP_CHILLI_PEPPER",
        value: Int(165),
        deprecated: false,
    },
    Constant {
        name: "CHIP_TACTICIAN_BULB",
        value: Int(166),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SAVANT_BULB",
        value: Int(167),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SERUM",
        value: Int(168),
        deprecated: false,
    },
    Constant {
        name: "CHIP_CRUSHING",
        value: Int(169),
        deprecated: false,
    },
    Constant {
        name: "CHIP_BRAINWASHING",
        value: Int(170),
        deprecated: false,
    },
    Constant {
        name: "CHIP_ARSENIC",
        value: Int(171),
        deprecated: false,
    },
    Constant {
        name: "CHIP_BRAMBLE",
        value: Int(172),
        deprecated: false,
    },
    Constant {
        name: "CHIP_DOME",
        value: Int(173),
        deprecated: false,
    },
    Constant {
        name: "CHIP_MANUMISSION",
        value: Int(174),
        deprecated: false,
    },
    Constant {
        name: "CHIP_HEMORRHAGE",
        value: Int(273),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PRISM",
        value: Int(276),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SHURIKEN",
        value: Int(411),
        deprecated: false,
    },
    Constant {
        name: "CHIP_KEMURIDAMA",
        value: Int(412),
        deprecated: false,
    },
    Constant {
        name: "CHIP_FIRE_BALL",
        value: Int(413),
        deprecated: false,
    },
    Constant {
        name: "CHIP_TREBUCHET",
        value: Int(414),
        deprecated: false,
    },
    Constant {
        name: "CHIP_AWAKENING",
        value: Int(415),
        deprecated: false,
    },
    Constant {
        name: "CHIP_AWEKENING",
        value: Int(415),
        deprecated: false,
    },
    Constant {
        name: "CHIP_THUNDER",
        value: Int(416),
        deprecated: false,
    },
    Constant {
        name: "CHIP_KILL",
        value: Int(417),
        deprecated: false,
    },
    Constant {
        name: "CHIP_APOCALYPSE",
        value: Int(418),
        deprecated: false,
    },
    Constant {
        name: "CHIP_DIVINE_PROTECTION",
        value: Int(419),
        deprecated: false,
    },
    Constant {
        name: "CHIP_EXASPERATION",
        value: Int(425),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PROTOTAXITE",
        value: Int(441),
        deprecated: false,
    },
    Constant {
        name: "CHIP_MATURATION",
        value: Int(442),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SUPERINFECTION",
        value: Int(443),
        deprecated: false,
    },
    Constant {
        name: "CHIP_PIQUANT",
        value: Int(444),
        deprecated: false,
    },
    Constant {
        name: "CHIP_CAPSAICIN",
        value: Int(445),
        deprecated: false,
    },
    Constant {
        name: "CHIP_SUGAR",
        value: Int(446),
        deprecated: false,
    },
    Constant {
        name: "CHIP_POPCORN",
        value: Int(447),
        deprecated: false,
    },
    Constant {
        name: "CHIP_GRAIL_PROTECTION",
        value: Int(448),
        deprecated: false,
    },
    Constant {
        name: "CHIP_NEUTRONIUM",
        value: Int(625),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_CORE",
        value: Int(290),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_CORE2",
        value: Int(291),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_CORE3",
        value: Int(292),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_BATTERY",
        value: Int(293),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_IRON_PLATE",
        value: Int(294),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_AMAZONITE_PLATE",
        value: Int(295),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_OBSIDIAN_PLATE",
        value: Int(296),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_SPRING",
        value: Int(297),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_COPPER_SPRING",
        value: Int(298),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_ELINVAR_SPRING",
        value: Int(299),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_SSD",
        value: Int(300),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_NUCLEAR_CORE",
        value: Int(301),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_FAN",
        value: Int(302),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_SDCARD",
        value: Int(303),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_CD",
        value: Int(304),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_NEURAL_CORE",
        value: Int(305),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_NEURAL_CORE_PRO",
        value: Int(306),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_POWER_SUPPLY",
        value: Int(307),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_CHIYEMBEKEZO",
        value: Int(308),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_UZOMA",
        value: Int(309),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_KIRABO",
        value: Int(310),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_LIMBANI",
        value: Int(311),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_THOKOZANI",
        value: Int(312),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_RAM",
        value: Int(313),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_RAM2",
        value: Int(314),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_RAM3",
        value: Int(315),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_MOTHERBOARD",
        value: Int(316),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_PROPULSOR",
        value: Int(317),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_PROPULSOR2",
        value: Int(318),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_MORUS",
        value: Int(319),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_HYLOCEREUS",
        value: Int(320),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_APPLE",
        value: Int(321),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_NEPHELIUM",
        value: Int(322),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_BLUE_MANGO",
        value: Int(323),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_WATERCOOLING",
        value: Int(324),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_STRAWBERRY",
        value: Int(365),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_CHESTNUT",
        value: Int(366),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_BLUE_PLUM",
        value: Int(369),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_KIWI",
        value: Int(370),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_QUINCE",
        value: Int(371),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_ONION",
        value: Int(372),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_ORANGE",
        value: Int(373),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_SOURSOP",
        value: Int(374),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_HOKAJIN",
        value: Int(375),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_PEAR",
        value: Int(376),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_MOTHERBOARD2",
        value: Int(381),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_MOTHERBOARD3",
        value: Int(382),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_SWITCH",
        value: Int(383),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_SWITCH2",
        value: Int(384),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_RGB",
        value: Int(385),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_RECOVERY_CORE",
        value: Int(406),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_RECOVERY_RAM",
        value: Int(407),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_WALNUT",
        value: Int(591),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_COCOA",
        value: Int(593),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_AMETHYST_RING",
        value: Int(595),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_GYROSCOPE",
        value: Int(597),
        deprecated: false,
    },
    Constant {
        name: "COMPONENT_LEVITATOR",
        value: Int(599),
        deprecated: false,
    },
    Constant {
        name: "EROSION_DAMAGE",
        value: Real(0.05),
        deprecated: false,
    },
    Constant {
        name: "EROSION_CRITICAL_BONUS",
        value: Real(0.1),
        deprecated: false,
    },
    Constant {
        name: "EROSION_POISON",
        value: Real(0.1),
        deprecated: false,
    },
    Constant {
        name: "CRITICAL_FACTOR",
        value: Real(1.3),
        deprecated: false,
    },
    Constant {
        name: "SUMMON_LIMIT",
        value: Int(8),
        deprecated: false,
    },
    Constant {
        name: "MAX_TURNS",
        value: Int(64),
        deprecated: false,
    },
    Constant {
        name: "EFFECT_FORCE",
        value: Int(3),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_AGILITY",
        value: Int(4),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_MP",
        value: Int(7),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_TP",
        value: Int(8),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_BUFF_DAMAGE",
        value: Int(1),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_BUFF_HEAL",
        value: Int(2),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_BUFF_RELATIVE_SHIELD",
        value: Int(5),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_BUFF_ABSOLUTE_SHIELD",
        value: Int(6),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_BUFF_DEBUFF",
        value: Int(9),
        deprecated: true,
    },
    Constant {
        name: "EFFECT_BUFF_TELEPORTATION",
        value: Int(10),
        deprecated: true,
    },
    Constant {
        name: "MESSAGE_BUFF_FORCE",
        value: Int(7),
        deprecated: true,
    },
    Constant {
        name: "USE_TOO_MUCH_SUMMONS",
        value: Int(-5),
        deprecated: true,
    },
];
