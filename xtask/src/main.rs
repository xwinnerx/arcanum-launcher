//! Work on the launcher in one word: `cargo xtask help`.

mod canon;
mod dist;
mod licences;
mod pack;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const HELP: &str = "\
cargo xtask verify            canon, formatting, clippy and all the tests
cargo xtask canon             the rules of ARCHITECTURE.md that a search can check
cargo xtask shots [folder]    frames of all the states without a window (shots/)
cargo xtask live <file.png> [seconds]
                              opens the window, writes what is on the screen, closes it, after that many seconds
                              (setup or uninstall after it: the windows that install and remove)
cargo xtask icon              crates/app/launcher.ico: the icon of the program, drawn by the program
cargo xtask setup             dist/setup/: the one file that installs the launcher, and beside it the versions of the game
cargo xtask licences          licences/launcher.txt: those of the libraries the launcher is built with
cargo xtask dist [game.exe]   dist/: the launcher with the game built beside it, ready to be started
cargo xtask pack <version> [game.exe]
                              the game as that version, where the launcher in dist/ finds it as an update";

pub type Done = Result<(), String>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["verify"] => verify(),
        ["canon"] => canon::check(&root()),
        ["shots"] => shots("shots"),
        ["shots", folder] => shots(folder),
        ["live", file, ref more @ ..] => live(&[&[file], more].concat()),
        ["icon"] => launcher(&["--icon", "crates/app/launcher.ico"]),
        ["setup"] => dist::setup(&root()),
        ["licences"] => {
            let file = root().join("licences/launcher.txt");
            licences::write(&root(), "launcher", &file)
        }
        ["pack", version] => pack::make(&root(), version, None),
        ["pack", version, game] => pack::make(&root(), version, Some(PathBuf::from(game))),
        ["dist"] => dist::make(&root(), None),
        ["dist", game] => dist::make(&root(), Some(PathBuf::from(game))),
        _ => {
            println!("{HELP}");
            Ok(())
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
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
    cargo(&["test", "--workspace", "--quiet"])?;
    println!("verify: ok");
    Ok(())
}

fn shots(folder: &str) -> Done {
    launcher(&["--shots", folder])?;
    println!("{folder}: written");
    Ok(())
}

fn launcher(args: &[&str]) -> Done {
    cargo(&[&["run", "--quiet", "--package", "launcher", "--"], args].concat())
}

/// The window is that of the program the player gets, not of a build for work.
fn live(args: &[&str]) -> Done {
    let run = [
        "run",
        "--quiet",
        "--release",
        "--package",
        "launcher",
        "--",
        "--live",
    ];
    cargo(&[&run, args].concat())
}

pub fn cargo(args: &[&str]) -> Done {
    let status = Command::new(env!("CARGO"))
        .args(args)
        .current_dir(root())
        .status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(format!("cargo {}: failed", args.join(" "))),
        Err(e) => Err(format!("cargo: {e}")),
    }
}
