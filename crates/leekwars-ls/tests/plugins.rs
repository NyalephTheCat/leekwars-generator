//! Fights with AIs compiled into native plugins (`leekscript-aot`) play exactly like the
//! interpreter's (the oracle comparison is `cargo xtask oracle compare --plugin`).

#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use leekwars_controller::api::{EntityInfo, FightInfo, TeamInfo};
use leekwars_data::{EntityType, FightContext, FightType};
use leekwars_engine::catalog::Catalog;
use leekwars_engine::setup::{EntitySpec, FightSpec};
use leekwars_engine::stat::{FightStat, StatVec};
use leekwars_ls::{
    AiPlugins, AiSource, EntitySetup, FightOutput, FightSetup, compile_plugin, plugin_file_name,
    run_fight, run_fight_with_plugins,
};

const GAME_DATA: &[u8] = include_bytes!("../../leekwars-replay/tests/fixtures/game-data.json");

fn ai(files: &[(&str, &str)]) -> AiSource {
    AiSource {
        files: files
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect::<BTreeMap<_, _>>(),
        entry: files[0].0.to_owned(),
        version: 4,
        strict: false,
    }
}

fn leek(team: usize, id: i64) -> EntitySpec {
    let mut base = StatVec::ZERO;
    base[FightStat::Life] = 1500;
    base[FightStat::Tp] = 12;
    base[FightStat::Mp] = 4;
    base[FightStat::Strength] = 200;
    base[FightStat::Frequency] = 100 + id as i32;
    base[FightStat::Cores] = 4;
    base[FightStat::Ram] = 10;
    EntitySpec {
        real_id: id,
        kind: EntityType::Leek,
        team,
        level: 100,
        name: format!("L{id}"),
        farmer: id,
        base,
        weapons: vec![37],
        chips: vec![],
        dead: false,
        loot: None,
        cell: None,
    }
}

fn fight(catalog: &Catalog, ais: [AiSource; 2], plugins: Option<&AiPlugins>) -> FightOutput {
    let [a, b] = ais;
    let setup = FightSetup {
        spec: FightSpec {
            catalog,
            seed: 99,
            fight_type: FightType::Solo,
            context: FightContext::Garden,
            entities: vec![leek(0, 1), leek(1, 2)],
            redraw_start_order: false,
            fixed_map: None,
        },
        info: FightInfo {
            teams: vec![TeamInfo::default(), TeamInfo::default()],
            entities: vec![EntityInfo::default(), EntityInfo::default()],
            winner: -1,
            loadouts: true,
            ..FightInfo::default()
        },
        entities: vec![
            EntitySetup {
                ai: Some(a),
                ai_owner: 1,
                registers: None,
                leek_id: 1,
            },
            EntitySetup {
                ai: Some(b),
                ai_owner: 2,
                registers: None,
                leek_id: 2,
            },
        ],
        max_turns: 20,
        draw_check_life: false,
        jit: false,
    };
    match plugins {
        Some(p) => run_fight_with_plugins(&setup, p),
        None => run_fight(&setup),
    }
}

const SHOOTER: &str = "include('lib.leek');\nsetWeapon(WEAPON_PISTOL);\nvar e = getNearestEnemy();\nmoveToward(e);\nwhile (useWeapon(e) > 0) { note(e); }\n";
const LIB: &str = "global seen = [];\nfunction note(e) { push(seen, getLife(e)); debug('hit ' + count(seen) + ' ' + seen[count(seen) - 1]); }\n";
const BROKEN: &str = "var x = [1, 2]\nif (getTurn() == 3) { x = x[5].y }\nvar o = {a: getTurn()}\ndebug(o)\nmoveToward(getNearestEnemy())\n";

fn dir() -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ls-plugins");
    std::fs::create_dir_all(&d).expect("directory");
    d
}

#[test]
fn plugin_fights_match_the_interpreter() {
    let catalog = Catalog::new(&leekwars_data::GameData::from_json(GAME_DATA).unwrap());
    let a = ai(&[("main.leek", SHOOTER), ("lib.leek", LIB)]);
    let b = ai(&[("b.leek", BROKEN)]);
    let mut plugins = AiPlugins::new();
    for s in [&a, &b] {
        let path = dir().join(plugin_file_name(s));
        compile_plugin(s, &path).expect("plugin");
        plugins.insert(s.clone(), path);
    }
    let reference = fight(&catalog, [a.clone(), b.clone()], None);
    let native = fight(&catalog, [a, b], Some(&plugins));
    assert!(reference.turn_ops.len() > 4);
    assert_eq!(native.turn_ops, reference.turn_ops);
    assert_eq!(native.actions, reference.actions);
    assert_eq!(native.ai_logs, reference.ai_logs);
    assert_eq!(native.winner, reference.winner);
}

#[test]
fn an_unusable_plugin_makes_the_ai_invalid() {
    let catalog = Catalog::new(&leekwars_data::GameData::from_json(GAME_DATA).unwrap());
    let a = ai(&[("main.leek", "moveToward(getNearestEnemy())")]);
    let path = dir().join("garbage.so");
    std::fs::write(&path, b"not a plugin").expect("write");
    let mut plugins = AiPlugins::new();
    plugins.insert(a.clone(), path);
    let out = fight(&catalog, [a.clone(), a], Some(&plugins));
    let logs = format!("{:?}", out.ai_logs);
    assert!(logs.contains("not a LeekScript plugin"), "{logs}");
    // A source that does not compile has no plugin.
    let bad = ai(&[("bad.leek", "var = ;")]);
    assert!(compile_plugin(&bad, &dir().join("bad.so")).is_err());
}
