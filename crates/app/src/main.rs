//! The launcher: puts the parts together. Without arguments it opens its window. A program that is neither installed nor carried about
//! with its folder `home` opens the window that installs it; with `--uninstall` the installed one opens the window that takes it away.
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
mod message;
mod ports;
mod raster;
mod shots;

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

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
    let exe = target.clone().map_or_else(std::env::current_exe, Ok);
    let home = exe.and_then(|exe| Home::of(&exe)).ok();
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
            let words =
                home.map_or_else(|| Words::on(HERE, system::language()), |home| words(&home));
            message::show(&told(&*e, words), words.close);
            ExitCode::FAILURE
        }
    }
}

type Done = Result<(), Box<dyn std::error::Error>>;

/// The window ended in a fault of the launcher or of a library, which is in the log.
#[derive(Debug)]
struct Broke;

impl std::fmt::Display for Broke {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the window broke")
    }
}

impl std::error::Error for Broke {}

/// An error in the words of the player. What the system or a library says of it is in the log; before there is one it is told too.
fn told(e: &(dyn std::error::Error + 'static), words: &Words) -> String {
    let told = if let Some(e) = e.downcast_ref::<io::Error>() {
        words.not_open(system::why(e))
    } else if e.is::<eframe::Error>() {
        words.no_window.to_owned()
    } else if e.is::<Broke>() {
        words.broke.to_owned()
    } else {
        return e.to_string();
    };
    match log::max_level() {
        log::LevelFilter::Off => format!("{told}\n\n{e}"),
        _ => told,
    }
}

/// Opens the window. In Linux a library that is not there is told of by a panic, and the player would see nothing at all.
fn show(home: Home, taken: File, opening: Opening) -> Result<Next, Box<dyn std::error::Error>> {
    let open = AssertUnwindSafe(|| launcher::open(home, taken, opening));
    std::panic::catch_unwind(open).unwrap_or_else(|_| Err(Broke.into()))
}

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
    match show(home, taken, opening)? {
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
    match show(home, taken, opening)? {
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

#[cfg(test)]
mod tests {
    use launcher_core::model::Why;
    use launcher_core::port::Lang;

    use super::*;

    /// The words of a library and of the system are for the log.
    #[test]
    fn an_error_at_the_start_is_told_in_the_words_of_the_launcher() {
        for lang in [Lang::Ru, Lang::En] {
            let words = Words::on(HERE, lang);
            let denied = io::Error::from(io::ErrorKind::PermissionDenied);
            // no log is written in a test, so the words of the system stand below
            let its = |text: &str| text.split("\n\n").next().unwrap().to_owned();
            assert_eq!(its(&told(&denied, words)), words.not_open(Why::Denied));
            assert!(told(&denied, words).ends_with(&denied.to_string()));
            let window = eframe::Error::AppCreation("requires opengl 2.0+".into());
            assert_eq!(its(&told(&window, words)), words.no_window);
            assert_eq!(its(&told(&Broke, words)), words.broke);
            let own: Box<dyn std::error::Error> = words.open_already.into();
            assert_eq!(told(&*own, words), words.open_already);
        }
    }
}
