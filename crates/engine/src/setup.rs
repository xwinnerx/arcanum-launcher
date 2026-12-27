//! Installs the launcher itself, and takes it away. What is the system's own of it is in `launcher_platform::installed`.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use launcher_core::build::Version;
use launcher_core::release::is_inside;
use launcher_core::setup::{Setup, Stage, What};
use launcher_platform::Home;
use launcher_platform::installed::{Files, Place};

use crate::install::clear;
use crate::patience::shortly;
use crate::versions;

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

/// Installs the program `exe`. Versions of games that lie beside it are taken along: until there is a place on the internet they come
/// with the launcher.
pub(crate) fn install(
    place: &Place,
    home: &Home,
    exe: &Path,
    licences: &str,
    version: Version,
    desktop: bool,
) -> io::Result<Option<io::Error>> {
    let program = fs::read(exe)?;
    let files = Files {
        program: &program,
        licences,
        version,
    };
    let done = shortly(|| place.install(&files, desktop))?;
    let beside = exe.with_file_name("releases");
    for game in fs::read_dir(&beside).into_iter().flatten().flatten() {
        let game = game.file_name();
        let from = beside.join(&game);
        if from.join(LIST).is_file() {
            take_along(&from, &home.releases(&game.to_string_lossy()))?;
        }
    }
    Ok(done)
}

const LIST: &str = "versions.toml";

/// The list last: it may not tell of an archive that is not there yet.
fn take_along(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    let names = fs::read_dir(from)?.flatten().map(|entry| entry.file_name());
    let archives = names.filter(|name| name != LIST && from.join(name).is_file());
    for name in archives.chain([LIST.into()]) {
        shortly(|| fs::copy(from.join(&name), to.join(&name)))?;
    }
    Ok(())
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
