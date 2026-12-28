//! Work on the launcher in one word: `cargo xtask help`.

mod canon;
mod dist;
mod game;
mod given;
mod icon;
mod language;
mod licences;
mod pack;
mod packs;
mod serve;
mod sign;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use launcher_core::system::System;
use launcher_core::{OWN, signed};

const HELP: &str = "\
cargo xtask verify            canon, formatting, clippy and all the tests
cargo xtask canon             the rules of ARCHITECTURE.md that a search can check
cargo xtask shots [folder]    frames of all the states without a window (shots/)
cargo xtask live <file.png> [seconds]
                              opens the window, writes what is on the screen, closes it, after that many seconds
                              (setup or uninstall after it: the windows that install and remove)
cargo xtask icon              crates/app/launcher.ico: draws the icon of the program anew, and shots/icon.png to look at
cargo xtask setup [version]   dist/setup/: the one file that installs the launcher, and beside it the newest version of the game;
                              with a version, the launcher as that one too, to try how it updates itself
cargo xtask licences          licences/launcher*.txt: those of the libraries the launcher is built with, for each system
cargo xtask licences <folder> <package> <features> <file>   those of a Rust part of ffmpeg, whose sources are in that folder
cargo xtask dist [game.exe]   dist/: the launcher with the game built beside it, ready to be started
cargo xtask pack <version>
                              the game as that version, as it can be given out: built from its last commit, with the enlarged pictures and
                              in Russian too; it is put where the launcher in dist/ finds it as an update
cargo xtask pack-for <linux|macos> <program>
                              the newest packed version for that system too, with its program, built there from the same commit
cargo xtask update [version]  the launcher as that version, or as that of the sources, where the one in dist/ finds it as an update
cargo xtask release [tag]     target/release-files/: the launcher and its list as they are given out; the tag has to be that of the version
cargo xtask key               makes the key versions are signed with: the secret half in your own folder, the public one for the launcher
cargo xtask sign <whose> <folder>
                              signs versions.toml in that folder as the list of the launcher (launcher) or of a game (arcanum), when all
                              it names lies beside it whole and does not name this computer; for another system its own list:
                              'launcher for Linux', 'launcher for macOS'
cargo xtask live-update <file.png>
                              a launcher in target/live brings a newer one from an address on this computer and updates itself to it,
                              and that one writes what is on the screen;
                              three windows open and close by themselves";

pub type Done = Result<(), String>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match done(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn done(args: &[&str]) -> Done {
    match *args {
        ["verify"] => verify(),
        ["canon"] => canon::check(&root()),
        ["shots"] => shots("shots"),
        ["shots", folder] => shots(folder),
        ["live", file, ref more @ ..] => live(&[&[file], more].concat()),
        ["icon"] => icon::make(&root()),
        ["setup"] => dist::setup(&root(), None),
        ["setup", newer] => dist::setup(&root(), Some(newer)),
        ["licences"] => licences::launcher(&root()),
        // a part of ffmpeg, which is built with another compiler
        ["licences", project, package, features, file] => {
            let program = licences::Program {
                project: Path::new(project),
                package,
                features,
                targets: &["x86_64-pc-windows-gnu"],
            };
            licences::write(&program, Path::new(file))
        }
        ["pack", version] => pack::make(&root(), version),
        ["pack-for", system, program] => match system {
            "linux" => pack::for_system(&root(), System::Linux, Path::new(program)),
            "macos" => pack::for_system(&root(), System::Mac, Path::new(program)),
            _ => Err(format!("{system}: linux or macos")),
        },
        ["update"] => pack::launcher(&root(), None),
        ["update", version] => pack::launcher(&root(), Some(version)),
        ["key"] => sign::key(&root()),
        ["sign", of, folder] => sign::sign(of, Path::new(folder)),
        ["release"] => pack::release(&root(), None),
        ["release", tag] => pack::release(&root(), Some(tag)),
        ["live-update", file] => live_update(&root(), file),
        ["dist"] => dist::make(&root(), None),
        ["dist", game] => dist::make(&root(), Some(PathBuf::from(game))),
        [] | ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        // an error: a step at GitHub that calls a wrong name is not to be green
        _ => Err(format!(
            "cargo xtask {}: not understood\n\n{HELP}",
            args.join(" ")
        )),
    }
}

fn root() -> PathBuf {
    (Path::new(env!("CARGO_MANIFEST_DIR")).parent())
        .expect("xtask is in the workspace")
        .to_owned()
}

fn verify() -> Done {
    canon::check(&root())?;
    cargo(&["fmt", "--all", "--check"])?;
    let clippy = [
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ];
    cargo(&clippy)?;
    cargo(&["test", "--workspace", "--quiet", "--no-fail-fast"])?;
    println!("verify: ok");
    Ok(())
}

fn shots(folder: &str) -> Done {
    launcher(&["--shots", folder])?;
    println!("{folder}: written");
    let cut = root().join(folder).join("cut.txt");
    let cut = std::fs::read_to_string(&cut).map_err(|e| format!("{}: {e}", cut.display()))?;
    match cut.is_empty() {
        true => Ok(()),
        false => Err(format!("words that have no room there:\n{cut}")),
    }
}

fn launcher(args: &[&str]) -> Done {
    cargo(&[&["run", "--quiet", "--package", "launcher", "--"], args].concat())
}

/// The window is that of the program the player gets, not of a build for work.
fn live(args: &[&str]) -> Done {
    dist::release(&["run", "--quiet"], &[&["--", "--live"], args].concat())
}

/// The whole of an update, with real windows: the launcher of the sources in a folder of its own finds a newer one, is told to take it,
/// closes, and the new one opens in its place.
fn live_update(root: &Path, file: &str) -> Done {
    let say = |what: &Path, e: std::io::Error| format!("{}: {e}", what.display());
    let folder = root.join("target/live");
    if let Err(e) = fs::remove_dir_all(&folder)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(say(&folder, e));
    }
    let (home, online) = (folder.join("home"), folder.join("online"));
    fs::create_dir_all(&home).map_err(|e| say(&home, e))?;
    let newer = "99.0.0".parse()?;
    let place = online.join(OWN);
    pack::launcher_to(root, newer, &place)?;
    // a key for this trial alone
    let (secret, list) = ([9; 32], place.join(dist::HERE.list()));
    let text = fs::read_to_string(&list).map_err(|e| say(&list, e))?;
    fs::write(
        &list,
        sign::signed_by(&text, &dist::HERE.list_of(OWN), &secret)?,
    )
    .map_err(|e| say(&list, e))?;
    let address = serve::folder(online)?;
    dist::release_to_try(&address, &signed::hex(&signed::public(&secret)))?;
    let program = dist::program(root);
    let exe = folder.join(program.file_name().unwrap_or_default());
    dist::copy(&program, &exe)?;
    let file = std::path::absolute(file).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&file);
    let mut old = Command::new(&exe)
        .arg("--live")
        .arg(&file)
        .args(["2", "update"])
        .spawn()
        .map_err(|e| say(&exe, e))?;
    let until = Instant::now() + Duration::from_secs(40);
    while !file.is_file() {
        if Instant::now() > until {
            let _ = old.kill();
            return Err("the new launcher did not open: see target/live/home/*.log".to_owned());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    match newer.is_of(&fs::read(&exe).map_err(|e| say(&exe, e))?, dist::HERE) {
        true => println!("{}: the launcher is {newer} now", exe.display()),
        false => return Err(format!("{}: it is the old one still", exe.display())),
    }
    Ok(())
}

pub fn cargo(args: &[&str]) -> Done {
    cargo_with(&[], args)
}

pub fn cargo_with(variables: &[(&str, String)], args: &[&str]) -> Done {
    let status = Command::new(env!("CARGO"))
        .args(args)
        // a launcher that believes another key is built only when it is asked for
        .env_remove(dist::TRY)
        .env_remove(dist::AS)
        .envs(variables.iter().map(|(name, value)| (name, value)))
        .current_dir(root())
        .status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(format!("cargo {}: failed", args.join(" "))),
        Err(e) => Err(format!("cargo: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At GitHub a step that calls a command by a wrong name would be green, with nothing done.
    #[test]
    fn what_is_not_understood_is_an_error() {
        for args in [&["verfy"][..], &["pack"], &["release", "v0.1.0", "more"]] {
            let e = done(args).unwrap_err();
            assert!(e.contains(&args.join(" ")) && e.contains(HELP), "{e}");
        }
        assert!(done(&["help"]).is_ok() && done(&[]).is_ok());
    }
}
