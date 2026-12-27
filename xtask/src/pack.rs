//! A version of the game as it will be given out: an archive, and a word about it in the list `versions.toml` beside it. They are put
//! where the launcher in dist/ looks for new versions. Not to be given out yet: like that of `dist`, the build names the folders with
//! the enlarged pictures of this computer.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use launcher_core::build::Version;
use launcher_core::port::News;
use launcher_core::release::{Release, Releases, is_inside};
use sha2::{Digest as _, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::{Done, dist};

pub fn make(root: &Path, version: &str, game: Option<PathBuf>) -> Done {
    let version: Version = version.parse()?;
    let place = root.join("dist/home/releases/arcanum");
    let list = place.join("versions.toml");
    let mut releases = match fs::read_to_string(&list) {
        Ok(text) => Releases::read(&text)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Releases::default(),
        Err(e) => return Err(format!("{}: {e}", list.display())),
    };
    raised(version, &releases)?;

    let exe = game.unwrap_or_else(|| root.join(dist::GAME));
    let folder = root.join("target/pack");
    let _ = fs::remove_dir_all(&folder);
    let build = dist::lay_out(root, &exe, version, &folder)?;
    fs::create_dir_all(&place).map_err(|e| format!("{}: {e}", place.display()))?;
    let archive = format!("arcanum-{version}.zip");
    zip(&folder, &place.join(&archive)).map_err(|e| format!("{archive}: {e}"))?;
    let bytes = fs::read(place.join(&archive)).map_err(|e| format!("{archive}: {e}"))?;
    let sum = Sha256::digest(&bytes);
    let news = fs::read_to_string(root.join("ports/arcanum/news.toml"));
    let news = News::read(&news.map_err(|e| e.to_string())?)?;
    releases.all.insert(
        0,
        Release {
            version,
            built: build.built,
            archive,
            size: bytes.len() as u64,
            sha256: sum.iter().map(|b| format!("{b:02x}")).collect(),
            launcher: None,
            news: news.into_iter().next(),
        },
    );
    // the archive first: a list that tells of what is not there yet would be a lie
    let aside = list.with_extension("new");
    fs::write(&aside, releases.write()?).map_err(|e| format!("{}: {e}", aside.display()))?;
    fs::rename(&aside, &list).map_err(|e| format!("{}: {e}", list.display()))?;
    println!("{}: Arcanum {version}", list.display());
    let games = root.join("dist/home/games/arcanum");
    if let Some(here) = dist::not_older_than(version, &games) {
        println!(
            "but the launcher will not offer it: {} is there",
            here.display()
        );
    }
    Ok(())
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
