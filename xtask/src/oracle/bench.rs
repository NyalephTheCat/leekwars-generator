//! `oracle bench`: our side's speed on a scenario set, single-threaded, with the AIs run by
//! the interpreter, the JIT and compiled plugins — AI load times and fights per second.

use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use leekwars_engine::catalog::Catalog;
use leekwars_ls::AiPlugins;
use serde_json::Value;

use super::{ours, parse_lines};

/// The median of `n` timings of `f`.
fn median(n: usize, mut f: impl FnMut() -> Result<()>) -> Result<Duration> {
    let mut times = Vec::with_capacity(n);
    for _ in 0..n {
        let t = Instant::now();
        f()?;
        times.push(t.elapsed());
    }
    times.sort();
    Ok(times[times.len() / 2])
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// Plays every scenario once in a mode; returns the elapsed time.
fn play_all(
    values: &[Value],
    catalog: &Catalog,
    jit: bool,
    plugins: Option<&AiPlugins>,
) -> Result<Duration> {
    let t = Instant::now();
    for v in values {
        ours::play(v, catalog, jit, plugins)?;
    }
    Ok(t.elapsed())
}

/// Runs the benchmark.
pub fn bench(
    scenarios: &Path,
    catalog: &Catalog,
    plugin_dir: &Path,
    rounds: usize,
    modes: &[String],
    load_times: bool,
) -> Result<()> {
    let text = std::fs::read_to_string(scenarios)
        .with_context(|| format!("reading {}", scenarios.display()))?;
    let values = parse_lines(&text)?;
    if values.is_empty() {
        bail!("no scenarios");
    }
    let plugins = ours::compile_plugins(&values, plugin_dir)?;
    let sources = ours::ai_sources(&values);

    for mode in modes {
        if !["interpreter", "jit", "plugin"].contains(&mode.as_str()) {
            bail!("unknown mode `{mode}` (interpreter, jit, plugin)");
        }
    }
    if load_times {
        load_table(&sources, &plugins, plugin_dir)?;
    }

    println!(
        "\n{} fights, single thread, best of {rounds} round(s):",
        values.len()
    );
    println!("{:<14} {:>10} {:>10}", "mode", "seconds", "fights/s");
    for (name, jit, plugins) in [
        ("interpreter", false, None),
        ("jit", true, None),
        ("plugin", false, Some(&plugins)),
    ] {
        if !modes.iter().any(|m| m == name) {
            continue;
        }
        let mut best = Duration::MAX;
        for _ in 0..rounds {
            best = best.min(play_all(&values, catalog, jit, plugins)?);
        }
        println!(
            "{name:<14} {:>10.2} {:>10.1}",
            best.as_secs_f64(),
            values.len() as f64 / best.as_secs_f64()
        );
    }
    Ok(())
}

/// Prints the AI load times: compilation, native code, plugin build and plugin load.
fn load_table(
    sources: &[leekwars_ls::AiSource],
    plugins: &AiPlugins,
    plugin_dir: &Path,
) -> Result<()> {
    let manifest_hash = leekwars_ls::manifest().hash();
    println!("AI load time (median of 20, per distinct AI):");
    println!(
        "{:<24} {:>12} {:>14} {:>14} {:>14}",
        "AI", "compile ms", "+ JIT ms", "plugin build", "plugin load"
    );
    for source in sources {
        let compile = median(20, || {
            leekwars_ls::compile(source);
            Ok(())
        })?;
        let compiled = leekwars_ls::compile(source);
        let jit = median(20, || {
            leekscript_jit::backend(&compiled.compiled);
            Ok(())
        })?;
        let Some(path) = plugins.get(source) else {
            continue;
        };
        let out = plugin_dir.join("bench-build.tmp.so");
        let build = median(5, || {
            leekwars_ls::compile_plugin(source, &out).map_err(anyhow::Error::msg)
        })?;
        let _ = std::fs::remove_file(&out);
        let load = median(20, || {
            leekscript_aot::Plugin::open(path, Some(manifest_hash))?;
            Ok(())
        })?;
        println!(
            "{:<24} {:>12.2} {:>14.2} {:>14.2} {:>14.2}",
            source.entry,
            ms(compile),
            ms(compile + jit),
            ms(build),
            ms(load)
        );
    }

    Ok(())
}
