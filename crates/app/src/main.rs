//! The launcher: puts the parts together. Without arguments it opens its window. A program that is neither installed nor carried about
//! with its folder `home` opens the window that installs it; Windows starts the installed one with `--uninstall` to take it away.
//!
//! For work on it: `--shots <folder>` writes the frames of all its states without a window,
//! `--live <file.png> [seconds] [setup | uninstall]` opens a window, writes what is on the screen and closes it.

// a program with a window has no console; a build for work keeps it
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icon;
mod launcher;
mod logger;
mod ports;
mod raster;
mod shots;

use std::path::PathBuf;
use std::process::ExitCode;

use launcher_core::NAME;
use launcher_core::words::Words;
use launcher_engine::setup;
use launcher_platform::installed::{Place, REMOVE};
use launcher_platform::{Home, run, system};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let args: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
    let args: Vec<&str> = args.iter().map(|arg| &**arg).collect();
    let done = match args[..] {
        ["--shots", folder] => shots::write(&PathBuf::from(folder)),
        ["--live", file, ref more @ ..] => {
            let seconds = more.iter().find_map(|word| word.parse().ok());
            let window = match more.last() {
                Some(&"setup") => Window::Install,
                Some(&"uninstall") => Window::Remove,
                _ => Window::Launcher,
            };
            open(window, Some((file.into(), seconds.unwrap_or(0))))
        }
        _ => open(which(args.contains(&REMOVE)), None),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("{e}");
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title(NAME)
                .set_description(e.to_string())
                .show();
            ExitCode::FAILURE
        }
    }
}

type Done = Result<(), Box<dyn std::error::Error>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Window {
    Launcher,
    Install,
    Remove,
}

/// Which window this program opens, by where it lies.
fn which(remove: bool) -> Window {
    let beside = Home::find().is_ok_and(|home| home.is_beside());
    let (Ok(place), Ok(exe)) = (Place::of_player(), std::env::current_exe()) else {
        return Window::Launcher;
    };
    match (beside, place.is(&exe), remove) {
        // only what was installed is taken away
        (false, true, true) => Window::Remove,
        (false, false, _) => Window::Install,
        _ => Window::Launcher,
    }
}

fn open(window: Window, live: Option<(PathBuf, u64)>) -> Done {
    let home = Home::find()?;
    let of_player = home.clone();
    let words = || {
        let lang = launcher_engine::settings(&of_player).lang;
        Words::of(lang.unwrap_or_else(system::language))
    };
    let Some(taken) = home.take()? else {
        let words = words();
        return Err(match window {
            Window::Launcher => words.open_already.into(),
            _ => words.close_first.into(),
        });
    };
    logger::start(&home);
    let setup = match window {
        Window::Launcher => None,
        Window::Install => Some(setup::to_install(&Place::of_player()?)),
        Window::Remove => Some(setup::to_remove()),
    };
    if launcher::open(home, taken, setup, live)?
        && let Err(e) = run::program(&Place::of_player()?.exe())
    {
        log::error!("the installed launcher: {e}");
        return Err(words().not_opened(system::why(&e)).into());
    }
    if window == Window::Remove
        && let Some(rest) = Place::of_player()?.rest()
        && let Err(e) = run::delete_later(&rest)
    {
        log::warn!("{}: {e}", rest.display());
    }
    Ok(())
}
