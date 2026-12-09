//! `cargo xtask oracle <command>`: the Java fight oracle, the official Leek Wars fight
//! generator driven by our own runner (`oracle/src`). Upstream sources are fetched (or copied
//! from a local checkout) into `oracle/build` at build time and never committed: see
//! `oracle/README.md`.

mod bench;
mod build;
mod compare;
mod data;
mod exec;
mod ours;
mod replay;
mod scenarios;
mod validate;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand};
use leekwars_engine::catalog::Catalog;
use serde_json::Value;

use data::DataSource;

#[derive(Subcommand)]
pub enum OracleCommand {
    /// Fetch upstream (generator + leekscript), download its dependencies, compile it and the
    /// runner.
    Build(BuildArgs),
    /// Run scenarios (JSON Lines) through the oracle (builds first if needed).
    Run {
        /// Scenarios, one JSON object per line.
        #[arg(long)]
        input: PathBuf,
        /// Responses, one JSON object per line, in scenario order.
        #[arg(long)]
        output: PathBuf,
        #[command(flatten)]
        exec: ExecArgs,
    },
    /// Run one scenario (a JSON file) and print the oracle's response.
    Fight {
        /// Scenario file.
        scenario: PathBuf,
        /// Print the fight record only.
        #[arg(long)]
        record: bool,
        #[command(flatten)]
        exec: ExecArgs,
    },
    /// Replay oracle responses through our engine and report the agreement.
    Replay {
        /// Responses written by `oracle run`.
        results: PathBuf,
        /// Game data snapshot for the engine (default: as for the oracle's data).
        #[arg(long)]
        snapshot: Option<PathBuf>,
        /// Write the divergences (JSON Lines) here.
        #[arg(long)]
        mismatches: Option<PathBuf>,
    },
    /// Compare upstream's game data with the snapshot.
    DataDiff {
        /// Game data snapshot (default: latest under `$LEEKWARS_PRIVATE/data/game`).
        #[arg(long)]
        snapshot: Option<PathBuf>,
    },
    /// Play scenarios through the oracle (cached) and through our engine with the LeekScript
    /// controller, and compare fight logs, AI operations, AI logs, registers and winners.
    Compare {
        /// Scenarios, one JSON object per line.
        scenarios: PathBuf,
        /// Write the divergences (JSON Lines) here.
        #[arg(long)]
        mismatches: Option<PathBuf>,
        /// Ignore the oracle cache.
        #[arg(long)]
        refresh: bool,
        /// Only the scenarios whose line contains this text.
        #[arg(long)]
        only: Option<String>,
        /// Run our side's AIs with the JIT (`leekscript-jit`) instead of the interpreter.
        #[arg(long)]
        jit: bool,
        /// Run our side's AIs from native plugins (`leekscript-aot`): each distinct AI is
        /// compiled once into the plugin cache.
        #[arg(long, conflicts_with = "jit")]
        plugin: bool,
        /// The plugin cache (default: `target/ai-plugins`).
        #[arg(long, value_name = "DIR", requires = "plugin")]
        plugin_cache: Option<PathBuf>,
        #[command(flatten)]
        exec: ExecArgs,
    },
    /// Time our side on a scenario set, single-threaded: AI load times and fights per second
    /// with the interpreter, the JIT and compiled plugins (no oracle).
    Bench {
        /// Scenarios, one JSON object per line.
        scenarios: PathBuf,
        /// The plugin cache (default: `target/ai-plugins`).
        #[arg(long, value_name = "DIR")]
        plugin_cache: Option<PathBuf>,
        /// Rounds per mode (the best one is reported).
        #[arg(long, default_value_t = 1)]
        rounds: usize,
        /// Game data snapshot (default: latest under `$LEEKWARS_PRIVATE/data/game`).
        #[arg(long)]
        snapshot: Option<PathBuf>,
        /// The modes to time (`interpreter`, `jit`, `plugin`).
        #[arg(long, value_delimiter = ',', default_value = "interpreter,jit,plugin")]
        modes: Vec<String>,
        /// Skip the AI load times (compilation, native code, plugin build and load).
        #[arg(long)]
        no_load_times: bool,
    },
    /// Write a scenario set (JSON Lines): `probes`, `behaviour`, `verdant`, or `private`
    /// (`$LEEKWARS_PRIVATE_AI`: the private AI's folder, entry `main.ls`).
    Scenarios {
        /// The set.
        set: String,
        /// Output file.
        #[arg(long)]
        output: PathBuf,
        /// Scenarios to generate (sets with random fights).
        #[arg(long, default_value_t = 40)]
        count: usize,
    },
    /// Generate the validation fights, run them through the oracle and replay them.
    Validate {
        /// Scenarios per fight type (solo, farmer, team, battle royale).
        #[arg(long, default_value_t = 25)]
        per_type: usize,
        #[command(flatten)]
        exec: ExecArgs,
    },
}

#[derive(Args, Default)]
pub struct BuildArgs {
    /// Local checkout of the generator to copy (its working tree, uncommitted changes included;
    /// its `leekscript` submodule too when checked out, else fetched at the pinned commit).
    #[arg(long, conflicts_with = "commit")]
    upstream: Option<PathBuf>,
    /// Full generator commit sha to clone (default: the one pinned in `oracle/upstream.lock`);
    /// its LeekScript is the commit its `leekscript` submodule pins.
    #[arg(long)]
    commit: Option<String>,
    /// Record the built commits in `oracle/upstream.lock`.
    #[arg(long)]
    pin: bool,
}

#[derive(Args)]
pub struct ExecArgs {
    /// Runner processes in parallel.
    #[arg(long, default_value_t = default_jobs())]
    jobs: usize,
    /// Wall-clock limit per fight, in milliseconds.
    #[arg(long, default_value_t = 120_000)]
    timeout_ms: u64,
    /// Game data the oracle plays with.
    #[arg(long, value_enum, default_value_t = DataSource::Snapshot)]
    data: DataSource,
    /// Game data snapshot (default: latest under `$LEEKWARS_PRIVATE/data/game`, else
    /// `../leekwars-private/data/game`).
    #[arg(long)]
    snapshot: Option<PathBuf>,
}

fn default_jobs() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 3).clamp(1, 6))
}

pub fn main(command: OracleCommand) -> Result<()> {
    let paths = Paths::new();
    match command {
        OracleCommand::Build(args) => {
            let state = build::build(&paths, &args)?;
            println!(
                "oracle built from generator {} + leekscript {} ({})",
                state.commit, state.leekscript_commit, state.origin
            );
            Ok(())
        }
        OracleCommand::Run {
            input,
            output,
            exec,
        } => {
            let text = fs::read_to_string(&input)
                .with_context(|| format!("reading {}", input.display()))?;
            let requests: Vec<String> = text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_owned)
                .collect();
            let responses = run(&paths, &requests, &exec)?;
            write_lines(&output, &responses)?;
            println!("{} responses -> {}", responses.len(), output.display());
            Ok(())
        }
        OracleCommand::Fight {
            scenario,
            record,
            exec,
        } => {
            let text = fs::read_to_string(&scenario)
                .with_context(|| format!("reading {}", scenario.display()))?;
            let value: Value = serde_json::from_str(&text)
                .with_context(|| format!("{} is not JSON", scenario.display()))?;
            let exec = ExecArgs { jobs: 1, ..exec };
            let responses = run(&paths, &[value.to_string()], &exec)?;
            let mut response: Value = serde_json::from_str(&responses[0])?;
            if record {
                response = response["record"].take();
            }
            println!("{}", serde_json::to_string_pretty(&response)?);
            Ok(())
        }
        OracleCommand::Replay {
            results,
            snapshot,
            mismatches,
        } => {
            let text = fs::read_to_string(&results)
                .with_context(|| format!("reading {}", results.display()))?;
            let responses = parse_lines(&text)?;
            let catalog = catalog(&paths, snapshot.as_deref())?;
            let (report, divergences) = replay::grade_all(&responses, &catalog);
            print!("{report}");
            if let Some(path) = mismatches {
                fs::write(&path, divergences)?;
                println!("divergences -> {}", path.display());
            }
            Ok(())
        }
        OracleCommand::DataDiff { snapshot } => {
            let state = build::ensure_built(&paths)?;
            let snap = data::snapshot(&paths, snapshot.as_deref())?;
            println!(
                "upstream {} data/ vs snapshot {}",
                &state.commit[..12],
                snap.manifest().master_version
            );
            let tables = data::snapshot_tables(&snap)?;
            print!("{}", data::diff(&state.upstream_dir.join("data"), &tables)?);
            Ok(())
        }
        OracleCommand::Validate { per_type, exec } => validate(&paths, per_type, &exec),
        OracleCommand::Compare {
            scenarios,
            mismatches,
            refresh,
            only,
            jit,
            plugin,
            plugin_cache,
            exec,
        } => {
            let catalog = catalog(&paths, exec.snapshot.as_deref())?;
            let plugin_dir =
                plugin_cache.unwrap_or_else(|| paths.root.join("target").join("ai-plugins"));
            let mode = if plugin {
                compare::AiMode::Plugins(&plugin_dir)
            } else if jit {
                compare::AiMode::Jit
            } else {
                compare::AiMode::Interpreter
            };
            let (report, divergences) = compare::compare_all(
                &paths,
                &scenarios,
                &exec,
                &catalog,
                refresh,
                only.as_deref(),
                mode,
            )?;
            print!("{report}");
            if let Some(path) = mismatches {
                fs::write(&path, divergences)?;
                println!("divergences -> {}", path.display());
            }
            Ok(())
        }
        OracleCommand::Bench {
            scenarios,
            plugin_cache,
            rounds,
            snapshot,
            modes,
            no_load_times,
        } => {
            let catalog = catalog(&paths, snapshot.as_deref())?;
            let dir = plugin_cache.unwrap_or_else(|| paths.root.join("target").join("ai-plugins"));
            bench::bench(
                &scenarios,
                &catalog,
                &dir,
                rounds.max(1),
                &modes,
                !no_load_times,
            )
        }
        OracleCommand::Scenarios { set, output, count } => {
            let lines = scenarios::generate(&paths, &set, count)?;
            write_lines(&output, &lines)?;
            println!("{} scenarios -> {}", lines.len(), output.display());
            Ok(())
        }
    }
}

/// Where everything lives.
pub struct Paths {
    root: PathBuf,
    oracle: PathBuf,
    build: PathBuf,
}

impl Paths {
    fn new() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let oracle = root.join("oracle");
        let build = oracle.join("build");
        Self {
            root,
            oracle,
            build,
        }
    }

    fn lock(&self) -> PathBuf {
        self.oracle.join("upstream.lock")
    }

    fn state(&self) -> PathBuf {
        self.build.join("current.json")
    }
}

/// Runs scenario lines through the oracle (building it and preparing its data as needed).
fn run(paths: &Paths, requests: &[String], exec: &ExecArgs) -> Result<Vec<String>> {
    let state = build::ensure_built(paths)?;
    let data = data::prepare(paths, &state, exec.data, exec.snapshot.as_deref())?;
    exec::run_requests(paths, &state, &data, requests, exec)
}

fn parse_lines(text: &str) -> Result<Vec<Value>> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).with_context(|| format!("bad JSON line: {l:.80}")))
        .collect()
}

fn write_lines(path: &Path, lines: &[String]) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut out = lines.join("\n");
    out.push('\n');
    fs::write(path, out).with_context(|| format!("writing {}", path.display()))
}

/// The engine's catalog, from the snapshot.
fn catalog(paths: &Paths, snapshot: Option<&Path>) -> Result<Catalog> {
    let snap = data::snapshot(paths, snapshot)?;
    let data = snap.game_data()?;
    Ok(Catalog::new(&data))
}

fn validate(paths: &Paths, per_type: usize, exec: &ExecArgs) -> Result<()> {
    if per_type == 0 {
        bail!("--per-type must be at least 1");
    }
    let dir = paths.build.join("validate");
    fs::create_dir_all(&dir)?;
    let scenarios: Vec<String> = validate::scenarios(per_type)
        .iter()
        .map(Value::to_string)
        .collect();
    let suffix = match exec.data {
        DataSource::Snapshot => "",
        DataSource::Upstream => "-upstream-data",
    };
    write_lines(&dir.join("scenarios.jsonl"), &scenarios)?;
    let responses = run(paths, &scenarios, exec)?;
    let results = dir.join(format!("results{suffix}.jsonl"));
    write_lines(&results, &responses)?;
    let values = parse_lines(&responses.join("\n"))?;
    let failed = values
        .iter()
        .filter(|v| v.get("record").is_none_or(Value::is_null))
        .count();
    println!(
        "{} fights -> {} ({failed} without a record)",
        values.len(),
        results.display()
    );
    let catalog = catalog(paths, exec.snapshot.as_deref())?;
    let (report, divergences) = replay::grade_all(&values, &catalog);
    let mismatches = dir.join(format!("mismatches{suffix}.jsonl"));
    fs::write(&mismatches, divergences)?;
    print!("{report}");
    println!("divergences -> {}", mismatches.display());
    Ok(())
}
