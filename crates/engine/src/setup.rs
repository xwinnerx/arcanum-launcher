//! Installs the launcher itself, and takes it away. What is the system's own of it is in `launcher_platform::installed`.

use std::cmp::Reverse;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use launcher_core::OWN;
use launcher_core::build::Version;
use launcher_core::release::{Releases, is_inside};
use launcher_core::setup::{Left, Setup, Stage, What};
use launcher_platform::Home;
use launcher_platform::installed::{Files, Place};

use crate::install::{clear, is_whole};
use crate::patience::shortly;
use crate::web::LIST;
use crate::{packs, versions};

/// What is installed beside the program.
#[derive(Clone, Copy, Default)]
pub struct Beside {
    /// The licences of the libraries.
    pub licences: &'static str,
    pub icon: &'static [u8],
}

/// What the window begins with when the program is not the installed one.
pub fn to_install(place: &Place) -> Setup {
    let have = place.version();
    Setup {
        what: What::Install(have),
        // the player may have thrown it away since the last time
        ticked: have.is_none() || place.has_desktop_shortcut(),
        left: Left::Other,
        stage: Stage::Asking,
    }
}

/// The window of the new launcher while it takes the place of the one before.
pub fn to_update() -> Setup {
    Setup {
        what: What::Update,
        ticked: false,
        left: Left::Other,
        stage: Stage::Working,
    }
}

pub fn to_remove() -> Setup {
    Setup {
        what: What::Remove,
        ticked: false,
        left: Left::Other,
        stage: Stage::Asking,
    }
}

/// Installs the program `exe`, with the games that came with it. They are copied first: if they are not, nothing is installed.
pub(crate) fn install(
    place: &Place,
    home: &Home,
    exe: &Path,
    beside: Beside,
    version: Version,
    desktop: bool,
) -> io::Result<Option<io::Error>> {
    let program = fs::read(exe)?;
    let files = Files {
        program: &program,
        icon: beside.icon,
        licences: beside.licences,
        version,
    };
    bring_games(home, exe)?;
    shortly(|| place.install(&files, desktop))
}

/// Takes along the versions of games, and of the launcher, that lie beside the program `exe`: they may come with it.
pub(crate) fn bring_games(home: &Home, exe: &Path) -> io::Result<()> {
    let beside = exe.with_file_name("releases");
    for game in fs::read_dir(&beside).into_iter().flatten().flatten() {
        let game = game.file_name();
        let from = beside.join(&game);
        if from.join(LIST).is_file() {
            let id = game.to_string_lossy();
            bring(&from, &home.releases(&id), &home.versions(&id))?;
        }
    }
    Ok(())
}

/// The files of those versions, but for what is there or in a version that is installed. Those that are `made` are told of when it fails too.
fn bring_files(
    coming: &Releases,
    from: &Path,
    to: &Path,
    versions: &Path,
    made: &mut Vec<PathBuf>,
) -> io::Result<()> {
    let installed = packs::all(versions);
    for release in &coming.all {
        let packs = (release.packs.iter())
            .filter(|pack| !installed.contains(&pack.sha256.to_ascii_lowercase()));
        for piece in [release.own()].iter().chain(packs) {
            let (file, copy) = (from.join(&piece.archive), to.join(&piece.archive));
            // another version may have brought a pack already
            if is_whole(&copy, piece) {
                continue;
            }
            // it may be another name of the file it was copied from, which is not to be written over
            gone(&copy)?;
            made.push(copy.clone());
            if fs::hard_link(&file, &copy).is_err() {
                shortly(|| fs::copy(&file, &copy))?;
            }
        }
    }
    Ok(())
}

/// What is there already stays in the list: the file may be older than what the player has.
fn bring(from: &Path, to: &Path, versions: &Path) -> io::Result<()> {
    let coming = Releases::read(&fs::read_to_string(from.join(LIST))?).map_err(io::Error::other)?;
    let mut have = match shortly(|| fs::read_to_string(to.join(LIST))) {
        // one that cannot be understood is of no use to the launcher either
        Ok(text) => Releases::read(&text).unwrap_or_default(),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::InvalidData
            ) =>
        {
            Releases::default()
        }
        Err(e) => return Err(e),
    };
    fs::create_dir_all(to)?;
    let mut made = vec![];
    if let Err(e) = bring_files(&coming, from, to, versions, &mut made) {
        // gigabytes that nothing would tell of
        for file in made {
            let _ = fs::remove_file(file);
        }
        return Err(e);
    }
    for release in coming.all {
        if have.of(release.version) != Some(&release) {
            have.all.retain(|it| it.version != release.version);
            have.all.push(release);
        }
    }
    have.all.sort_by_key(|release| Reverse(release.version));
    // the list last: it may not tell of an archive that is not there yet
    let (list, aside) = (to.join(LIST), to.join("versions.new"));
    fs::write(&aside, have.write().map_err(io::Error::other)?)?;
    shortly(|| fs::rename(&aside, &list))
}

/// Takes the launcher away with the versions of the games `ids`, their archives and the logs; the saves, settings and feedback only
/// `with_saves`. While a game runs nothing is touched. What the launcher does not know of stays.
pub(crate) fn remove<'a>(
    place: &Place,
    home: &Home,
    ids: impl Iterator<Item = &'a str> + Clone,
    with_saves: bool,
) -> io::Result<Left> {
    for (build, app) in ids.clone().flat_map(|id| versions(&home.versions(id))) {
        // a program that runs cannot be written to; its folder could be moved, but not deleted
        if !is_inside(&build.run.exe) {
            continue;
        }
        let exe = app.join(&build.run.exe);
        if let Err(e) = shortly(|| File::options().write(true).open(&exe)) {
            log::warn!("{}: {e}", exe.display());
            return Err(io::ErrorKind::ResourceBusy.into());
        }
    }
    for id in ids.clone() {
        // moved first: a folder that is only half deleted is not taken for a version
        let (all, aside) = (home.versions(id), home.loading(id));
        clear(&aside)?;
        fs::create_dir_all(aside.parent().unwrap_or(home.path()))?;
        match shortly(|| fs::rename(&all, &aside)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            done => done?,
        }
        clear(&aside)?;
    }
    clear(&home.parts())?;
    clear(&home.leavings())?;
    for id in ids.clone().chain([OWN]) {
        // the other is one that was being written
        for list in [home.list(id), home.list(id).with_extension("new")] {
            gone(&list)?;
        }
        drop_empty(&parent(&home.list(id)));
        clear(&home.releases(id))?;
        clear(&home.loading(id))?;
        clear(&parent(&home.game_log(id)))?;
        for folder in [home.versions(id), home.loading(id), home.releases(id)] {
            drop_empty(&parent(&folder));
        }
    }
    if with_saves {
        clear(&home.reports())?;
    }
    for id in ids.clone() {
        let (saves, backups) = (home.saves(id), home.backups(id));
        if with_saves {
            clear(&backups)?;
            clear(&saves)?;
        }
        drop_empty(&saves);
        drop_empty(&backups);
        let is_gone = |folder: &Path| matches!(folder.try_exists(), Ok(false));
        if is_gone(&saves) && is_gone(&backups) {
            gone(&home.last_version(id))?;
        }
        let game = parent(&saves);
        drop_empty(&game);
        drop_empty(&parent(&game));
    }
    if with_saves {
        for name in ["toml", "new", "bad"] {
            gone(&home.settings().with_extension(name))?;
        }
    }
    // the last of all: when something before it failed, there is still a launcher to do it again with
    shortly(|| place.remove())?;

    // the log and the lock are open here; Windows lets them be deleted all the same
    for file in [home.log_before(), home.log(), home.lock()] {
        if let Err(e) = gone(&file) {
            log::warn!("{}: {e}", file.display());
        }
    }
    drop_empty(home.path());
    let mut saved = ids.flat_map(|id| [home.saves(id), home.backups(id)]);
    Ok(if matches!(home.path().try_exists(), Ok(false)) {
        Left::Nothing
    } else if saved.any(|folder| folder.exists()) {
        Left::Saves
    } else {
        Left::Other
    })
}

fn parent(file: &Path) -> PathBuf {
    file.parent().map(Path::to_owned).unwrap_or_default()
}

/// Deletes a folder with nothing in it. It is looked into first: Windows deletes a link to a folder even when that folder is full.
fn drop_empty(folder: &Path) {
    if fs::read_dir(folder).is_ok_and(|mut all| all.next().is_none()) {
        let _ = fs::remove_dir(folder);
    }
}

fn gone(file: &Path) -> io::Result<()> {
    match shortly(|| fs::remove_file(file)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}
