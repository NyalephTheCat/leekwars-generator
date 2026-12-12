//! Parallel batches of scenario fights (unofficial, native only).
//!
//! A [`Batch`] owns a pool of worker threads that live as long as it does, so everything
//! `leekwars-engine` and `leekwars-ls` keep per thread — the path-search scratch, the JIT's
//! compiled programs, the loaded AI plugins — is built once per worker and reused by every
//! fight and every later batch it runs.
//!
//! - [`Batch::run`]: plays [`Scenario`]s and answers a compact [`FightSummary`] per fight
//!   (winner, turns, per-entity operations and errors, wall time), in input order;
//! - [`Batch::map`]: the same pool, any job ([`run_one_profiled`]: a fight with the operations
//!   of some entities' AIs profiled);
//! - [`Batch::compile_plugins`]: AIs compiled ahead of time into native plugins, in parallel;
//! - [`Control`]: a progress callback and a [`Cancel`] token.
//!
//! **Determinism**: a fight depends only on its scenario (seed included) and the AI mode
//! (which gives identical results in every mode); results come back in input order, so a batch
//! gives the same results on 1 or 64 threads. Only [`FightSummary::elapsed`] varies.
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let game_data = std::fs::read("../leekwars-replay/tests/fixtures/game-data.json")?;
//! use leekwars_batch::{AiMode, Batch, Control};
//! use leekwars_scenario::Scenario;
//!
//! let catalog = leekwars_scenario::catalog_from_json(&game_data)?;
//! let fights: Vec<Scenario> = (1..=8)
//!     .map(|seed| {
//!         Scenario::from_json(&format!(
//!             r#"{{"seed": {seed}, "teams": [
//!                 {{"entities": [{{"weapons": [37], "ai": {{"code": "useWeapon(getNearestEnemy())"}}}}]}},
//!                 {{"entities": [{{}}]}}]}}"#
//!         ))
//!     })
//!     .collect::<Result<_, _>>()?;
//! let batch = Batch::new(4)?;
//! let outcomes = batch.run(&fights, &catalog, &AiMode::Interpreter, &Control::default());
//! assert_eq!(outcomes.len(), 8);
//! assert!(outcomes.iter().all(|o| o.summary().is_some()));
//! # Ok(())
//! # }
//! ```

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use leekwars_engine::catalog::Catalog;
use leekwars_ls::{AiPlugins, AiProfile, AiSource, FightOutput, kinds};
use leekwars_scenario::Scenario;
use rayon::prelude::*;

/// Why a batch could not be set up.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The worker threads could not be started.
    ThreadPool(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::ThreadPool(e) => write!(f, "thread pool: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// How the LeekScript AIs run. Every mode gives the same results, operations and logs.
#[derive(Clone, Debug, Default)]
pub enum AiMode {
    /// The `leekscript-vm` interpreter.
    #[default]
    Interpreter,
    /// The Cranelift JIT; each worker compiles each AI once and keeps it.
    Jit,
    /// Native plugins compiled ahead of time ([`Batch::compile_plugins`]); AIs without a
    /// plugin run in the interpreter.
    Plugins(AiPlugins),
}

/// A cancellation token: clone it, hand it to a batch, call [`Cancel::cancel`] from anywhere.
/// Fights not started yet are skipped ([`Outcome::Cancelled`]); running fights finish.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    /// A token not cancelled yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Cancels every batch holding this token.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether [`Cancel::cancel`] was called.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Where a batch stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Jobs finished (or skipped after a cancellation).
    pub done: usize,
    /// Jobs in the batch.
    pub total: usize,
}

/// The progress callback of a batch: called from the worker threads after each job.
pub type ProgressFn<'a> = dyn Fn(Progress) + Sync + 'a;

/// Progress reporting and cancellation of a batch (both optional).
#[derive(Clone, Copy, Default)]
pub struct Control<'a> {
    /// Called after each job.
    pub progress: Option<&'a ProgressFn<'a>>,
    /// Checked before each job.
    pub cancel: Option<&'a Cancel>,
}

impl std::fmt::Debug for Control<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Control")
            .field("progress", &self.progress.is_some())
            .field("cancel", &self.cancel)
            .finish()
    }
}

impl Control<'_> {
    fn cancelled(&self) -> bool {
        self.cancel.is_some_and(Cancel::is_cancelled)
    }
}

/// One starting entity at the end of a fight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntitySummary {
    /// Fight id (start order of the scenario: teams in order, entities in order).
    pub fid: usize,
    /// Engine team (the scenario's team index).
    pub team: usize,
    /// The leek's id in the scenario.
    pub leek_id: i64,
    /// Life at the end (0: dead).
    pub life: i32,
    /// Max life at the end.
    pub max_life: i32,
    /// AI runs (turns played with an AI, hooks excluded).
    pub ai_runs: u32,
    /// Operations of all its AI runs.
    pub ops: i64,
    /// Operations of its most expensive AI run.
    pub max_run_ops: i64,
    /// Operations of its summons' runs (their closures run on its AI).
    pub summon_ops: i64,
    /// System errors in its farmer log (invalid AI, crashes, too many operations…).
    pub errors: u32,
    /// A chest (`"type": "chest"` in the scenario), not a leek.
    pub chest: bool,
    /// Who landed its last killing blow (fid of a starting entity; a summon's kill counts for
    /// its summoner), when it died by an entity's hand.
    pub killer: Option<usize>,
}

/// What one fight of a batch produced: the facts a lab keeps, not the fight log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FightSummary {
    /// Engine team of the winner (the first team is 0), −1 for a draw, −2 for a chest hunt
    /// won by every survivor.
    pub winner: i32,
    /// Last turn played.
    pub turns: i32,
    /// The starting entities, by fid.
    pub entities: Vec<EntitySummary>,
    /// Wall time of the fight (setup included). The only field that varies between runs.
    pub elapsed: Duration,
}

impl FightSummary {
    /// Summarises a fight's output (`elapsed` is left at zero).
    pub fn from_output(scenario: &Scenario, out: &FightOutput) -> Self {
        let starting = scenario
            .teams
            .iter()
            .map(|t| t.entities.len())
            .sum::<usize>();
        // Own turns by fid; a summon's runs go to the starting entity that summoned it.
        let mut runs: BTreeMap<usize, (u32, i64, i64)> = BTreeMap::new();
        let mut summon_ops: BTreeMap<usize, i64> = BTreeMap::new();
        for &[_, fid, ops] in &out.turn_ops {
            let fid = usize::try_from(fid).unwrap_or(usize::MAX);
            if fid < starting {
                let r = runs.entry(fid).or_default();
                r.0 += 1;
                r.1 += ops;
                r.2 = r.2.max(ops);
            } else if let Some(owner) = summoner(out, fid, starting) {
                *summon_ops.entry(owner).or_default() += ops;
            }
        }
        // The last killer of each starting entity.
        let mut killers: BTreeMap<usize, usize> = BTreeMap::new();
        for action in &out.actions {
            if let leekwars_fightlog::Action::PlayerDead {
                entity,
                killer: Some(k),
            } = action
                && let (Ok(victim), Ok(k)) = (usize::try_from(*entity), usize::try_from(*k))
                && victim < starting
                && let Some(k) = summoner(out, k, starting)
            {
                killers.insert(victim, k);
            }
        }
        let entities = out
            .entities
            .iter()
            .take(starting)
            .enumerate()
            .map(|(fid, e)| {
                let (ai_runs, ops, max_run_ops) = runs.get(&fid).copied().unwrap_or_default();
                let errors = out.ai_logs.get(&(fid as i32)).map_or(0, |lines| {
                    lines
                        .iter()
                        .filter(|l| l.get(1).and_then(|k| k.as_i64()) == Some(kinds::SERROR))
                        .count() as u32
                });
                EntitySummary {
                    fid,
                    team: e.team,
                    leek_id: e.real_id,
                    life: e.life.max(0),
                    max_life: e.max_life,
                    ai_runs,
                    ops,
                    max_run_ops,
                    summon_ops: summon_ops.get(&fid).copied().unwrap_or_default(),
                    errors,
                    chest: e.kind == leekwars_data::EntityType::Chest,
                    killer: killers.get(&fid).copied(),
                }
            })
            .collect();
        FightSummary {
            winner: out.winner,
            turns: out.duration,
            entities,
            elapsed: Duration::ZERO,
        }
    }

    /// Sum of a team's operations, AI runs and errors.
    pub fn team_totals(&self, team: usize) -> TeamTotals {
        let mut t = TeamTotals::default();
        for e in self.entities.iter().filter(|e| e.team == team) {
            t.ops += e.ops;
            t.ai_runs += e.ai_runs;
            t.max_run_ops = t.max_run_ops.max(e.max_run_ops);
            t.summon_ops += e.summon_ops;
            t.errors += e.errors;
        }
        t
    }
}

/// The starting entity a summon belongs to (following summoners of summons).
fn summoner(out: &FightOutput, mut fid: usize, starting: usize) -> Option<usize> {
    for _ in 0..out.entities.len() {
        if fid < starting {
            return Some(fid);
        }
        fid = usize::from(out.entities.get(fid)?.owner?.0);
    }
    None
}

/// A team's operations, AI runs and errors over a fight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TeamTotals {
    /// Operations of all its AI runs.
    pub ops: i64,
    /// AI runs.
    pub ai_runs: u32,
    /// The most expensive single run.
    pub max_run_ops: i64,
    /// Operations of its summons' runs.
    pub summon_ops: i64,
    /// System errors.
    pub errors: u32,
}

/// The outcome of one fight of a batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The fight was played.
    Done(FightSummary),
    /// The scenario is invalid, or the fight panicked.
    Failed(String),
    /// Skipped after a cancellation.
    Cancelled,
}

impl Outcome {
    /// The summary of a fight played.
    pub fn summary(&self) -> Option<&FightSummary> {
        match self {
            Outcome::Done(s) => Some(s),
            _ => None,
        }
    }
}

/// Plays one scenario on the calling thread.
pub fn run_one(scenario: &Scenario, catalog: &Catalog, mode: &AiMode) -> Outcome {
    let start = Instant::now();
    let jit = matches!(mode, AiMode::Jit);
    let prepared = match scenario.prepare(catalog, jit) {
        Ok(p) => p,
        Err(e) => return Outcome::Failed(e.to_string()),
    };
    let played = catch_unwind(AssertUnwindSafe(|| match mode {
        AiMode::Plugins(plugins) => prepared.play(Some(plugins)),
        AiMode::Interpreter | AiMode::Jit => prepared.play(None),
    }));
    match played {
        Ok(out) => {
            let mut summary = FightSummary::from_output(scenario, &out);
            summary.elapsed = start.elapsed();
            Outcome::Done(summary)
        }
        Err(panic) => Outcome::Failed(format!("fight panicked: {}", panic_message(&*panic))),
    }
}

/// [`run_one`] profiling the operations of the AIs of the starting entities `profiled`
/// (fids): they run in the interpreter whatever the mode, with the same results. The profiles
/// come with the summary (none when the fight failed).
pub fn run_one_profiled(
    scenario: &Scenario,
    catalog: &Catalog,
    mode: &AiMode,
    profiled: &[usize],
) -> (Outcome, Vec<AiProfile>) {
    let start = Instant::now();
    let jit = matches!(mode, AiMode::Jit);
    let prepared = match scenario.prepare(catalog, jit) {
        Ok(p) => p,
        Err(e) => return (Outcome::Failed(e.to_string()), Vec::new()),
    };
    let played = catch_unwind(AssertUnwindSafe(|| match mode {
        AiMode::Plugins(plugins) => prepared.play_profiled(Some(plugins), profiled),
        AiMode::Interpreter | AiMode::Jit => prepared.play_profiled(None, profiled),
    }));
    match played {
        Ok((out, profiles)) => {
            let mut summary = FightSummary::from_output(scenario, &out);
            summary.elapsed = start.elapsed();
            (Outcome::Done(summary), profiles)
        }
        Err(panic) => (
            Outcome::Failed(format!("fight panicked: {}", panic_message(&*panic))),
            Vec::new(),
        ),
    }
}

fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".to_owned())
}

/// A pool of worker threads running fights.
#[derive(Debug)]
pub struct Batch {
    pool: rayon::ThreadPool,
}

impl Batch {
    /// A pool of `threads` workers (0: one per logical CPU).
    pub fn new(threads: usize) -> Result<Self, Error> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("leekwars-batch-{i}"))
            .build()
            .map_err(|e| Error::ThreadPool(e.to_string()))?;
        Ok(Batch { pool })
    }

    /// Number of workers.
    pub fn threads(&self) -> usize {
        self.pool.current_num_threads()
    }

    /// Runs `f` on every job over the pool; results in input order, `None` for jobs skipped
    /// after a cancellation.
    pub fn map<J, R, F>(&self, jobs: &[J], control: &Control<'_>, f: F) -> Vec<Option<R>>
    where
        J: Sync,
        R: Send,
        F: Fn(&J) -> R + Sync,
    {
        let done = AtomicUsize::new(0);
        let total = jobs.len();
        self.pool.install(|| {
            jobs.par_iter()
                .with_max_len(1)
                .map(|job| {
                    let r = (!control.cancelled()).then(|| f(job));
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Some(progress) = control.progress {
                        progress(Progress { done: n, total });
                    }
                    r
                })
                .collect()
        })
    }

    /// Plays every scenario; outcomes in input order.
    pub fn run(
        &self,
        scenarios: &[Scenario],
        catalog: &Catalog,
        mode: &AiMode,
        control: &Control<'_>,
    ) -> Vec<Outcome> {
        self.map(scenarios, control, |s| run_one(s, catalog, mode))
            .into_iter()
            .map(|o| o.unwrap_or(Outcome::Cancelled))
            .collect()
    }

    /// Compiles AIs into native plugins in `dir` (file names from
    /// [`leekwars_ls::plugin_file_name`]; a plugin already there is reused), in parallel.
    /// Fails with the first AI that does not compile and its farmer-log message.
    pub fn compile_plugins(
        &self,
        sources: &[AiSource],
        dir: &Path,
    ) -> Result<AiPlugins, PluginError> {
        std::fs::create_dir_all(dir).map_err(|e| PluginError {
            entry: String::new(),
            message: format!("creating {}: {e}", dir.display()),
        })?;
        let built = self.map(sources, &Control::default(), |source| {
            let path = dir.join(leekwars_ls::plugin_file_name(source));
            if path.is_file() {
                return Ok(path);
            }
            // Build next to the target and rename, so a reader never sees half a file.
            let tmp = dir.join(format!(
                ".{}.{}.tmp",
                leekwars_ls::plugin_file_name(source),
                std::process::id()
            ));
            leekwars_ls::compile_plugin(source, &tmp)
                .and_then(|()| std::fs::rename(&tmp, &path).map_err(|e| e.to_string()))
                .map(|()| path)
                .map_err(|message| PluginError {
                    entry: source.entry.clone(),
                    message,
                })
        });
        let mut plugins = AiPlugins::new();
        for (source, path) in sources.iter().zip(built) {
            match path {
                Some(Ok(path)) => plugins.insert(source.clone(), path),
                Some(Err(e)) => return Err(e),
                None => unreachable!("no cancellation token was given"),
            }
        }
        Ok(plugins)
    }
}

/// An AI that could not be compiled into a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginError {
    /// Its entry file.
    pub entry: String,
    /// Why.
    pub message: String,
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "plugin of `{}`: {}", self.entry, self.message)
    }
}

impl std::error::Error for PluginError {}
