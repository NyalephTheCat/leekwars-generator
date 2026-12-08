//! The fight functions as typed Rust over a running fight (`docs/rules/fight-functions.md`).
//!
//! An [`Api`] is a short-lived view of the fight for one acting entity ("self", [`Actor`]).
//! Its methods are the catalogue's functions after argument conversion: entity, cell and item
//! ids arrive as `i32` (the reference narrows them to 32 bits), an optional entity as
//! `Option<i32>` where `None` means "no argument" (or a `null` the language passed through).
//! Results use Rust types: `Option` where the reference returns `null` (or −1, which the
//! caller maps), plain vectors for lists.
//!
//! Dynamic operation charges and console warnings go through a [`Meter`]; actions that can
//! wake a plant take the engine [`Controller`] that runs its AI.

mod comms;
mod entity;
mod field;
mod fight;
mod items;

pub use comms::{Mailbox, Message, Registers, SayInbox};
pub use entity::{Characteristic, EffectView, STATS_ORDER, TemplateView};
pub use field::LosIgnore;
pub use fight::{BULB_STATS, FULL_SEARCH_COST, Life, MOVE_COST, MoveGoal, Side};
pub use items::{CHIP_AWAKENING, CHIP_RESURRECTION, Target};

use leekwars_engine::fight::Fight;
use leekwars_engine::map::EntityId;
use leekwars_engine::turn::Controller;

/// When the AI runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    /// During a turn (or a plant awakening).
    #[default]
    Turn,
    /// In `beforeFight()`.
    BeforeFight,
    /// In `afterFight()`.
    AfterFight,
}

/// Who acts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Actor {
    /// Self: the leek, or the summon whose closure runs.
    pub me: EntityId,
    /// The phase.
    pub phase: Phase,
    /// During a plant awakening: the entity that woke it.
    pub plant_trigger: Option<EntityId>,
}

impl Actor {
    /// An entity acting in its turn.
    pub fn new(me: EntityId) -> Self {
        Actor {
            me,
            phase: Phase::Turn,
            plant_trigger: None,
        }
    }
}

/// Host data a fight log does not hold, for the identity and fight-information functions.
#[derive(Clone, Debug, Default)]
pub struct FightInfo {
    /// Fight id (`getFightID`).
    pub fight_id: i64,
    /// Boss id (`getFightBoss`).
    pub boss: i64,
    /// Part of a measurement batch (`isBatchFight`).
    pub batch: bool,
    /// Anonymous fight (AI tournaments): other farmers' identities are masked.
    pub anonymous: bool,
    /// The scenario lets AIs change loadouts.
    pub loadouts: bool,
    /// Per engine team: the host's team id (0 if none) and name.
    pub teams: Vec<TeamInfo>,
    /// Per starting entity (fight id order).
    pub entities: Vec<EntityInfo>,
    /// The fight's winner once computed (−1 before).
    pub winner: i32,
}

/// Host data about a team.
#[derive(Clone, Debug, Default)]
pub struct TeamInfo {
    /// Host team id (0 = none).
    pub id: i64,
    /// Team name.
    pub name: Option<String>,
    /// Composition name.
    pub composition: Option<String>,
}

/// Host data about a starting entity.
#[derive(Clone, Debug, Default)]
pub struct EntityInfo {
    /// AI file name.
    pub ai_name: Option<String>,
    /// AI file path.
    pub ai_path: Option<String>,
    /// AI id.
    pub ai_id: i64,
    /// Owner of its AI file (farmer).
    pub ai_owner: i64,
    /// Farmer name.
    pub farmer_name: Option<String>,
    /// Farmer country.
    pub farmer_country: Option<String>,
    /// Mob or chest skin.
    pub skin: i64,
}

/// The running AI's budget was exceeded by a checked charge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Interrupt;

/// Severity of a console entry written by a fight function.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    /// Standard (type 6).
    Standard,
    /// Warning (type 7).
    Warning,
    /// Error (type 8).
    Error,
}

/// How a console entry is billed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Billing {
    /// `U(10 000)` (the generator's log path).
    Unchecked,
    /// `C(10 000)` (the language's log path).
    Checked,
    /// Nothing.
    Free,
}

/// A console entry written by a fight function.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Warning {
    /// Index of the last fight action logged when it was written (the farmer log groups
    /// entries by it).
    pub action: usize,
    /// Severity.
    pub level: Level,
    /// The reference's code (`FarmerLog` codes 1000+, or language error ordinals).
    pub code: i32,
    /// Parameters, rendered.
    pub params: Option<Vec<String>>,
    /// Billing.
    pub billing: Billing,
}

/// Console codes of the generator.
pub mod codes {
    /// `useWeapon` without a weapon.
    pub const NO_WEAPON_EQUIPPED: i32 = 1000;
    /// Chip not owned.
    pub const CHIP_NOT_EQUIPPED: i32 = 1001;
    /// Unknown chip.
    pub const CHIP_NOT_EXISTS: i32 = 1002;
    /// Unknown weapon.
    pub const WEAPON_NOT_EXISTS: i32 = 1003;
    /// Weapon not owned.
    pub const WEAPON_NOT_EQUIPPED: i32 = 1004;
    /// Summon chip used without an AI.
    pub const BULB_WITHOUT_AI: i32 = 1005;
    /// Unknown saved loadout.
    pub const LOADOUT_NOT_FOUND: i32 = 1006;
    /// `setLoadout` outside `beforeFight`.
    pub const SET_LOADOUT_OUT_OF_HOOK: i32 = 1007;
    /// Action refused in a hook.
    pub const ACTION_DENIED_IN_HOOK: i32 = 1008;
    /// Language: deprecated function.
    pub const DEPRECATED_FUNCTION: i32 = 55;
    /// Language: no AI equipped.
    pub const NO_AI_EQUIPPED: i32 = 60;
    /// Language: invalid AI.
    pub const INVALID_AI: i32 = 61;
    /// Language: wrong argument type.
    pub const WRONG_ARGUMENT_TYPE: i32 = 98;
    /// Language: operation budget exceeded.
    pub const TOO_MUCH_OPERATIONS: i32 = 101;
    /// Help page link.
    pub const HELP_PAGE_LINK: i32 = 113;
}

/// Where dynamic charges and console entries go.
pub trait Meter {
    /// Checked charge `C(n)`: fails when the budget is exceeded.
    fn charge(&mut self, n: i64) -> Result<(), Interrupt>;
    /// Unchecked charge `U(n)`.
    fn charge_unchecked(&mut self, n: i64);
    /// A console entry (the meter bills it as [`Warning::billing`] says).
    fn warn(&mut self, warning: Warning) -> Result<(), Interrupt>;
}

/// What actions need: a [`Meter`] and the engine [`Controller`] that runs woken plants' AIs.
pub trait Env: Meter + Controller {}

impl<T: Meter + Controller> Env for T {}

/// A meter that charges nothing and drops entries (native AIs, tests).
#[derive(Clone, Copy, Debug, Default)]
pub struct FreeMeter;

impl Meter for FreeMeter {
    fn charge(&mut self, _: i64) -> Result<(), Interrupt> {
        Ok(())
    }
    fn charge_unchecked(&mut self, _: i64) {}
    fn warn(&mut self, _: Warning) -> Result<(), Interrupt> {
        Ok(())
    }
}

/// The result of an action that may end the AI's execution.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome<T> {
    /// Done; the AI goes on.
    Done(T),
    /// Self died during its own use: the execution stops silently (`ENTITY_DIED`).
    SelfDied,
}

/// A view of the fight for one acting entity.
pub struct Api<'a, 'c> {
    /// The fight.
    pub fight: &'a mut Fight<'c>,
    /// Host data.
    pub info: &'a FightInfo,
    /// Self and phase.
    pub actor: Actor,
}

impl<'a, 'c> Api<'a, 'c> {
    /// A view for an actor.
    pub fn new(fight: &'a mut Fight<'c>, info: &'a FightInfo, actor: Actor) -> Self {
        Api { fight, info, actor }
    }

    /// Index of the last action of the fight log (0 when empty).
    pub fn last_action(&self) -> usize {
        self.fight.log.len().saturating_sub(1)
    }

    /// Self.
    pub fn me(&self) -> EntityId {
        self.actor.me
    }

    /// An entity by fight id (any ever created, dead or alive).
    pub fn entity_id(&self, fid: i32) -> Option<EntityId> {
        usize::try_from(fid)
            .ok()
            .filter(|&i| i < self.fight.entities.len())
            .map(|i| EntityId(i as u16))
    }

    /// The plain resolver: no argument → self.
    pub fn plain(&self, e: Option<i32>) -> Option<EntityId> {
        match e {
            None => Some(self.actor.me),
            Some(fid) => self.entity_id(fid),
        }
    }

    /// The stat resolver: plain, other entities masked in `beforeFight`.
    pub fn stat(&self, e: Option<i32>) -> Option<EntityId> {
        self.plain(e)
            .filter(|&id| self.actor.phase != Phase::BeforeFight || id == self.actor.me)
    }

    /// The identity resolver: plain, other farmers masked in anonymous fights.
    pub fn identity(&self, e: Option<i32>) -> Option<EntityId> {
        self.plain(e).filter(|&id| {
            !self.info.anonymous
                || self.fight.entity(id).farmer == self.fight.entity(self.actor.me).farmer
        })
    }

    /// Whether actions are refused (hooks).
    pub fn in_hook(&self) -> bool {
        self.actor.phase != Phase::Turn
    }

    /// Logs `ACTION_DENIED_IN_HOOK` when in a hook; returns whether the action is refused.
    pub fn deny_in_hook(&self, function: &str, meter: &mut dyn Meter) -> Result<bool, Interrupt> {
        if !self.in_hook() {
            return Ok(false);
        }
        meter.warn(Warning {
            action: self.last_action(),
            level: Level::Warning,
            code: codes::ACTION_DENIED_IN_HOOK,
            params: Some(vec![function.to_owned()]),
            billing: Billing::Unchecked,
        })?;
        Ok(true)
    }

    /// The cell of a valid cell id.
    pub fn cell(&self, id: i32) -> Option<leekwars_engine::grid::CellId> {
        self.fight.map.grid().cell(id)
    }

    /// Engine team of self.
    pub fn my_team(&self) -> usize {
        self.fight.entity(self.actor.me).team
    }
}

/// Fight id of an entity.
pub fn fid(id: EntityId) -> i32 {
    i32::from(id.0)
}
