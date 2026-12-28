//! The saves are copied when another version of the game is about to be started than was the last time: a newer one may write them in a
//! way the older one does not read.

use std::fs;
use std::io;
use std::path::Path;

use launcher_core::build::Version;
use launcher_platform::Home;

use crate::patience::shortly;

/// Stands in the file after the version when its saves are copied already, and only the start of another one failed.
const COPIED: &str = "copied";

/// The version that was started last, and so wrote the saves; and whether they are copied since.
fn last(home: &Home, game: &str) -> (Option<Version>, bool) {
    let text = fs::read_to_string(home.last_version(game)).unwrap_or_default();
    let mut lines = text.lines();
    let version = lines.next().and_then(|line| line.trim().parse().ok());
    (version, lines.next() == Some(COPIED))
}

/// Copies the saves if it is time to, and remembers the version. Until the copy is whole nothing is started. What comes back is for
/// [`not_started`].
pub(crate) fn before(home: &Home, game: &str, version: Version) -> io::Result<Option<String>> {
    let (backups, file) = (home.backups(game), home.last_version(game));
    // a copy that is not whole has another name
    let part = backups.join("part");
    clear(&part)?;
    let (last, copied) = last(home, game);
    let remember = |text: &str| shortly(|| fs::write(&file, text));
    if last == Some(version) {
        if copied {
            remember(&version.to_string())?;
        }
        return Ok(None);
    }
    let saves = home.saves(game);
    let any = fs::read_dir(&saves)?.next().is_some();
    if any && !copied {
        fs::create_dir_all(&backups)?;
        let of = last.map_or("earlier".to_owned(), |version| version.to_string());
        let place = backups.join(format!("{:04}-{of}", number(&backups)?));
        let done = copy(&saves, &part).and_then(|()| shortly(|| fs::rename(&part, &place)));
        if let Err(e) = done {
            // on a full disk it would take the room of the next save
            let _ = clear(&part);
            return Err(e);
        }
        log::info!("the saves are copied to {}", place.display());
    }
    remember(&version.to_string())?;
    let last = last.map_or(String::new(), |version| version.to_string());
    Ok(Some(match any {
        true => format!("{last}\n{COPIED}"),
        false => last,
    }))
}

/// The version did not start, so it wrote no saves: they are still those of the one before.
pub(crate) fn not_started(home: &Home, game: &str, before: Option<String>) {
    if let Some(text) = before {
        let file = home.last_version(game);
        if let Err(e) = shortly(|| fs::write(&file, &text)) {
            log::warn!("{}: {e}", file.display());
        }
    }
}

/// Is there a whole copy to be shown?
pub(crate) fn are_copied(backups: &Path) -> bool {
    number(backups).is_ok_and(|next| next > 1)
}

/// One more than the last copy has.
fn number(backups: &Path) -> io::Result<u32> {
    let names = fs::read_dir(backups)?.flatten().map(|e| e.file_name());
    let numbers = names.filter_map(|name| name.to_str()?.split('-').next()?.parse::<u32>().ok());
    Ok(numbers.max().unwrap_or(0) + 1)
}

fn clear(folder: &Path) -> io::Result<()> {
    match shortly(|| fs::remove_dir_all(folder)) {
        // a file may stand where the folder with it should be
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(())
        }
        done => done,
    }
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let place = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &place)?;
        } else {
            shortly(|| fs::copy(entry.path(), &place))?;
        }
    }
    Ok(())
}
