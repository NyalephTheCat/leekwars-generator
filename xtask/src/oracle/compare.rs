//! `oracle compare`: each scenario through the oracle (cached) and through our engine with the
//! LeekScript controller; the fight log, the operations of every AI run, the AI logs, the
//! registers and the winner must agree.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use leekwars_engine::catalog::Catalog;
use serde_json::{Value, json};

use super::{ExecArgs, Paths, build, ours, parse_lines, run};

/// Where an oracle response is cached: keyed by the scenario text and the upstream build.
fn cache_path(dir: &Path, key: &str, line: &str) -> PathBuf {
    let mut h = std::hash::DefaultHasher::new();
    key.hash(&mut h);
    line.hash(&mut h);
    dir.join(format!("{:016x}.json", h.finish()))
}

/// Oracle responses for the scenarios, from the cache or by running the missing ones.
pub fn oracle_responses(
    paths: &Paths,
    lines: &[String],
    exec: &ExecArgs,
    refresh: bool,
) -> Result<Vec<Value>> {
    let state = build::ensure_built(paths)?;
    let dir = paths.build.join("cache");
    fs::create_dir_all(&dir)?;
    let key = format!("{}-{:?}", state.key, exec.data);
    let mut out: Vec<Option<Value>> = lines
        .iter()
        .map(|l| {
            if refresh {
                return None;
            }
            fs::read_to_string(cache_path(&dir, &key, l))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
        })
        .collect();
    let missing: Vec<usize> = (0..lines.len()).filter(|&i| out[i].is_none()).collect();
    if !missing.is_empty() {
        eprintln!("oracle: running {} scenarios", missing.len());
        let requests: Vec<String> = missing.iter().map(|&i| lines[i].clone()).collect();
        let responses = run(paths, &requests, exec)?;
        for (&i, r) in missing.iter().zip(responses) {
            let value: Value = serde_json::from_str(&r).context("oracle response")?;
            // A runner that died or timed out is not an answer: run it again next time.
            let failed = value.get("fatal").is_some()
                || value.get("exception").and_then(Value::as_str) == Some("ORACLE_CRASH");
            if !failed {
                fs::write(cache_path(&dir, &key, &lines[i]), &r)?;
            }
            out[i] = Some(value);
        }
    }
    Ok(out.into_iter().map(Option::unwrap_or_default).collect())
}

/// One component's first divergence.
struct Diff {
    component: &'static str,
    category: String,
    detail: String,
}

fn show(v: Option<&Value>) -> String {
    v.map_or_else(|| "end".to_owned(), Value::to_string)
}

/// First difference of two lists, with context.
fn list_diff(component: &'static str, expected: &[Value], actual: &[Value]) -> Option<Diff> {
    let i = (0..expected.len().max(actual.len())).find(|&i| expected.get(i) != actual.get(i))?;
    let from = i.saturating_sub(3);
    let context: Vec<String> = expected[from.min(expected.len())..i.min(expected.len())]
        .iter()
        .map(Value::to_string)
        .collect();
    let head = |v: Option<&Value>| -> String {
        match v {
            Some(Value::Array(a)) => match component {
                "logs" => format!(
                    "{}:{}",
                    a.get(1).map_or_else(String::new, Value::to_string),
                    a.get(3).map_or_else(String::new, Value::to_string)
                ),
                "ops" => "ops".to_owned(),
                _ => a.first().map_or_else(String::new, Value::to_string),
            },
            Some(v) => v.to_string(),
            None => "end".to_owned(),
        }
    };
    Some(Diff {
        component,
        category: format!(
            "{component}: oracle {} vs ours {}",
            head(expected.get(i)),
            head(actual.get(i))
        ),
        detail: format!(
            "{component} #{i}: oracle {} vs ours {} (after {})",
            show(expected.get(i)),
            show(actual.get(i)),
            context.join(" ")
        ),
    })
}

fn array(v: &Value, key: &str) -> Vec<Value> {
    v.get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Compares our response with the oracle's; every component's first divergence.
fn compare(oracle: &Value, ours: &Value) -> Vec<Diff> {
    let mut diffs = Vec::new();
    let expected_actions = oracle
        .pointer("/record/data/actions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if let Some(d) = list_diff("actions", &expected_actions, &array(ours, "actions")) {
        diffs.push(d);
    }
    if let Some(d) = list_diff("ops", &array(oracle, "turn_ops"), &array(ours, "turn_ops")) {
        diffs.push(d);
    }
    let empty = serde_json::Map::new();
    let logs_o = oracle
        .get("ai_logs")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let logs_u = ours
        .get("ai_logs")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let mut keys: Vec<&String> = logs_o.keys().chain(logs_u.keys()).collect();
    keys.sort();
    keys.dedup();
    for k in keys {
        let e = logs_o
            .get(k)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let a = logs_u
            .get(k)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if let Some(mut d) = list_diff("logs", &e, &a) {
            d.detail = format!("fid {k}: {}", d.detail);
            diffs.push(d);
            break;
        }
    }
    let regs_o = oracle.get("registers").cloned().unwrap_or(json!({}));
    let regs_u = ours.get("registers").cloned().unwrap_or(json!({}));
    if regs_o != regs_u {
        diffs.push(Diff {
            component: "registers",
            category: "registers".to_owned(),
            detail: format!("oracle {regs_o} vs ours {regs_u}"),
        });
    }
    if oracle.get("winner") != ours.get("winner") {
        diffs.push(Diff {
            component: "winner",
            category: "winner".to_owned(),
            detail: format!(
                "oracle {} vs ours {}",
                show(oracle.get("winner")),
                show(ours.get("winner"))
            ),
        });
    }
    diffs
}

/// The set a scenario belongs to: its id up to the second `/` (`probe/entity/…` → `probe/entity`).
fn set_of(id: &str) -> String {
    let mut parts = id.splitn(3, '/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(a), Some(b), Some(_)) => format!("{a}/{b}"),
        (Some(a), _, _) => a.to_owned(),
        _ => "?".to_owned(),
    }
}

#[derive(Default)]
struct Tally {
    total: usize,
    exact: usize,
    actions: usize,
    ops: usize,
    logs: usize,
}

/// How our side runs the AIs.
#[derive(Clone, Copy, Debug)]
pub enum AiMode<'a> {
    /// The interpreter.
    Interpreter,
    /// The JIT (`leekscript-jit`).
    Jit,
    /// Native plugins compiled into this cache directory (`leekscript-aot`).
    Plugins(&'a Path),
}

/// Runs the comparison; returns the report and the divergences (JSON Lines).
pub fn compare_all(
    paths: &Paths,
    scenarios: &Path,
    exec: &ExecArgs,
    catalog: &Catalog,
    refresh: bool,
    only: Option<&str>,
    mode: AiMode<'_>,
) -> Result<(String, String)> {
    let dump = std::env::var_os("ORACLE_DUMP").map(PathBuf::from);
    let text = fs::read_to_string(scenarios)
        .with_context(|| format!("reading {}", scenarios.display()))?;
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect();
    if let Some(only) = only {
        lines.retain(|l| l.contains(only));
    }
    let values = parse_lines(&lines.join("\n"))?;
    let oracle = oracle_responses(paths, &lines, exec, refresh)?;
    let plugins = match mode {
        AiMode::Plugins(dir) => Some(ours::compile_plugins(&values, dir)?),
        _ => None,
    };
    let jit = matches!(mode, AiMode::Jit);
    let plugins = plugins.as_ref();
    // Our side, in parallel (each fight owns its AIs; nothing crosses threads but JSON).
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Vec<std::sync::Mutex<Option<Value>>> =
        values.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(scenario) = values.get(i) else { break };
                    let skip = oracle[i].get("record").is_none_or(Value::is_null);
                    let value = if skip {
                        Value::Null
                    } else {
                        match std::panic::catch_unwind(|| {
                            ours::play(scenario, catalog, jit, plugins)
                        }) {
                            Ok(Ok(v)) => v,
                            Ok(Err(e)) => json!({"error": e.to_string()}),
                            Err(_) => json!({"error": "panic"}),
                        }
                    };
                    if let Ok(mut slot) = results[i].lock() {
                        *slot = Some(value);
                    }
                }
            });
        }
    });
    let mut ours_all: Vec<Value> = results
        .into_iter()
        .map(|m| m.into_inner().ok().flatten().unwrap_or_default())
        .collect();
    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    let mut categories: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut mismatches = String::new();
    for (i, (scenario, expected)) in values.iter().zip(&oracle).enumerate() {
        let id = scenario.get("id").and_then(Value::as_str).unwrap_or("?");
        let set = set_of(id);
        let tally = tallies.entry(set.clone()).or_default();
        tally.total += 1;
        if expected.get("record").is_none_or(Value::is_null) {
            let e = show(expected.get("exception"));
            *categories
                .entry((set, "oracle: no record".to_owned()))
                .or_default() += 1;
            let _ = writeln!(
                mismatches,
                "{}",
                json!({"id": id, "category": "oracle: no record", "detail": e})
            );
            continue;
        }
        let ours = std::mem::take(&mut ours_all[i]);
        let diffs = compare(expected, &ours);
        if diffs.is_empty() {
            tally.exact += 1;
        }
        let failed = |c: &str| diffs.iter().any(|d| d.component == c);
        if !failed("actions") && !failed("winner") {
            tally.actions += 1;
        }
        if !failed("ops") {
            tally.ops += 1;
        }
        if !failed("logs") {
            tally.logs += 1;
        }
        if let (Some(dir), false) = (
            &dump,
            diffs.is_empty() && std::env::var_os("ORACLE_DUMP_ALL").is_none(),
        ) {
            let name = id.replace('/', "_");
            let _ = fs::create_dir_all(dir);
            let _ = fs::write(
                dir.join(format!("{name}.oracle.json")),
                expected.to_string(),
            );
            let _ = fs::write(dir.join(format!("{name}.ours.json")), ours.to_string());
        }
        if let Some(first) = diffs.first() {
            *categories
                .entry((set.clone(), first.category.clone()))
                .or_default() += 1;
            let detail: Vec<String> = diffs.iter().map(|d| d.detail.clone()).collect();
            let _ = writeln!(
                mismatches,
                "{}",
                json!({"id": id, "category": first.category, "details": detail})
            );
        }
    }
    let mut report = String::new();
    let _ = writeln!(
        report,
        "{:<28} {:>6} {:>6} {:>8} {:>8} {:>8} {:>8}",
        "set", "total", "exact", "rate", "actions", "ops", "logs"
    );
    for (set, t) in &tallies {
        let _ = writeln!(
            report,
            "{set:<28} {:>6} {:>6} {:>7.1}% {:>8} {:>8} {:>8}",
            t.total,
            t.exact,
            100.0 * t.exact as f64 / t.total.max(1) as f64,
            t.actions,
            t.ops,
            t.logs
        );
    }
    if !categories.is_empty() {
        let _ = writeln!(report, "first divergences:");
        let mut sorted: Vec<_> = categories.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for ((set, category), n) in sorted.into_iter().take(60) {
            let _ = writeln!(report, "  {n:5}  {set:<24} {category}");
        }
    }
    Ok((report, mismatches))
}
