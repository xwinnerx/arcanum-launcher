//! The launcher: puts the parts together. Without arguments it opens its window. A program that is neither installed nor carried about
//! with its folder `home` opens the window that installs it; Windows starts the installed one with `--uninstall` to take it away.
//!
//! For work on it: `--shots <folder>` writes the frames of all its states without a window, `--lay-out <folder>` installs it into that
//! folder and tells the system nothing,
//! `--live <file.png> [seconds] [setup | uninstall | update]` opens a window, writes what is on the screen and closes it; `update` presses
//! "Update launcher" first, and the picture is that of the new one.

// a program with a window has no console; a build for work keeps it
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icon;
mod launcher;
mod logger;
mod ports;
mod raster;
mod shots;

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use launcher_core::NAME;
use launcher_core::setup::Next;
use launcher_core::words::Words;
use launcher_engine::own::{UPDATE, UPDATED};
use launcher_engine::{own, setup};
use launcher_platform::installed::{Place, REMOVE};
use launcher_platform::{HERE, Home, run, system};

use crate::launcher::{Look, Opening};

/// By these the launcher before this one knows which version it has brought.
static VERSION: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/version.bin"));

fn main() -> ExitCode {
    // or they would be left out of the program: nothing else here needs them
    std::hint::black_box(VERSION);
    let mut args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // the program whose place this one is to take; what follows is for the launcher that is opened then
    let target = match args.first() {
        Some(first) if first == UPDATE && args.len() > 1 => {
            let target = PathBuf::from(args.remove(1));
            args.remove(0);
            Some(target)
        }
        _ => None,
    };
    let done = match target {
        Some(target) => update(&target, args),
        None => {
            let args: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
            start(&args.iter().map(|arg| &**arg).collect::<Vec<_>>())
        }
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

fn start(args: &[&str]) -> Done {
    let updated = args.contains(&UPDATED);
    let args: Vec<&str> = (args.iter().copied())
        .filter(|arg| *arg != UPDATED)
        .collect();
    match args[..] {
        ["--lay-out", folder] => launcher::lay_out(Path::new(folder)),
        ["--shots", folder] => shots::write(&PathBuf::from(folder)),
        ["--live", file, ref more @ ..] => {
            let window = match more.last() {
                Some(&"setup") => Window::Install,
                Some(&"uninstall") => Window::Remove,
                _ => Window::Launcher,
            };
            let look = Look {
                file: file.into(),
                seconds: more.iter().find_map(|word| word.parse().ok()).unwrap_or(0),
                update: more.last() == Some(&"update") && !updated,
            };
            open(window, updated, Some(look))
        }
        _ => open(which(args.contains(&REMOVE)), updated, None),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Window {
    Launcher,
    Install,
    Remove,
}

/// Which window this program opens, by where it lies.
fn which(remove: bool) -> Window {
    let (Ok(place), Ok(exe)) = (Place::of_player(), std::env::current_exe()) else {
        return Window::Launcher;
    };
    let beside = Home::of(&exe).is_ok_and(|home| home.is_beside(&exe));
    match (beside, place.is(&exe), remove) {
        // only what was installed is taken away
        (false, true, true) => Window::Remove,
        (false, false, _) => Window::Install,
        _ => Window::Launcher,
    }
}

fn open(window: Window, updated: bool, live: Option<Look>) -> Done {
    let exe = std::env::current_exe()?;
    let home = Home::of(&exe)?;
    let of_player = home.clone();
    let Some(taken) = home.take()? else {
        let words = words(&of_player);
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
    let opening = Opening {
        exe,
        setup,
        updated,
        live,
    };
    match launcher::open(home, taken, opening)? {
        Next::Nothing => {}
        Next::Remove => open_next(&Place::of_player()?.exe(), &[REMOVE.into()], &of_player)?,
        _ => open_next(&Place::of_player()?.exe(), &[], &of_player)?,
    }
    if window == Window::Remove
        && let Some(rest) = Place::of_player()?.rest()
        && let Err(e) = run::delete_later(&rest)
    {
        log::warn!("{}: {e}", rest.display());
    }
    Ok(())
}

/// This program was started by the launcher `target` to take its place.
fn update(target: &Path, mut args: Vec<OsString>) -> Done {
    let home = Home::of(target)?;
    let of_player = home.clone();
    let Some(taken) = taken_soon(&home)? else {
        return Err(words(&of_player).close_first.into());
    };
    logger::start(&home);
    let opening = Opening {
        exe: target.to_owned(),
        setup: Some(setup::to_update()),
        updated: false,
        live: None,
    };
    match launcher::open(home, taken, opening)? {
        Next::Nothing | Next::Remove => return Ok(()),
        Next::Launcher => args.clear(),
        Next::Updated => args.insert(0, UPDATED.into()),
    }
    open_next(target, &args, &of_player)
}

/// The folder of the launcher's files, when the launcher that has it is closing.
fn taken_soon(home: &Home) -> io::Result<Option<File>> {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        let taken = home.take()?;
        if taken.is_some() || Instant::now() > until {
            return Ok(taken);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn open_next(exe: &Path, args: &[OsString], home: &Home) -> Done {
    own::start(exe, args).map_err(|e| {
        log::error!("the installed launcher: {e}");
        words(home).not_opened(system::why(&e)).into()
    })
}

fn words(home: &Home) -> &'static Words {
    let lang = launcher_engine::settings(home).lang;
    Words::on(HERE, lang.unwrap_or_else(system::language))
}
