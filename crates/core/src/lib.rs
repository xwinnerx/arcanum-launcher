//! What the launcher knows and decides. No disk, no network, no window and no clock here: those are the other crates'
//! (ARCHITECTURE.md, "Crates").

pub mod build;
pub mod card;
pub mod model;
pub mod port;
pub mod release;
pub mod report;
pub mod settings;
pub mod setup;
pub mod steam;
pub mod words;

/// The name of the launcher on its window, its shortcuts and in "Apps". It has no name of its own yet; another one is written here.
pub const NAME: &str = "Launcher";
