//! Batches: determinism across thread counts and AI modes, progress, cancellation.

use std::sync::Mutex;

use leekwars_batch::{AiMode, Batch, Cancel, Control, Outcome, Progress};
use leekwars_engine::catalog::Catalog;
use leekwars_scenario::Scenario;

const AI: &str = r#"
var me = getEntity();
var e = getNearestEnemy();
moveToward(e);
setWeapon(37);
while (useWeapon(e) == USE_SUCCESS) {}
moveAwayFrom(e);
"#;

fn catalog() -> Catalog {
    let data = std::fs::read("../leekwars-replay/tests/fixtures/game-data.json").unwrap();
    leekwars_scenario::catalog_from_json(&data).unwrap()
}

fn scenarios(n: i32) -> Vec<Scenario> {
    (0..n)
        .map(|i| {
            let ai = serde_json::json!({ "code": AI });
            let leek = |life: i32| {
                serde_json::json!({
                    "level": 50, "life": life, "strength": 100, "tp": 10, "mp": 4,
                    "weapons": [37], "ai": ai,
                })
            };
            let kind = ["solo", "farmer", "team"][(i % 3) as usize];
            let per_side = if kind == "solo" { 1 } else { 2 };
            let team = |t: i32| {
                serde_json::json!({
                    "id": if kind == "team" { t + 1 } else { 0 },
                    "entities": (0..per_side).map(|k| leek(300 + 10 * k + t)).collect::<Vec<_>>(),
                })
            };
            let v = serde_json::json!({
                "type": kind,
                "seed": 1000 + i * 7919,
                "teams": [team(0), team(1)],
            });
            Scenario::from_json(&v.to_string()).unwrap()
        })
        .collect()
}

/// Winner, turns, and (life, operations, AI runs) per entity.
type Result = (i32, i32, Vec<(i32, i64, u32)>);

fn results(outcomes: &[Outcome]) -> Vec<Result> {
    outcomes
        .iter()
        .map(|o| {
            let s = o.summary().expect("fight played");
            let e = s
                .entities
                .iter()
                .map(|e| (e.life, e.ops, e.ai_runs))
                .collect();
            (s.winner, s.turns, e)
        })
        .collect()
}

#[test]
fn same_results_on_any_thread_count_and_mode() {
    let catalog = catalog();
    let fights = scenarios(24);
    let one = Batch::new(1).unwrap();
    let many = Batch::new(4).unwrap();
    let reference = results(&one.run(&fights, &catalog, &AiMode::Interpreter, &Control::default()));
    assert!(
        reference.iter().any(|r| r.2.iter().any(|e| e.1 > 0)),
        "AIs ran"
    );
    for mode in [AiMode::Interpreter, AiMode::Jit] {
        let got = results(&many.run(&fights, &catalog, &mode, &Control::default()));
        assert_eq!(got, reference, "{mode:?}");
    }
    // Twice on the same pool (warm per-thread caches).
    let again = results(&many.run(&fights, &catalog, &AiMode::Jit, &Control::default()));
    assert_eq!(again, reference);
}

#[test]
fn plugins_give_the_same_results() {
    let catalog = catalog();
    let fights = scenarios(6);
    let batch = Batch::new(2).unwrap();
    let reference =
        results(&batch.run(&fights, &catalog, &AiMode::Interpreter, &Control::default()));
    let source = fights[0].teams[0].entities[0]
        .ai
        .as_ref()
        .unwrap()
        .source()
        .unwrap();
    let dir = std::env::temp_dir().join(format!("leekwars-batch-test-{}", std::process::id()));
    let plugins = batch.compile_plugins(&[source], &dir).unwrap();
    assert_eq!(plugins.len(), 1);
    let got = results(&batch.run(
        &fights,
        &catalog,
        &AiMode::Plugins(plugins),
        &Control::default(),
    ));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(got, reference);
}

#[test]
fn progress_and_cancellation() {
    let catalog = catalog();
    let fights = scenarios(12);
    let batch = Batch::new(2).unwrap();
    let seen = Mutex::new(Vec::new());
    let progress = |p: Progress| seen.lock().unwrap().push(p);
    let control = Control {
        progress: Some(&progress),
        cancel: None,
    };
    batch.run(&fights, &catalog, &AiMode::Interpreter, &control);
    let mut seen = seen.into_inner().unwrap();
    seen.sort_by_key(|p| p.done);
    assert_eq!(seen.len(), 12);
    assert!(
        seen.iter()
            .enumerate()
            .all(|(i, p)| p.done == i + 1 && p.total == 12)
    );

    let cancel = Cancel::new();
    let progress = |p: Progress| {
        if p.done >= 3 {
            cancel.cancel();
        }
    };
    let control = Control {
        progress: Some(&progress),
        cancel: Some(&cancel),
    };
    let outcomes = batch.run(&fights, &catalog, &AiMode::Interpreter, &control);
    let played = outcomes.iter().filter(|o| o.summary().is_some()).count();
    assert!((3..12).contains(&played), "{played} played");
    assert!(outcomes.contains(&Outcome::Cancelled));
}

#[test]
fn invalid_scenarios_fail_alone() {
    let catalog = catalog();
    let mut fights = scenarios(3);
    fights[1].teams.clear();
    let outcomes =
        Batch::new(2)
            .unwrap()
            .run(&fights, &catalog, &AiMode::Interpreter, &Control::default());
    assert!(matches!(outcomes[1], Outcome::Failed(_)));
    assert!(outcomes[0].summary().is_some() && outcomes[2].summary().is_some());
}
