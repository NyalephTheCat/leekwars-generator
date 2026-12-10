//! Boss scenarios: every boss fight plays to its end with the mobs' native AIs, and its record
//! replays exactly through `leekwars-replay` (the engine's own consistency on fixed maps, mobs,
//! protections, awakenings and exasperations).

use std::fs;
use std::path::Path;

use leekwars_engine::catalog::Catalog;
use leekwars_scenario::{RunOptions, Scenario, catalog_from_json, replay_check, run};

fn catalog() -> Catalog {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../leekwars-replay/tests/fixtures/game-data.json");
    catalog_from_json(&fs::read(path).unwrap()).unwrap()
}

const SHOOTER: &str = r#"
var e = getNearestEnemy();
if (getWeapon() == null) setWeapon(WEAPON_MAGNUM);
moveToward(e);
while (useWeapon(e) > 0) {}
useChip(CHIP_SPARK, e);
say("t" + getTurn() + " " + count(listen()));
"#;

fn scenario(boss: &str, leeks: usize, seed: i32) -> Scenario {
    let entities: Vec<serde_json::Value> = (0..leeks)
        .map(|i| {
            serde_json::json!({
                "name": format!("L{i}"), "level": 301, "life": 3000, "tp": 20, "mp": 6,
                "strength": 600, "resistance": 200, "wisdom": 200, "frequency": 150,
                "weapons": [45], "chips": [18], "farmer": 1,
                "ai": {"code": SHOOTER}
            })
        })
        .collect();
    Scenario::from_json(
        &serde_json::json!({"boss": boss, "seed": seed, "teams": [{"entities": entities}]})
            .to_string(),
    )
    .unwrap()
}

#[test]
fn boss_fights_play_and_replay() {
    let catalog = catalog();
    for (boss, mobs) in [
        ("nasu_samurai", 8),
        ("fennel_king", 13),
        ("evil_pumpkin", 8),
        ("fennel_pumpkin", 21),
    ] {
        for seed in [1, 2] {
            let s = scenario(boss, 4, seed);
            let result = run(&s, &catalog, &RunOptions::default()).unwrap();
            assert_eq!(result.record.fight_type, leekwars_data::FightType::Boss);
            assert_eq!(result.record.data.leeks.len(), 4 + mobs, "{boss}");
            assert!(result.duration >= 2, "{boss}: {}", result.duration);
            let check = replay_check(&result.record, &catalog);
            assert!(check.ok, "{boss} seed {seed}: {:?}", check.divergence);
        }
    }
}

#[test]
fn mobs_speak_to_the_leeks() {
    // The pumpkin side's numbers reach the leeks' listen().
    let catalog = catalog();
    let result = run(
        &scenario("evil_pumpkin", 2, 3),
        &catalog,
        &RunOptions::default(),
    )
    .unwrap();
    let heard = result
        .record
        .data
        .actions
        .iter()
        .filter_map(|a| match a {
            leekwars_fightlog::Action::Say { message } if message.starts_with('t') => message
                .split(' ')
                .nth(1)
                .and_then(|n| n.parse::<u32>().ok()),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    assert!(heard > 0, "the leeks heard nothing");
}
