//! Python bindings of the Leek Wars fight generator (unofficial), module `leekwars`.
//!
//! A thin layer over [`leekwars_scenario`]: scenarios (dicts or JSON text) are handed to it as
//! JSON and its JSON output is parsed back with Python's `json` module, so results are exactly
//! the Rust API's. Fights run with the GIL released; `run_fights` spreads a batch over
//! threads.
//!
//! ```python
//! import leekwars
//! data = leekwars.GameData.from_snapshot("data/game")       # or GameData.from_json(text)
//! result = leekwars.run_fight(data, {"type": "solo", "teams": [...]})
//! results = leekwars.run_fights(data, scenarios, threads=8)
//! leekwars.replay_check(data, result["record"])            # {"ok": True, ...}
//! ```

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use leekwars_engine::catalog::Catalog;
use leekwars_scenario::{Error, RunOptions, to_json};
use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyString};

create_exception!(
    leekwars,
    LeekWarsError,
    PyException,
    "Game data could not be loaded."
);

fn py_err(e: Error) -> PyErr {
    match e {
        Error::BadRequest(m) => PyValueError::new_err(m),
        other => LeekWarsError::new_err(other.to_string()),
    }
}

/// JSON text of a Python value: a `str` is taken as JSON text, anything else goes through
/// `json.dumps`.
fn json_text(value: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(s) = value.cast::<PyString>() {
        return s.extract();
    }
    let json = value.py().import("json")?;
    json.call_method1("dumps", (value,))?.extract()
}

fn from_json(py: Python<'_>, text: &str) -> PyResult<Py<PyAny>> {
    Ok(py.import("json")?.call_method1("loads", (text,))?.unbind())
}

/// Game data: the engine's catalog of weapons, chips and summons. Immutable; share one
/// between fights and threads.
#[pyclass(frozen, module = "leekwars")]
struct GameData {
    catalog: Arc<Catalog>,
}

#[pymethods]
impl GameData {
    /// Game data in the site's `data/get-all` format (`str`, `bytes` or a dict).
    #[staticmethod]
    fn from_json(py: Python<'_>, data: &Bound<'_, PyAny>) -> PyResult<GameData> {
        let bytes: Vec<u8> = match data.cast::<PyBytes>() {
            Ok(b) => b.as_bytes().to_vec(),
            Err(_) => json_text(data)?.into_bytes(),
        };
        let catalog = py
            .detach(|| leekwars_scenario::catalog_from_json(&bytes))
            .map_err(py_err)?;
        Ok(GameData {
            catalog: Arc::new(catalog),
        })
    }

    /// Game data of a snapshot directory (holding `snapshot.toml`), or of the latest snapshot
    /// of a directory of snapshots.
    #[staticmethod]
    fn from_snapshot(py: Python<'_>, path: PathBuf) -> PyResult<GameData> {
        let catalog = py
            .detach(|| leekwars_scenario::catalog_from_snapshot(&path))
            .map_err(py_err)?;
        Ok(GameData {
            catalog: Arc::new(catalog),
        })
    }
}

fn run_one(catalog: &Catalog, scenario: &str, jit: bool) -> Result<String, Error> {
    leekwars_scenario::run_json(scenario, catalog, &RunOptions { jit }).map(|r| to_json(&r))
}

/// Plays a scenario (a dict or JSON text) and returns the result as JSON text.
#[pyfunction]
#[pyo3(signature = (data, scenario, *, jit = false))]
fn run_fight_json(
    py: Python<'_>,
    data: &GameData,
    scenario: &Bound<'_, PyAny>,
    jit: bool,
) -> PyResult<String> {
    let text = json_text(scenario)?;
    let catalog = &*data.catalog;
    py.detach(|| run_one(catalog, &text, jit)).map_err(py_err)
}

/// Plays a scenario (a dict or JSON text): `record` (`fight/get` format), `winner`,
/// `duration`, `fight_ids`, `ai_logs`, `turn_ops`, `registers`.
#[pyfunction]
#[pyo3(signature = (data, scenario, *, jit = false))]
fn run_fight(
    py: Python<'_>,
    data: &GameData,
    scenario: &Bound<'_, PyAny>,
    jit: bool,
) -> PyResult<Py<PyAny>> {
    let text = run_fight_json(py, data, scenario, jit)?;
    from_json(py, &text)
}

/// Plays scenarios on `threads` threads (default: the available parallelism), the GIL
/// released; results as JSON text, in order. The first failing scenario raises.
#[pyfunction]
#[pyo3(signature = (data, scenarios, *, threads = None, jit = false))]
fn run_fights_json(
    py: Python<'_>,
    data: &GameData,
    scenarios: Vec<Bound<'_, PyAny>>,
    threads: Option<usize>,
    jit: bool,
) -> PyResult<Vec<String>> {
    let texts = scenarios
        .iter()
        .map(json_text)
        .collect::<PyResult<Vec<_>>>()?;
    let catalog = &*data.catalog;
    let threads = threads
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .clamp(1, texts.len().max(1));
    let results = py.detach(|| {
        let next = AtomicUsize::new(0);
        let mut done: Vec<(usize, Result<String, Error>)> = std::thread::scope(|s| {
            let workers: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(text) = texts.get(i) else { break };
                            mine.push((i, run_one(catalog, text, jit)));
                        }
                        mine
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap_or_default())
                .collect()
        });
        done.sort_by_key(|(i, _)| *i);
        done
    });
    if results.len() != texts.len() {
        return Err(LeekWarsError::new_err("a fight thread panicked"));
    }
    results
        .into_iter()
        .map(|(i, r)| {
            r.map_err(|e| match e {
                Error::BadRequest(m) => PyValueError::new_err(format!("scenario {i}: {m}")),
                other => py_err(other),
            })
        })
        .collect()
}

/// `run_fights_json` returning dicts.
#[pyfunction]
#[pyo3(signature = (data, scenarios, *, threads = None, jit = false))]
fn run_fights(
    py: Python<'_>,
    data: &GameData,
    scenarios: Vec<Bound<'_, PyAny>>,
    threads: Option<usize>,
    jit: bool,
) -> PyResult<Vec<Py<PyAny>>> {
    run_fights_json(py, data, scenarios, threads, jit)?
        .iter()
        .map(|t| from_json(py, t))
        .collect()
}

/// Replays a fight record (a dict or JSON text, `fight/get` format) through the engine:
/// `{"ok": bool, "actions": int, "divergence": str | None}`.
#[pyfunction]
fn replay_check(py: Python<'_>, data: &GameData, record: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let text = json_text(record)?;
    let catalog = &*data.catalog;
    let result = py
        .detach(|| leekwars_scenario::replay_check_json(&text, catalog))
        .map_err(py_err)?;
    from_json(py, &to_json(&result))
}

/// The generator's version.
#[pyfunction]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The Leek Wars fight generator (unofficial).
#[pymodule]
fn leekwars(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<GameData>()?;
    m.add("LeekWarsError", m.py().get_type::<LeekWarsError>())?;
    m.add_function(wrap_pyfunction!(run_fight, m)?)?;
    m.add_function(wrap_pyfunction!(run_fight_json, m)?)?;
    m.add_function(wrap_pyfunction!(run_fights, m)?)?;
    m.add_function(wrap_pyfunction!(run_fights_json, m)?)?;
    m.add_function(wrap_pyfunction!(replay_check, m)?)?;
    m.add_function(wrap_pyfunction!(version, m)?)?;
    Ok(())
}
