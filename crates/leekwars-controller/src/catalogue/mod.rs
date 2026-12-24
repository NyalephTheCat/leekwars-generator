//! The fight-function catalogue as data: every function the official generator registers
//! (`docs/rules/fight-functions.md`), with its category, fixed operation cost, overload
//! signatures and version bounds, and the fight constants (§11 there).
//!
//! [`FightFunction`] numbers the functions; its discriminant is the function's host id in the
//! exported manifest ([`crate::manifest`]).

use num_enum::{IntoPrimitive, TryFromPrimitive};

mod constants;
mod table;

pub use constants::CONSTANTS;
pub use table::FUNCTIONS;

/// Site category of a fight function.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Category {
    /// Entity reads and `say`/`setWeapon`/`listen`.
    Entity,
    /// Weapons.
    Weapon,
    /// Chips.
    Chip,
    /// Map and cells.
    Field,
    /// Fight state, searches, movement.
    Fight,
    /// Registers, marks, `show`.
    Util,
    /// Team messages.
    Network,
}

/// Static type of a parameter or result, as the generator declares it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ValueType {
    /// Anything.
    Any,
    /// No value.
    Void,
    /// `null`.
    Null,
    /// Integer.
    Int,
    /// Integer or `null`.
    IntOrNull,
    /// Real.
    Real,
    /// Boolean.
    Bool,
    /// Boolean or `null`.
    BoolOrNull,
    /// String.
    Str,
    /// String or `null`.
    StrOrNull,
    /// Function value.
    Function,
    /// Array of anything.
    Array,
    /// Array or `null`.
    ArrayOrNull,
    /// Array of integers.
    ArrayInt,
    /// Array of integers or `null`.
    ArrayIntOrNull,
    /// An integer or an array of integers.
    IntOrArrayInt,
    /// An integer, an array of integers or `null`.
    IntOrArrayIntOrNull,
    /// Map of anything.
    Map,
    /// Map integer → integer.
    MapIntInt,
    /// Map integer → integer, or `null`.
    MapIntIntOrNull,
    /// Map string → string.
    MapStrStr,
    /// Map integer → string.
    MapIntStr,
    /// Set of integers.
    SetInt,
    /// Set of integers or `null`.
    SetIntOrNull,
    /// Array of arrays.
    ArrayOfArrays,
    /// Effect templates (arrays of numbers).
    Templates,
    /// Effect templates or `null`.
    TemplatesOrNull,
    /// Effects (arrays of integers and booleans).
    Effects,
    /// Effects or `null`.
    EffectsOrNull,
}

/// One overload of a fight function.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Signature {
    /// Result type.
    pub ret: ValueType,
    /// Parameter types.
    pub params: &'static [ValueType],
    /// A `null` first argument is passed through instead of being converted to 0.
    pub keep_null: bool,
}

/// How a function behaves in LeekScript 5 (gated, unreleased).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum V5 {
    /// Same as in versions 1–4.
    Same,
    /// A `_v5` twin with other "none" conventions.
    Twin,
}

/// A registered fight function.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FunctionInfo {
    /// The function.
    pub function: FightFunction,
    /// Its LeekScript name.
    pub name: &'static str,
    /// Site category.
    pub category: Category,
    /// Fixed operation cost charged at the call site (the generator's value).
    pub cost: i64,
    /// Overloads, longest first.
    pub signatures: &'static [Signature],
    /// Last language version where it exists (`REMOVED_FUNCTION` after).
    pub max_version: Option<u8>,
    /// LeekScript 5 behaviour.
    pub v5: V5,
    /// Deprecated on the site.
    pub deprecated: bool,
    /// Replacement named by the site.
    pub replacement: Option<&'static str>,
    /// Its argument is a file name resolved at compile time (`getLoadout`).
    pub file_argument: bool,
}

impl FunctionInfo {
    /// Smallest argument count of its overloads.
    pub fn min_args(&self) -> usize {
        self.signatures
            .iter()
            .map(|s| s.params.len())
            .min()
            .unwrap_or(0)
    }

    /// Largest argument count of its overloads.
    pub fn max_args(&self) -> usize {
        self.signatures
            .iter()
            .map(|s| s.params.len())
            .max()
            .unwrap_or(0)
    }

    /// A null first argument is kept as `null`.
    pub fn keeps_null(&self) -> bool {
        self.signatures.iter().any(|s| s.keep_null)
    }
}

impl FightFunction {
    /// Its catalogue entry.
    pub fn info(self) -> &'static FunctionInfo {
        &FUNCTIONS[usize::from(u16::from(self)) - 1]
    }

    /// The function with this LeekScript name.
    pub fn by_name(name: &str) -> Option<FightFunction> {
        FUNCTIONS
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.function)
    }

    /// The function with this host id.
    pub fn from_id(id: u32) -> Option<FightFunction> {
        u16::try_from(id)
            .ok()
            .and_then(|i| FightFunction::try_from(i).ok())
    }
}

/// Value of a fight constant.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ConstantValue {
    /// Integer.
    Int(i64),
    /// Real.
    Real(f64),
}

/// A fight constant.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Constant {
    /// Name.
    pub name: &'static str,
    /// Value.
    pub value: ConstantValue,
    /// Deprecated name.
    pub deprecated: bool,
}

/// A registered fight function (the discriminant is its host [`FnId`](leekscript_host::FnId)).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, IntoPrimitive, TryFromPrimitive)]
#[repr(u16)]
pub enum FightFunction {
    /// `getLife`.
    GetLife = 1,
    /// `getForce`.
    GetForce = 2,
    /// `getStrength`.
    GetStrength = 3,
    /// `getAgility`.
    GetAgility = 4,
    /// `getScience`.
    GetScience = 5,
    /// `getWisdom`.
    GetWisdom = 6,
    /// `getResistance`.
    GetResistance = 7,
    /// `getMagic`.
    GetMagic = 8,
    /// `getStat`.
    GetStat = 9,
    /// `getStats`.
    GetStats = 10,
    /// `getCell`.
    GetCell = 11,
    /// `getWeapon`.
    GetWeapon = 12,
    /// `getName`.
    GetName = 13,
    /// `getTP`.
    GetTP = 14,
    /// `getMP`.
    GetMP = 15,
    /// `getTotalTP`.
    GetTotalTP = 16,
    /// `getTotalMP`.
    GetTotalMP = 17,
    /// `getTotalLife`.
    GetTotalLife = 18,
    /// `getPower`.
    GetPower = 19,
    /// `getAbsoluteShield`.
    GetAbsoluteShield = 20,
    /// `getRelativeShield`.
    GetRelativeShield = 21,
    /// `getDamageReturn`.
    GetDamageReturn = 22,
    /// `setWeapon`.
    SetWeapon = 23,
    /// `say`.
    Say = 24,
    /// `lama`.
    Lama = 25,
    /// `listen`.
    Listen = 26,
    /// `getWeapons`.
    GetWeapons = 27,
    /// `isEnemy`.
    IsEnemy = 28,
    /// `isAlly`.
    IsAlly = 29,
    /// `isAlive`.
    IsAlive = 30,
    /// `isDead`.
    IsDead = 31,
    /// `getLeek`.
    GetLeek = 32,
    /// `getEntity`.
    GetEntity = 33,
    /// `getChips`.
    GetChips = 34,
    /// `getComponents`.
    GetComponents = 35,
    /// `getEffects`.
    GetEffects = 36,
    /// `getLaunchedEffects`.
    GetLaunchedEffects = 37,
    /// `getPassiveEffects`.
    GetPassiveEffects = 38,
    /// `getStates`.
    GetStates = 39,
    /// `getLevel`.
    GetLevel = 40,
    /// `getFrequency`.
    GetFrequency = 41,
    /// `getCores`.
    GetCores = 42,
    /// `getRAM`.
    GetRAM = 43,
    /// `getTeamName`.
    GetTeamName = 44,
    /// `getCompositionName`.
    GetCompositionName = 45,
    /// `getFarmerName`.
    GetFarmerName = 46,
    /// `getFarmerCountry`.
    GetFarmerCountry = 47,
    /// `getTeamID`.
    GetTeamID = 48,
    /// `getFarmerID`.
    GetFarmerID = 49,
    /// `getAIName`.
    GetAIName = 50,
    /// `getAIPath`.
    GetAIPath = 51,
    /// `getAIID`.
    GetAIID = 52,
    /// `getSummons`.
    GetSummons = 53,
    /// `getType`.
    GetType = 54,
    /// `isSummon`.
    IsSummon = 55,
    /// `getSummoner`.
    GetSummoner = 56,
    /// `isStatic`.
    IsStatic = 57,
    /// `getBirthTurn`.
    GetBirthTurn = 58,
    /// `getEntityTurnOrder`.
    GetEntityTurnOrder = 59,
    /// `getLeekID`.
    GetLeekID = 60,
    /// `getSide`.
    GetSide = 61,
    /// `getItemUses`.
    GetItemUses = 62,
    /// `useWeapon`.
    UseWeapon = 63,
    /// `useWeaponOnCell`.
    UseWeaponOnCell = 64,
    /// `getWeaponMinScope`.
    GetWeaponMinScope = 65,
    /// `getWeaponMaxScope`.
    GetWeaponMaxScope = 66,
    /// `getWeaponMinRange`.
    GetWeaponMinRange = 67,
    /// `getWeaponMaxRange`.
    GetWeaponMaxRange = 68,
    /// `getWeaponLaunchType`.
    GetWeaponLaunchType = 69,
    /// `getWeaponCost`.
    GetWeaponCost = 70,
    /// `getWeaponEffects`.
    GetWeaponEffects = 71,
    /// `getWeaponPassiveEffects`.
    GetWeaponPassiveEffects = 72,
    /// `getWeaponName`.
    GetWeaponName = 73,
    /// `isInlineWeapon`.
    IsInlineWeapon = 74,
    /// `weaponNeedLos`.
    WeaponNeedLos = 75,
    /// `canUseWeapon`.
    CanUseWeapon = 76,
    /// `canUseWeaponOnCell`.
    CanUseWeaponOnCell = 77,
    /// `getWeaponTargets`.
    GetWeaponTargets = 78,
    /// `getWeaponFailure`.
    GetWeaponFailure = 79,
    /// `isWeapon`.
    IsWeapon = 80,
    /// `getWeaponArea`.
    GetWeaponArea = 81,
    /// `getWeaponEffectiveArea`.
    GetWeaponEffectiveArea = 82,
    /// `getAllWeapons`.
    GetAllWeapons = 83,
    /// `getWeaponMaxUses`.
    GetWeaponMaxUses = 84,
    /// `getCurrentCooldown`.
    GetCurrentCooldown = 85,
    /// `getCooldown`.
    GetCooldown = 86,
    /// `useChip`.
    UseChip = 87,
    /// `useChipOnCell`.
    UseChipOnCell = 88,
    /// `getChipName`.
    GetChipName = 89,
    /// `getChipMinScope`.
    GetChipMinScope = 90,
    /// `getChipMaxScope`.
    GetChipMaxScope = 91,
    /// `getChipMinRange`.
    GetChipMinRange = 92,
    /// `getChipMaxRange`.
    GetChipMaxRange = 93,
    /// `getChipCost`.
    GetChipCost = 94,
    /// `getChipEffects`.
    GetChipEffects = 95,
    /// `isInlineChip`.
    IsInlineChip = 96,
    /// `chipNeedLos`.
    ChipNeedLos = 97,
    /// `getChipCooldown`.
    GetChipCooldown = 98,
    /// `canUseChip`.
    CanUseChip = 99,
    /// `canUseChipOnCell`.
    CanUseChipOnCell = 100,
    /// `getChipTargets`.
    GetChipTargets = 101,
    /// `getChipFailure`.
    GetChipFailure = 102,
    /// `isChip`.
    IsChip = 103,
    /// `getChipLaunchType`.
    GetChipLaunchType = 104,
    /// `getChipArea`.
    GetChipArea = 105,
    /// `resurrect`.
    Resurrect = 106,
    /// `summon`.
    Summon = 107,
    /// `getChipEffectiveArea`.
    GetChipEffectiveArea = 108,
    /// `getAllChips`.
    GetAllChips = 109,
    /// `getChipMaxUses`.
    GetChipMaxUses = 110,
    /// `getDistance`.
    GetDistance = 111,
    /// `getCellDistance`.
    GetCellDistance = 112,
    /// `getPathLength`.
    GetPathLength = 113,
    /// `getPath`.
    GetPath = 114,
    /// `getLeekOnCell`.
    GetLeekOnCell = 115,
    /// `getEntityOnCell`.
    GetEntityOnCell = 116,
    /// `getCellContent`.
    GetCellContent = 117,
    /// `isEmptyCell`.
    IsEmptyCell = 118,
    /// `isObstacle`.
    IsObstacle = 119,
    /// `isOnSameLine`.
    IsOnSameLine = 120,
    /// `isLeek`.
    IsLeek = 121,
    /// `isEntity`.
    IsEntity = 122,
    /// `getCellX`.
    GetCellX = 123,
    /// `getCellY`.
    GetCellY = 124,
    /// `getCellFromXY`.
    GetCellFromXY = 125,
    /// `lineOfSight`.
    LineOfSight = 126,
    /// `getObstacles`.
    GetObstacles = 127,
    /// `getMapType`.
    GetMapType = 128,
    /// `getBulbChips`.
    GetBulbChips = 129,
    /// `getBulbCharacteristics`.
    GetBulbCharacteristics = 130,
    /// `getBulbStats`.
    GetBulbStats = 131,
    /// `getBulbType`.
    GetBulbType = 132,
    /// `getPlantType`.
    GetPlantType = 133,
    /// `getPlantTrigger`.
    GetPlantTrigger = 134,
    /// `getAwakeningZone`.
    GetAwakeningZone = 135,
    /// `getPlantTriggers`.
    GetPlantTriggers = 136,
    /// `getMobType`.
    GetMobType = 137,
    /// `getChestType`.
    GetChestType = 138,
    /// `getNearestEnemy`.
    GetNearestEnemy = 139,
    /// `getFarestEnemy`.
    GetFarestEnemy = 140,
    /// `getFarthestEnemy`.
    GetFarthestEnemy = 141,
    /// `getTurn`.
    GetTurn = 142,
    /// `getAliveEnemies`.
    GetAliveEnemies = 143,
    /// `getAliveEnemiesCount`.
    GetAliveEnemiesCount = 144,
    /// `getAlliedTurret`.
    GetAlliedTurret = 145,
    /// `getAllEffects`.
    GetAllEffects = 146,
    /// `getEnemyTurret`.
    GetEnemyTurret = 147,
    /// `getDeadEnemies`.
    GetDeadEnemies = 148,
    /// `getDeadEnemiesCount`.
    GetDeadEnemiesCount = 149,
    /// `getEnemies`.
    GetEnemies = 150,
    /// `getAllies`.
    GetAllies = 151,
    /// `getEnemiesCount`.
    GetEnemiesCount = 152,
    /// `getNearestAlly`.
    GetNearestAlly = 153,
    /// `getFarestAlly`.
    GetFarestAlly = 154,
    /// `getFarthestAlly`.
    GetFarthestAlly = 155,
    /// `getAliveAllies`.
    GetAliveAllies = 156,
    /// `getAliveAlliesCount`.
    GetAliveAlliesCount = 157,
    /// `getDeadAllies`.
    GetDeadAllies = 158,
    /// `getDeadAlliesCount`.
    GetDeadAlliesCount = 159,
    /// `getAlliesCount`.
    GetAlliesCount = 160,
    /// `getNextPlayer`.
    GetNextPlayer = 161,
    /// `getPreviousPlayer`.
    GetPreviousPlayer = 162,
    /// `getCellToUseWeapon`.
    GetCellToUseWeapon = 163,
    /// `getCellToUseWeaponOnCell`.
    GetCellToUseWeaponOnCell = 164,
    /// `getCellToUseChip`.
    GetCellToUseChip = 165,
    /// `getCellToUseChipOnCell`.
    GetCellToUseChipOnCell = 166,
    /// `getEnemiesLife`.
    GetEnemiesLife = 167,
    /// `getAlliesLife`.
    GetAlliesLife = 168,
    /// `moveToward`.
    MoveToward = 169,
    /// `moveTowardCell`.
    MoveTowardCell = 170,
    /// `moveTowardLeeks`.
    MoveTowardLeeks = 171,
    /// `moveTowardEntities`.
    MoveTowardEntities = 172,
    /// `moveTowardCells`.
    MoveTowardCells = 173,
    /// `moveAwayFrom`.
    MoveAwayFrom = 174,
    /// `moveAwayFromCell`.
    MoveAwayFromCell = 175,
    /// `moveAwayFromCells`.
    MoveAwayFromCells = 176,
    /// `moveAwayFromLeeks`.
    MoveAwayFromLeeks = 177,
    /// `moveAwayFromEntities`.
    MoveAwayFromEntities = 178,
    /// `moveAwayFromLine`.
    MoveAwayFromLine = 179,
    /// `moveTowardLine`.
    MoveTowardLine = 180,
    /// `getFightID`.
    GetFightID = 181,
    /// `getFightType`.
    GetFightType = 182,
    /// `getFightContext`.
    GetFightContext = 183,
    /// `isBatchFight`.
    IsBatchFight = 184,
    /// `getFightBoss`.
    GetFightBoss = 185,
    /// `getCellsToUseWeapon`.
    GetCellsToUseWeapon = 186,
    /// `getCellsToUseWeaponOnCell`.
    GetCellsToUseWeaponOnCell = 187,
    /// `getCellsToUseChip`.
    GetCellsToUseChip = 188,
    /// `getCellsToUseChipOnCell`.
    GetCellsToUseChipOnCell = 189,
    /// `getNearestEnemyTo`.
    GetNearestEnemyTo = 190,
    /// `getNearestEnemyToCell`.
    GetNearestEnemyToCell = 191,
    /// `getNearestAllyToCell`.
    GetNearestAllyToCell = 192,
    /// `getNearestAllyTo`.
    GetNearestAllyTo = 193,
    /// `setLoadout`.
    SetLoadout = 194,
    /// `getWinner`.
    GetWinner = 195,
    /// `sendTo`.
    SendTo = 196,
    /// `sendAll`.
    SendAll = 197,
    /// `getMessages`.
    GetMessages = 198,
    /// `getMessageAuthor`.
    GetMessageAuthor = 199,
    /// `getMessageType`.
    GetMessageType = 200,
    /// `getMessageParams`.
    GetMessageParams = 201,
    /// `mark`.
    Mark = 202,
    /// `markText`.
    MarkText = 203,
    /// `clearMarks`.
    ClearMarks = 204,
    /// `show`.
    Show = 205,
    /// `pause`.
    Pause = 206,
    /// `getRegisters`.
    GetRegisters = 207,
    /// `getRegister`.
    GetRegister = 208,
    /// `setRegister`.
    SetRegister = 209,
    /// `deleteRegister`.
    DeleteRegister = 210,
    /// `sendNotification`.
    SendNotification = 211,
    /// `getLoadout`.
    GetLoadout = 212,
    /// `getInventory`.
    GetInventory = 213,
    /// `getCurrentLoadout`.
    GetCurrentLoadout = 214,
    /// `getAlliedFlag`.
    GetAlliedFlag = 215,
    /// `getEnemyFlag`.
    GetEnemyFlag = 216,
    /// `getAlliedFlagZone`.
    GetAlliedFlagZone = 217,
    /// `getEnemyFlagZone`.
    GetEnemyFlagZone = 218,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_in_enum_order() {
        for (i, f) in FUNCTIONS.iter().enumerate() {
            assert_eq!(usize::from(u16::from(f.function)), i + 1, "{}", f.name);
            assert_eq!(FightFunction::by_name(f.name), Some(f.function));
        }
        assert_eq!(FUNCTIONS.len(), 218);
        assert_eq!(CONSTANTS.len(), 464);
    }

    #[test]
    fn costs_follow_the_generator() {
        let cost = |n| FightFunction::by_name(n).unwrap().info().cost;
        assert_eq!(cost("getLife"), 15);
        assert_eq!(cost("show"), 0);
        assert_eq!(cost("getCellToUseChip"), 38_080);
        assert_eq!(cost("moveToward"), 500);
        assert_eq!(cost("useWeapon"), 3000);
    }
}
