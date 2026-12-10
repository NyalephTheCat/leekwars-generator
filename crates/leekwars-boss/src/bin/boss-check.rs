//! Turn-by-turn agreement of the mob AIs with real mobs.
//!
//! ```text
//! boss-check <game data snapshot dir> <records.jsonl> [--min-id N] [--jsonl out.jsonl]
//!            [--features out.jsonl] [--kits observed]
//! ```
//!
//! `--features` writes, for every mob turn counted, the board as the mob saw it (its life, TP,
//! MP, effects, cooldowns; every other entity's distance by Manhattan and by walk, life,
//! effects) and what the real mob did, action by action, for fitting the mob models.
//! `--kits observed` gives every mob the chips its record shows it using (the server draws
//! each mob's chips per fight), to measure the behaviour apart from the kit.
//!
//! Every boss record is replayed; before each mob turn the board is copied, our mob AI plays
//! the turn on the copy, and what it did is compared with what the real mob did (the replay
//! then continues with the real decisions). Only turns that ended before a replay's first
//! divergence are counted.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};
use std::path::PathBuf;

use leekwars_boss::{Boss, MobAis};
use leekwars_data::{EntityState, EntityType};
use leekwars_engine::catalog::Catalog;
use leekwars_engine::fight::Fight;
use leekwars_engine::grid::CellId;
use leekwars_engine::map::EntityId;
use leekwars_fightlog::{Action, FightRecord};
use leekwars_replay::{Observer, replay_observed};
use serde_json::{Value, json};

/// What a turn did, for comparison.
#[derive(Clone, Debug, Default, PartialEq)]
struct Turn {
    /// Items used, in order (chip templates, weapons as 10 000 + template).
    items: Vec<i32>,
    /// Entities that lost life or got an effect (not the mob itself).
    targets: BTreeSet<i32>,
    /// Cell at the end.
    end: Option<u32>,
    /// Boss decisions: special chips, awakenings, checks.
    special: Vec<String>,
    /// Spoke a cipher number.
    number: bool,
}

const SPECIAL: [i32; 6] = [109, 111, 112, 113, 114, 122];

fn summarise(actions: &[Action], me: i32, fight: &Fight<'_>) -> Turn {
    let mut t = Turn::default();
    let mut weapon = fight.entity(EntityId(me as u16)).weapon;
    for a in actions {
        match a {
            Action::UseChip { chip, .. } => {
                t.items.push(*chip);
                if SPECIAL.contains(chip) {
                    t.special.push(format!("chip{chip}"));
                }
            }
            Action::SetWeapon { weapon: w } => weapon = fight.catalog.weapon_by_template(*w),
            Action::UseWeapon { .. } => {
                let tpl = weapon
                    .and_then(|w| fight.catalog.weapon(w))
                    .map_or(0, |w| w.template);
                t.items.push(10_000 + tpl);
            }
            Action::Damage { entity, .. } if *entity != me => {
                t.targets.insert(*entity);
            }
            Action::AddEffect { target, .. } if *target != me => {
                t.targets.insert(*target);
            }
            Action::Resurrection { .. } => t.special.push("awaken".into()),
            Action::Say { message } => {
                if leekwars_boss::cipher::decode(message).is_some() {
                    t.number = true;
                } else if message == leekwars_boss::cipher::PRIVET {
                    t.special.push("privet".into());
                } else if message == leekwars_boss::cipher::KOPILE {
                    t.special.push("kopile".into());
                }
            }
            Action::Move { entity, to, .. } if *entity == me => t.end = Some(*to as u32),
            _ => {}
        }
    }
    if t.end.is_none() {
        t.end = fight
            .entity(EntityId(me as u16))
            .cell
            .map(|c| u32::from(c.0));
    }
    t
}

#[derive(Default)]
struct Stats {
    turns: u32,
    items_equal: u32,
    set_equal: u32,
    jaccard: f64,
    first_equal: u32,
    targets_equal: u32,
    end_equal: u32,
    idle_equal: u32,
    special_turns: u32,
    special_equal: u32,
    number_equal: u32,
}

struct Check<'a> {
    boss: Boss,
    /// Each mob's chips as the record shows them used (`--kits observed`), by fight id.
    observed: Option<BTreeMap<i32, Vec<i32>>>,
    lines: Vec<(usize, String, Turn, Turn, i32, Value)>,
    pending: Option<(usize, Turn, i32, Value)>,
    _catalog: &'a Catalog,
}

/// Walking distance (free cells, the goal may be taken) from `from` to `to`, up to 60.
fn walk(fight: &Fight<'_>, from: CellId, to: CellId) -> Option<u32> {
    let grid = fight.map.grid();
    let mut dist = vec![u32::MAX; grid.len()];
    let mut queue = std::collections::VecDeque::new();
    dist[usize::from(from.0)] = 0;
    queue.push_back(from);
    while let Some(c) = queue.pop_front() {
        let d = dist[usize::from(c.0)];
        if c == to {
            return Some(d);
        }
        if d >= 60 {
            continue;
        }
        for n in grid.search_neighbours(c).iter().flatten() {
            let i = usize::from(n.0);
            if dist[i] != u32::MAX || (*n != to && !fight.map.is_available(*n)) {
                continue;
            }
            dist[i] = d + 1;
            queue.push_back(*n);
        }
    }
    None
}

fn effects_of(fight: &Fight<'_>, who: EntityId) -> Vec<Value> {
    fight
        .entity(who)
        .effects
        .iter()
        .map(|&k| {
            let x = fight.effect(k);
            json!({
                "kind": format!("{:?}", x.kind), "turns": x.turns, "v": x.v1,
                "item": x.item.map(|i| i.id), "weapon": x.item.is_some_and(|i| i.weapon),
                "by": i32::from(x.caster.0),
            })
        })
        .collect()
}

/// The board as `me` sees it at the start of its turn.
fn features(fight: &Fight<'_>, me: EntityId, chips: &[i32]) -> Value {
    let e = fight.entity(me);
    let here = e.cell;
    let grid = fight.map.grid();
    let others: Vec<Value> = fight
        .entities
        .iter()
        .filter(|x| x.id != me && x.is_alive())
        .filter_map(|x| {
            let c = x.cell?;
            Some(json!({
                "id": i32::from(x.id.0), "name": x.name, "ally": x.team == e.team,
                "summon": x.summon, "kind": format!("{:?}", x.kind), "cell": c.0,
                "dist": here.map(|h| grid.distance(h, c)),
                "walk": here.and_then(|h| walk(fight, h, c)),
                "life": x.life, "max_life": x.max_life,
                "invincible": x.has_state(EntityState::Invincible),
                "effects": effects_of(fight, x.id),
            }))
        })
        .collect();
    let cooldowns: Vec<Value> = chips
        .iter()
        .map(|&c| {
            let tpl = fight.catalog.chip(c).map_or(0, |a| a.template);
            json!({"chip": c, "template": tpl, "cooldown": e.cooldown(c)})
        })
        .collect();
    json!({
        "cell": here.map(|c| c.0), "life": e.life, "max_life": e.max_life,
        "tp": e.tp(), "mp": e.mp(), "weapon": e.weapon,
        "invincible": e.has_state(EntityState::Invincible),
        "effects": effects_of(fight, me), "chips": cooldowns, "others": others,
    })
}

/// The real turn's actions, with what stood on each target cell when the turn began.
fn real_actions(actions: &[Action], me: i32, start: &Value) -> Vec<Value> {
    let at = |cell: i32| -> Value {
        start["others"]
            .as_array()
            .and_then(|o| {
                o.iter()
                    .find(|x| x["cell"].as_i64() == Some(i64::from(cell)))
            })
            .map_or(
                Value::Null,
                |x| json!({"id": x["id"], "ally": x["ally"], "name": x["name"]}),
            )
    };
    let mut out = Vec::new();
    for a in actions {
        match a {
            Action::UseChip { chip, cell, .. } => {
                out.push(json!({"use": "chip", "template": chip, "cell": cell, "on": at(*cell)}));
            }
            Action::UseWeapon { cell, .. } => {
                out.push(json!({"use": "weapon", "cell": cell, "on": at(*cell)}));
            }
            Action::SetWeapon { weapon } => {
                out.push(json!({"use": "set_weapon", "template": weapon}))
            }
            Action::Move { entity, to, path } if *entity == me => {
                out.push(json!({"use": "move", "to": to, "len": path.len()}));
            }
            Action::Say { message } => out.push(json!({"use": "say", "text": message})),
            _ => {}
        }
    }
    out
}

impl Observer for Check<'_> {
    fn restart(&mut self) {
        self.lines.clear();
        self.pending = None;
    }

    fn before_turn(&mut self, fight: &Fight<'_>, entity: EntityId) {
        if fight.entity(entity).kind != EntityType::Mob {
            return;
        }
        let mut copy = fight.snapshot();
        let start = fight.log.len();
        copy.log_enabled = true;
        // Records list no mob chips: give every mob its arena's.
        let arena = self.boss.arena();
        for e in copy
            .entities
            .iter_mut()
            .filter(|e| e.kind == EntityType::Mob)
        {
            if let Some(kit) = self
                .observed
                .as_ref()
                .and_then(|o| o.get(&i32::from(e.id.0)))
            {
                e.chips = kit.clone();
            } else if let Some(spec) = arena.mobs.iter().find(|m| m.name == e.name) {
                e.chips = spec.chips.clone();
            }
        }
        let copy_start = copy.log.len();
        let chips = copy.entity(entity).chips.clone();
        let seen = features(&copy, entity, &chips);
        let mut mobs = MobAis::new(self.boss, &[], 0);
        mobs.sync_from_log(fight);
        mobs.play(&mut copy, entity);
        let ours = summarise(&copy.log[copy_start..], i32::from(entity.0), &copy);
        self.pending = Some((start, ours, fight.order.turn(), seen));
    }

    fn after_turn(&mut self, fight: &Fight<'_>, entity: EntityId) {
        let Some((start, ours, turn, mut seen)) = self.pending.take() else {
            return;
        };
        let real = summarise(&fight.log[start..], i32::from(entity.0), fight);
        seen["actions"] = json!(real_actions(
            &fight.log[start..],
            i32::from(entity.0),
            &seen
        ));
        seen["id"] = json!(entity.0);
        self.lines.push((
            fight.log.len(),
            fight.entity(entity).name.clone(),
            real,
            ours,
            turn,
            seen,
        ));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: boss-check <snapshot dir> <records.jsonl> [--min-id N] [--jsonl out]");
        std::process::exit(2);
    }
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let min_id: u64 = opt("--min-id").and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut jsonl = opt("--jsonl").map(|p| std::fs::File::create(p).expect("jsonl"));
    let mut feats = opt("--features").map(|p| std::fs::File::create(p).expect("features"));
    let snapshot = leekwars_data::snapshot::SnapshotDir::open(PathBuf::from(&args[1]))
        .or_else(|_| {
            leekwars_data::snapshot::SnapshotDir::latest(&PathBuf::from(&args[1]))
                .map(|s| s.expect("no snapshot"))
        })
        .expect("snapshot");
    let catalog = Catalog::new(&snapshot.game_data().expect("game data"));
    let input = std::io::BufReader::new(std::fs::File::open(&args[2]).expect("records"));
    let mut stats: BTreeMap<(String, String), Stats> = BTreeMap::new();
    let (mut fights, mut exact) = (0, 0);
    for line in input.lines() {
        let line = line.expect("line");
        let Ok(record) = FightRecord::from_json(line.as_bytes()) else {
            continue;
        };
        if record.id < min_id {
            continue;
        }
        let Some(boss) = record
            .boss_name
            .as_ref()
            .and_then(Value::as_str)
            .and_then(Boss::parse)
        else {
            continue;
        };
        fights += 1;
        let observed = (opt("--kits").as_deref() == Some("observed")).then(|| {
            let mut kits: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
            let mut current = -1;
            for a in &record.data.actions {
                match a {
                    Action::EntityTurn { entity } => current = *entity,
                    Action::UseChip { chip, .. } => {
                        if let Some(id) = catalog.chip_by_template(*chip) {
                            let kit = kits.entry(current).or_default();
                            if !kit.contains(&id) {
                                kit.push(id);
                            }
                        }
                    }
                    _ => {}
                }
            }
            kits
        });
        let mut check = Check {
            boss,
            observed,
            lines: Vec::new(),
            pending: None,
            _catalog: &catalog,
        };
        let limit = match replay_observed(&record, &catalog, &mut check) {
            Ok(_) => {
                exact += 1;
                usize::MAX
            }
            Err(leekwars_replay::Divergence::Action(m)) => m.index,
            Err(_) => 0,
        };
        for (end, name, real, ours, turn, seen) in &check.lines {
            if *end > limit {
                continue;
            }
            if let Some(f) = feats.as_mut() {
                let row = json!({
                    "fight": record.id, "boss": boss.name(), "turn": turn, "mob": name,
                    "seen": seen, "real": real.items, "ours": ours.items,
                });
                writeln!(f, "{row}").expect("write");
            }
            let s = stats
                .entry((boss.name().to_owned(), name.clone()))
                .or_default();
            s.turns += 1;
            let mut a = real.items.clone();
            let mut b = ours.items.clone();
            a.sort_unstable();
            b.sort_unstable();
            s.items_equal += u32::from(a == b);
            let sa: BTreeSet<_> = a.iter().collect();
            let sb: BTreeSet<_> = b.iter().collect();
            s.set_equal += u32::from(sa == sb);
            let union = sa.union(&sb).count();
            s.jaccard += if union == 0 {
                1.0
            } else {
                sa.intersection(&sb).count() as f64 / union as f64
            };
            s.first_equal += u32::from(real.items.first() == ours.items.first());
            s.targets_equal += u32::from(real.targets == ours.targets);
            s.end_equal += u32::from(real.end == ours.end);
            s.idle_equal += u32::from(real.items.is_empty() == ours.items.is_empty());
            if !real.special.is_empty() || !ours.special.is_empty() {
                s.special_turns += 1;
                s.special_equal += u32::from(real.special == ours.special);
            }
            s.number_equal += u32::from(real.number == ours.number);
            if let Some(f) = jsonl.as_mut() {
                let row = json!({
                    "fight": record.id, "boss": boss.name(), "turn": turn, "mob": name,
                    "real": {"items": real.items, "targets": real.targets, "end": real.end, "special": real.special},
                    "ours": {"items": ours.items, "targets": ours.targets, "end": ours.end, "special": ours.special},
                });
                writeln!(f, "{row}").expect("write");
            }
        }
    }
    println!(
        "{fights} boss records, {exact} replayed exactly (turns up to the first divergence of the others are counted)\n"
    );
    println!(
        "| boss | mob | turns | items = | item set | Jaccard | 1st item | targets | end cell | acts/idle | special | number |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    let pct = |a: u32, n: u32| {
        if n == 0 {
            "–".to_owned()
        } else {
            format!("{:.1} %", 100.0 * f64::from(a) / f64::from(n))
        }
    };
    let mut total = Stats::default();
    for ((boss, mob), s) in &stats {
        println!(
            "| {boss} | {mob} | {} | {} | {} | {:.2} | {} | {} | {} | {} | {}/{} | {} |",
            s.turns,
            pct(s.items_equal, s.turns),
            pct(s.set_equal, s.turns),
            s.jaccard / f64::from(s.turns.max(1)),
            pct(s.first_equal, s.turns),
            pct(s.targets_equal, s.turns),
            pct(s.end_equal, s.turns),
            pct(s.idle_equal, s.turns),
            s.special_equal,
            s.special_turns,
            pct(s.number_equal, s.turns),
        );
        total.turns += s.turns;
        total.items_equal += s.items_equal;
        total.set_equal += s.set_equal;
        total.jaccard += s.jaccard;
        total.first_equal += s.first_equal;
        total.targets_equal += s.targets_equal;
        total.end_equal += s.end_equal;
        total.idle_equal += s.idle_equal;
        total.special_turns += s.special_turns;
        total.special_equal += s.special_equal;
        total.number_equal += s.number_equal;
    }
    let s = &total;
    println!(
        "| **all** | | {} | {} | {} | {:.2} | {} | {} | {} | {} | {}/{} | {} |",
        s.turns,
        pct(s.items_equal, s.turns),
        pct(s.set_equal, s.turns),
        s.jaccard / f64::from(s.turns.max(1)),
        pct(s.first_equal, s.turns),
        pct(s.targets_equal, s.turns),
        pct(s.end_equal, s.turns),
        pct(s.idle_equal, s.turns),
        s.special_equal,
        s.special_turns,
        pct(s.number_equal, s.turns),
    );
}
