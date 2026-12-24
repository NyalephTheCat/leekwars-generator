//! Capture the flag: the natives, the capture that ends the fight, and the return of the dead.

use std::fs;
use std::path::Path;

use leekwars_engine::catalog::Catalog;
use leekwars_fightlog::Action;
use leekwars_scenario::{FightResult, RunOptions, Scenario, catalog_from_json, run};

fn catalog() -> Catalog {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../leekwars-replay/tests/fixtures/game-data.json");
    catalog_from_json(&fs::read(path).unwrap()).unwrap()
}

fn fight(kind: &str, seed: i32, turns: i32, ai: [&str; 2]) -> FightResult {
    let teams: Vec<serde_json::Value> = ai
        .iter()
        .enumerate()
        .map(|(t, code)| {
            serde_json::json!({"id": t + 1, "entities": [{
                "name": format!("L{t}"), "level": 301, "life": 1000, "tp": 30, "mp": 60,
                "strength": 600, "frequency": 150 - t, "weapons": [45], "chips": [163],
                "farmer": t + 1, "ai": {"code": code}
            }]})
        })
        .collect();
    let s = Scenario::from_json(
        &serde_json::json!({"type": kind, "seed": seed, "max_turns": turns, "teams": teams})
            .to_string(),
    )
    .unwrap();
    run(&s, &catalog(), &RunOptions::default()).unwrap()
}

fn said(result: &FightResult) -> Vec<String> {
    result
        .record
        .data
        .actions
        .iter()
        .filter_map(|a| match a {
            Action::Say { message, .. } => Some(message.clone()),
            _ => None,
        })
        .collect()
}

const ASK: &str = r#"
var a = getAlliedFlag();
var e = getEnemyFlag();
say((a == null) + " " + (e == null) + " " + count(getAlliedFlagZone()) + " " + count(getEnemyFlagZone()));
if (a != null) say(getCell(a) + " " + getCell(e) + " " + (getType(a) == ENTITY_FLAG)
    + " " + inArray(getAlliedFlagZone(), getCell(a)) + " " + inArray(getAlliedFlagZone(), getCell(e)));
"#;

#[test]
fn the_natives_tell_the_flags_and_the_zones() {
    let said_ctf = said(&fight("capture_flag", 1, 1, [ASK, ""]));
    assert_eq!(said_ctf, ["false false 13 13", "317 295 true true false"]);
    let other = said(&fight("capture_flag", 1, 1, ["", ASK]));
    assert_eq!(other, ["false false 13 13", "295 317 true true false"]);
    assert_eq!(said(&fight("solo", 1, 1, [ASK, ""])), ["true true 0 0"]);
}

/// Pushes the enemy flag with the boxing glove, greedily along the direction that gets closest.
const PUSH: &str = r#"
var flag = getEnemyFlag();
var home = getCell(getAlliedFlag());
for (var n = 0; n < 4; n++) {
    var x = getCellX(getCell(flag));
    var y = getCellY(getCell(flag));
    var best = getCellDistance(getCell(flag), home);
    var from = null;
    var to = null;
    for (var d in [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        var f = getCellFromXY(x - 2 * d[0], y - 2 * d[1]);
        var b = getCellFromXY(x - d[0], y - d[1]);
        if (f == null || b == null || isObstacle(f) || isObstacle(b)) continue;
        for (var j = 1; j <= 6; j++) {
            var t = getCellFromXY(x + j * d[0], y + j * d[1]);
            if (t == null || !isEmptyCell(t)) break;
            if (getCellDistance(t, home) < best) {
                best = getCellDistance(t, home);
                from = f;
                to = t;
            }
        }
    }
    if (to == null) break;
    moveTowardCell(from);
    useChipOnCell(CHIP_BOXING_GLOVE, to);
}
"#;

#[test]
fn the_enemy_flag_in_the_zone_wins_at_once() {
    let mut captures = 0;
    for seed in 1..=8 {
        for side in [0, 1] {
            let ai = if side == 0 { [PUSH, ""] } else { ["", PUSH] };
            let result = fight("capture_flag", seed, 10, ai);
            assert!(result.winner == -1 || result.winner == side, "{seed}");
            if result.winner == side {
                captures += 1;
                assert!(result.duration < 10, "{seed}: {}", result.duration);
            }
        }
    }
    // The greedy pusher gets stuck behind the obstacles of most maps.
    assert!(captures > 0);
}

const SHOOT: &str = r#"
var e = null;
for (var x in getAliveEnemies()) if (getType(x) != ENTITY_FLAG) e = x;
if (e == null) return;
if (getWeapon() == null) setWeapon(WEAPON_MAGNUM);
moveToward(e);
while (useWeapon(e) > 0) {}
"#;

#[test]
fn the_dead_come_back_and_kills_do_not_win() {
    let result = fight("capture_flag", 1, 12, [SHOOT, ""]);
    assert_eq!((result.winner, result.duration), (-1, 12));
    let (mut turn, mut died, mut back) = (0, None, 0);
    for action in &result.record.data.actions {
        match *action {
            Action::NewTurn { turn: t } => turn = t,
            Action::PlayerDead { .. } => died = Some(turn),
            Action::Resurrection { life, max_life, .. } => {
                assert_eq!(turn, died.unwrap() + 3);
                assert_eq!(life, max_life / 2);
                back += 1;
            }
            _ => {}
        }
    }
    assert!(back >= 1);
}
