//! What is large in the game or may be taken back, in archives of its own: the enlarged pictures, the movies, the program that plays them,
//! the Russian language.
//! An archive is made anew only when something in it has changed, and the same files always give the same archive: the players do not
//! bring it again with every version.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use launcher_core::release::{Piece, is_inside};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::game::Game;
use crate::{Done, dist, language};

/// `ffmpeg` as it is unpacked: a build under the LGPL, whose libraries are files of their own. It is not kept in the project.
const PLAYER: &str = "ext/ffmpeg";
/// GitHub takes no larger file into a release.
const LARGEST: u64 = 2 * 1024 * 1024 * 1024 - 1;

/// Each file with the name it has in the folder of a version.
pub type Files = Vec<(PathBuf, String)>;

#[derive(Default)]
pub struct Parts {
    /// By the names of their archives.
    packs: BTreeMap<&'static str, Files>,
    /// Lists of what the pictures were made of: they are small, and go with the program.
    pub lists: Files,
    /// What tells the game where all of it is.
    pub env: BTreeMap<String, String>,
}

/// All there is on this computer, and the language made for this very build of the game.
pub fn find(root: &Path, game: &Game) -> Result<Parts, String> {
    let mut parts = Parts::default();
    let russian = language::make(root, game)?;
    parts.packs.insert("russian", russian);
    let pictures = root.join(dist::PICTURES);
    let mut windows = vec![];
    walk(&pictures.join("art"), "hd/art", &mut windows)?;
    parts.add("windows", windows);
    for folder in folders(&pictures.join("world"))? {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        // people and beasts are two thirds of the world
        let pack = match &*name {
            "critter" => "people",
            "monster" | "unique_npc" => "creatures",
            _ => "places",
        };
        let mut files = vec![];
        walk(&folder, &format!("hd/world/{name}"), &mut files)?;
        parts.add(pack, files);
    }
    let made_of = pictures.join("world/made-of.txt");
    parts
        .lists
        .push((made_of, "hd/world/made-of.txt".to_owned()));
    let mut env = vec![
        ("ARC_HD_ART", "{app}/hd/art"),
        ("ARC_HD_WORLD", "{app}/hd/world"),
        ("ARC_HD_MOVIES", ""),
        language::PLACE,
    ];

    let player = root.join(PLAYER);
    if player.join("bin/ffmpeg.exe").is_file() {
        for folder in ["community", "own"] {
            let mut movies = vec![];
            walk(
                &pictures.join("movies").join(folder),
                "hd/movies",
                &mut movies,
            )?;
            parts.add("movies", movies);
        }
        let mut files = vec![];
        walk(&player.join("bin"), "player/bin", &mut files)?;
        // it only shows movies in a window of its own
        files.retain(|(_, name)| !name.ends_with("/ffplay.exe"));
        files.extend(player_words(root, &player));
        parts.packs.insert("player", files);
        env.retain(|(name, _)| *name != "ARC_HD_MOVIES");
        env.extend([
            ("ARC_HD_MOVIES", "{app}/hd/movies"),
            ("ARC_FFMPEG", "{app}/player/bin/ffmpeg.exe"),
            ("ARC_FFPROBE", "{app}/player/bin/ffprobe.exe"),
        ]);
    } else {
        println!("no {PLAYER}: this version plays no movies where there is no ffmpeg");
    }
    let owned = |(name, value): (&str, &str)| (name.to_owned(), value.to_owned());
    parts.env = env.into_iter().map(owned).collect();
    Ok(parts)
}

/// The licences of what plays the movies, and what is built into it.
fn player_words(root: &Path, player: &Path) -> Files {
    let ours = root.join("licences");
    [
        (player.join("LICENSE.txt"), "LICENSE.txt"),
        (ours.join("GPL-3.0.txt"), "GPL-3.0.txt"),
        (ours.join("ffmpeg.txt"), "README.txt"),
        (ours.join("ffmpeg-libraries.txt"), "LIBRARIES.txt"),
        (ours.join("ffmpeg-licences.txt"), "LICENCES.txt"),
        (ours.join("ffmpeg-rav1e.txt"), "LICENCES-rav1e.txt"),
        (ours.join("ffmpeg-librsvg.txt"), "LICENCES-librsvg.txt"),
    ]
    .map(|(from, name)| (from, format!("player/{name}")))
    .into()
}

impl Parts {
    fn add(&mut self, pack: &'static str, files: Files) {
        for (file, name) in files {
            match name.ends_with(".txt") {
                true => self.lists.push((file, name)),
                false => self.packs.entry(pack).or_default().push((file, name)),
            }
        }
    }

    pub fn count(&self) -> usize {
        self.packs.len()
    }

    /// The files written after that moment: what the pictures were made of is in no history, and unfinished work may be among them.
    pub fn after(&self, moment: SystemTime) -> Vec<&str> {
        let files = self.packs.values().flatten().chain(&self.lists);
        let is_after = |file: &Path| {
            let written = fs::metadata(file).and_then(|it| it.modified());
            written.is_ok_and(|written| written > moment)
        };
        let all = files.filter(|(file, name)| name.starts_with("hd/") && is_after(file));
        all.map(|(_, name)| name.as_str()).collect()
    }

    /// Puts the archives into the folder `place`; what is there already is left as it is.
    pub fn put(self, root: &Path, place: &Path) -> Result<Vec<Piece>, String> {
        let kept = root.join("target/packs");
        fs::create_dir_all(&kept).map_err(|e| format!("{}: {e}", kept.display()))?;
        let made = std::thread::scope(|scope| {
            let threads: Vec<_> = (self.packs.into_iter())
                .map(|(name, files)| {
                    let kept = &kept;
                    scope.spawn(move || made(name, files, kept))
                })
                .collect();
            let all = threads.into_iter().map(|it| it.join().expect("a pack"));
            all.collect::<Result<Vec<_>, String>>()
        })?;
        for piece in &made {
            let (from, to) = (kept.join(&piece.archive), place.join(&piece.archive));
            if is_whole(&to, piece) {
                continue;
            }
            // not written over: it may be a file of another folder too
            let _ = fs::remove_file(&to);
            fs::hard_link(&from, &to)
                .or_else(|_| fs::copy(&from, &to).map(drop))
                .map_err(|e| format!("{}: {e}", to.display()))?;
        }
        Ok(made)
    }
}

/// What an archive was made of, and what came of it.
#[derive(Deserialize, Serialize)]
struct Made {
    print: String,
    piece: Piece,
}

fn made(name: &str, mut files: Files, kept: &Path) -> Result<Piece, String> {
    files.sort_by(|a, b| a.1.cmp(&b.1));
    let print = print(&files)?;
    let about = kept.join(format!("{name}.toml"));
    let before = fs::read_to_string(&about).ok();
    let before = before.and_then(|text| toml::from_str::<Made>(&text).ok());
    let is_there =
        |made: &Made| made.print == print && is_whole(&kept.join(&made.piece.archive), &made.piece);
    if let Some(mut made) = before.filter(is_there) {
        if made.piece.unpacked.is_none() {
            made.piece.unpacked = Some(unpacked(&kept.join(&made.piece.archive))?);
            keep(&about, &made)?;
        }
        return Ok(made.piece);
    }
    let aside = kept.join(format!("{name}.new"));
    zip(&files, &aside).map_err(|e| format!("{name}: {e}"))?;
    let (size, sha256) = sum(&aside).map_err(|e| format!("{name}: {e}"))?;
    if size > LARGEST {
        return Err(format!("{name}: {size} bytes are too many for GitHub"));
    }
    // two versions may be published at once, each with its own
    let archive = format!("arcanum-{name}-{}.zip", &sha256[..8]);
    fs::rename(&aside, kept.join(&archive)).map_err(|e| format!("{archive}: {e}"))?;
    let piece = Piece {
        unpacked: Some(unpacked(&kept.join(&archive))?),
        archive,
        size,
        sha256,
    };
    let made = Made { print, piece };
    keep(&about, &made)?;
    println!(
        "{}: {} files, {size} bytes",
        made.piece.archive,
        files.len()
    );
    Ok(made.piece)
}

fn keep(about: &Path, made: &Made) -> Done {
    let text = toml::to_string(made).map_err(|e| e.to_string())?;
    fs::write(about, text).map_err(|e| format!("{}: {e}", about.display()))
}

/// How much room on a disk is taken by what is in an archive.
pub fn unpacked(archive: &Path) -> Result<u64, String> {
    let say = |e: &dyn std::fmt::Display| format!("{}: {e}", archive.display());
    let file = File::open(archive).map_err(|e| say(&e))?;
    let mut zip = ZipArchive::new(io::BufReader::new(file)).map_err(|e| say(&e))?;
    let mut bytes = 0;
    for at in 0..zip.len() {
        bytes += zip.by_index_raw(at).map_err(|e| say(&e))?.size();
    }
    Ok(launcher_core::release::on_disk(bytes, zip.len()))
}

/// By this it is known that nothing has changed: the names of the files, how long they are and when they were written.
fn print(files: &Files) -> Result<String, String> {
    let mut all = String::new();
    for (file, name) in files {
        let about = fs::metadata(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let written = about.modified().ok();
        let written = written.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
        let written = written.unwrap_or_default().as_millis();
        let _ = writeln!(all, "{name} {} {written}", about.len());
    }
    Ok(launcher_core::signed::hex(&Sha256::digest(all)))
}

/// Is this file what is said of it?
pub fn is_whole(file: &Path, piece: &Piece) -> bool {
    fs::metadata(file).is_ok_and(|it| it.len() == piece.size)
        && sum(file).is_ok_and(|(_, sha256)| sha256 == piece.sha256)
}

/// How long a file is, and its SHA-256.
pub fn sum(file: &Path) -> io::Result<(u64, String)> {
    let (mut from, mut sum, mut size) = (File::open(file)?, Sha256::new(), 0);
    let mut part = vec![0; 1024 * 1024];
    loop {
        match from.read(&mut part)? {
            0 => return Ok((size, launcher_core::signed::hex(&sum.finalize()))),
            read => {
                sum.update(&part[..read]);
                size += read as u64;
            }
        }
    }
}

/// The files stand in it in the order they are given, all with the same time, and nothing in it names the user of this computer.
pub fn zip(files: &Files, archive: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // not written over: it may be a file of another folder too
    let _ = fs::remove_file(archive);
    let mut zip = ZipWriter::new(io::BufWriter::new(File::create(archive)?));
    for (file, name) in files {
        // the launcher of the player would refuse the whole archive
        if !is_inside(name) {
            return Err(format!("{name:?} is no name for a file on every Windows").into());
        }
        // these are as small as they can be
        let how = match name.ends_with(".png") || name.ends_with(".webm") {
            true => CompressionMethod::Stored,
            false => CompressionMethod::Deflated,
        };
        let mut options = SimpleFileOptions::DEFAULT.compression_method(how);
        // a name without a dot is taken for a program of Linux or macOS: the launcher lets it be started when the archive says that it may
        // be
        if !name.rsplit('/').next().unwrap_or(name).contains('.') {
            options = options.unix_permissions(0o755).system(zip::System::Unix);
        }
        zip.start_file(name.as_str(), options)?;
        let bytes = fs::read(file)?;
        dist::say_nothing(name, &bytes)?;
        zip.write_all(&bytes)?;
    }
    // its sum is written down next: what it is of has to be on the disk
    Ok(zip.finish()?.into_inner()?.sync_all()?)
}

/// Does a file that is given out name the user of this computer? Of an archive all that is in it is looked at.
pub fn say_nothing(file: &Path) -> Done {
    let name = file.display().to_string();
    if !name.ends_with(".zip") {
        return dist::says_nothing_of_this_computer(file);
    }
    let say = |e: &dyn std::fmt::Display| format!("{name}: {e}");
    let mut zip = File::open(file)
        .map_err(|e| say(&e))
        .and_then(|file| ZipArchive::new(file).map_err(|e| say(&e)))?;
    for at in 0..zip.len() {
        let mut inside = zip.by_index(at).map_err(|e| say(&e))?;
        let mut bytes = vec![];
        inside.read_to_end(&mut bytes).map_err(|e| say(&e))?;
        dist::say_nothing(&name, &bytes)?;
    }
    Ok(())
}

/// All the files under a folder, each with its name after `to`.
pub fn walk(folder: &Path, to: &str, files: &mut Files) -> Done {
    for path in entries(folder)? {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{to}/{name}");
        match path.is_dir() {
            true => walk(&path, &name, files)?,
            false => files.push((path, name)),
        }
    }
    Ok(())
}

fn folders(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let all = entries(folder)?.into_iter();
    Ok(all.filter(|path| path.is_dir()).collect())
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let say = |e: io::Error| format!("{}: {e}", folder.display());
    let all = fs::read_dir(folder).map_err(say)?;
    all.map(|entry| entry.map(|it| it.path()))
        .collect::<io::Result<_>>()
        .map_err(say)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_in_an_archive_is_told() {
        let folder = std::env::temp_dir().join(format!("xtask-unpacked-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.txt");
        fs::write(&file, "a".repeat(10_000)).unwrap();
        let files = vec![
            (file.clone(), "a.txt".to_owned()),
            (file, "b.txt".to_owned()),
        ];
        let archive = folder.join("a.zip");
        zip(&files, &archive).unwrap();
        assert!(fs::metadata(&archive).unwrap().len() < 1000);
        assert_eq!(unpacked(&archive), Ok(2 * (10_000 + 4096)));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_plays_the_movies_goes_with_the_words_of_its_authors() {
        let root = crate::root();
        let words = player_words(&root, &root.join(PLAYER));
        let names: Vec<_> = words.iter().map(|(_, name)| name.as_str()).collect();
        assert!(names.contains(&"player/LICENSE.txt"));
        assert!(names.contains(&"player/LIBRARIES.txt"));
        // every library of the list has its licence there
        let read = |name: &str| fs::read_to_string(root.join("licences").join(name)).unwrap();
        let licences = read("ffmpeg-licences.txt");
        for line in read("ffmpeg-libraries.txt").lines() {
            if let Some((name, _)) = line.split_once(' ').filter(|_| line.contains("  https:")) {
                let named = licences.contains(&format!("\n{name} ("));
                assert!(named, "{name} is without a licence");
            }
        }
        let ours = words
            .iter()
            .filter(|(from, _)| from.starts_with(root.join("licences")));
        assert!(ours.clone().count() >= 6);
        for (from, _) in ours {
            assert!(from.is_file(), "{} is not there", from.display());
        }
    }

    #[test]
    fn the_same_files_give_the_same_archive_and_it_is_made_once() {
        let folder = std::env::temp_dir().join(format!("launcher-packs-{}", std::process::id()));
        let kept = folder.join("kept");
        fs::create_dir_all(&kept).unwrap();
        let files: Files = (["b.art", "a.png"].into_iter())
            .map(|name| {
                fs::write(folder.join(name), name).unwrap();
                (folder.join(name), format!("hd/{name}"))
            })
            .collect();
        let first = made("test", files.clone(), &kept).unwrap();
        let archive = kept.join(&first.archive);
        let written = || fs::metadata(&archive).unwrap().modified().unwrap();
        let then = written();
        assert_eq!(made("test", files.clone(), &kept).unwrap(), first);
        assert_eq!(written(), then);
        // a damaged one is made anew, and is the same in whatever order the disk gives the files
        fs::write(&archive, vec![0; first.size as usize]).unwrap();
        let turned = files.iter().rev().cloned().collect();
        assert_eq!(made("test", turned, &kept).unwrap(), first);
        assert!(is_whole(&archive, &first));
        fs::write(folder.join("b.art"), "another").unwrap();
        assert_ne!(
            made("test", files.clone(), &kept).unwrap().sha256,
            first.sha256
        );
        // the name of the user of this computer is not given out
        fs::write(folder.join("b.art"), dist::user().unwrap()).unwrap();
        assert!(made("test", files, &kept).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
