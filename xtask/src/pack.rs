//! A version of the game as it is given out: an archive, the packs with its pictures and movies, and a word about them in the list
//! `versions.toml` beside them. They are put where the launcher in dist/ looks for new versions.

use std::fs;
use std::io;
use std::path::Path;

use launcher_core::OWN;
use launcher_core::build::Version;
use launcher_core::port::News;
use launcher_core::release::{Release, Releases, Stock};
use launcher_core::signed;

use crate::{Done, dist, game, packs};

/// The first launcher that knows of packs: an older one would install the game without them.
const KNOWS_PACKS: &str = "0.1.4";

/// The game is built from the last commit of its project.
pub fn make(root: &Path, version: &str) -> Done {
    let version: Version = version.parse()?;
    let place = root.join("dist/home/releases/arcanum");
    let before = list_in(&place)?;
    raised(version, &before)?;

    let game = game::build(root)?;
    let parts = packs::find(root, &game)?;
    let after = parts.after(game.committed);
    if !after.is_empty() {
        println!(
            "pictures newer than that commit go with it, {}:",
            after.len()
        );
        after
            .iter()
            .take(10)
            .for_each(|name| println!("    {name}"));
    }
    let folder = root.join("target/pack");
    let _ = fs::remove_dir_all(&folder);
    let told = (parts.env.clone(), parts.count());
    let build = dist::lay_out(&game.exe, &game.sources, version, told, &folder)?;
    let mut files = parts.lists.clone();
    for name in ["game.toml", "arc-dat.exe", "licences.txt"] {
        files.push((folder.join(name), name.to_owned()));
    }
    fs::create_dir_all(&place).map_err(|e| format!("{}: {e}", place.display()))?;
    let packs = parts.put(root, &place)?;
    let archive = format!("arcanum-{version}.zip");
    packs::zip(&files, &place.join(&archive)).map_err(|e| format!("{archive}: {e}"))?;
    let news = fs::read_to_string(root.join("ports/arcanum/news.toml"));
    let news = News::read(&news.map_err(|e| e.to_string())?)?;
    let release = Release {
        built: build.built,
        launcher: Some(KNOWS_PACKS.parse()?),
        news: news.into_iter().next(),
        packs,
        ..of(&place, version, archive)?
    };
    let all = release.to_bring(&Stock::new());
    // who has the version before brings only what has changed
    let had = before.newest().into_iter().flat_map(|it| &it.packs);
    let had = had.map(|pack| (pack.sha256.clone(), u64::MAX)).collect();
    let update = release.to_bring(&had);
    tell_of(&place, release)?;
    println!(
        "{}: Arcanum {version}, {all} bytes, {update} of them for who has the version before",
        place.join(LIST).display()
    );
    let games = root.join("dist/home/games/arcanum");
    if let Some(here) = dist::not_older_than(version, &games) {
        println!(
            "but the launcher will not offer it: {} is there",
            here.display()
        );
    }
    Ok(())
}

/// The newest version of the list in `from` with its files, alone in `to`.
pub fn newest_to(from: &Path, to: &Path) -> Done {
    let list = list_in(from)?;
    let newest = list.newest().ok_or("no version of the game is packed")?;
    // those packed before the packs were have the folders of this computer in them
    if newest.packs.is_empty() {
        let version = newest.version;
        return Err(format!(
            "{version} is not to be given out: pack a newer one"
        ));
    }
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for piece in [newest.own()].iter().chain(&newest.packs) {
        let (from, to) = (from.join(&piece.archive), to.join(&piece.archive));
        fs::hard_link(&from, &to).or_else(|_| dist::copy(&from, &to))?;
    }
    tell_of(to, newest.clone())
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
    let release = Release {
        built: Some(dist::day_of(&program)?),
        ..of(place, version, name)?
    };
    tell_of(place, release)
}

fn list_in(place: &Path) -> Result<Releases, String> {
    let list = place.join(LIST);
    match fs::read_to_string(&list) {
        Ok(text) => Releases::read(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Releases::default()),
        Err(e) => Err(format!("{}: {e}", list.display())),
    }
}

/// What the list says of a file beside it.
fn of(place: &Path, version: Version, archive: String) -> Result<Release, String> {
    let (size, sha256) =
        packs::sum(&place.join(&archive)).map_err(|e| format!("{archive}: {e}"))?;
    Ok(Release {
        version,
        built: None,
        archive,
        size,
        sha256,
        launcher: None,
        news: None,
        packs: vec![],
    })
}

/// Adds a version to the list. Its files are there already: a list that tells of what is not there yet would be a lie.
fn tell_of(place: &Path, release: Release) -> Done {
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
            packs: vec![],
        };
        let releases = Releases { all: vec![release] };
        assert!(raised(version("0.2.1"), &releases).is_ok());
        assert!(raised(version("0.2.0"), &releases).is_err());
        assert!(raised(version("0.1.9"), &releases).is_err());
        assert!(raised(version("0.0.1"), &Releases::default()).is_ok());
    }
}
