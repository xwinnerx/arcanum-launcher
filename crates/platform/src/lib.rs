//! All that is the system's own: where the launcher keeps its files, where the stores keep games, the language, the fonts, how a program is
//! started and a folder shown. Nothing of the system is asked anywhere else.

mod disk;
mod folders;
pub mod installed;
pub mod original;
pub mod proxy;
mod record;
#[cfg(windows)]
mod registry;
pub mod run;
mod shape;
pub mod system;

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use launcher_core::system::System;

pub use disk::has_room;

/// The system this launcher is built for.
pub const HERE: System = if cfg!(windows) {
    System::Windows
} else if cfg!(target_os = "macos") {
    System::Mac
} else {
    System::Linux
};

/// The name of most of the launcher's folders, of its key in the registry, of its entry in the menu of Linux and of its window for the
/// system. It stays when the launcher is given another name.
pub const ID: &str = "arcanum-launcher";

/// How the program of the launcher is called.
pub const PROGRAM: &str = if cfg!(windows) {
    "launcher.exe"
} else {
    "launcher"
};

/// The folder of the launcher's files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home(PathBuf);

impl Home {
    pub fn find() -> io::Result<Home> {
        Home::of(&std::env::current_exe()?)
    }

    /// That of the launcher `exe`: `home` beside it if it is there (a launcher that is carried about whole), else the player's own folder.
    pub fn of(exe: &Path) -> io::Result<Home> {
        let beside = exe.with_file_name("home");
        if beside.is_dir() {
            return Ok(Home(beside));
        }
        folders::home().map(Home)
    }

    /// Is it carried about with the launcher `exe`, and not that of an installed one?
    pub fn is_beside(&self, exe: &Path) -> bool {
        exe.with_file_name("home") == self.0
    }

    pub fn at(folder: impl Into<PathBuf>) -> Home {
        Home(folder.into())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Takes the folder for this launcher until the file is dropped; none when another launcher has it. Where files cannot be locked
    /// the launcher goes on without.
    pub fn take(&self) -> io::Result<Option<File>> {
        fs::create_dir_all(&self.0)?;
        let file = (File::options().write(true).create(true).truncate(false)).open(self.lock())?;
        match file.try_lock() {
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => {
                log::warn!("launcher.lock: {e}");
                Ok(Some(file))
            }
            Ok(()) => Ok(Some(file)),
        }
    }

    pub fn lock(&self) -> PathBuf {
        self.0.join("launcher.lock")
    }

    pub fn settings(&self) -> PathBuf {
        self.0.join("settings.toml")
    }

    pub fn log(&self) -> PathBuf {
        self.0.join("launcher.log")
    }

    /// The log of the start before.
    pub fn log_before(&self) -> PathBuf {
        self.0.join("launcher-before.log")
    }

    pub fn reports(&self) -> PathBuf {
        self.0.join("reports")
    }

    /// The versions of a game, each in a folder of its own.
    pub fn versions(&self, game: &str) -> PathBuf {
        self.0.join("games").join(game)
    }

    /// The versions of a game that came with the launcher, or were put there: a list, and the archives beside it.
    pub fn releases(&self, game: &str) -> PathBuf {
        self.0.join("releases").join(game)
    }

    /// A version on its way; empty but for that time.
    pub fn loading(&self, game: &str) -> PathBuf {
        self.0.join("loading").join(game)
    }

    /// What a launcher that was closed halfway has left there, until it is deleted.
    pub fn leavings(&self) -> PathBuf {
        self.0.join("loading").join("old")
    }

    /// The files that come from the internet, each under its SHA-256 until all of it is here.
    pub fn parts(&self) -> PathBuf {
        self.0.join("loading").join("parts")
    }

    /// The list of versions the internet gave last, signed as it was.
    pub fn list(&self, game: &str) -> PathBuf {
        self.0.join("lists").join(format!("{game}.toml"))
    }

    /// The copies of the saves.
    pub fn backups(&self, game: &str) -> PathBuf {
        self.0.join("data").join(game).join("backups")
    }

    /// The file that says which version was started last.
    pub fn last_version(&self, game: &str) -> PathBuf {
        self.0.join("data").join(game).join("version.txt")
    }

    pub fn saves(&self, game: &str) -> PathBuf {
        self.0.join("data").join(game).join("saves")
    }

    pub fn game_log(&self, game: &str) -> PathBuf {
        self.0.join("data").join(game).join("logs").join("game.log")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_for_one_launcher_at_a_time() {
        let folder = std::env::temp_dir().join(format!("launcher-lock-{}", std::process::id()));
        let home = Home::at(&folder);
        let first = home.take().unwrap();
        assert!(first.is_some());
        assert!(home.take().unwrap().is_none());
        drop(first);
        // not in Windows a program that another test starts right now holds the file too, until it has begun
        let free = (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            home.take().unwrap().is_some()
        });
        assert!(free);
        fs::remove_dir_all(folder).unwrap();
    }
}
