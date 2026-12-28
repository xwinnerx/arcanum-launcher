//! The launcher updates itself. It brings the program of the new version and starts it; that one waits for this one to be closed, takes its
//! place and opens it again. So the new version itself knows what belongs to it and how it is installed.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use launcher_core::OWN;
use launcher_core::build::Version;
use launcher_core::card::{Listed, NotLoaded};
use launcher_core::model::{Event, Why};
use launcher_platform::installed::{self, Files, Place};
use launcher_platform::{Home, PROGRAM, run, system};

use crate::Engine;
use crate::install::{self, clear, is_whole};
use crate::patience::{LONG, patiently, shortly};
use crate::setup::Beside;

/// What the new launcher is started with, and after it the program it takes the place of.
pub const UPDATE: &str = "--update";
/// What it opens the launcher with then.
pub const UPDATED: &str = "--updated";

impl Engine {
    pub(crate) fn look_for_own(&self) {
        let known = self.known(OWN);
        // once: a new one may be on its way when it is asked again
        self.0.tidy.call_once(|| {
            // the one that has just updated this launcher; a newer one waits for the player
            let rest = self.0.home.loading(OWN);
            if !self.waits(&known)
                && let Err(e) = clear(&rest)
            {
                log::warn!("{}: {e}", rest.display());
            }
        });
        self.say(Event::OwnListed(known));
        match self.ask(OWN, self.0.online.own.as_deref()) {
            Ok(true) => self.say(Event::OwnListed(self.known(OWN))),
            Ok(false) => {}
            Err(_) => log::info!("the launcher does not know if there is a newer one"),
        }
    }

    /// Is there a launcher that was brought and not started yet? The player may have been in the middle of a game.
    fn waits(&self, known: &Listed) -> bool {
        let Listed::List(list) = known else {
            return false;
        };
        let new = self.new_own();
        (list.all.iter())
            .any(|release| release.version > self.0.launcher && is_whole(&new, &release.own()))
    }

    pub(crate) fn load_own(&self, version: Version) {
        log::info!("bringing launcher {version}");
        let (aside, to) = (self.0.home.loading(OWN), self.new_own());
        let tell = |percent| self.say(Event::OwnLoading(percent));
        let address = self.0.online.own.as_deref();
        let done = self.with_version(OWN, address, version, &tell, |release, source| {
            install::program(release, source, &aside, &to, &tell)
        });
        self.say(match done {
            Some(Ok(())) => Event::OwnLoaded,
            Some(Err(failed)) => {
                log::error!("launcher {version}: {failed}");
                // no one can stop it
                let why = failed.why().unwrap_or(NotLoaded::System(Why::Other(None)));
                Event::OwnNotLoaded(why)
            }
            None => {
                log::warn!("launcher {version} is not in the list any more");
                Event::OwnNotLoaded(NotLoaded::System(Why::Gone))
            }
        });
    }

    /// The program of the new launcher, until it is in its place.
    fn new_own(&self) -> PathBuf {
        self.0.home.loading(OWN).join(PROGRAM)
    }

    pub(crate) fn start_own(&self) {
        let started = std::env::current_exe().and_then(|exe| {
            // what this one was started with goes on to the next one
            let more = std::env::args_os().skip(1).filter(|arg| arg != UPDATED);
            let args: Vec<OsString> = [UPDATE.into(), exe.into()]
                .into_iter()
                .chain(more)
                .collect();
            let new = self.new_own();
            run::may_run(&new)?;
            start(&new, &args)
        });
        log::info!("the new launcher: {started:?}");
        self.say(match started {
            Ok(()) => Event::OwnStarted,
            Err(e) => Event::OwnNotLoaded(NotLoaded::System(system::why(&e))),
        });
    }
}

/// Starts a program that was written a moment ago: the antivirus may still have it.
pub fn start(exe: &Path, args: &[OsString]) -> io::Result<()> {
    shortly(|| run::program(exe, args))
}

/// Puts the program `exe`, this one, in the place of the launcher `target`, whose files are in `home`. The shortcuts stay as they were.
pub(crate) fn replace(
    place: &Place,
    home: &Home,
    exe: &Path,
    target: &Path,
    beside: Beside,
    version: Version,
) -> io::Result<()> {
    let is_carried = home.is_beside(target);
    // no other program is written over, whatever this one is started with
    if !target.is_file() || !(is_carried || place.is(target)) {
        return Err(io::ErrorKind::NotFound.into());
    }
    let program = fs::read(exe)?;
    let files = Files {
        program: &program,
        icon: beside.icon,
        licences: beside.licences,
        version,
    };
    // its window is closed, but it may not have come to its end; a program that runs cannot be written to
    let never = AtomicBool::new(false);
    patiently(LONG, &never, || run::is_free(target))?;
    shortly(|| match is_carried {
        true => installed::put_over(target, &files),
        false => {
            let shortcut = place.install(&files, place.has_desktop_shortcut())?;
            if let Some(e) = shortcut {
                log::warn!("the shortcut: {e}");
            }
            Ok(())
        }
    })
}
