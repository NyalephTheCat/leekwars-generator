//! Local only: the records of scenario fights against the Java oracle's, from the oracle's
//! response cache (`oracle/build/cache`, filled by `cargo xtask oracle compare`) and the
//! public scenario sets (`probes`, `behaviour`, `verdant`; never the private set). Skipped when
//! the cache or the game data snapshot is absent. Ignored by default (about two minutes in
//! release): `cargo test --release -p leekwars-scenario --test oracle -- --ignored`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use leekwars_data::snapshot::SnapshotDir;
use leekwars_engine::catalog::Catalog;
use leekwars_fightlog::compare::first_difference;
use leekwars_scenario::{RunOptions, Scenario, run, to_json};
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn catalog() -> Option<Catalog> {
    let dir = std::env::var_os("LEEKWARS_PRIVATE")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("../leekwars-private"))
        .join("data/game");
    let snap = SnapshotDir::latest(&dir).ok()??;
    Some(Catalog::new(&snap.game_data().ok()?))
}

#[test]
#[ignore = "local, ~2 min in release: cargo test --release -p leekwars-scenario --test oracle -- --ignored"]
fn records_match_the_java_oracle() {
    let build = root().join("oracle/build");
    let (Ok(entries), Some(catalog)) = (fs::read_dir(build.join("cache")), catalog()) else {
        eprintln!("skipped: no oracle cache or game data snapshot");
        return;
    };
    let mut scenarios: BTreeMap<String, String> = BTreeMap::new();
    for set in ["probes", "behaviour", "verdant"] {
        let Ok(text) = fs::read_to_string(build.join(format!("sets/{set}.jsonl"))) else {
            continue;
        };
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let v: Value = serde_json::from_str(line).unwrap();
            if let Some(id) = v["id"].as_str() {
                scenarios.insert(id.to_owned(), line.to_owned());
            }
        }
    }
    let mut responses: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for entry in entries.flatten() {
        let Ok(text) = fs::read_to_string(entry.path()) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if let Some(id) = v["id"].as_str()
            && scenarios.contains_key(id)
            && v["record"].is_object()
        {
            responses.entry(id.to_owned()).or_default().push(v);
        }
    }
    let jobs: Vec<(&String, &Vec<Value>)> = responses.iter().collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let outcomes: Vec<Option<Result<(), String>>> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..std::thread::available_parallelism().map_or(1, |n| n.get()))
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    while let Some((id, candidates)) =
                        jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        mine.push(compare(id, &scenarios[*id], candidates, &catalog));
                    }
                    mine
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    let same = outcomes
        .iter()
        .filter(|o| matches!(o, Some(Ok(()))))
        .count();
    let stale = outcomes.iter().filter(|o| o.is_none()).count();
    let different: Vec<String> = outcomes
        .into_iter()
        .filter_map(|o| o.and_then(Result::err))
        .collect();
    eprintln!(
        "oracle records: {same} identical, {} different, {stale} without a matching cached fight",
        different.len()
    );
    assert!(different.is_empty(), "{}", different.join("\n"));
}

/// Our record against the cached Java one that played the same fight (`None`: none did; the
/// cache keeps responses to older versions of a scenario).
fn compare(
    id: &str,
    scenario: &str,
    candidates: &[Value],
    catalog: &Catalog,
) -> Option<Result<(), String>> {
    let scenario = Scenario::from_json(scenario).unwrap();
    let ours = run(&scenario, catalog, &RunOptions::default()).unwrap();
    let record: Value = serde_json::from_str(&to_json(&ours.record)).unwrap();
    let actions = &record["data"]["actions"];
    let java = candidates
        .iter()
        .find(|c| &c["record"]["data"]["actions"] == actions)?;
    Some(match first_difference(&java["record"], &record) {
        None => Ok(()),
        Some(d) => Err(format!("{id}: {d}")),
    })
}
