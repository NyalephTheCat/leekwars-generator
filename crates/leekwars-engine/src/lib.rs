//! Leek Wars fight engine.
//!
//! Built in layers, each checked against real fights (see the `leekwars-replay` crate):
//!
//! - [`rng`]: the fight's random generator — every draw's position matters for exact parity.
//! - [`grid`]: the static geometry of the diamond-shaped map (cells, coordinates, neighbours).
//! - [`map`]: per-fight map state (obstacles, occupancy, connected components).
//! - [`mapgen`]: random map generation and initial placement.
//! - [`start_order`]: who plays first.
//! - [`geometry`]: launch types and range, line of sight, areas, forced movement, paths.
//! - [`catalog`], [`entity`], [`effect`], [`fight`]: items, entities, effects and the fight state.
//! - [`setup`], [`turn`], [`actions`]: fight start, the turn loop, what an AI can do.
//! - [`step`]: the step API — actions as values, legal actions, apply, advance, snapshots —
//!   for search and learning.
//!
//! The engine is WASM-clean: no threads, files, clocks or network.
//!
//! Unofficial: not affiliated with Leek Wars.

pub mod actions;
mod apply;
pub mod catalog;
pub mod effect;
pub mod entity;
pub mod fight;
pub mod flag;
pub mod geometry;
pub mod grid;
pub mod map;
pub mod mapgen;
pub mod numeric;
pub mod order;
mod plants;
pub mod rng;
pub mod setup;
pub mod start_order;
pub mod stat;
pub mod step;
pub mod turn;
