//! WebAssembly bindings of the Leek Wars fight generator (unofficial), for browsers and
//! Node.js: scenario fights with LeekScript AIs (interpreter) answered with the fight record,
//! and replay checks of records.
//!
//! A thin layer over [`leekwars_scenario`]: inputs are JS objects (or JSON strings), turned
//! into JSON and handed to it; its JSON output is parsed back into objects, so results are
//! exactly the Rust API's. Errors are thrown as JS `Error`s.
//!
//! ```js
//! import { Generator } from "leekwars-wasm";
//! const generator = new Generator(gameDataJson);     // site's data/get-all response
//! const result = generator.runFight({ type: "solo", seed: 7, teams: [...] });
//! result.record;                                     // fight/get format
//! generator.replayCheck(result.record);              // { ok, actions, divergence }
//! ```

use js_sys::JSON;
use leekwars_engine::catalog::Catalog;
use leekwars_scenario::{RunOptions, to_json};
use wasm_bindgen::prelude::*;

/// The generator's version.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// JSON text of a JS value: a string is taken as JSON text, anything else is stringified.
fn json_text(value: &JsValue) -> Result<String, JsError> {
    if let Some(s) = value.as_string() {
        return Ok(s);
    }
    JSON::stringify(value)
        .ok()
        .and_then(|s| s.as_string())
        .ok_or_else(|| JsError::new("the value cannot be converted to JSON"))
}

fn parse(text: &str) -> Result<JsValue, JsError> {
    JSON::parse(text).map_err(|_| JsError::new("invalid JSON output"))
}

fn err(e: leekwars_scenario::Error) -> JsError {
    JsError::new(&e.to_string())
}

/// A fight generator over one set of game data.
#[wasm_bindgen]
pub struct Generator {
    catalog: Catalog,
}

#[wasm_bindgen]
impl Generator {
    /// Loads game data in the site's `data/get-all` format (an object or its JSON text).
    #[wasm_bindgen(constructor)]
    pub fn new(game_data: JsValue) -> Result<Generator, JsError> {
        let text = json_text(&game_data)?;
        let catalog = leekwars_scenario::catalog_from_json(text.as_bytes()).map_err(err)?;
        Ok(Generator { catalog })
    }

    /// Plays a scenario (an object or its JSON text, format of the generator's
    /// `oracle/README.md`) and returns the result object: `record` (`fight/get` format),
    /// `winner`, `duration`, `fight_ids`, `ai_logs`, `turn_ops`, `registers`.
    #[wasm_bindgen(js_name = runFight)]
    pub fn run_fight(&self, scenario: JsValue) -> Result<JsValue, JsError> {
        parse(&self.run_fight_json(&json_text(&scenario)?)?)
    }

    /// [`Generator::run_fight`] with JSON text in and out.
    #[wasm_bindgen(js_name = runFightJson)]
    pub fn run_fight_json(&self, scenario: &str) -> Result<String, JsError> {
        let result = leekwars_scenario::run_json(scenario, &self.catalog, &RunOptions::default())
            .map_err(err)?;
        Ok(to_json(&result))
    }

    /// Replays a record (an object or its JSON text, `fight/get` format) through the engine:
    /// `{ ok, actions, divergence }`.
    #[wasm_bindgen(js_name = replayCheck)]
    pub fn replay_check(&self, record: JsValue) -> Result<JsValue, JsError> {
        let result = leekwars_scenario::replay_check_json(&json_text(&record)?, &self.catalog)
            .map_err(err)?;
        parse(&to_json(&result))
    }
}
