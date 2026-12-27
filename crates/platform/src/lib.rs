//! All that is Windows' own: where the launcher keeps its files, where the stores keep games, the language, the fonts, how a program is
//! started and a folder shown. Nothing of the system is asked anywhere else.

pub mod original;
mod registry;
pub mod run;
pub mod system;

use std::io;
use std::path::{Path, PathBuf};

/// The folder of the launcher's files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home(PathBuf);

impl Home {
    /// `home` beside the program if it is there (a launcher that is carried about whole), else the player's own folder.
    pub fn find() -> io::Result<Home> {
        let exe = std::env::current_exe()?;
        let beside = exe.with_file_name("home");
        if beside.is_dir() {
            return Ok(Home(beside));
        }
        let local = std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::other("LOCALAPPDATA is not set"))?;
        Ok(Home(PathBuf::from(local).join("Launcher")))
    }

    pub fn at(folder: impl Into<PathBuf>) -> Home {
        Home(folder.into())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn settings(&self) -> PathBuf {
        self.0.join("settings.toml")
    }

    pub fn log(&self) -> PathBuf {
        self.0.join("launcher.log")
    }

    pub fn reports(&self) -> PathBuf {
        self.0.join("reports")
    }

    /// The versions of a game, each in a folder of its own.
    pub fn versions(&self, game: &str) -> PathBuf {
        self.0.join("games").join(game)
    }

    pub fn saves(&self, game: &str) -> PathBuf {
        self.0.join("data").join(game).join("saves")
    }

    pub fn game_log(&self, game: &str) -> PathBuf {
        self.0.join("data").join(game).join("logs").join("game.log")
    }
}
