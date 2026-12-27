//! A version of the game as it will be given out: an archive, and a word about it in the list `versions.toml` beside it. They are put
//! where the launcher in dist/ looks for new versions. Not to be given out yet: like that of `dist`, the build names the folders with
//! the enlarged pictures of this computer.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use launcher_core::OWN;
use launcher_core::build::Version;
use launcher_core::port::News;
use launcher_core::release::{Release, Releases, is_inside};
use launcher_core::signed;
use sha2::{Digest as _, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::{Done, dist};

pub fn make(root: &Path, version: &str, game: Option<PathBuf>) -> Done {
    let version: Version = version.parse()?;
    let place = root.join("dist/home/releases/arcanum");
    raised(version, &list_in(&place)?)?;

    let exe = game.unwrap_or_else(|| root.join(dist::GAME));
    let folder = root.join("target/pack");
    let _ = fs::remove_dir_all(&folder);
    let build = dist::lay_out(root, &exe, version, &folder)?;
    fs::create_dir_all(&place).map_err(|e| format!("{}: {e}", place.display()))?;
    let archive = format!("arcanum-{version}.zip");
    zip(&folder, &place.join(&archive)).map_err(|e| format!("{archive}: {e}"))?;
    let news = fs::read_to_string(root.join("ports/arcanum/news.toml"));
    let news = News::read(&news.map_err(|e| e.to_string())?)?;
    tell_of(
        &place,
        version,
        build.built,
        archive,
        news.into_iter().next(),
    )?;
    println!("{}: Arcanum {version}", place.join(LIST).display());
    let games = root.join("dist/home/games/arcanum");
    if let Some(here) = dist::not_older_than(version, &games) {
        println!(
            "but the launcher will not offer it: {} is there",
            here.display()
        );
    }
    Ok(())
}

const LIST: &str = "versions.toml";

/// The launcher as that version, where the one in dist/ looks for a newer one; without a version it is that of the sources. It is the
/// same file that installs it.
pub fn launcher(root: &Path, version: Option<&str>) -> Done {
    let place = root.join("dist/home/releases").join(OWN);
    let version = match version {
        Some(version) => version.parse()?,
        None => dist::own_version(root)?,
    };
    launcher_to(root, version, &place)?;
    println!("{}: launcher {version}", place.join(LIST).display());
    Ok(())
}

/// What is given out of the launcher: the file and the list, alone in `target/release-files`. The tag it is released under names the
/// version of the sources.
pub fn release(root: &Path, tag: Option<&str>) -> Done {
    let version = dist::own_version(root)?;
    if tag.is_some_and(|tag| tag != format!("v{version}")) {
        let tag = tag.unwrap_or_default();
        return Err(format!(
            "the tag is {tag}, but Cargo.toml says {version}: it has to be v{version}"
        ));
    }
    if signed::keys().is_empty() {
        let why = "there is no key yet, so this launcher would never learn of the next one: cargo xtask key";
        match tag {
            Some(_) => return Err(why.to_owned()),
            None => println!("not to be given out: {why}"),
        }
    }
    let place = root.join("target/release-files");
    if let Err(e) = fs::remove_dir_all(&place)
        && e.kind() != io::ErrorKind::NotFound
    {
        return Err(format!("{}: {e}", place.display()));
    }
    launcher_to(root, version, &place)?;
    println!("{}: launcher {version}", place.display());
    Ok(())
}

pub fn launcher_to(root: &Path, version: Version, place: &Path) -> Done {
    raised(version, &list_in(place)?)?;
    dist::release_as(Some(version), &["build"], &[])?;
    let program = root.join("target/release/launcher.exe");
    dist::says_nothing_of_this_computer(&program)?;
    let bytes = fs::read(&program).map_err(|e| format!("{}: {e}", program.display()))?;
    if !version.is_of(&bytes) {
        return Err(format!("{}: it is not {version}", program.display()));
    }
    let name = dist::file_name(version);
    fs::create_dir_all(place).map_err(|e| format!("{}: {e}", place.display()))?;
    fs::write(place.join(&name), &bytes).map_err(|e| format!("{name}: {e}"))?;
    tell_of(place, version, Some(dist::day_of(&program)?), name, None)
}

fn list_in(place: &Path) -> Result<Releases, String> {
    let list = place.join(LIST);
    match fs::read_to_string(&list) {
        Ok(text) => Releases::read(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Releases::default()),
        Err(e) => Err(format!("{}: {e}", list.display())),
    }
}

/// Adds a version to the list. Its file is there already: a list that tells of what is not there yet would be a lie.
fn tell_of(
    place: &Path,
    version: Version,
    built: Option<String>,
    archive: String,
    news: Option<News>,
) -> Done {
    let bytes = fs::read(place.join(&archive)).map_err(|e| format!("{archive}: {e}"))?;
    let release = Release {
        version,
        built,
        size: bytes.len() as u64,
        sha256: (Sha256::digest(&bytes).iter())
            .map(|b| format!("{b:02x}"))
            .collect(),
        archive,
        launcher: None,
        news,
    };
    let mut releases = list_in(place)?;
    releases.all.insert(0, release);
    let (list, aside) = (place.join(LIST), place.join("versions.new"));
    fs::write(&aside, releases.write()?).map_err(|e| format!("{}: {e}", aside.display()))?;
    fs::rename(&aside, &list).map_err(|e| format!("{}: {e}", list.display()))
}

/// Only the version says that something is newer, so each one is higher than all before it.
fn raised(version: Version, releases: &Releases) -> Done {
    match releases.newest() {
        Some(last) if last.version >= version => Err(format!(
            "{version} is not newer than {}, which is in the list already",
            last.version
        )),
        _ => Ok(()),
    }
}

fn zip(folder: &Path, archive: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut zip = ZipWriter::new(File::create(archive)?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut folders = vec![folder.to_owned()];
    while let Some(here) = folders.pop() {
        for entry in fs::read_dir(here)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let parts = path.strip_prefix(folder)?.iter();
            let parts: Vec<_> = parts.map(|part| part.to_string_lossy()).collect();
            let name = parts.join("/");
            // the launcher of the player would refuse the whole archive
            if !is_inside(&name) {
                return Err(format!("{name:?} is no name for a file on every Windows").into());
            }
            zip.start_file(name, options)?;
            io::copy(&mut File::open(&path)?, &mut zip)?;
        }
    }
    zip.finish()?.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_given_out_once() {
        let version = |text: &str| -> Version { text.parse().unwrap() };
        let release = Release {
            version: version("0.2.0"),
            built: None,
            archive: "a.zip".to_owned(),
            size: 1,
            sha256: String::new(),
            launcher: None,
            news: None,
        };
        let releases = Releases { all: vec![release] };
        assert!(raised(version("0.2.1"), &releases).is_ok());
        assert!(raised(version("0.2.0"), &releases).is_err());
        assert!(raised(version("0.1.9"), &releases).is_err());
        assert!(raised(version("0.0.1"), &Releases::default()).is_ok());
    }
}
