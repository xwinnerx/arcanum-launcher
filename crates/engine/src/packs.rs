//! The large archives of a version, which seldom change. What came out of each is written down in the folder of the version, and the next
//! version takes those files from there: they are the same files under two names, and take no room twice.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use launcher_core::release::{Piece, is_inside};

/// In the folder of a version: for each pack a list of its files, called by its SHA-256.
pub(crate) const LISTS: &str = "packs";

/// A pack that is on the disk whole.
pub(crate) struct Here {
    app: PathBuf,
    /// The names of its files.
    files: Vec<String>,
}

/// What came out of a pack: the length and the name of each file.
#[derive(Default)]
pub(crate) struct List(String);

impl List {
    pub(crate) fn add(&mut self, size: u64, name: &str) {
        let _ = writeln!(self.0, "{size} {name}");
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        let names = self.0.lines().filter_map(|line| line.split_once(' '));
        names.map(|(_, it)| it).any(|it| it == name)
    }

    pub(crate) fn write(&self, app: &Path, pack: &Piece) -> io::Result<()> {
        let file = list_of(app, pack);
        fs::create_dir_all(file.parent().unwrap_or(app))?;
        fs::write(file, &self.0)
    }
}

fn list_of(app: &Path, pack: &Piece) -> PathBuf {
    let name = format!("{}.txt", pack.sha256.to_ascii_lowercase());
    app.join(LISTS).join(name)
}

/// The packs in the folder of a version, by their SHA-256.
pub(crate) fn of(app: &Path) -> Vec<String> {
    let lists = fs::read_dir(app.join(LISTS))
        .into_iter()
        .flatten()
        .flatten();
    lists
        .filter_map(|list| Some(list.file_name().to_str()?.strip_suffix(".txt")?.to_owned()))
        .collect()
}

/// Looks for a pack in all the folders of versions there are, in one that cannot be started too: the antivirus may have taken only its
/// program. Each file has to be there and as long as it was.
pub(crate) fn find(versions: &Path, pack: &Piece) -> Option<Here> {
    let folders = fs::read_dir(versions).ok()?.flatten();
    (folders.map(|folder| folder.path())).find_map(|app| {
        let list = fs::read_to_string(list_of(&app, pack)).ok()?;
        let files = list.lines().map(|line| {
            let (size, name) = line.split_once(' ')?;
            let is_whole = is_inside(name)
                && fs::metadata(app.join(name))
                    .is_ok_and(|it| it.is_file() && Ok(it.len()) == size.parse());
            is_whole.then(|| name.to_owned())
        });
        match files.collect() {
            Some(files) => Some(Here { app, files }),
            None => {
                log::warn!("{}: not all of {} is there", app.display(), pack.archive);
                None
            }
        }
    })
}

impl Here {
    /// Puts the files into another folder too. `on` is asked before each if it should go on.
    pub(crate) fn share<E: From<io::Error>>(
        &self,
        pack: &Piece,
        folder: &Path,
        mut on: impl FnMut() -> Result<(), E>,
    ) -> Result<(), E> {
        // the files of one folder come one after another
        let mut last = PathBuf::new();
        for name in &self.files {
            on()?;
            let (from, to) = (self.app.join(name), folder.join(name));
            let parent = to.parent().unwrap_or(folder);
            if parent != last {
                fs::create_dir_all(parent)?;
                last = parent.to_owned();
            }
            // not every disk can give a file two names
            fs::hard_link(&from, &to).or_else(|_| fs::copy(&from, &to).map(drop))?;
        }
        let list = list_of(folder, pack);
        fs::create_dir_all(list.parent().unwrap_or(folder))?;
        fs::copy(list_of(&self.app, pack), list)?;
        Ok(())
    }
}
