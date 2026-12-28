//! A version from its archive to the disk. It is brought, compared with what the list says of it, unpacked aside and moved into its place
//! whole: a launcher stopped halfway, or a damaged archive, leaves the versions there are as they were.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use launcher_core::build::Build;
use launcher_core::card::NotLoaded;
use launcher_core::model::Why;
use launcher_core::release::{Piece, Release, is_inside};
use launcher_platform::{HERE, has_room, run, system};
use sha2::{Digest as _, Sha256};
use zip::ZipArchive;
use zip::result::ZipError;

use crate::packs::{self, Here, LISTS, List};
use crate::patience::{LONG, SHORT, patiently, shortly};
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
        /// This folder may have it all the same: it came with another version, or with the file that installed the launcher.
        beside: PathBuf,
    },
}

impl Source<'_> {
    /// How long it takes to bring a byte of that file, when to unpack it takes 1.
    fn pace(&self, piece: &Piece) -> u64 {
        match self {
            Source::Web { beside, .. } if !lies_in(beside, piece) => 10,
            _ => 1,
        }
    }

    /// Brings an archive, whole and compared, into the launcher's own folder: to `to`, or where what comes from the internet is kept.
    fn take(&self, piece: &Piece, to: &Path, way: &mut Way<'_>) -> Result<PathBuf, Failed> {
        let folder = match self {
            Source::Folder(folder) => folder,
            Source::Web { beside, .. } if lies_in(beside, piece) => beside,
            Source::Web { .. } => return self.bring(piece, way),
        };
        let done = way.done;
        match linked(piece, &folder.join(&piece.archive), to, way) {
            Err(e @ (Failed::Damaged(_) | Failed::Unread(_)))
                if matches!(self, Source::Web { .. }) =>
            {
                log::warn!("{}: {e}; it is brought", piece.archive);
                way.done = done;
                self.bring(piece, way)
            }
            Err(Failed::Unread(e)) if e.kind() == io::ErrorKind::NotFound => Err(Failed::Missing),
            done => done.map(|()| to.to_owned()),
        }
    }

    /// The file from the internet, or that of the folder.
    fn bring(&self, piece: &Piece, way: &mut Way<'_>) -> Result<PathBuf, Failed> {
        match self {
            Source::Folder(folder) => Ok(folder.join(&piece.archive)),
            Source::Web {
                web,
                address,
                parts,
                ..
            } => {
                let part = part(parts, piece);
                let address = format!("{address}{}", piece.archive);
                web.bring(&address, piece, &part, way)?;
                Ok(part)
            }
        }
    }

    /// How many bytes of that file are not on the disk yet and will be.
    pub(crate) fn rest(&self, piece: &Piece, can_link: bool) -> u64 {
        match self {
            Source::Web { parts, beside, .. } if !lies_in(beside, piece) => {
                let have = part(parts, piece).metadata().map_or(0, |it| it.len());
                piece.size.saturating_sub(have)
            }
            // it is copied then
            _ if !can_link => piece.size,
            _ => 0,
        }
    }

    /// The file is of no more use.
    fn forget(&self, piece: &Piece) {
        if let Source::Web { parts, .. } = self {
            forget(&part(parts, piece));
        }
    }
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
    /// It is not in the folder any more: it came with the setup file.
    Missing,
    /// It was written, and is gone: the antivirus has taken it, as a rule.
    TakenAway(String),
    /// So many bytes have to be free.
    NoRoom(u64),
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
            Failed::Missing => Some(NotLoaded::Missing),
            Failed::TakenAway(_) => Some(NotLoaded::System(Why::Blocked)),
            Failed::NoRoom(bytes) => Some(NotLoaded::NoRoom(*bytes)),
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
            Failed::Missing => f.write_str("it is not in the folder any more"),
            Failed::TakenAway(name) => write!(f, "{name} was taken away since"),
            Failed::NoRoom(bytes) => write!(f, "{bytes} bytes have to be free"),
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
    /// Where this stretch of the way begins and ends, in per cent.
    from: u8,
    to: u8,
    told: u8,
}

impl<'a> Way<'a> {
    pub(crate) fn new(stop: &'a AtomicBool, tell: &'a dyn Fn(u8), all: u64) -> Way<'a> {
        Way::up_to(100, stop, tell, all)
    }

    /// The first stretch of a way, up to so many per cent.
    fn up_to(to: u8, stop: &'a AtomicBool, tell: &'a dyn Fn(u8), all: u64) -> Way<'a> {
        Way {
            stop,
            tell,
            done: 0,
            all,
            from: 0,
            to,
            told: 0,
        }
    }

    /// The rest of it.
    fn rest(&mut self, all: u64) {
        (self.from, self.to) = (self.to, 100);
        (self.done, self.all) = (0, all);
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
        let long = u128::from(self.to - self.from);
        let gone = u128::from(self.done.min(self.all)) * long / u128::from(self.all.max(1));
        let percent = self.from + gone as u8;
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
    let done = unpacked(release, source, versions, aside, stop, tell).and_then(|folder| {
        // stopped at the last moment is stopped too
        if stop.load(Ordering::Relaxed) {
            return Err(Failed::Stopped);
        }
        fs::create_dir_all(versions)?;
        put(&folder, versions, &release.version.to_string(), aside, stop)
    });
    if let Err(e) = clear(aside) {
        log::warn!("{}: {e}", aside.display());
    }
    // whole as they are, they are not brought again when the disk was full or the player stopped it
    if done.is_ok() {
        source.forget(&release.own());
        release.packs.iter().for_each(|pack| source.forget(pack));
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
        let program = release.own();
        if is_whole(to, &program) {
            return Ok(());
        }
        clear(aside)?;
        fs::create_dir_all(aside)?;
        let never = AtomicBool::new(false);
        let mut way = Way::new(&never, tell, release.size);
        let file = source.bring(&program, &mut way)?;
        match source {
            Source::Folder(_) => copy(&program, &file, to, &mut way),
            Source::Web { .. } => Ok(shortly(|| fs::rename(&file, to))?),
        }
    };
    let done = brought().and_then(|()| {
        // one of another version would be offered again and again
        match release.version.is_of(&shortly(|| fs::read(to))?, HERE) {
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
    cleared(folder, SHORT)
}

/// The same, waiting so long for who holds something in it.
pub(crate) fn cleared(folder: &Path, long: Duration) -> io::Result<()> {
    let never = AtomicBool::new(false);
    match patiently(long, &never, || fs::remove_dir_all(folder)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// After the name of a version: its folder from before, while a new one is put into its place.
pub(crate) const BEFORE: &str = ".before";

/// Puts a version into its place. What is there is no whole version, for a whole one is not installed again, but it may have the only copy
/// of a pack: until the new one is there it lies beside, where `packs::find` sees it. Then it goes to `aside`, where nothing stays; when
/// the new one does not come, it comes back. What a launcher closed meanwhile leaves of it, the next one puts right: see `sweep`.
pub(crate) fn put(
    folder: &Path,
    versions: &Path,
    name: &str,
    aside: &Path,
    stop: &AtomicBool,
) -> Result<(), Failed> {
    let (place, before) = (
        versions.join(name),
        versions.join(format!("{name}{BEFORE}")),
    );
    if place.exists() {
        clear(&before)?;
        moved(&place, &before, stop)?;
    }
    let done = moved(folder, &place, stop);
    let after = match &done {
        Ok(()) if before.exists() => shortly(|| fs::rename(&before, aside.join("before"))),
        Err(_) if before.exists() => shortly(|| fs::rename(&before, &place)),
        _ => Ok(()),
    };
    if let Err(e) = after {
        log::warn!("{}: {e}", before.display());
    }
    done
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

/// The folder in `aside` with the version, whole and compared. Of its packs only those are brought that no version in `versions` has.
fn unpacked(
    release: &Release,
    source: &Source<'_>,
    versions: &Path,
    aside: &Path,
    stop: &AtomicBool,
    tell: &dyn Fn(u8),
) -> Result<PathBuf, Failed> {
    let own = release.own();
    let (mut here, mut coming): (Vec<(&Piece, Here)>, _) = (vec![], vec![(&own, false)]);
    for pack in &release.packs {
        match packs::find(versions, pack) {
            Some(it) => here.push((pack, it)),
            None => coming.push((pack, true)),
        }
    }

    let all = |sizes: &mut dyn Iterator<Item = u64>| sizes.fold(0, u64::saturating_add);
    let links = LINK * here.iter().map(|(_, it)| it.list.len() as u64).sum::<u64>();
    let size = all(&mut coming.iter().map(|(piece, _)| piece.size));
    let bring = all(&mut (coming.iter()).map(|(it, _)| it.size.saturating_mul(source.pace(it))));
    let can_link = can_link(aside);
    let rest = all(&mut coming.iter().map(|(piece, _)| source.rest(piece, can_link)));
    let shared = match can_link {
        true => 0,
        false => all(&mut here
            .iter()
            .map(|(_, it)| on_disk(it.list.size(), it.list.len()))),
    };
    let out = all(&mut coming.iter().map(|(piece, _)| unpacked_size(piece.size)));
    room(aside, rest.saturating_add(out).saturating_add(shared))?;
    let whole = u128::from(bring) + u128::from(size) + u128::from(links);
    let share = (u128::from(bring) * 100 / whole.max(1)).clamp(10, 90);
    let mut way = Way::up_to(share as u8, stop, tell, size);
    let mut archives = vec![];
    for (n, (piece, is_pack)) in coming.into_iter().enumerate() {
        let archive = source.take(piece, &aside.join(format!("{n}.zip")), &mut way)?;
        archives.push((piece, is_pack, archive));
    }

    let folder = aside.join("version");
    fs::create_dir(&folder)?;
    // of what is wrong nothing can be used; the others are as they should be
    let spoiled = |piece: &Piece, e: Failed| {
        if matches!(e, Failed::Damaged(_)) {
            source.forget(piece);
        }
        e
    };
    let (mut zips, mut inside) = (vec![], 0);
    for (piece, is_pack, archive) in &archives {
        let (zip, size) = opened(archive).map_err(|e| spoiled(piece, e))?;
        zips.push((*piece, *is_pack, zip));
        inside += size;
    }
    // now it is known how much comes out
    let files = zips.iter().map(|(_, _, zip)| zip.len()).sum();
    room(&folder, on_disk(inside, files).saturating_add(shared))?;
    way.rest(inside.saturating_add(links));
    let mut lists = vec![];
    for (piece, is_pack, mut zip) in zips {
        let list = poured(&mut zip, &folder, &mut way).map_err(|e| spoiled(piece, e))?;
        if is_pack {
            list.write(&folder, piece)?;
        }
        lists.push(list);
    }
    for (pack, it) in &here {
        it.share(pack, &folder, || way.on(LINK))?;
    }
    let had = |name: &str| {
        let mut lists = lists.iter().chain(here.iter().map(|(_, it)| &it.list));
        lists.any(|list| list.has(name))
    };
    check(release, &folder, had).map_err(|e| spoiled(&own, e))?;
    Ok(folder)
}

/// How much comes out of an archive, about: the list does not tell it. Of Arcanum a small one is a program, and is taken to give 2.7 times
/// as much; a large one is pictures, and is taken to give 1.27 times.
fn unpacked_size(size: u64) -> u64 {
    const LARGE: u64 = 100 * 1024 * 1024;
    match size < LARGE {
        true => size.saturating_mul(27) / 10,
        false => size / 100 * 127,
    }
}

/// What files take on a disk, about: the last piece of a file is seldom full, so a whole piece more is counted for each.
fn on_disk(bytes: u64, files: usize) -> u64 {
    const PIECE: u64 = 4096;
    bytes.saturating_add(files as u64 * PIECE)
}

/// Can a file have two names on the disk of this folder?
pub(crate) fn can_link(folder: &Path) -> bool {
    let (one, two) = (folder.join("one"), folder.join("two"));
    let done = File::create(&one).and_then(|_| fs::hard_link(&one, &two));
    for file in [one, two] {
        let _ = fs::remove_file(file);
    }
    done.is_ok()
}

/// Better now than after an hour. When it cannot be asked, it is seen when the disk is full.
fn room(folder: &Path, bytes: u64) -> Result<(), Failed> {
    match has_room(folder, bytes) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Failed::NoRoom(bytes)),
        Err(e) => {
            log::warn!("{}: the room is not known: {e}", folder.display());
            Ok(())
        }
    }
}

/// To give a file a second name takes as long as to unpack so many bytes.
const LINK: u64 = 64 * 1024;

type Zip = ZipArchive<BufReader<File>>;

/// An archive, and how much is in it.
fn opened(archive: &Path) -> Result<(Zip, u64), Failed> {
    let mut zip = ZipArchive::new(BufReader::new(File::open(archive)?))?;
    // of two entries with one name only the last would be seen
    if zip.has_duplicate_names() {
        return Err(Failed::Damaged("two entries of one name".to_owned()));
    }
    let inside = (0..zip.len())
        .map(|at| zip.by_index_raw(at).map(|file| file.size()))
        .sum::<Result<u64, _>>()?;
    Ok((zip, inside))
}

/// Unpacks an archive into a folder, in which there may be others already. The list is of what came out of it.
fn poured(zip: &mut Zip, folder: &Path, way: &mut Way<'_>) -> Result<List, Failed> {
    let mut list = List::default();
    for at in 0..zip.len() {
        let mut file = zip.by_index(at)?;
        let name = file.name()?.trim_end_matches('/').to_owned();
        if !is_inside(&name) {
            return Err(Failed::Damaged(format!("{name:?} leads out of the folder")));
        }
        let first = name.split('/').next().unwrap_or_default();
        if first.eq_ignore_ascii_case(LISTS) {
            return Err(Failed::Damaged(format!("{name:?} is the launcher's own")));
        }
        let place = folder.join(&name);
        if file.is_dir() {
            fs::create_dir_all(place)?;
            continue;
        }
        if !file.is_file() {
            return Err(Failed::Damaged(format!("{name:?} is no file")));
        }
        fs::create_dir_all(place.parent().unwrap_or(folder))?;
        let mut out = packs::new(&place, &name)?;
        let mut size = 0;
        pour(&mut file, &mut out, way, |bytes| size += bytes.len() as u64)?;
        out.sync_all()?;
        if file.unix_mode().is_some_and(|mode| mode & 0o111 != 0) {
            run::may_run(&place)?;
        }
        list.add(size, name);
    }
    Ok(list)
}

/// Is there a file of that name and length in the folder? Its sum is looked at when it is taken.
pub(crate) fn lies_in(folder: &Path, piece: &Piece) -> bool {
    (folder.join(&piece.archive).metadata()).is_ok_and(|it| it.is_file() && it.len() == piece.size)
}

/// By its sum and not by its name: a part of one file is never gone on with as another.
fn part(parts: &Path, piece: &Piece) -> PathBuf {
    parts.join(piece.sha256.to_ascii_lowercase())
}

/// The archive in the launcher's own folder, compared there. It is the same file under another name, which takes no room; only where that
/// cannot be, it is copied.
fn linked(piece: &Piece, from: &Path, to: &Path, way: &mut Way<'_>) -> Result<(), Failed> {
    match fs::hard_link(from, to) {
        Ok(()) => compared(piece, to, &mut io::sink(), way),
        Err(_) => copy(piece, from, to, way),
    }
}

/// A file copied to the launcher's own folder and compared on the way.
fn copy(piece: &Piece, from: &Path, to: &Path, way: &mut Way<'_>) -> Result<(), Failed> {
    // what is there may be another name of a file that is not the launcher's
    let _ = fs::remove_file(to);
    compared(piece, from, &mut File::create(to)?, way)
}

fn compared(
    piece: &Piece,
    from: &Path,
    to: &mut impl Write,
    way: &mut Way<'_>,
) -> Result<(), Failed> {
    let mut from = shortly(|| File::open(from)).map_err(Failed::Unread)?;
    let size = from.metadata().map_err(Failed::Unread)?.len();
    if size != piece.size {
        let wanted = piece.size;
        return Err(Failed::Damaged(format!("{size} bytes and not {wanted}")));
    }
    let mut sum = Sha256::new();
    pour(&mut from, to, way, |bytes| sum.update(bytes))?;
    let sum = hex(&sum.finalize());
    if !sum.eq_ignore_ascii_case(&piece.sha256) {
        return Err(Failed::Damaged(format!("SHA-256 is {sum}")));
    }
    Ok(())
}

/// Is this the file the list tells of?
pub(crate) fn is_whole(archive: &Path, piece: &Piece) -> bool {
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
    archive.metadata().is_ok_and(|it| it.len() == piece.size)
        && sum().is_ok_and(|sum| sum.eq_ignore_ascii_case(&piece.sha256))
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
pub(crate) fn check(
    release: &Release,
    folder: &Path,
    has: impl Fn(&str) -> bool,
) -> Result<(), Failed> {
    let lacks = |name: &str, e: io::Error| match e.kind() {
        io::ErrorKind::NotFound if !has(name) => Failed::Damaged(format!("no {name}")),
        io::ErrorKind::NotFound => Failed::TakenAway(name.to_owned()),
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
    if !file.is_file() {
        return Err(Failed::Damaged(format!("{exe:?} is no program")));
    }
    // an archive that was made in Windows may not say that this file is a program
    run::may_run(&folder.join(exe))?;
    // without its pictures it would start, and look as if they had never been
    match release.packs.len() < build.packs {
        true => Err(Failed::Damaged(format!(
            "the list names {} packs of {}",
            release.packs.len(),
            build.packs
        ))),
        false => Ok(()),
    }
}
