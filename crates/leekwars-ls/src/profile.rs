//! Operation profiles of entities' AIs over a fight ([`crate::run_fight_profiled`]).
//!
//! A profiled AI runs in the interpreter with `leekscript-vm`'s profiling on: every run of
//! its AI object (its turns, its summons' turns, its plants' awakenings, its hooks) is
//! attributed to the LeekScript functions and lines that spent the operations. Results,
//! operations and logs are the same as without profiling.

use leekscript_vm::Ai;
pub use leekscript_vm::profile::{FunctionKind, FunctionStat, LineStat, Profile};

/// What a run of an AI object was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RunKind {
    /// The entity's own turn (its main block).
    Turn,
    /// A summon's turn (its closure on its summoner's AI object).
    Summon,
    /// A plant's awakening outside its summoner's own run.
    Awakening,
    /// The `beforeFight()` hook.
    BeforeFight,
    /// The `afterFight()` hook.
    AfterFight,
}

/// A function's operations in one run (see [`leekscript_vm::profile::FunctionStat`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionSample {
    /// Index into the fight's [`AiProfile::profile`] functions.
    pub function: usize,
    /// Calls.
    pub calls: u64,
    /// Self operations.
    pub self_ops: i64,
    /// Inclusive operations.
    pub inclusive_ops: i64,
}

/// One run of a profiled AI object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunProfile {
    /// Fight turn.
    pub turn: i32,
    /// What it was.
    pub kind: RunKind,
    /// The entity played (fid): the AI's own entity, a summon or a plant.
    pub entity: usize,
    /// Operations of the run (its profile's total). A plant woken during one of the AI's own
    /// runs is part of that run.
    pub ops: i64,
    /// The functions that ran.
    pub functions: Vec<FunctionSample>,
}

/// The operation profile of a starting entity's AI over a fight.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiProfile {
    /// The starting entity (fid).
    pub fid: usize,
    /// Every run together: functions and lines.
    pub profile: Profile,
    /// Each run, in order, by function.
    pub runs: Vec<RunProfile>,
}

impl AiProfile {
    /// An empty profile of the AI of `fid`.
    pub(crate) fn new(fid: usize) -> Self {
        AiProfile {
            fid,
            ..AiProfile::default()
        }
    }

    /// Adds the run `ai` just finished (nothing when it is not profiled).
    pub(crate) fn add_run(&mut self, ai: &mut Ai, turn: i32, kind: RunKind, entity: usize) {
        let Some(run) = ai.take_profile() else {
            return;
        };
        if run.runs == 0 {
            return;
        }
        let map = self.profile.merge(&run);
        self.runs.push(RunProfile {
            turn,
            kind,
            entity,
            ops: run.total,
            functions: run
                .functions
                .iter()
                .zip(map)
                .map(|(f, function)| FunctionSample {
                    function,
                    calls: f.calls,
                    self_ops: f.self_ops,
                    inclusive_ops: f.inclusive_ops,
                })
                .collect(),
        });
    }
}
