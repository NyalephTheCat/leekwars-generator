//! Replay checks over the private fight corpus (`LEEKWARS_PRIVATE`); passes trivially without it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use leekwars_fightlog::FightRecord;
use leekwars_fightlog::corpus::Corpus;
use leekwars_replay::{Divergence, check_setup};

fn corpus() -> Option<Corpus> {
    let root = std::env::var_os("LEEKWARS_PRIVATE")?;
    Some(Corpus::new(PathBuf::from(root).join("data/fights")))
}

#[test]
fn setup_matches_every_random_map_fight() {
    let Some(corpus) = corpus() else {
        eprintln!("LEEKWARS_PRIVATE not set: skipping");
        return;
    };
    let mut by_outcome: BTreeMap<String, usize> = BTreeMap::new();
    let mut failures: Vec<String> = Vec::new();
    for record in corpus.records().unwrap() {
        let record: FightRecord = record.unwrap();
        let outcome = match check_setup(&record) {
            Ok(report) if report.start_order_redrawn => "ok (start order redrawn)".to_owned(),
            Ok(_) => "ok".to_owned(),
            Err(Divergence::Unsupported(what)) => format!("unsupported: {what}"),
            Err(e) => {
                let kind = format!("{e}").split(':').next().unwrap_or("").to_owned();
                if failures.len() < 15 {
                    failures.push(format!(
                        "fight {} ({:?}): {e}",
                        record.id, record.fight_type
                    ));
                }
                format!("diverged: {kind}")
            }
        };
        *by_outcome.entry(outcome).or_default() += 1;
    }
    eprintln!("{by_outcome:#?}");
    for f in &failures {
        eprintln!("{f}");
    }
    assert!(failures.is_empty(), "{} divergences", failures.len());
}

fn catalog() -> Option<std::sync::Arc<leekwars_engine::catalog::Catalog>> {
    let root = std::env::var_os("LEEKWARS_PRIVATE")?;
    let snapshot =
        leekwars_data::snapshot::SnapshotDir::latest(&PathBuf::from(root).join("data/game"))
            .ok()??;
    let data = snapshot.game_data().ok()?;
    Some(std::sync::Arc::new(leekwars_engine::catalog::Catalog::new(
        &data,
    )))
}

/// Replays every fight of a type and groups the divergences by their first differing action.
fn replay_type(
    fight_type: leekwars_data::FightType,
) -> (usize, usize, BTreeMap<String, usize>, Vec<String>) {
    let (Some(corpus), Some(catalog)) = (corpus(), catalog()) else {
        return (0, 0, BTreeMap::new(), Vec::new());
    };
    let (mut total, mut ok) = (0, 0);
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut examples = Vec::new();
    for record in corpus.records().unwrap() {
        let record: FightRecord = record.unwrap();
        if record.fight_type != fight_type {
            continue;
        }
        total += 1;
        match leekwars_replay::replay(&record, catalog.clone()) {
            Ok(_) => ok += 1,
            Err(e) => {
                let kind = match &e {
                    Divergence::Action(m) => {
                        let code = |s: &Option<String>| {
                            s.as_deref()
                                .and_then(|s| s.trim_start_matches('[').split([',', ']']).next())
                                .unwrap_or("end")
                                .to_owned()
                        };
                        format!("log {} vs engine {}", code(&m.expected), code(&m.actual))
                    }
                    other => other.to_string(),
                };
                if examples.len() < 12 {
                    examples.push(format!("fight {}: {e}", record.id));
                }
                *kinds.entry(kind).or_default() += 1;
            }
        }
    }
    (total, ok, kinds, examples)
}

#[test]
fn replay_solo_fights() {
    let (total, ok, kinds, examples) = replay_type(leekwars_data::FightType::Solo);
    eprintln!("solo: {ok}/{total} replay exactly");
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    for (kind, n) in kinds.iter().take(15) {
        eprintln!("  {n:5}  {kind}");
    }
    for e in &examples {
        eprintln!("{e}");
    }
}

#[test]
fn replay_other_fight_types() {
    use leekwars_data::FightType as F;
    for fight_type in [
        F::Farmer,
        F::Team,
        F::BattleRoyale,
        F::Boss,
        F::War,
        F::ChestHunt,
        F::Colossus,
    ] {
        let (total, ok, kinds, examples) = replay_type(fight_type);
        eprintln!("{fight_type:?}: {ok}/{total} replay exactly");
        let mut kinds: Vec<_> = kinds.into_iter().collect();
        kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
        for (kind, n) in kinds.iter().take(6) {
            eprintln!("  {n:5}  {kind}");
        }
        for e in examples.iter().take(3) {
            eprintln!("  {e}");
        }
    }
}

/// Debug helper: `FIGHT_ID=… cargo test --release -p leekwars-replay --test private_corpus
/// debug_fight -- --nocapture` prints one fight's replay outcome and its log up to the
/// divergence.
#[test]
fn debug_fight() {
    let (Some(id), Some(corpus), Some(catalog)) = (
        std::env::var("FIGHT_ID")
            .ok()
            .and_then(|v| v.parse::<u64>().ok()),
        corpus(),
        catalog(),
    ) else {
        return;
    };
    for record in corpus.records().unwrap() {
        let record: FightRecord = record.unwrap();
        if record.id != id {
            continue;
        }
        let result = leekwars_replay::replay(&record, catalog.clone());
        eprintln!("{result:?}");
        let upto = match &result {
            Err(Divergence::Action(m)) => m.index + 3,
            _ => record.data.actions.len(),
        };
        for (i, a) in record.data.actions.iter().enumerate().take(upto) {
            eprintln!("{i:5} {}", serde_json::to_string(&a.encode()).unwrap());
        }
        for e in &record.data.leeks {
            eprintln!(
                "entity {} {:?} team {} res {} agi {} sci {} str {} wis {} life {} summon {}",
                e.id,
                e.entity_type(),
                e.team,
                e.resistance,
                e.agility,
                e.science,
                e.strength,
                e.wisdom,
                e.life,
                e.summon
            );
        }
    }
}
