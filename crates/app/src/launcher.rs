//! The window: hands the deeds of the player to the state, its tasks to the engine, and what came of them back to the state.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use eframe::Frame;
use egui::{Context, IconData, Pos2, Ui, Vec2, ViewportBuilder, ViewportCommand, vec2};
use launcher_core::build::Version;
use launcher_core::model::{Event, Model, Msg, Note, Own, Task, Update};
use launcher_core::port::Port;
use launcher_core::settings::Settings;
use launcher_core::setup::{Next, Setup, What};
use launcher_core::system::System;
use launcher_core::words::Words;
use launcher_core::{NAME, OWN, OWN_RELEASES, signed};
use launcher_engine::setup::Beside;
use launcher_engine::{Engine, Online, settings};
use launcher_platform::installed::{Files, Place};
use launcher_platform::{HERE, Home, ID, system};
use launcher_ui::{View, theme};

use crate::{ports, raster};

/// Installs this program into a folder, to be given out from there.
pub fn lay_out(folder: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let program = std::fs::read(std::env::current_exe()?)?;
    let files = Files {
        program: &program,
        icon: BESIDE.icon,
        licences: BESIDE.licences,
        version: version(),
    };
    Place::at(folder, "").lay_out(&files)?;
    Ok(())
}

macro_rules! licences {
    ($of:literal) => {
        concat!(
            include_str!("../../../LICENSE"),
            "\n\n",
            include_str!(concat!("../../../licences/", $of))
        )
    };
}

/// Goes with the program into the folder it is installed in.
const BESIDE: Beside = Beside {
    licences: match HERE {
        System::Windows => licences!("launcher.txt"),
        System::Linux => licences!("launcher-linux.txt"),
        System::Mac => licences!("launcher-macos.txt"),
    },
    icon: crate::icon::FILE,
};

/// Where newer versions are asked for, and whose signature is believed. `cargo xtask live-update` builds a launcher for a trial with another
/// address and key: in one that is given out there is no such variable.
fn online(ports: &[Port]) -> Online {
    let own = match option_env!("LAUNCHER_TRY").and_then(|it| it.split_once(' ')) {
        Some((address, key)) => {
            let of = |id: &str| Some(format!("{address}{id}/"));
            return Online {
                own: of(OWN),
                games: ports.iter().map(|port| of(&port.id)).collect(),
                keys: signed::keys_in(key),
            };
        }
        None => OWN_RELEASES.to_owned(),
    };
    Online {
        own: Some(own),
        games: ports.iter().map(|port| port.releases.clone()).collect(),
        keys: signed::keys(),
    }
}

struct Launcher {
    model: Model,
    view: View,
    engine: Engine,
    events: Receiver<Event>,
    live: Option<Live>,
    /// The window was fitted to the monitor.
    fitted: bool,
    /// What is to be opened when this window is closed.
    next: Arc<Mutex<Next>>,
    home: Home,
    /// The folder of the launcher's files is this window's while it has this.
    taken: Option<File>,
}

/// The one frame that is written, how many are waited for before it, and until when.
struct Live {
    file: PathBuf,
    wait: u32,
    until: Instant,
    /// "Update launcher" is pressed first, and the picture is that of the new one.
    update: bool,
}

/// What the window is opened with.
pub struct Opening {
    /// This program, or that which it takes the place of.
    pub exe: PathBuf,
    pub setup: Option<Setup>,
    /// This launcher has just been updated.
    pub updated: bool,
    pub live: Option<Look>,
}

/// A picture of the window is written to that file after so many seconds; `update` is that of [`Live`].
pub struct Look {
    pub file: PathBuf,
    pub seconds: u64,
    pub update: bool,
}

pub fn version() -> Version {
    (env!("LAUNCHER_VERSION").parse()).expect("build.rs gives three numbers")
}

/// Only what was installed is taken away; Windows has a list of programs to do it from.
fn removes_itself(exe: &Path) -> bool {
    HERE != System::Windows && Place::of_player().is_ok_and(|place| place.is(exe))
}

/// Opens the window, and says what is to be opened after it.
pub fn open(home: Home, taken: File, opening: Opening) -> Result<Next, Box<dyn std::error::Error>> {
    let Opening {
        exe,
        setup,
        updated,
        live,
    } = opening;
    let (games, covers) = ports::all()?;
    let (size, least) = match setup {
        Some(_) => (theme::SETUP, theme::SETUP),
        None => (theme::WINDOW, theme::WINDOW_MIN),
    };
    let next = Arc::new(Mutex::new(Next::Nothing));
    let opens = next.clone();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(NAME)
            .with_app_id(ID)
            .with_decorations(false)
            .with_inner_size(size)
            .with_min_inner_size(least)
            .with_resizable(setup.is_none())
            .with_maximize_button(setup.is_none())
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    let live = live.map(|look| Live {
        file: look.file,
        wait: 40,
        until: Instant::now() + Duration::from_secs(look.seconds),
        update: look.update,
    });
    eframe::run_native(
        NAME,
        options,
        Box::new(move |context| {
            let ctx = context.egui_ctx.clone();
            dress(&ctx);
            let own = Own {
                version: version(),
                newer: None,
                home: home.path().to_owned(),
                removes_itself: removes_itself(&exe),
                exe: exe.clone(),
                update: Update::No,
                system: HERE,
            };
            let ports: Vec<Port> = games.iter().map(|game| game.port.clone()).collect();
            let online = online(&ports);
            let (mut model, mut tasks) =
                Model::new(settings(&home), system::language(), games, own);
            let (say, events) = channel();
            if setup.is_some() {
                // it is not about the games
                model.setup = setup;
                tasks.clear();
            }
            if setup.is_some_and(|setup| setup.what == What::Update) {
                tasks.push(Task::ReplaceOwn(exe));
            }
            if updated {
                model.note = Some(Note::Updated(version()));
            }
            let files = home.clone();
            let engine = Engine::new(home, ports, version(), BESIDE, online, move |event| {
                // the window is gone when no one listens
                if say.send(event).is_ok() {
                    ctx.request_repaint();
                }
            });
            tasks.into_iter().for_each(|task| engine.run(task));
            Ok(Box::new(Launcher {
                model,
                view: View::new(covers),
                engine,
                events,
                live,
                fitted: setup.is_some(),
                next: opens,
                home: files,
                taken: Some(taken),
            }))
        }),
    )?;
    // without this line the launcher did not close, it was ended
    log::info!("closed");
    let next = *next.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(next)
}

/// The fonts and colours, the same for the window and for the frames without one.
pub fn dress(ctx: &Context) {
    let [regular, semibold, bold] = system::fonts();
    let fonts = theme::Fonts {
        regular,
        semibold,
        bold,
    };
    fonts.install(ctx);
    theme::install(ctx);
}

impl eframe::App for Launcher {
    /// What does not wait for the window to be seen: this is called for a minimised one too.
    fn logic(&mut self, ctx: &Context, frame: &mut Frame) {
        let works = self.model.setup.is_some_and(|setup| setup.is_working());
        if works && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        while let Ok(event) = self.events.try_recv() {
            if matches!(event, Event::SetUp(Ok(_))) {
                // the launcher may be opened from the Start menu before this window is closed
                self.taken = None;
            }
            self.update(Msg::Happened(event), ctx, frame);
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
        if !self.fitted
            && let Some(monitor) = ui.input(|i| i.viewport().monitor_size)
        {
            self.fitted = true;
            if let Some((size, at)) = fitting(monitor) {
                (ui.ctx()).send_viewport_cmd(ViewportCommand::InnerSize(size));
                (ui.ctx()).send_viewport_cmd(ViewportCommand::OuterPosition(at));
            }
        }
        for msg in self.view.show(ui, &self.model) {
            self.update(msg, ui.ctx(), frame);
            ui.ctx().request_repaint();
        }
        if let Some(live) = &mut self.live {
            live.wait = live.wait.saturating_sub(1);
            let is_time = live.wait == 0 && live.until <= Instant::now();
            if is_time && self.model.own.update == Update::No {
                match live.update {
                    true => {
                        // should it come to nothing, the picture is of the note that says why
                        live.update = false;
                        self.update(Msg::UpdateOwn, ui.ctx(), frame);
                    }
                    false => shoot(ui.ctx(), self.live.take()),
                }
            }
            ui.ctx().request_repaint();
        }
    }
}

impl Launcher {
    fn update(&mut self, msg: Msg, ctx: &Context, frame: &Frame) {
        self.model.letter = self.view.has_letter();
        for task in self.model.update(msg) {
            match task {
                Task::AskFolder(at) => self.ask_folder(at, frame),
                Task::Leave(next) => {
                    self.taken = None;
                    *self.next.lock().unwrap_or_else(PoisonError::into_inner) = next;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Task::Keep(mine) if self.taken.is_none() => {
                    // another launcher may have written its own since: only the language is this window's
                    let now = settings(&self.home);
                    if now.unread {
                        // what the other one has written would be lost, and this window has no place to tell of it
                        log::warn!("settings: they cannot be read, the language is not kept");
                    } else {
                        let lang = mine.lang;
                        self.engine.run(Task::Keep(Settings { lang, ..now }));
                    }
                }
                task => self.engine.run(task),
            }
        }
    }

    /// The system's window for choosing a folder; it waits on a thread of its own, the launcher goes on.
    fn ask_folder(&self, at: usize, frame: &Frame) {
        let game = &self.model.games[at];
        let words = Words::on(HERE, self.model.lang);
        let mut window = rfd::FileDialog::new()
            .set_title(words.original_folder)
            .set_parent(frame);
        if let Some(found) = game.found() {
            window = window.set_directory(&found.folder);
        }
        let engine = self.engine.clone();
        std::thread::spawn(move || engine.chosen(at, window.pick_folder()));
    }
}

/// The size and place of the window on a monitor that has no room for it above the taskbar; none when there is room.
fn fitting(monitor: Vec2) -> Option<(Vec2, Pos2)> {
    const TASKBAR: f32 = 48.0;
    const AROUND: f32 = 12.0;
    // where the taskbar is, is not known: above in some systems, below in others
    let room = monitor - vec2(0.0, 2.0 * TASKBAR);
    let most = room - Vec2::splat(2.0 * AROUND);
    let wanted = Vec2::from(theme::WINDOW);
    let size = wanted.min(most).max(Vec2::from(theme::WINDOW_MIN));
    let mut at = ((room - size) / 2.0).max(Vec2::ZERO).to_pos2();
    // where there is no room for both, rather over a taskbar than beyond the edge of the screen
    at.y = (at.y + TASKBAR).min((monitor.y - size.y).max(0.0));
    (size != wanted).then_some((size, at))
}

fn shoot(ctx: &Context, live: Option<Live>) {
    let Some(live) = live else { return };
    let after = ctx.clone();
    ctx.request_screenshot(move |picture| {
        if let Err(e) = raster::write(&picture, &live.file) {
            log::error!("{}: {e}", live.file.display());
        }
        after.send_viewport_cmd(ViewportCommand::Close);
    });
}

/// The sign of the launcher in the taskbar.
pub fn icon() -> IconData {
    const SIZE: u8 = 64;
    let picture = |rgba| IconData {
        rgba,
        width: SIZE.into(),
        height: SIZE.into(),
    };
    crate::icon::rgba(SIZE).map(picture).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_not_under_the_taskbar_wherever_that_is() {
        for (w, h) in [(1280.0, 720.0), (1366.0, 768.0), (1536.0, 864.0)] {
            let monitor = vec2(w, h);
            let (size, at) = fitting(monitor).expect("no room for the whole of it");
            assert!(
                at.y >= 48.0 && at.y + size.y <= h - 48.0,
                "{monitor}: {size} at {at}"
            );
            assert!(
                at.x >= 0.0 && at.x + size.x <= w,
                "{monitor}: {size} at {at}"
            );
        }
        for (w, h) in [(1093.0, 614.0), (1097.0, 617.0), (1024.0, 600.0)] {
            let (size, at) = fitting(vec2(w, h)).expect("no room for the whole of it");
            assert!(at.y >= 0.0 && at.y + size.y <= h, "{h}: {size} at {at}");
        }
        for (w, h) in [(1472.0, 920.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            assert_eq!(fitting(vec2(w, h)), None, "{w}x{h}");
        }
    }
}
