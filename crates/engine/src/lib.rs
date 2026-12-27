//! Does what the state asks for (`launcher_core::model::Task`), each deed on a thread of its own, and says what came of it.

mod reports;

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::Arc;
use std::time::SystemTime;

use launcher_core::build::{Build, Places, Version};
use launcher_core::model::{Attached, Event, Place, Task};
use launcher_core::port::Port;
use launcher_core::settings::Settings;
use launcher_platform::{Home, original, run};

/// Cheap to clone: a thread takes one with it.
#[derive(Clone)]
pub struct Engine(Arc<Inside>);

struct Inside {
    home: Home,
    ports: Vec<Port>,
    launcher: Version,
    say: Box<dyn Fn(Event) + Send + Sync>,
}

impl Engine {
    /// `say` is told what happened, from any thread.
    pub fn new(
        home: Home,
        ports: Vec<Port>,
        launcher: Version,
        say: impl Fn(Event) + Send + Sync + 'static,
    ) -> Engine {
        Engine(Arc::new(Inside {
            home,
            ports,
            launcher,
            say: Box::new(say),
        }))
    }

    /// Does a task. The window that asks for a folder is not the engine's: `Task::AskFolder` is done by the program, which then calls
    /// [`Engine::chosen`].
    pub fn run(&self, task: Task) {
        // in the order they come, not to write an old choice over a new one
        if let Task::Keep(settings) = &task {
            if let Err(e) = keep(&self.0.home, settings) {
                self.say(Event::NotKept(e.to_string()));
            }
            return;
        }
        let engine = self.clone();
        std::thread::spawn(move || engine.work(task));
    }

    /// The player's answer about the folder of a game.
    pub fn chosen(&self, game: usize, folder: Option<PathBuf>) {
        let answer = folder.map(|folder| {
            let lacks = original::lacks(&self.0.ports[game].original, &folder);
            (folder, lacks)
        });
        self.say(Event::Chosen(game, answer));
    }

    fn say(&self, event: Event) {
        (self.0.say)(event);
    }

    fn work(&self, task: Task) {
        let Inside { home, ports, .. } = &*self.0;
        match task {
            Task::Search(at, chosen) => {
                let found = original::find(&ports[at].original, chosen);
                log::info!("{}: the original: {found:?}", ports[at].id);
                self.say(Event::Searched(at, found));
            }
            Task::LookAtDisk(at) => {
                let build = newest(&home.versions(&ports[at].id)).map(|(build, _)| build);
                self.say(Event::Installed(at, build));
            }
            Task::Play(at, build, folder) => self.play(at, &build, &folder),
            Task::Show(place) => self.show(place),
            Task::LookAtFiles(at) => {
                let save = self.last_save(at);
                let logs = self.logs(at).into_iter();
                let sizes = logs.filter_map(|log| Some(log.metadata().ok()?.len()));
                self.say(Event::Attached(Attached {
                    log: sizes.reduce(|all, one| all + one),
                    save: save.map(|(file, size)| (stem(&file), size)),
                }));
            }
            Task::Save(at, draft, lang) => {
                let saved = self.save_report(at, &draft, lang);
                self.say(Event::Saved(saved.map_err(|e| e.to_string())));
            }
            Task::Load(..) | Task::StopLoading(_) | Task::LoadOwn => {
                log::error!("{task:?}: there is nowhere to load from yet");
            }
            Task::Keep(_) | Task::AskFolder(_) => log::error!("{task:?} is not for a thread"),
        }
    }

    fn log(&self, at: usize) -> PathBuf {
        self.0.home.game_log(&self.0.ports[at].id)
    }

    /// The log of the last run, and that of the run before it.
    fn logs(&self, at: usize) -> [PathBuf; 2] {
        let last = self.log(at);
        let before = last.with_file_name("game-before.log");
        [last, before]
    }

    fn play(&self, at: usize, build: &Build, folder: &Path) {
        let port = &self.0.ports[at];
        if let Some(file) = original::lacks(&port.original, folder) {
            log::warn!("{}: no {file} in {}", port.id, folder.display());
            return self.say(Event::OriginalGone(at));
        }
        let here = versions(&self.0.home.versions(&port.id));
        let Some((_, app)) = (here.into_iter()).find(|(it, _)| it.version == build.version) else {
            log::warn!("{}: version {} is gone", port.id, build.version);
            return self.say(Event::BuildGone(at));
        };
        match self.start(at, build, &app, folder) {
            Ok(mut child) => {
                let code = child.wait().ok().and_then(|status| status.code());
                log::info!("{} ended: {code:?}", port.id);
                self.say(Event::Ended(at, code));
            }
            Err(e) => {
                log::error!("{} did not start: {e}", port.id);
                self.say(Event::NotStarted(at, e.to_string()));
            }
        }
    }

    fn start(&self, at: usize, build: &Build, app: &Path, original: &Path) -> io::Result<Child> {
        let Inside { home, ports, .. } = &*self.0;
        let (saves, [log, before]) = (home.saves(&ports[at].id), self.logs(at));
        fs::create_dir_all(&saves)?;
        fs::create_dir_all(log.parent().unwrap_or(home.path()))?;
        // the player may start the game again before telling of a crash; a start that came to nothing has no log worth keeping
        if log.metadata().is_ok_and(|about| about.len() > 0) {
            let _ = fs::rename(&log, before);
        }
        let start = build.run.start(&Places {
            app,
            original,
            saves: &saves,
        });
        log::info!("start {start:?}");
        run::game(&start, app, File::create(&log)?)
    }

    fn show(&self, place: Place) {
        let Inside { home, ports, .. } = &*self.0;
        let shown = match place {
            Place::Original(at) => {
                original::find(&ports[at].original, chosen_of(home, &ports[at].id))
                    .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
                    .and_then(|found| run::show(&found.folder))
            }
            Place::Saves(at) => {
                let saves = home.saves(&ports[at].id);
                fs::create_dir_all(&saves).and_then(|()| run::show(&saves))
            }
            Place::Log(at) => {
                let log = self.log(at);
                if !log.is_file() {
                    return self.say(Event::NoLog);
                }
                run::show(&log)
            }
            Place::Logs(at) => run::show(self.log(at).parent().unwrap_or(home.path())),
            Place::LastSave(at) => match self.last_save(at) {
                Some((file, _)) => run::point_at(&file),
                None => Err(io::ErrorKind::NotFound.into()),
            },
            Place::Home => run::show(home.path()),
            Place::Folder(folder) => run::show(&folder),
        };
        if let Err(e) = shown {
            self.say(Event::NotShown(e.to_string()));
        }
    }

    /// The save written last, and its length.
    fn last_save(&self, at: usize) -> Option<(PathBuf, u64)> {
        let saves = self.0.home.saves(&self.0.ports[at].id);
        let files = fs::read_dir(saves).ok()?.flatten().filter_map(|entry| {
            let (path, about) = (entry.path(), entry.metadata().ok()?);
            let is_save = path.extension().is_some_and(|x| x == "json");
            let written = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            is_save.then_some((written, path, about.len()))
        });
        files.max().map(|(_, path, size)| (path, size))
    }
}

fn stem(file: &Path) -> String {
    file.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn chosen_of(home: &Home, game: &str) -> Option<PathBuf> {
    settings(home).originals.remove(game)
}

/// The settings on the disk; those of a first start when there are none. A file that cannot be read is put aside as `settings.bad`: the
/// next choice of the player is written over it.
pub fn settings(home: &Home) -> Settings {
    let file = home.settings();
    let read = match fs::read_to_string(&file) {
        Ok(text) => Settings::read(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e.to_string()),
    };
    read.unwrap_or_else(|e| {
        log::warn!("settings: {e}");
        let _ = fs::copy(&file, file.with_extension("bad"));
        Settings::default()
    })
}

/// Written aside and put in place whole: a launcher stopped halfway leaves the old ones.
fn keep(home: &Home, settings: &Settings) -> io::Result<()> {
    let text = settings.write().map_err(io::Error::other)?;
    fs::create_dir_all(home.path())?;
    let file = home.settings();
    let aside = file.with_extension("new");
    fs::write(&aside, text)?;
    fs::rename(aside, file)
}

/// The versions of a game that can be started, each with its folder.
fn versions(folder: &Path) -> Vec<(Build, PathBuf)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    (entries.map(|entry| entry.path()))
        .filter_map(|app| {
            let text = fs::read_to_string(app.join("game.toml")).ok()?;
            let build = Build::read(&text)
                .inspect_err(|e| log::warn!("{}: {e}", app.display()))
                .ok()?;
            (app.join(&build.run.exe)).is_file().then_some((build, app))
        })
        .collect()
}

fn newest(folder: &Path) -> Option<(Build, PathBuf)> {
    (versions(folder).into_iter()).max_by_key(|(build, _)| build.version)
}

#[cfg(test)]
mod tests;
