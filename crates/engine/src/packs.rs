//! The large archives of a version, which seldom change. What came out of each is written down in the folder of the version, and the next
//! version takes those files from there: they are the same files under two names, and take no room twice.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use launcher_core::model::Why;
use launcher_core::release::{Piece, is_inside};
use launcher_platform::{run, system};

use crate::install::Failed;
use crate::patience::shortly;

/// In the folder of a version: for each pack a list of its files, called by its SHA-256.
pub(crate) const LISTS: &str = "packs";

/// What came out of a pack: the length and the name of each file.
#[derive(Default)]
pub(crate) struct List(Vec<(u64, String)>);

impl List {
    pub(crate) fn add(&mut self, size: u64, name: String) {
        self.0.push((size, name));
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// How long all of them are.
    pub(crate) fn size(&self) -> u64 {
        self.0.iter().map(|(size, _)| size).sum()
    }

    /// Is there a file, or a folder with files, of that name?
    pub(crate) fn has(&self, name: &str) -> bool {
        let names = self.0.iter().filter_map(|(_, it)| it.strip_prefix(name));
        names
            .into_iter()
            .any(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    /// The last line says how many there are: a list cut short by a power cut is no list.
    pub(crate) fn write(&self, app: &Path, pack: &Piece) -> io::Result<()> {
        let mut text = String::new();
        for (size, name) in &self.0 {
            text += &format!("{size} {name}\n");
        }
        text += &format!("all {}\n", self.0.len());
        let file = list_of(app, pack);
        fs::create_dir_all(file.parent().unwrap_or(app))?;
        let mut file = File::create(file)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    }

    fn read(text: &str) -> Option<List> {
        let (files, last) = text.strip_suffix('\n')?.rsplit_once('\n')?;
        let files = files.lines().map(|line| {
            let (size, name) = line.split_once(' ')?;
            is_inside(name).then_some((size.parse().ok()?, name.to_owned()))
        });
        let list = List(files.collect::<Option<_>>()?);
        (last.strip_prefix("all ")?.parse() == Ok(list.len())).then_some(list)
    }
}

fn list_of(app: &Path, pack: &Piece) -> PathBuf {
    let name = format!("{}.txt", pack.sha256.to_ascii_lowercase());
    app.join(LISTS).join(name)
}

/// The packs some version in `versions` has, by their SHA-256, as far as the names of the lists tell.
pub(crate) fn all(versions: &Path) -> Vec<String> {
    let apps = fs::read_dir(versions).into_iter().flatten().flatten();
    apps.filter_map(|app| fs::read_dir(app.path().join(LISTS)).ok())
        .flat_map(|lists| lists.flatten())
        .filter_map(|list| Some(list.file_name().to_str()?.strip_suffix(".txt")?.to_owned()))
        .collect()
}

/// A pack that is on the disk whole.
pub(crate) struct Here {
    app: PathBuf,
    pub(crate) list: List,
}

/// Looks for a pack in all the folders of versions there are, in one that cannot be started too: the antivirus may have taken only its
/// program. Each file has to be there and as long as it was.
pub(crate) fn find(versions: &Path, pack: &Piece) -> Option<Here> {
    let folders = fs::read_dir(versions).ok()?.flatten();
    (folders.map(|folder| folder.path())).find_map(|app| {
        let text = fs::read_to_string(list_of(&app, pack)).ok()?;
        let is_whole = |(size, name): &(u64, String)| {
            fs::metadata(app.join(name)).is_ok_and(|it| it.is_file() && it.len() == *size)
        };
        let list = List::read(&text).filter(|list| list.0.iter().all(is_whole));
        if list.is_none() {
            log::warn!("{}: not all of {} is there", app.display(), pack.archive);
        }
        Some(Here { list: list?, app })
    })
}

impl Here {
    /// Puts the files into another folder too. `on` is asked before each if it should go on.
    pub(crate) fn share(
        &self,
        pack: &Piece,
        folder: &Path,
        mut on: impl FnMut() -> Result<(), Failed>,
    ) -> Result<(), Failed> {
        // the files of one folder come one after another
        let mut last = PathBuf::new();
        for (_, name) in &self.list.0 {
            on()?;
            let (from, to) = (self.app.join(name), folder.join(name));
            let parent = to.parent().unwrap_or(folder);
            if parent != last {
                fs::create_dir_all(parent)?;
                last = parent.to_owned();
            }
            match fs::hard_link(&from, &to) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(twice(name)),
                // not every disk can give a file two names
                Err(_) => copy(&from, &to, name).inspect_err(|e| self.doubt(pack, e))?,
                Ok(()) => {}
            }
        }
        Ok(self.list.write(folder, pack)?)
    }

    /// What cannot be read here is not looked for here again: the next time the pack is brought. A file that another program holds is as it
    /// should be.
    fn doubt(&self, pack: &Piece, why: &Failed) {
        if let Failed::Unread(e) = why
            && system::why(e) != Why::Busy
        {
            let list = list_of(&self.app, pack);
            log::warn!("{}: {e}; it is not believed any more", list.display());
            if let Err(e) = fs::remove_file(&list) {
                log::warn!("{}: {e}", list.display());
            }
        }
    }
}

fn copy(from: &Path, to: &Path, name: &str) -> Result<(), Failed> {
    let bytes = shortly(|| fs::read(from)).map_err(Failed::Unread)?;
    let mut out = new(to, name)?;
    out.write_all(&bytes)?;
    out.sync_all()?;
    Ok(run::may_run_as(from, to)?)
}

/// A file of a version that nothing in it may have written before.
pub(crate) fn new(place: &Path, name: &str) -> Result<File, Failed> {
    File::create_new(place).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => twice(name),
        _ => Failed::System(e),
    })
}

/// Two archives of a version may have a file of one name; and in Windows and macOS names that differ only in their capitals are one file,
/// as a rule.
fn twice(name: &str) -> Failed {
    Failed::Damaged(format!("{name:?} is there twice"))
}
