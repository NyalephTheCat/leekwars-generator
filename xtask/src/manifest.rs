//! `cargo xtask manifest`: exports the fight functions and constants as a `leekscript-host`
//! manifest (JSON), for the LeekScript language server and CLI.
//!
//! Parameter names: the catalogue has none (`arg0`, `arg1`…); when a game-data snapshot is
//! found, the names the site gives (`data/get-all` → `functions[].arguments_names`) replace
//! them for the overload with the same number of parameters.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::Args;
use leekwars_data::snapshot::SnapshotDir;
use serde_json::Value;

/// Options of `cargo xtask manifest`.
#[derive(Args)]
pub struct ManifestArgs {
    /// Output file (stdout when absent).
    #[arg(long, short)]
    output: Option<PathBuf>,
    /// Game-data snapshot (a snapshot, or a directory of snapshots) to read parameter names
    /// from; default: the latest under `$LEEKWARS_PRIVATE/data/game`, else
    /// `../leekwars-private/data/game`.
    #[arg(long)]
    snapshot: Option<PathBuf>,
    /// Keep the catalogue's `argN` parameter names.
    #[arg(long)]
    no_param_names: bool,
}

/// Runs `cargo xtask manifest`.
pub fn main(args: ManifestArgs) -> Result<()> {
    let mut manifest = leekwars_controller::manifest::manifest();
    if !args.no_param_names {
        match site_functions(args.snapshot.as_deref())? {
            Some(functions) => {
                let mut renamed = 0;
                for f in &mut manifest.functions {
                    if let Some(names) = site_param_names(&functions, &f.name, f.params.len()) {
                        for (p, n) in f.params.iter_mut().zip(names) {
                            p.name = n;
                        }
                        renamed += 1;
                    }
                }
                eprintln!("parameter names from the snapshot: {renamed} functions");
            }
            None => eprintln!("no game-data snapshot found: parameters keep their argN names"),
        }
    }
    manifest
        .validate()
        .map_err(|e| anyhow::anyhow!("invalid manifest: {e}"))?;
    let json = serde_json::to_string_pretty(&manifest)? + "\n";
    match &args.output {
        Some(path) => {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
            }
            fs::write(path, json).with_context(|| format!("writing {}", path.display()))?;
            eprintln!(
                "{} functions, {} constants -> {}",
                manifest.functions.len(),
                manifest.constants.len(),
                path.display()
            );
        }
        None => print!("{json}"),
    }
    Ok(())
}

/// The site's `functions` table of the snapshot, if one is found.
fn site_functions(given: Option<&Path>) -> Result<Option<Vec<Value>>> {
    let root = match given {
        Some(dir) => dir.to_path_buf(),
        None => match std::env::var_os("LEEKWARS_PRIVATE") {
            Some(private) => PathBuf::from(private).join("data/game"),
            None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../leekwars-private/data/game"),
        },
    };
    let snapshot = if root.join("snapshot.toml").is_file() {
        SnapshotDir::open(&root)?
    } else if root.is_dir() {
        match SnapshotDir::latest(&root)? {
            Some(s) => s,
            None => return Ok(None),
        }
    } else if given.is_some() {
        anyhow::bail!("no snapshot at {}", root.display());
    } else {
        return Ok(None);
    };
    let raw: Value = serde_json::from_slice(&snapshot.read("data-get-all.json.zst")?)?;
    Ok(raw["data"]["functions"].as_array().cloned())
}

/// The site's parameter names of the overload of `name` with `count` parameters.
fn site_param_names(site: &[Value], name: &str, count: usize) -> Option<Vec<String>> {
    let names = site
        .iter()
        .filter(|s| s["name"].as_str() == Some(name))
        .filter_map(|s| s["arguments_names"].as_array())
        .find(|a| a.len() == count)?;
    let names: Vec<String> = names
        .iter()
        .filter_map(Value::as_str)
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .collect();
    (names.len() == count).then_some(names)
}
