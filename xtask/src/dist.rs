//! The launcher as it is started: `dist/launcher.exe` and beside it `home/` with the game built on this computer. What the player keeps
//! there (`home/data`, the settings, the reports) is never touched.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use launcher_core::build::{Build, Run, Version};
use launcher_core::system::System;
use launcher_core::{NAME, OWN};

use crate::{Done, cargo_with, language, licences, pack};

/// The game built beside this project, and the enlarged pictures and movies it takes from there.
pub const PROJECT: &str = "../arcanum/arc-dat";
pub const GAME: &str = "target/release/arc-dat.exe";
pub const PICTURES: &str = "../arcanum/hd-assets";
const LANGUAGES: &str = "../arcanum/languages";

pub fn make(root: &Path, game: Option<PathBuf>) -> Done {
    only_in_windows()?;
    release(&["build"], &[])?;
    let dist = root.join("dist");
    let home = dist.join("home");
    fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    copy(
        &root.join("target/release/launcher.exe"),
        &dist.join("launcher.exe"),
    )?;

    licences::write(
        &licences::Program::ours(root, "launcher"),
        &dist.join("licences.txt"),
    )?;

    let exe = game.unwrap_or_else(|| root.join(PROJECT).join(GAME));
    let version: Version = version_of(&project_of(&exe)?)?.parse()?;
    let app = home.join("games/arcanum").join(version.to_string());
    lay_out(&exe, &project_of(&exe)?, version, (pictures(root), 0), &app)?;
    println!("{}: Arcanum {version}", dist.join("launcher.exe").display());
    // the launcher starts the newest one there is
    let newest = not_older_than(version, &home.join("games/arcanum"));
    if let Some(newer) = newest.filter(|newest| *newest != app) {
        let newer = newer.display();
        println!("but Play starts a newer one: {newer}\nremove that folder to start {version}");
    }
    Ok(())
}

/// The file that installs the launcher: it is the launcher itself. It lies in a folder of its own, for beside `home` it would not
/// install but use it. The newest version of the game packed for `dist` goes with it: none is on the internet yet.
///
/// With a `newer` version the launcher of these sources goes along as that one too, for the installed one to update itself to.
pub fn setup(root: &Path, newer: Option<&str>) -> Done {
    only_in_windows()?;
    let newer: Option<Version> = newer.map(str::parse).transpose()?;
    let releases = root.join("dist/home/releases/arcanum");
    if !releases.join("versions.toml").is_file() {
        return Err("no version of the game to go with it: cargo xtask pack <version>".to_owned());
    }
    release(&["build"], &[])?;
    let program = root.join("target/release/launcher.exe");
    says_nothing_of_this_computer(&program)?;
    let folder = root.join("dist/setup");
    // all of it is made here; what an earlier version left would be given out too
    if let Err(e) = fs::remove_dir_all(&folder)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        let folder = folder.display();
        return Err(format!("{folder}: {e}\nIs something from it still open?"));
    }
    let to = folder.join("releases/arcanum");
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let version = own_version(root)?;
    let file = folder.join(file_name(version));
    copy(&program, &file)?;
    pack::newest_to(&releases, &to)?;
    if let Some(newer) = newer {
        if newer <= version {
            return Err(format!("{newer} is not newer than the launcher, {version}"));
        }
        pack::launcher_to(root, newer, &folder.join("releases").join(OWN))?;
        println!("with launcher {newer} beside it, to be updated to");
    }
    println!("{}", file.display());
    println!("it goes with the folder releases beside it");
    Ok(())
}

/// The game that is packed and laid out here is that for Windows.
pub fn only_in_windows() -> Done {
    match HERE {
        System::Windows => Ok(()),
        _ => Err("this can be done in Windows only".to_owned()),
    }
}

/// Builds or runs the launcher as it is given out. The folders of this computer, which the messages of the libraries name, are left out
/// of it.
pub fn release(what: &[&str], args: &[&str]) -> Done {
    release_as(None, what, args)
}

/// The variables a launcher is built with that is not that of the sources: as another version, and one that asks another address and
/// believes another key.
pub const AS: &str = "LAUNCHER_AS";
pub const TRY: &str = "LAUNCHER_TRY";

/// The same as another version than the sources are of.
pub fn release_as(version: Option<Version>, what: &[&str], args: &[&str]) -> Done {
    let version = version.map(|version| (AS, version.to_string()));
    release_with(version.as_slice(), what, args)
}

/// A launcher for a trial on this computer. It is not to be given out.
pub fn release_to_try(address: &str, key: &str) -> Done {
    release_with(&[(TRY, format!("{address} {key}"))], &["build"], &[])
}

/// All the launcher is built for.
const TARGETS: [&str; 4] = [
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    MACS[0],
    MACS[1],
];
/// The two kinds of processors a Mac may have.
pub const MACS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];

/// The system this command runs on: a launcher is built where it is to run.
pub const HERE: System = if cfg!(windows) {
    System::Windows
} else if cfg!(target_os = "macos") {
    System::Mac
} else {
    System::Linux
};

fn release_with(variables: &[(&str, String)], what: &[&str], args: &[&str]) -> Done {
    let user = user()?;
    // added to the flags in .cargo/config.toml; the variable RUSTFLAGS would take their place
    let of = |target: &str| format!("target.{target}.rustflags=['--remap-path-prefix={user}=~']");
    let flags = TARGETS.map(of);
    let flags: Vec<&str> = flags.iter().flat_map(|it| ["--config", it]).collect();
    let all = [&flags, what, &["--release", "--package", "launcher"], args];
    cargo_with(variables, &all.concat())
}

/// The folder of who builds it, whose name is not to be given out.
pub fn user() -> Result<String, String> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var(name).map_err(|e| format!("{name}: {e}"))
}

pub fn says_nothing_of_this_computer(file: &Path) -> Done {
    let bytes = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    say_nothing(&file.display().to_string(), &bytes)
}

/// The same of what is in a file called `name`.
pub fn say_nothing(name: &str, bytes: &[u8]) -> Done {
    let user = user()?;
    let ways = ways_to_write(&user);
    // one way through the file for all of them: there are gigabytes
    let begins = |at: usize| {
        let mut ways = ways.iter();
        ways.any(|way| {
            (bytes.get(at..at + way.len())).is_some_and(|it| it.eq_ignore_ascii_case(way))
        })
    };
    let first = |byte: &u8| ways.iter().any(|way| way[0].eq_ignore_ascii_case(byte));
    match (bytes.iter().enumerate()).any(|(at, byte)| first(byte) && begins(at)) {
        true => Err(format!("{name}: it names {user}")),
        false => Ok(()),
    }
}

/// A folder as programs write it: with the slashes of Windows or the others, with the first of them twice (JSON, the code of most
/// languages), in one byte to a letter or two. The disk is left out, for the shell of git calls it `/c`; but not of a folder that lies on
/// it alone, whose name would be found everywhere.
fn ways_to_write(folder: &str) -> Vec<Vec<u8>> {
    let path = (folder.split_once(':').map(|(_, path)| path))
        .filter(|path| path.matches('\\').count() > 1)
        .unwrap_or(folder);
    let slashes = ["\\", "/", "\\\\"].map(|slash| path.replace('\\', slash));
    let wide = |text: &String| text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut ways: Vec<Vec<u8>> = slashes.iter().map(wide).collect();
    ways.extend(slashes.map(String::into_bytes));
    ways.retain(|way| !way.is_empty());
    ways
}

/// A version of the game as it lies on the disk, in the folder `app`: the program `exe`, built from `project`, what it is told and how many
/// packs go with it.
pub fn lay_out(
    exe: &Path,
    project: &Path,
    version: Version,
    (env, packs): (BTreeMap<String, String>, usize),
    app: &Path,
) -> Result<Build, String> {
    let build = Build {
        version,
        built: Some(day_of(exe)?),
        packs,
        run: Run {
            exe: "arc-dat.exe".to_owned(),
            args: ["game", "--game", "{original}", "--saves", "{saves}"]
                .map(str::to_owned)
                .to_vec(),
            env,
        },
    };
    fs::create_dir_all(app).map_err(|e| format!("{}: {e}", app.display()))?;
    licences::write(
        &licences::Program::ours(project, "arc-dat"),
        &app.join("licences.txt"),
    )?;
    copy(exe, &app.join("arc-dat.exe"))?;
    // the last: with it the launcher takes the folder for a version
    let text = toml::to_string(&build).map_err(|e| e.to_string())?;
    fs::write(app.join("game.toml"), text).map_err(|e| e.to_string())?;
    Ok(build)
}

/// The newest version on the disk, when it is this one or a newer one.
pub fn not_older_than(version: Version, games: &Path) -> Option<PathBuf> {
    let folders = fs::read_dir(games).ok()?.flatten().map(|e| e.path());
    (folders.filter_map(|f| Some((f.file_name()?.to_str()?.parse::<Version>().ok()?, f))))
        .filter(|(it, _)| *it >= version)
        .max()
        .map(|(_, folder)| folder)
}

/// A program that is running cannot be written over, and the message of the system does not say so.
pub fn copy(from: &Path, to: &Path) -> Done {
    fs::copy(from, to).map(drop).map_err(|e| {
        let (from, to) = (from.display(), to.display());
        format!("{from} -> {to}: {e}\nIs the launcher or the game still open?")
    })
}

/// The project of the game the program was built from.
pub fn project_of(exe: &Path) -> Result<PathBuf, String> {
    (exe.ancestors())
        .find(|folder| folder.join("crates/arc-dat/Cargo.toml").is_file())
        .map(Path::to_owned)
        .ok_or_else(|| format!("{}: it is in no project of the game", exe.display()))
}

/// The version the sources of the launcher are of.
pub fn own_version(root: &Path) -> Result<Version, String> {
    version_of(root)?.parse()
}

/// How the program is called that installs the launcher, or updates one.
pub fn file_name(version: Version) -> String {
    let name = NAME.to_lowercase().replace(' ', "-");
    match HERE {
        System::Windows => format!("{name}-{version}-setup.exe"),
        System::Linux => format!("{name}-{version}-linux-x86_64"),
        System::Mac => format!("{name}-{version}-macos"),
    }
}

/// The program of the launcher after `cargo build --release`.
pub fn program(root: &Path) -> PathBuf {
    let name = if cfg!(windows) {
        "launcher.exe"
    } else {
        "launcher"
    };
    root.join("target/release").join(name)
}

fn version_of(project: &Path) -> Result<String, String> {
    let project = project.join("Cargo.toml");
    let text = fs::read_to_string(&project).map_err(|e| e.to_string())?;
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let version = (table.get("workspace").and_then(|w| w.get("package")))
        .or_else(|| table.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(|version| version.as_str());
    (version.map(str::to_owned)).ok_or_else(|| format!("{}: no version", project.display()))
}

/// The day the program was built, `2026-12-27`.
pub fn day_of(exe: &Path) -> Result<String, String> {
    let time = (fs::metadata(exe).and_then(|m| m.modified()))
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    let since = time
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    Ok(day(since.as_secs() / 86400))
}

/// The date of a day counted from 1970 (Howard Hinnant, "civil_from_days").
fn day(since_1970: u64) -> String {
    let z = since_1970 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{:02}", doy - (153 * mp + 2) / 5 + 1)
}

/// The variables that show the game where the pictures and the languages of this computer are. A folder that is not there is left out:
/// the game then draws the original's and speaks its own language.
fn pictures(root: &Path) -> BTreeMap<String, String> {
    let folder_in = |place: &str, name: &str| {
        let path = std::path::absolute(root.join(place).join(name)).ok()?;
        path.is_dir()
            .then(|| path.components().collect::<PathBuf>().display().to_string())
    };
    let folder = |name: &str| folder_in(PICTURES, name);
    let movies: Vec<String> = (["movies/community", "movies/own"].into_iter())
        .filter_map(folder)
        .collect();
    let of = |name| folder(name).unwrap_or_default();
    // unlike those of the pictures this one may not be empty: the game would not start
    let languages = folder_in(LANGUAGES, "").map(|folder| (language::PLACE.0, folder));
    [
        ("ARC_HD_ART", of("art")),
        ("ARC_HD_WORLD", of("world")),
        ("ARC_HD_MOVIES", movies.join(";")),
    ]
    .into_iter()
    .chain(languages)
    .map(|(name, value)| (name.to_owned(), value))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_user_is_found_however_it_is_written() {
        let user = user().unwrap();
        let path = user.split_once(':').map_or(user.as_str(), |(_, path)| path);
        let wide =
            |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };
        for text in [
            format!("{user}\\hd"),
            user.to_uppercase(),
            user.replace('\\', "/"),
            // in JSON, and in the code of most languages
            user.replace('\\', "\\\\"),
            // as the shell of git has it
            format!("/c{}", path.replace('\\', "/")),
        ] {
            let text = format!("\"{text}\"");
            assert!(say_nothing("a", text.as_bytes()).is_err(), "{text}");
            assert!(say_nothing("a", &wide(&text)).is_err(), "wide {text}");
        }
        for right in ["", "C:", r"C:\Users", "~/hd", "/usr/bin"] {
            assert_eq!(say_nothing("a", right.as_bytes()), Ok(()));
            assert_eq!(say_nothing("a", &wide(right)), Ok(()));
        }
    }

    #[test]
    fn days_are_counted_from_1970() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(19_782), "2024-02-29");
        assert_eq!(day(20_814), "2026-12-27");
        assert_eq!(day(20_819), "2027-01-01");
    }
}
