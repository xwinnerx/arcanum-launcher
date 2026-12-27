//! What is large in the game and seldom changes, in archives of its own: the enlarged pictures, the movies, the program that plays them.
//! An archive is made anew only when something in it has changed, and the same files always give the same archive: the players do not
//! bring it again with every version.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read as _, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use launcher_core::release::{Piece, is_inside};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::Done;

const PICTURES: &str = "../arcanum/hd-assets";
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

/// All there is on this computer.
pub fn find(root: &Path) -> Result<Parts, String> {
    let mut parts = Parts::default();
    let pictures = root.join(PICTURES);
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
        let words = root.join("licences");
        for (from, name) in [
            (player.join("LICENSE.txt"), "LICENSE.txt"),
            (words.join("GPL-3.0.txt"), "GPL-3.0.txt"),
            (words.join("ffmpeg.txt"), "README.txt"),
        ] {
            files.push((from, format!("player/{name}")));
        }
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

impl Parts {
    fn add(&mut self, pack: &'static str, files: Files) {
        for (file, name) in files {
            match name.ends_with(".txt") {
                true => self.lists.push((file, name)),
                false => self.packs.entry(pack).or_default().push((file, name)),
            }
        }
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
            if fs::metadata(&to).is_ok_and(|it| it.len() == piece.size) {
                continue;
            }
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
    let is_there = |made: &Made| {
        let archive = fs::metadata(kept.join(&made.piece.archive));
        made.print == print && archive.is_ok_and(|it| it.len() == made.piece.size)
    };
    if let Some(made) = before.filter(is_there) {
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
        archive,
        size,
        sha256,
    };
    let made = Made { print, piece };
    let text = toml::to_string(&made).map_err(|e| e.to_string())?;
    fs::write(&about, text).map_err(|e| format!("{}: {e}", about.display()))?;
    println!(
        "{}: {} files, {size} bytes",
        made.piece.archive,
        files.len()
    );
    Ok(made.piece)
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

/// The order and the times in it do not depend on this computer.
pub fn zip(files: &Files, archive: &Path) -> Result<(), Box<dyn std::error::Error>> {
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
        let options = SimpleFileOptions::DEFAULT.compression_method(how);
        zip.start_file(name.as_str(), options)?;
        io::copy(&mut File::open(file)?, &mut zip)?;
    }
    let mut out = zip.finish()?;
    out.flush()?;
    out.rewind()?;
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
        // it is not made anew: what lies there is taken as it is
        fs::write(kept.join(&first.archive), vec![0; first.size as usize]).unwrap();
        assert_eq!(made("test", files.clone(), &kept).unwrap(), first);
        // and made anew it is the same, in whatever order the disk gives the files
        fs::remove_file(kept.join(&first.archive)).unwrap();
        let turned = files.iter().rev().cloned().collect();
        assert_eq!(made("test", turned, &kept).unwrap(), first);
        fs::write(folder.join("b.art"), "another").unwrap();
        assert_ne!(made("test", files, &kept).unwrap().sha256, first.sha256);
        fs::remove_dir_all(folder).unwrap();
    }
}
