//! Installs the launcher itself, and takes it away. What is the system's own of it is in `launcher_platform::installed`.

use std::cmp::Reverse;
use std::fs::{self, File};
use std::io;
use std::path::Path;

use launcher_core::build::Version;
use launcher_core::release::{Releases, is_inside};
use launcher_core::setup::{Setup, Stage, What};
use launcher_platform::Home;
use launcher_platform::installed::{Files, Place};

use crate::install::{clear, is_whole};
use crate::patience::shortly;
use crate::versions;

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
        desktop: have.is_none() || place.has_desktop_shortcut(),
        stage: Stage::Asking,
    }
}

pub fn to_remove() -> Setup {
    Setup {
        what: What::Remove,
        desktop: false,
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

const LIST: &str = "versions.toml";

/// Takes along the versions of games that lie beside the program `exe`: until there is a place on the internet they come with it.
pub(crate) fn bring_games(home: &Home, exe: &Path) -> io::Result<()> {
    let beside = exe.with_file_name("releases");
    for game in fs::read_dir(&beside).into_iter().flatten().flatten() {
        let game = game.file_name();
        let from = beside.join(&game);
        if from.join(LIST).is_file() {
            bring(&from, &home.releases(&game.to_string_lossy()))?;
        }
    }
    Ok(())
}

/// What is there already stays in the list: the file may be older than what the player has.
fn bring(from: &Path, to: &Path) -> io::Result<()> {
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
    for release in coming.all {
        let (archive, copy) = (from.join(&release.archive), to.join(&release.archive));
        let is_here = have.of(release.version) == Some(&release) && is_whole(&copy, &release);
        if !is_here {
            shortly(|| fs::copy(&archive, &copy))?;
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

/// Takes the launcher away with the versions of the games `ids`. Saves, settings and feedback stay. While a game runs nothing is touched.
pub(crate) fn remove<'a>(
    place: &Place,
    home: &Home,
    ids: impl Iterator<Item = &'a str> + Clone,
) -> io::Result<()> {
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
    for id in ids {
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
    shortly(|| place.remove())
}
