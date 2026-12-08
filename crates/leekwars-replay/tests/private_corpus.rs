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
