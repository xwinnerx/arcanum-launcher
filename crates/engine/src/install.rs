//! A version from its archive to the disk. It is copied, compared with what the list says of it, unpacked aside and moved into its place
//! whole: a launcher stopped halfway, or a damaged archive, leaves the versions there are as they were.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use launcher_core::build::Build;
use launcher_core::card::NotLoaded;
use launcher_core::model::Why;
use launcher_core::release::{Release, is_inside};
use launcher_platform::system;
use sha2::{Digest as _, Sha256};
use zip::ZipArchive;
use zip::result::ZipError;

use crate::patience::{LONG, patiently, shortly};
use crate::web::{Web, forget};

/// Where the file of a version is taken from.
pub(crate) enum Source<'a> {
    /// This folder has it.
    Folder(PathBuf),
    Web {
        web: &'a Web,
        /// What its name is put after.
        address: &'a str,
        /// The folder for what is not whole yet.
        parts: PathBuf,
    },
}

impl fmt::Display for Source<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Source::Folder(folder) => folder.display().fmt(f),
            Source::Web { address, .. } => f.write_str(address),
        }
    }
}

/// Why a version was not installed.
#[derive(Debug)]
pub(crate) enum Failed {
    /// The player stopped it.
    Stopped,
    /// The archive is not what it should be.
    Damaged(String),
    /// What it is read from does not give it: a disk that fails, or another program that holds it.
    Unread(io::Error),
    System(io::Error),
    /// Another program holds what was written.
    Held(io::Error),
    /// The connection.
    Lost(String),
    /// The server does not have it any more.
    Withdrawn,
}

impl Failed {
    /// In the words of the state; none when the player stopped it.
    pub(crate) fn why(&self) -> Option<NotLoaded> {
        match self {
            Failed::Stopped => None,
            Failed::Damaged(_) => Some(NotLoaded::Damaged),
            Failed::Held(_) => Some(NotLoaded::System(Why::Busy)),
            Failed::Lost(_) => Some(NotLoaded::NoConnection),
            Failed::Withdrawn => Some(NotLoaded::Withdrawn),
            Failed::Unread(e) | Failed::System(e) => Some(NotLoaded::System(system::why(e))),
        }
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failed::Stopped => f.write_str("stopped"),
            Failed::Damaged(why) | Failed::Lost(why) => f.write_str(why),
            Failed::Withdrawn => f.write_str("it is not on the server any more"),
            Failed::Held(e) | Failed::Unread(e) | Failed::System(e) => e.fmt(f),
        }
    }
}

impl From<io::Error> for Failed {
    fn from(e: io::Error) -> Failed {
        Failed::System(e)
    }
}

impl From<ZipError> for Failed {
    fn from(e: ZipError) -> Failed {
        match e {
            ZipError::Io(e) if !is_of_the_file(&e) => Failed::System(e),
            e => Failed::Damaged(e.to_string()),
        }
    }
}

fn is_of_the_file(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput | io::ErrorKind::UnexpectedEof
    )
}

/// How far it is, told when the per cent changes; and whether the player has stopped it.
pub(crate) struct Way<'a> {
    pub(crate) stop: &'a AtomicBool,
    tell: &'a dyn Fn(u8),
    done: u64,
    all: u64,
    told: u8,
}

impl<'a> Way<'a> {
    pub(crate) fn new(stop: &'a AtomicBool, tell: &'a dyn Fn(u8), all: u64) -> Way<'a> {
        Way {
            stop,
            tell,
            done: 0,
            all,
            told: 0,
        }
    }

    /// So much has to be done again.
    pub(crate) fn back(&mut self, bytes: u64) {
        self.done = self.done.saturating_sub(bytes);
    }

    pub(crate) fn on(&mut self, bytes: u64) -> Result<(), Failed> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(Failed::Stopped);
        }
        self.done += bytes;
        let percent = (self.done.min(self.all) * 100 / self.all.max(1)) as u8;
        if percent != self.told {
            self.told = percent;
            (self.tell)(percent);
        }
        Ok(())
    }
}

/// Installs the version of `release` into `versions`, the folder of all the versions of the game. The archive is taken from `source`;
/// `aside` is a folder of this work alone, and there is nothing left of it in the end.
pub(crate) fn install(
    release: &Release,
    source: &Source<'_>,
    versions: &Path,
    aside: &Path,
    stop: &AtomicBool,
    tell: &dyn Fn(u8),
) -> Result<(), Failed> {
    clear(aside)?;
    fs::create_dir_all(aside)?;
    let done = unpacked(release, source, aside, stop, tell).and_then(|folder| {
        fs::create_dir_all(versions)?;
        let place = versions.join(release.version.to_string());
        // what is there is no whole version: a whole one is not installed again
        if place.exists() {
            moved(&place, &aside.join("before"), stop)?;
        }
        // stopped at the last moment is stopped too
        if stop.load(Ordering::Relaxed) {
            return Err(Failed::Stopped);
        }
        moved(&folder, &place, stop)
    });
    if let Err(e) = clear(aside) {
        log::warn!("{}: {e}", aside.display());
    }
    // whole as it is, it is not brought again when the disk was full or the player stopped it
    if let Source::Web { parts, .. } = source
        && matches!(done, Ok(()) | Err(Failed::Damaged(_)))
    {
        forget(&part(parts, release));
    }
    done
}

/// Brings the program of a launcher into the folder `aside`, whole and compared. Unlike the versions of a game it is no archive: the file
/// that installs the launcher is the launcher. One that was brought before and is still there is not brought again.
pub(crate) fn program(
    release: &Release,
    source: &Source<'_>,
    aside: &Path,
    to: &Path,
    tell: &dyn Fn(u8),
) -> Result<(), Failed> {
    let brought = || {
        if is_whole(to, release) {
            return Ok(());
        }
        clear(aside)?;
        fs::create_dir_all(aside)?;
        let never = AtomicBool::new(false);
        let file = take(
            release,
            source,
            to,
            &mut Way::new(&never, tell, release.size),
        )?;
        if file != to {
            shortly(|| fs::rename(&file, to))?;
        }
        Ok(())
    };
    let done = brought().and_then(|()| {
        // one of another version would be offered again and again
        match release.version.is_of(&shortly(|| fs::read(to))?) {
            true => Ok(()),
            false => Err(Failed::Damaged("it is of another version".to_owned())),
        }
    });
    if done.is_err()
        && let Err(e) = clear(aside)
    {
        log::warn!("{}: {e}", aside.display());
    }
    done
}

pub(crate) fn clear(folder: &Path) -> io::Result<()> {
    match shortly(|| fs::remove_dir_all(folder)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// Moves a folder that was written a moment ago. All its files could be written, so what stands in the way is another program.
fn moved(from: &Path, to: &Path, stop: &AtomicBool) -> Result<(), Failed> {
    let done = patiently(LONG, stop, || fs::rename(from, to));
    if stop.load(Ordering::Relaxed) && done.is_err() {
        return Err(Failed::Stopped);
    }
    done.map_err(|e| match e.kind() {
        io::ErrorKind::PermissionDenied => Failed::Held(e),
        _ => Failed::System(e),
    })
}

/// The folder in `aside` with the version, whole and compared.
fn unpacked(
    release: &Release,
    source: &Source<'_>,
    aside: &Path,
    stop: &AtomicBool,
    tell: &dyn Fn(u8),
) -> Result<PathBuf, Failed> {
    // the other half is the unpacking
    let mut way = Way::new(stop, tell, release.size.saturating_mul(2));
    let archive = take(release, source, &aside.join("archive.zip"), &mut way)?;

    let mut zip = ZipArchive::new(BufReader::new(File::open(&archive)?))?;
    // of two entries with one name only the last would be seen
    if zip.has_duplicate_names() {
        return Err(Failed::Damaged("two entries of one name".to_owned()));
    }
    let folder = aside.join("version");
    fs::create_dir(&folder)?;
    let inside: u64 = (0..zip.len())
        .map(|at| zip.by_index_raw(at).map(|file| file.size()))
        .sum::<Result<u64, _>>()?;
    // half of the way is behind, whatever the files take unpacked
    way.done = inside.max(1);
    way.all = 2 * inside.max(1);
    for at in 0..zip.len() {
        let mut file = zip.by_index(at)?;
        let name = file.name()?.trim_end_matches('/').to_owned();
        if !is_inside(&name) {
            return Err(Failed::Damaged(format!("{name:?} leads out of the folder")));
        }
        let place = folder.join(&name);
        if file.is_dir() {
            fs::create_dir_all(place)?;
            continue;
        }
        if !file.is_file() {
            return Err(Failed::Damaged(format!("{name:?} is no file")));
        }
        fs::create_dir_all(place.parent().unwrap_or(&folder))?;
        // names that differ only in their capitals are one file on Windows
        let mut out = File::create_new(&place).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => Failed::Damaged(format!("{name:?} is there twice")),
            _ => Failed::System(e),
        })?;
        pour(&mut file, &mut out, &mut way, |_| ())?;
        out.sync_all()?;
    }
    check(release, &folder, |name| zip.index_for_name(name).is_some())?;
    Ok(folder)
}

/// The file of a version, whole and compared, in the launcher's own folder: at `to`, or where it was brought from the internet.
fn take(
    release: &Release,
    source: &Source<'_>,
    to: &Path,
    way: &mut Way<'_>,
) -> Result<PathBuf, Failed> {
    match source {
        Source::Folder(folder) => {
            copy(release, &folder.join(&release.archive), to, way)?;
            Ok(to.to_owned())
        }
        Source::Web {
            web,
            address,
            parts,
        } => {
            let part = part(parts, release);
            let address = format!("{address}{}", release.archive);
            web.bring(&address, release, &part, way)?;
            Ok(part)
        }
    }
}

/// By its sum and not by its name: a part of one file is never gone on with as another.
fn part(parts: &Path, release: &Release) -> PathBuf {
    parts.join(release.sha256.to_ascii_lowercase())
}

/// The archive, copied to the launcher's own folder and compared on the way: what is unpacked is what was compared.
fn copy(release: &Release, from: &Path, to: &Path, way: &mut Way<'_>) -> Result<(), Failed> {
    let mut from = shortly(|| File::open(from)).map_err(Failed::Unread)?;
    let size = from.metadata().map_err(Failed::Unread)?.len();
    if size != release.size {
        let wanted = release.size;
        return Err(Failed::Damaged(format!("{size} bytes and not {wanted}")));
    }
    let mut sum = Sha256::new();
    pour(&mut from, &mut File::create(to)?, way, |bytes| {
        sum.update(bytes);
    })?;
    let sum = hex(&sum.finalize());
    if !sum.eq_ignore_ascii_case(&release.sha256) {
        return Err(Failed::Damaged(format!("SHA-256 is {sum}")));
    }
    Ok(())
}

/// Is this the archive the list tells of?
pub(crate) fn is_whole(archive: &Path, release: &Release) -> bool {
    let sum = || -> io::Result<String> {
        let (mut from, mut sum) = (shortly(|| File::open(archive))?, Sha256::new());
        let mut part = vec![0; 256 * 1024];
        loop {
            match from.read(&mut part)? {
                0 => break Ok(hex(&sum.finalize())),
                read => sum.update(&part[..read]),
            }
        }
    };
    archive.metadata().is_ok_and(|it| it.len() == release.size)
        && sum().is_ok_and(|sum| sum.eq_ignore_ascii_case(&release.sha256))
}

pub(crate) use launcher_core::signed::hex;

pub(crate) fn pour(
    from: &mut impl Read,
    to: &mut impl Write,
    way: &mut Way<'_>,
    mut seen: impl FnMut(&[u8]),
) -> Result<(), Failed> {
    let mut part = vec![0; 256 * 1024];
    loop {
        let read = match from.read(&mut part) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) if is_of_the_file(&e) => return Err(Failed::Damaged(e.to_string())),
            Err(e) => return Err(Failed::Unread(e)),
        };
        seen(&part[..read]);
        to.write_all(&part[..read])?;
        way.on(read as u64)?;
    }
}

/// Is it the version the list tells of, and can it be started? What is in the archive and not on the disk was taken away since: by the
/// antivirus, as a rule.
fn check(release: &Release, folder: &Path, has: impl Fn(&str) -> bool) -> Result<(), Failed> {
    let lacks = |name: &str, e: io::Error| match e.kind() {
        io::ErrorKind::NotFound if !has(name) => Failed::Damaged(format!("no {name}")),
        io::ErrorKind::InvalidData => Failed::Damaged(format!("{name}: {e}")),
        _ => Failed::System(e),
    };
    let about = shortly(|| fs::read_to_string(folder.join("game.toml")));
    let build = Build::read(&about.map_err(|e| lacks("game.toml", e))?).map_err(Failed::Damaged)?;
    if build.version != release.version {
        return Err(Failed::Damaged(format!("it is {}", build.version)));
    }
    let exe = &build.run.exe;
    if !is_inside(exe) {
        return Err(Failed::Damaged(format!("{exe:?} is not in it")));
    }
    let file = shortly(|| fs::metadata(folder.join(exe))).map_err(|e| lacks(exe, e))?;
    match file.is_file() {
        true => Ok(()),
        false => Err(Failed::Damaged(format!("{exe:?} is no program"))),
    }
}
