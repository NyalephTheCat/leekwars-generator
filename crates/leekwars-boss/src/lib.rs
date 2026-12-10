//! Boss fights for `leekwars-engine`: the arenas and mob teams of the four bosses, the mobs'
//! AIs (rebuilt from real fight records: the server does not publish them), and the checks of
//! those AIs against records. Rules and behaviour: `docs/rules/bosses.md`.
//!
//! Unofficial: not affiliated with Leek Wars.

pub mod arena;
pub mod cipher;
pub mod mobs;

pub use arena::{Arena, Boss, Kit, MobSpec};
pub use mobs::MobAis;
