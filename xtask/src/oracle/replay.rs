//! Grading our engine against the oracle: every oracle fight record is replayed through
//! `leekwars_replay::replay` (the engine plays the fight, the log provides the AI decisions).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use leekwars_engine::catalog::Catalog;
use leekwars_fightlog::FightRecord;
use leekwars_replay::Divergence;
use serde_json::{Value, json};

/// Outcome of the replay of one oracle response.
pub struct Graded {
    /// Fight type name (or `?` when there is no record).
    pub fight_type: String,
    /// `None`: replayed exactly; otherwise the divergence category.
    pub category: Option<String>,
    /// Full description of the divergence.
    pub detail: Option<String>,
}

/// First word of an action as the record encodes it: `[10,0,…]` → `10`.
fn action_code(action: Option<&str>) -> String {
    action
        .and_then(|s| s.trim_start_matches('[').split([',', ']']).next())
        .unwrap_or("end")
        .to_owned()
}

/// Groups divergences: setup (map, cells, order), refused decisions, action mismatches (by
/// action codes), record problems (log format) and unsupported features.
fn category(divergence: &Divergence) -> String {
    match divergence {
        Divergence::Unsupported(what) => format!("unsupported: {what}"),
        Divergence::InvalidRecord(what) => format!("log format: invalid record: {what}"),
        Divergence::Obstacles(_) => "setup: obstacles".to_owned(),
        Divergence::StartCell { .. } => "setup: start cell".to_owned(),
        Divergence::Theme { .. } => "setup: map theme".to_owned(),
        Divergence::StartOrder { .. } => "setup: start order".to_owned(),
        Divergence::Refused(what) => {
            let head: String = what
                .split(':')
                .next()
                .unwrap_or(what)
                .chars()
                .take(60)
                .collect();
            format!("refused: {head}")
        }
        Divergence::Action(m) => format!(
            "action: log {} vs engine {}",
            action_code(m.expected.as_deref()),
            action_code(m.actual.as_deref())
        ),
        other => format!("other: {other}"),
    }
}

const FIGHT_TYPES: [&str; 8] = [
    "solo",
    "farmer",
    "team",
    "battle_royale",
    "boss",
    "war",
    "chest_hunt",
    "colossus",
];

fn type_name(code: i64) -> String {
    usize::try_from(code)
        .ok()
        .and_then(|i| FIGHT_TYPES.get(i))
        .map_or_else(|| code.to_string(), |s| (*s).to_owned())
}

/// Replays one oracle response.
pub fn grade(response: &Value, catalog: &Catalog) -> Graded {
    let Some(record) = response.get("record").filter(|r| !r.is_null()) else {
        let exception = response
            .get("exception")
            .and_then(Value::as_str)
            .unwrap_or("no record");
        let head = exception.lines().next().unwrap_or(exception);
        return Graded {
            fight_type: "?".to_owned(),
            category: Some(format!(
                "no record: {}",
                head.chars().take(80).collect::<String>()
            )),
            detail: Some(exception.to_owned()),
        };
    };
    let fight_type = type_name(record.get("type").and_then(Value::as_i64).unwrap_or(-1));
    let parsed = serde_json::to_vec(record)
        .map_err(|e| e.to_string())
        .and_then(|bytes| FightRecord::from_json(&bytes).map_err(|e| e.to_string()));
    let record = match parsed {
        Ok(record) => record,
        Err(e) => {
            return Graded {
                fight_type,
                category: Some("log format: does not parse".to_owned()),
                detail: Some(e),
            };
        }
    };
    match leekwars_replay::replay(&record, catalog) {
        Ok(_) => Graded {
            fight_type,
            category: None,
            detail: None,
        },
        Err(e) => Graded {
            fight_type,
            category: Some(category(&e)),
            detail: Some(e.to_string()),
        },
    }
}

/// Replays every response; returns the report and the divergences (one JSON line each).
pub fn grade_all(responses: &[Value], catalog: &Catalog) -> (String, String) {
    let mut by_type: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut categories: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut mismatches = String::new();
    for response in responses {
        let graded = grade(response, catalog);
        let entry = by_type.entry(graded.fight_type.clone()).or_default();
        entry.1 += 1;
        match &graded.category {
            None => entry.0 += 1,
            Some(category) => {
                *categories
                    .entry((graded.fight_type.clone(), category.clone()))
                    .or_default() += 1;
                let line = json!({
                    "id": response.get("id"), "type": graded.fight_type,
                    "category": category, "divergence": graded.detail,
                });
                mismatches.push_str(&line.to_string());
                mismatches.push('\n');
            }
        }
    }
    let mut report = String::new();
    let _ = writeln!(
        report,
        "{:<14} {:>6} {:>6} {:>8}",
        "type", "exact", "total", "rate"
    );
    let (mut all_ok, mut all) = (0, 0);
    for (fight_type, (ok, total)) in &by_type {
        let _ = writeln!(
            report,
            "{fight_type:<14} {ok:>6} {total:>6} {:>7.1}%",
            100.0 * *ok as f64 / (*total).max(1) as f64
        );
        all_ok += ok;
        all += total;
    }
    let _ = writeln!(
        report,
        "{:<14} {all_ok:>6} {all:>6} {:>7.1}%",
        "all",
        100.0 * all_ok as f64 / all.max(1) as f64
    );
    if !categories.is_empty() {
        let _ = writeln!(report, "divergences:");
        let mut sorted: Vec<_> = categories.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for ((fight_type, category), n) in sorted {
            let _ = writeln!(report, "  {n:5}  {fight_type:<14} {category}");
        }
    }
    (report, mismatches)
}
