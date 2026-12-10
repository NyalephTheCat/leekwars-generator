//! Turn-by-turn agreement of the mob AIs with real mobs.
//!
//! ```text
//! boss-check <game data snapshot dir> <records.jsonl> [--min-id N] [--jsonl out.jsonl]
//! ```
//!
//! Every boss record is replayed; before each mob turn the board is copied, our mob AI plays
//! the turn on the copy, and what it did is compared with what the real mob did (the replay
//! then continues with the real decisions). Only turns that ended before a replay's first
//! divergence are counted.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};
use std::path::PathBuf;

use leekwars_boss::{Boss, MobAis};
use leekwars_data::EntityType;
use leekwars_engine::catalog::Catalog;
use leekwars_engine::fight::Fight;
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
    lines: Vec<(usize, String, Turn, Turn, i32)>,
    pending: Option<(usize, Turn, i32)>,
    _catalog: &'a Catalog,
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
            if let Some(spec) = arena.mobs.iter().find(|m| m.name == e.name) {
                e.chips = spec.chips.clone();
            }
        }
        let copy_start = copy.log.len();
        let mut mobs = MobAis::new(self.boss, &[], 0);
        mobs.sync_from_log(fight);
        mobs.play(&mut copy, entity);
        let ours = summarise(&copy.log[copy_start..], i32::from(entity.0), &copy);
        self.pending = Some((start, ours, fight.order.turn()));
    }

    fn after_turn(&mut self, fight: &Fight<'_>, entity: EntityId) {
        let Some((start, ours, turn)) = self.pending.take() else {
            return;
        };
        let real = summarise(&fight.log[start..], i32::from(entity.0), fight);
        self.lines.push((
            fight.log.len(),
            fight.entity(entity).name.clone(),
            real,
            ours,
            turn,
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
        let mut check = Check {
            boss,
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
        for (end, name, real, ours, turn) in &check.lines {
            if *end > limit {
                continue;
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
