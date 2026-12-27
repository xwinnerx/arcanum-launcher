//! The window: hands the deeds of the player to the state, its tasks to the engine, and what came of them back to the state.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use eframe::Frame;
use egui::{Context, IconData, Ui, ViewportBuilder, ViewportCommand};
use launcher_core::build::Version;
use launcher_core::model::{Event, Model, Msg, Own, Task};
use launcher_core::words::Words;
use launcher_engine::{Engine, settings};
use launcher_platform::{Home, system};
use launcher_ui::{View, theme};

use crate::{Done, ports, raster};

/// The name of the window in the taskbar. The launcher has no name of its own yet.
const TITLE: &str = "Launcher";

struct Launcher {
    model: Model,
    view: View,
    engine: Engine,
    events: Receiver<Event>,
    live: Option<Live>,
}

/// The one frame that is written, and how many are waited for before it.
struct Live {
    file: PathBuf,
    wait: u32,
}

pub fn version() -> Version {
    (env!("CARGO_PKG_VERSION").parse()).expect("the version of the crate is three numbers")
}

pub fn open(home: Home, live: Option<PathBuf>) -> Done {
    let (games, covers) = ports::all()?;
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(TITLE)
            .with_decorations(false)
            .with_inner_size(theme::WINDOW)
            .with_min_inner_size(theme::WINDOW_MIN)
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    let live = live.map(|file| Live { file, wait: 40 });
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |context| {
            let ctx = context.egui_ctx.clone();
            dress(&ctx);
            let own = Own {
                version: version(),
                newer: None,
                home: home.path().to_owned(),
            };
            let ports = games.iter().map(|game| game.port.clone()).collect();
            let (model, tasks) = Model::new(settings(&home), system::language(), games, own);
            let (say, events) = channel();
            let engine = Engine::new(home, ports, version(), move |event| {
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
            }))
        }),
    )?;
    Ok(())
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
    fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
        while let Ok(event) = self.events.try_recv() {
            self.update(Msg::Happened(event), frame);
        }
        for msg in self.view.show(ui, &self.model) {
            self.update(msg, frame);
            ui.ctx().request_repaint();
        }
        if let Some(live) = &mut self.live {
            live.wait = live.wait.saturating_sub(1);
            if live.wait == 0 {
                shoot(ui.ctx(), self.live.take());
            }
            ui.ctx().request_repaint();
        }
    }
}

impl Launcher {
    fn update(&mut self, msg: Msg, frame: &Frame) {
        for task in self.model.update(msg) {
            match task {
                Task::AskFolder(at) => self.ask_folder(at, frame),
                task => self.engine.run(task),
            }
        }
    }

    /// The system's window for choosing a folder; it waits on a thread of its own, the launcher goes on.
    fn ask_folder(&self, at: usize, frame: &Frame) {
        let game = &self.model.games[at];
        let words = Words::of(self.model.lang);
        let mut window = rfd::FileDialog::new()
            .set_title(words.folder_of(&game.port.name))
            .set_parent(frame);
        if let Some(found) = game.found() {
            window = window.set_directory(&found.folder);
        }
        let engine = self.engine.clone();
        std::thread::spawn(move || engine.chosen(at, window.pick_folder()));
    }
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

/// The sign of the launcher in the taskbar: «play» on a plate of its accent.
fn icon() -> IconData {
    const SIZE: usize = 64;
    let (plate, ink) = (theme::ACCENT.fill, theme::ACCENT.ink);
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    for i in 0..SIZE * SIZE {
        let (x, y) = ((i % SIZE) as f32 + 0.5, (i / SIZE) as f32 + 0.5);
        // how far the dot is outside of a square with round corners
        let away = |v: f32| ((v - 32.0).abs() - 18.0).max(0.0);
        let cover = (13.0 - away(x).hypot(away(y))).clamp(0.0, 1.0);
        // the triangle points right: narrower the further from its left side
        let half = (47.0 - x) * 0.62;
        let inside = (half - (y - 32.0).abs()).min(x - 23.0).clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| (f32::from(a) * (1.0 - inside) + f32::from(b) * inside) as u8;
        rgba.extend([
            mix(plate.r(), ink.r()),
            mix(plate.g(), ink.g()),
            mix(plate.b(), ink.b()),
            (cover * 255.0) as u8,
        ]);
    }
    IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}
