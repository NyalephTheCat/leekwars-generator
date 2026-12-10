//! Replays boss fight records and writes, for every AI turn of a mob, the board as the mob saw
//! it and what it did (JSON Lines on stdout), for studying the mobs' behaviour.
//!
//! ```text
//! boss-study <game data snapshot dir> <records.jsonl> [--all-turns] > turns.jsonl
//! ```
//!
//! Each input line is a `fight/get` response. Fights that do not replay exactly are reported on
//! stderr and skipped.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use leekwars_data::EntityType;
use leekwars_engine::catalog::Catalog;
use leekwars_engine::fight::Fight;
use leekwars_engine::map::EntityId;
use leekwars_fightlog::FightRecord;
use leekwars_replay::{Observer, replay_observed};
use serde_json::{Value, json};

fn board(fight: &Fight<'_>) -> Value {
    let grid = fight.map.grid();
    let entities: Vec<Value> = fight
        .entities
        .iter()
        .map(|e| {
            let xy = e.cell.map(|c| {
                let g = grid.geometry(c);
                [i32::from(g.x), i32::from(g.y)]
            });
            let effects: Vec<Value> = e
                .effects
                .iter()
                .map(|&k| {
                    let x = fight.effect(k);
                    json!([
                        i64::from(x.kind),
                        x.value,
                        x.turns,
                        x.caster.0,
                        x.item.map(|i| format!("{i:?}"))
                    ])
                })
                .collect();
            let states: Vec<u32> = (0..32).filter(|b| e.states.0 & (1 << b) != 0).collect();
            json!({
                "fid": e.id.0,
                "name": e.name,
                "team": e.team,
                "kind": i64::from(e.kind),
                "summon": e.summon,
                "cell": e.cell.map(|c| c.index()),
                "xy": xy,
                "life": e.life,
                "max": e.max_life,
                "tp": e.tp(),
                "mp": e.mp(),
                "alive": e.is_alive(),
                "states": states,
                "effects": effects,
                "cooldowns": e.cooldowns,
                "weapon": e.weapon,
                "weapons": e.weapons,
                "str": e.stat(leekwars_engine::stat::FightStat::Strength),
                "res": e.stat(leekwars_engine::stat::FightStat::Resistance),
                "abs": e.stat(leekwars_engine::stat::FightStat::AbsoluteShield),
                "rel": e.stat(leekwars_engine::stat::FightStat::RelativeShield),
            })
        })
        .collect();
    json!(entities)
}

struct Study {
    all: bool,
    fight_id: u64,
    boss: String,
    lines: Vec<Value>,
    pending: Option<(usize, Value, i32)>,
}

impl Observer for Study {
    fn restart(&mut self) {
        self.lines.clear();
        self.pending = None;
    }

    fn before_turn(&mut self, fight: &Fight<'_>, entity: EntityId) {
        if !self.all && fight.entity(entity).kind != EntityType::Mob {
            return;
        }
        self.pending = Some((fight.log.len(), board(fight), fight.order.turn()));
    }

    fn after_turn(&mut self, fight: &Fight<'_>, entity: EntityId) {
        let Some((start, before, turn)) = self.pending.take() else {
            return;
        };
        let actions: Vec<Value> = fight.log[start..]
            .iter()
            .map(|a| Value::Array(a.encode()))
            .collect();
        let e = fight.entity(entity);
        self.lines.push(json!({
            "fight": self.fight_id,
            "boss": self.boss,
            "turn": turn,
            "fid": entity.0,
            "name": e.name,
            "board": before,
            "actions": actions,
            "end": fight.log.len(),
        }));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: boss-study <snapshot dir> <records.jsonl> [--all-turns]");
        std::process::exit(2);
    }
    let all = args.iter().any(|a| a == "--all-turns");
    let snapshot = leekwars_data::snapshot::SnapshotDir::open(PathBuf::from(&args[1]))
        .or_else(|_| {
            leekwars_data::snapshot::SnapshotDir::latest(&PathBuf::from(&args[1]))
                .map(|s| s.expect("no snapshot"))
        })
        .expect("snapshot");
    let catalog = Catalog::new(&snapshot.game_data().expect("game data"));
    let input = std::io::BufReader::new(std::fs::File::open(&args[2]).expect("records"));
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let (mut ok, mut bad) = (0, 0);
    for line in input.lines() {
        let line = line.expect("line");
        if line.trim().is_empty() {
            continue;
        }
        let record = match FightRecord::from_json(line.as_bytes()) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("parse error: {e}");
                bad += 1;
                continue;
            }
        };
        let boss = record
            .boss_name
            .as_ref()
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let mut study = Study {
            all,
            fight_id: record.id,
            boss,
            lines: Vec::new(),
            pending: None,
        };
        match replay_observed(&record, &catalog, &mut study) {
            Ok(_) => {
                ok += 1;
                for l in &study.lines {
                    writeln!(out, "{l}").expect("write");
                }
            }
            Err(e) => {
                bad += 1;
                eprintln!("fight {}: {e}", record.id);
                // Turns that ended before the first difference saw an exact board.
                if let leekwars_replay::Divergence::Action(m) = &e {
                    for l in &study.lines {
                        if l["end"].as_u64().is_some_and(|end| end as usize <= m.index) {
                            let mut l = l.clone();
                            l["partial"] = json!(true);
                            writeln!(out, "{l}").expect("write");
                        }
                    }
                }
            }
        }
    }
    eprintln!("replayed exactly: {ok}, skipped: {bad}");
}
