//! The launcher: puts the parts together. Without arguments it opens its window; `--shots <folder>` writes the frames of all its
//! states without one, `--live <file.png> [seconds]` opens the window, writes what is on the screen and closes it,
//! after that many seconds if they are named.

// a program with a window has no console; a build for work keeps it
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod launcher;
mod logger;
mod ports;
mod raster;
mod shots;

use std::path::PathBuf;
use std::process::ExitCode;

use launcher_core::words::Words;
use launcher_platform::{Home, system};

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let done = match args.next().as_deref().and_then(|a| a.to_str()) {
        Some("--shots") => match args.next() {
            Some(folder) => shots::write(&PathBuf::from(folder)),
            None => Err("--shots <folder>".into()),
        },
        Some("--live") => match args.next() {
            Some(file) => {
                let seconds = args.next().and_then(|a| a.to_str()?.parse().ok());
                open(Some((file.into(), seconds.unwrap_or(0))))
            }
            None => Err("--live <file.png> [seconds]".into()),
        },
        _ => open(None),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log::error!("{e}");
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Launcher")
                .set_description(e.to_string())
                .show();
            ExitCode::FAILURE
        }
    }
}

type Done = Result<(), Box<dyn std::error::Error>>;

fn open(live: Option<(PathBuf, u64)>) -> Done {
    let home = Home::find()?;
    let Some(_taken) = home.take()? else {
        let lang = launcher_engine::settings(&home).lang;
        return Err(Words::of(lang.unwrap_or_else(system::language))
            .open_already
            .into());
    };
    logger::start(&home);
    launcher::open(home, live)
}
