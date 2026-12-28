//! The leek saber (Leek Wars 3.07): its area (`AREA_PERPENDICULAR_LINE`) and its passive
//! (`EFFECT_DAMAGE_TO_VITALITY`). The game data fixture is older than the weapon: it is added
//! here as the site gives it. The same fights play identically through the Java oracle.

use std::fs;
use std::path::Path;

use leekwars_engine::catalog::Catalog;
use leekwars_scenario::{FightResult, RunOptions, Scenario, catalog_from_json, replay_check, run};
use serde_json::{Value, json};

const LEEK_SABER: i64 = 651;

fn catalog() -> Catalog {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../leekwars-replay/tests/fixtures/game-data.json");
    let mut data: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let root = if data.get("data").is_some() {
        &mut data["data"]
    } else {
        &mut data
    };
    root["weapons"]["45"] = json!({
        "id": 45, "name": "leek_saber", "level": 249, "min_range": 1, "max_range": 1,
        "launch_type": 7, "cost": 12, "area": 16, "los": true, "template": 45,
        "effects": [
            {"id": 1, "value1": 110, "value2": 20, "turns": 0, "targets": 31, "modifiers": 0, "type": 1},
            {"id": 59, "value1": 13, "value2": 0, "turns": 1, "targets": 31, "modifiers": 0, "type": 9}
        ],
        "passive_effects": [
            {"id": 66, "value1": 10, "value2": 0, "turns": 0, "targets": 31, "modifiers": 0, "type": 0}
        ],
        "forgotten": true, "item": LEEK_SABER, "max_uses": 1
    });
    catalog_from_json(&serde_json::to_vec(&data).unwrap()).unwrap()
}

/// Goes to the nearest enemy and strikes; logs the area and the constants once.
const SABER: &str = r#"
var e = getNearestEnemy()
if (getTurn() == 1) {
    var c = getCellFromXY(0, 0)
    var row = arrayMap(getWeaponEffectiveArea(WEAPON_LEEK_SABER, c, getCellFromXY(-1, 0)), function(x) { return [getCellX(x), getCellY(x)] })
    var column = arrayMap(getWeaponEffectiveArea(WEAPON_LEEK_SABER, c, getCellFromXY(0, 1)), function(x) { return [getCellX(x), getCellY(x)] })
    debug([row, column, getWeaponArea(WEAPON_LEEK_SABER) == AREA_PERPENDICULAR_LINE, getWeaponPassiveEffects(WEAPON_LEEK_SABER)[0][0] == EFFECT_DAMAGE_TO_VITALITY])
}
setWeapon(WEAPON_LEEK_SABER)
moveToward(e)
useWeapon(e)
"#;

const PISTOL: &str = r#"
setWeapon(WEAPON_PISTOL)
var e = getNearestEnemy()
moveToward(e)
while (useWeapon(e) > 0) {}
"#;

fn fight(seed: i32) -> FightResult {
    let leek = |weapon: i64, code: &str| {
        json!({"level": 301, "life": 5000, "tp": 14, "mp": 8, "strength": 150,
               "weapons": [weapon], "ai": {"code": code}})
    };
    let scenario = Scenario::from_json(
        &json!({"type": "farmer", "seed": seed, "max_turns": 20, "teams": [
            {"entities": [leek(LEEK_SABER, SABER)]},
            {"entities": [leek(37, PISTOL), leek(37, PISTOL), leek(37, PISTOL)]}
        ]})
        .to_string(),
    )
    .unwrap();
    run(&scenario, &catalog(), &RunOptions::default()).unwrap()
}

/// `[code, args…]` of every action.
fn actions(result: &FightResult) -> Vec<Vec<i64>> {
    result
        .record
        .data
        .actions
        .iter()
        .map(|a| {
            let a = serde_json::to_value(a).unwrap();
            let args = a.as_array().unwrap().iter();
            args.map(|x| x.as_i64().unwrap_or(i64::MIN)).collect()
        })
        .collect()
}

#[test]
fn ais_see_the_area_and_the_passive() {
    let result = fight(1);
    let logs = serde_json::to_string(&result.ai_logs).unwrap();
    let expected = "[[[0, 0], [0, -1], [0, 1]], [[0, 0], [-1, 0], [1, 0]], true, true]";
    assert!(logs.contains(expected), "{logs}");
}

#[test]
fn damage_taken_raises_the_max_life_of_the_owner_only() {
    const DAMAGE: i64 = 101;
    const NOVA_VITALITY: i64 = 112;
    let mut gains = 0;
    for seed in 1..=5 {
        let result = fight(seed);
        let actions = actions(&result);
        for (i, hit) in actions.iter().enumerate().filter(|(_, a)| a[0] == DAMAGE) {
            // The first entity owns the saber.
            let gain = (hit[2] as f64 * 0.1).round() as i64;
            let next = actions.get(i + 1);
            let raised = next.is_some_and(|n| n[..] == [NOVA_VITALITY, hit[1], gain]);
            let died = next.is_some_and(|n| n[0] == 5);
            assert_eq!(
                raised,
                hit[1] == 0 && gain > 0 && !died,
                "{hit:?} then {next:?}"
            );
            gains += u32::from(raised);
        }
        let check = replay_check(&result.record, &catalog());
        assert!(check.ok, "{check:?}");
    }
    assert!(gains > 20, "{gains} gains: the fights do not test much");
}
