//! The Leek Wars fight-function catalogue over [`leekwars_engine`] (unofficial, clean-room).
//!
//! - [`catalogue`]: every fight function the official generator offers to AIs, as data
//!   (names, categories, costs, overloads, version bounds), and the fight constants;
//! - [`manifest`]: the catalogue as a `leekscript-host` manifest;
//! - [`api`]: the functions themselves, as typed Rust over a running [`Fight`]: queries and
//!   actions callable by any controller (the LeekScript one in `leekwars-ls`, native Rust AIs,
//!   search). Arguments arrive already converted (no LeekScript values here); dynamic
//!   operation charges and console warnings go through a [`api::Meter`];
//! - [`search`]: the path and cast-cell searches the functions need (attacks spec §4.4, §11).
//!
//! Rules: `docs/rules/fight-functions.md`, `docs/rules/ai.md`, `docs/rules/attacks.md`.
//! WASM-clean: no LeekScript runtime, threads, files or clocks.
//!
//! [`Fight`]: leekwars_engine::fight::Fight

pub mod api;
pub mod catalogue;
pub mod manifest;
pub mod search;

pub use api::{Actor, FightInfo, Meter, Phase, Warning};
pub use catalogue::FightFunction;
