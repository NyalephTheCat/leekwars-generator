//! `leekwars-gen`: run and benchmark fights.

mod basic;
mod step;

#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use leekwars_data::{EntityType, FightContext, FightType, GameData};
use leekwars_engine::catalog::Catalog;
use leekwars_engine::fight::Fight;
use leekwars_engine::setup::{EntitySpec, FightSpec};
use leekwars_engine::stat::{FightStat, StatVec};
use rayon::prelude::*;

/// Game data embedded for benchmarks (weapons, chips and summons of the 2026-12-06 snapshot).
const EMBEDDED_DATA: &[u8] = include_bytes!("../../leekwars-replay/tests/fixtures/game-data.json");

#[derive(Parser)]
#[command(name = "leekwars-gen", about = "Leek Wars fight engine (unofficial)")]
struct Cli {
    /// A `data/get-all` JSON file (default: embedded data).
    #[arg(long, global = true)]
    data: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Throughput benchmark: solo 1v1, two identical level-301 leeks, the basic native AI.
    Bench {
        /// Fights to run (seeds 1..=n).
        #[arg(long, default_value_t = 20_000)]
        fights: u32,
        /// Worker threads (0 = all logical CPUs, 1 = single-threaded).
        #[arg(long, default_value_t = 1)]
        threads: usize,
        /// Keep the action log (exact profile) instead of the fast profile.
        #[arg(long)]
        log: bool,
        /// Only time fight setup (map generation, placement, start order).
        #[arg(long)]
        setup_only: bool,
    },
    /// Step API costs on the benchmark fights: snapshot, copy into a reused state, legal
    /// actions, apply (one thread).
    Step {
        /// Fights to play (seeds 1..=n).
        #[arg(long, default_value_t = 2_000)]
        fights: u32,
    },
}

fn leek(name: &str, team: usize) -> EntitySpec {
    let mut base = StatVec::ZERO;
    for (stat, value) in [
        (FightStat::Life, 2500),
        (FightStat::Strength, 600),
        (FightStat::Agility, 200),
        (FightStat::Wisdom, 200),
        (FightStat::Resistance, 100),
        (FightStat::Science, 300),
        (FightStat::Magic, 0),
        (FightStat::Frequency, 150),
        (FightStat::Tp, 20),
        (FightStat::Mp, 6),
        (FightStat::Cores, 10),
        (FightStat::Ram, 20),
    ] {
        base[stat] = value;
    }
    EntitySpec {
        real_id: team as i64 + 1,
        kind: EntityType::Leek,
        team,
        level: 301,
        name: name.to_owned(),
        farmer: team as i64 + 1,
        base,
        weapons: vec![45, 40],
        chips: vec![5, 18, 4, 21],
        dead: false,
        loot: None,
        cell: None,
    }
}

/// Outcome counters of a batch.
#[derive(Clone, Copy, Debug, Default)]
struct Stats {
    fights: u64,
    turns: u64,
    wins: [u64; 2],
    draws: u64,
}

impl Stats {
    fn merge(mut self, other: Stats) -> Stats {
        self.fights += other.fights;
        self.turns += other.turns;
        self.wins[0] += other.wins[0];
        self.wins[1] += other.wins[1];
        self.draws += other.draws;
        self
    }
}

fn run_one(spec: &FightSpec<'_>, seed: i32, log: bool) -> Stats {
    let mut fight = Fight::setup_seeded(spec, seed);
    fight.log_enabled = log;
    fight.start();
    fight.run(&mut basic::BasicAi);
    let alive = |t: usize| {
        fight.teams[t]
            .members
            .iter()
            .any(|&m| fight.entity(m).is_alive())
    };
    let mut stats = Stats {
        fights: 1,
        turns: u64::try_from(fight.order.turn().min(fight.max_turns)).unwrap_or(0),
        ..Stats::default()
    };
    match (alive(0), alive(1)) {
        (true, false) => stats.wins[0] += 1,
        (false, true) => stats.wins[1] += 1,
        _ => stats.draws += 1,
    }
    stats
}

fn main() -> Result<()> {
    #[cfg(feature = "dhat-heap")]
    let _profiler = dhat::Profiler::new_heap();
    let cli = Cli::parse();
    let bytes = match &cli.data {
        Some(path) => std::fs::read(path).with_context(|| format!("reading {}", path.display()))?,
        None => EMBEDDED_DATA.to_vec(),
    };
    let data = GameData::from_json(&bytes)?;
    let catalog = Catalog::new(&data);
    let bench_spec = || FightSpec {
        catalog: &catalog,
        seed: 0,
        fight_type: FightType::Solo,
        context: FightContext::Test,
        entities: vec![leek("A", 0), leek("B", 1)],
        redraw_start_order: false,
        fixed_map: None,
    };
    match cli.command {
        Command::Step { fights } => step::run(&bench_spec(), fights),
        Command::Bench {
            fights,
            threads,
            log,
            setup_only,
        } => {
            let spec = bench_spec();
            if setup_only {
                let mut total = 0usize;
                let mut attempts = 0u64;
                let teams = [
                    vec![leekwars_engine::mapgen::Placement {
                        entity: leekwars_engine::map::EntityId(0),
                        kind: EntityType::Leek,
                        cell: None,
                        dead: false,
                    }],
                    vec![leekwars_engine::mapgen::Placement {
                        entity: leekwars_engine::map::EntityId(1),
                        kind: EntityType::Leek,
                        cell: None,
                        dead: false,
                    }],
                ];
                let t = Instant::now();
                for seed in 1..=fights as i32 {
                    let mut rng = leekwars_engine::rng::FightRng::new(seed);
                    attempts += u64::from(
                        leekwars_engine::mapgen::generate(
                            &mut rng,
                            &leekwars_engine::mapgen::MapRequest {
                                fight_type: FightType::Solo,
                                context: FightContext::Test,
                                teams: &teams,
                            },
                        )
                        .attempts,
                    );
                }
                eprintln!(
                    "mapgen alone: {:.1} µs, {:.2} attempts/map",
                    t.elapsed().as_secs_f64() * 1e6 / f64::from(fights),
                    attempts as f64 / f64::from(fights)
                );
                let start = Instant::now();
                for seed in 1..=fights as i32 {
                    total += Fight::setup_seeded(&spec, seed).entities.len();
                }
                let elapsed = start.elapsed().as_secs_f64();
                println!(
                    "{fights} setups in {elapsed:.3} s: {:.1} µs/setup ({total})",
                    elapsed * 1e6 / f64::from(fights)
                );
                return Ok(());
            }
            // Warm-up.
            for seed in 1_000_000_000..1_000_002_000 {
                run_one(&spec, seed, log);
            }
            let start = Instant::now();
            let stats = if threads == 1 {
                (1..=fights as i32)
                    .map(|seed| run_one(&spec, seed, log))
                    .fold(Stats::default(), Stats::merge)
            } else {
                let pool = rayon::ThreadPoolBuilder::new()
                    .num_threads(threads)
                    .build()?;
                pool.install(|| {
                    (1..=fights as i32)
                        .into_par_iter()
                        .map(|seed| run_one(&spec, seed, log))
                        .reduce(Stats::default, Stats::merge)
                })
            };
            let elapsed = start.elapsed().as_secs_f64();
            println!(
                "{} fights in {:.3} s: {:.0} fights/s, {:.1} µs/fight; avg {:.2} turns, wins {}/{}/{} ({})",
                stats.fights,
                elapsed,
                stats.fights as f64 / elapsed,
                elapsed * 1e6 / stats.fights as f64,
                stats.turns as f64 / stats.fights as f64,
                stats.wins[0],
                stats.wins[1],
                stats.draws,
                if log { "with log" } else { "fast" },
            );
        }
    }
    Ok(())
}
