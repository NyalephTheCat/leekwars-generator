//! Leek Wars fight engine.
//!
//! Built in layers, each checked against real fights (see the `leekwars-replay` crate):
//!
//! - [`rng`]: the fight's random generator — every draw's position matters for exact parity.
//! - [`grid`]: the static geometry of the diamond-shaped map (cells, coordinates, neighbours).
//! - [`map`]: per-fight map state (obstacles, occupancy, connected components).
//! - [`mapgen`]: random map generation and initial placement.
//! - [`start_order`]: who plays first.
//!
//! The engine is WASM-clean: no threads, files, clocks or network.
//!
//! Unofficial: not affiliated with Leek Wars.

pub mod grid;
pub mod map;
pub mod mapgen;
pub mod rng;
pub mod start_order;
