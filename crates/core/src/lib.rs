//! What the launcher knows and decides. No disk, no network, no window and no clock here: those are the other crates'
//! (ARCHITECTURE.md, "Crates").

pub mod build;
pub mod card;
pub mod heroic;
pub mod model;
pub mod port;
pub mod release;
pub mod report;
pub mod settings;
pub mod setup;
pub mod signed;
pub mod steam;
pub mod system;
pub mod words;

/// The name of the launcher on its window, its shortcuts and in "Apps", the same in both languages.
pub const NAME: &str = "Winner Remake";
/// Its own versions lie among those of the games under this name; no port may have it.
pub const OWN: &str = "launcher";
/// Where they are on the internet: the files of the release that was published last.
pub const OWN_RELEASES: &str =
    "https://github.com/xwinnerx/arcanum-launcher/releases/latest/download/";
