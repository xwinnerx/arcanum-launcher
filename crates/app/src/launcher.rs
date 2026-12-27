//! The window: hands the deeds of the player to the state, its tasks to the engine, and what came of them back to the state.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::Frame;
use egui::{Context, IconData, Pos2, Ui, Vec2, ViewportBuilder, ViewportCommand, vec2};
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
    /// The window was fitted to the monitor.
    fitted: bool,
}

/// The one frame that is written, how many are waited for before it, and until when.
struct Live {
    file: PathBuf,
    wait: u32,
    until: Instant,
}

pub fn version() -> Version {
    (env!("CARGO_PKG_VERSION").parse()).expect("the version of the crate is three numbers")
}

pub fn open(home: Home, live: Option<(PathBuf, u64)>) -> Done {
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
    let live = live.map(|(file, seconds)| Live {
        file,
        wait: 40,
        until: Instant::now() + Duration::from_secs(seconds),
    });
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
                fitted: false,
            }))
        }),
    )?;
    // without this line the launcher did not close, it was ended
    log::info!("closed");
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
        if !self.fitted
            && let Some(monitor) = ui.input(|i| i.viewport().monitor_size)
        {
            self.fitted = true;
            if let Some((size, at)) = fitting(monitor) {
                (ui.ctx()).send_viewport_cmd(ViewportCommand::InnerSize(size));
                (ui.ctx()).send_viewport_cmd(ViewportCommand::OuterPosition(at));
            }
        }
        while let Ok(event) = self.events.try_recv() {
            self.update(Msg::Happened(event), frame);
        }
        for msg in self.view.show(ui, &self.model) {
            self.update(msg, frame);
            ui.ctx().request_repaint();
        }
        if let Some(live) = &mut self.live {
            live.wait = live.wait.saturating_sub(1);
            if live.wait == 0 && live.until <= Instant::now() {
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
    let room = monitor - vec2(0.0, TASKBAR);
    let most = room - Vec2::splat(2.0 * AROUND);
    let wanted = Vec2::from(theme::WINDOW);
    let size = wanted.min(most).max(Vec2::from(theme::WINDOW_MIN));
    let at = ((room - size) / 2.0).max(Vec2::ZERO).to_pos2();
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

/// The sign of the launcher in the taskbar: "play" on a plate of its accent.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_stands_above_the_taskbar() {
        for (w, h) in [(1280.0, 720.0), (1366.0, 768.0), (1536.0, 864.0)] {
            let monitor = vec2(w, h);
            let (size, at) = fitting(monitor).expect("no room for the whole of it");
            assert!(
                at.y >= 0.0 && at.y + size.y <= h - 48.0,
                "{monitor}: {size} at {at}"
            );
            assert!(
                at.x >= 0.0 && at.x + size.x <= w,
                "{monitor}: {size} at {at}"
            );
        }
        for (w, h) in [(1472.0, 920.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            assert_eq!(fitting(vec2(w, h)), None, "{w}x{h}");
        }
    }
}
