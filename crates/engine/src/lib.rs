//! Does what the state asks for (`launcher_core::model::Task`), each deed on a thread of its own, and says what came of it.

mod install;
pub mod own;
mod packs;
mod patience;
mod reports;
mod saves;
pub mod setup;
mod web;

use std::fs::{self, File};
use std::io::{self, BufRead as _, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once, PoisonError, TryLockError};
use std::time::{Duration, SystemTime};

use launcher_core::build::{Build, Places, Version};
use launcher_core::card::{Listed, NotAsked, NotLoaded};
use launcher_core::model::{Attached, Event, Place as Shown, Task};
use launcher_core::port::Port;
use launcher_core::release::{Release, Releases, Stock, is_inside};
use launcher_core::settings::Settings;
use launcher_platform::installed::Place;
use launcher_platform::{Home, original, run, system};

use crate::install::{BEFORE, Failed, Source, lies_in};
use crate::patience::{BLINK, LONG, patiently, shortly};
use crate::setup::Beside;
pub use crate::web::Online;
use crate::web::{LIST, Web};

/// Cheap to clone: a thread takes one with it.
#[derive(Clone)]
pub struct Engine(Arc<Inside>);

struct Inside {
    home: Home,
    ports: Vec<Port>,
    launcher: Version,
    /// For each game, what stops the installing of its version.
    stops: Vec<Mutex<Arc<AtomicBool>>>,
    beside: Beside,
    online: Online,
    web: Web,
    /// Held by who writes or reads a list that is kept: two may ask for the same one at once.
    lists: Mutex<()>,
    /// Held by who sends feedback: the same must not go twice at once.
    mail: Mutex<()>,
    /// The settings that could not be read at the start lie in `settings.bad` now.
    aside: AtomicBool,
    /// For each game: held by who starts it or waits for its end.
    turns: Vec<Turn>,
    /// What was left of the last update of the launcher is cleared away.
    tidy: Once,
    say: Box<dyn Fn(Event) + Send + Sync>,
}

/// Of a game only one runs at a time.
#[derive(Default)]
struct Turn {
    held: Mutex<()>,
    /// One that was not started here runs, and its end is waited for.
    watched: AtomicBool,
}

impl Engine {
    /// `say` is told what happened, from any thread.
    pub fn new(
        home: Home,
        ports: Vec<Port>,
        launcher: Version,
        beside: Beside,
        online: Online,
        say: impl Fn(Event) + Send + Sync + 'static,
    ) -> Engine {
        sweep(&home, &ports);
        reports::finish(&home.reports());
        forget_old(&home.parts());
        Engine(Arc::new(Inside {
            web: Web::new(online.keys.clone(), launcher),
            online,
            lists: Mutex::default(),
            mail: Mutex::default(),
            aside: AtomicBool::default(),
            tidy: Once::new(),
            home,
            stops: ports.iter().map(|_| Mutex::default()).collect(),
            turns: ports.iter().map(|_| Turn::default()).collect(),
            ports,
            launcher,
            beside,
            say: Box::new(say),
        }))
    }

    /// Does a task. The window that asks for a folder is not the engine's: `Task::AskFolder` is done by the program, which then calls
    /// [`Engine::chosen`].
    pub fn run(&self, task: Task) {
        // in the order they come, not to write an old choice over a new one
        if let Task::Keep(settings) = &task {
            if let Err(e) = self.keep(settings, BLINK) {
                log::warn!("settings: {e}");
                self.say(Event::NotKept(system::why(&e)));
            }
            return;
        }
        // at once too: a thread that stops may be faster than one that begins
        match task {
            Task::Load(at, version) => {
                let stop = Arc::new(AtomicBool::new(false));
                *self.stop(at) = stop.clone();
                let engine = self.clone();
                std::thread::spawn(move || engine.load(at, version, &stop));
            }
            Task::StopLoading(at) => self.stop(at).store(true, Ordering::Relaxed),
            task => {
                let engine = self.clone();
                std::thread::spawn(move || engine.work(task));
            }
        }
    }

    /// Written aside and put in place whole: a launcher stopped halfway leaves the old ones. The window waits for it, so not for long.
    fn keep(&self, settings: &Settings, long: Duration) -> io::Result<()> {
        let file = self.0.home.settings();
        let never = AtomicBool::new(false);
        if settings.unread && !self.0.aside.load(Ordering::Relaxed) {
            let copied = patiently(long, &never, || fs::copy(&file, file.with_extension("bad")));
            match copied {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => self.0.aside.store(true, Ordering::Relaxed),
            }
        }
        let text = settings.write().map_err(io::Error::other)?;
        patiently(long, &never, || put(&file, &text))
    }

    fn stop(&self, at: usize) -> impl std::ops::DerefMut<Target = Arc<AtomicBool>> {
        (self.0.stops[at].lock()).unwrap_or_else(PoisonError::into_inner)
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
        let Inside { ports, .. } = &*self.0;
        match task {
            Task::Search(at, chosen) => {
                let found = original::find(&ports[at].original, chosen);
                log::info!("{}: the original: {found:?}", ports[at].id);
                self.say(Event::Searched(at, found));
            }
            Task::LookAtDisk(at) => {
                self.tell_stock(at);
                self.say(Event::Installed(at, self.builds(at)));
            }
            Task::LookIfRuns(at) => {
                if let Some(_turn) = self.turn(at)
                    && let Some((build, exe)) = self.running(at)
                {
                    self.watch(at, build, &exe);
                }
            }
            Task::LookForNewer(at) => {
                let id = &ports[at].id;
                self.tell_stock(at);
                self.say(Event::Listed(at, self.known(id)));
                let answer = self.ask(id, self.address(at));
                if answer == Ok(true) {
                    self.tell_stock(at);
                    self.say(Event::Listed(at, self.known(id)));
                }
                self.say(Event::Asked(at, answer.map(drop)));
            }
            Task::LookForOwn => self.look_for_own(),
            Task::LoadOwn(version) => self.load_own(version),
            Task::StartOwn => self.start_own(),
            Task::ReplaceOwn(target) => {
                let done = Place::of_player().and_then(|place| {
                    let (exe, version) = (std::env::current_exe()?, self.0.launcher);
                    let (home, beside) = (&self.0.home, self.0.beside);
                    own::replace(&place, home, &exe, &target, beside, version)
                });
                log::info!("updated: {done:?}");
                let done = done.map(|()| None).map_err(|e| system::why(&e));
                self.say(Event::SetUp(done));
            }
            Task::Play(at, build, folder) => self.play(at, &build, &folder),
            Task::Show(place) => self.show(place),
            Task::LookAtFiles(at) => {
                let save = self.last_save(at);
                let logs = self.all_logs(at).into_iter();
                let sizes = logs.filter_map(|(_, log)| Some(log.metadata().ok()?.len()));
                self.say(Event::Attached(Attached {
                    log: sizes.reduce(|all, one| all + one),
                    save: save.map(|(file, size)| (stem(&file), size)),
                }));
            }
            Task::Save(at, draft, lang) => {
                let saved = self.save_report(at, &draft, lang, false);
                self.say(Event::Saved(saved.map_err(|e| {
                    log::error!("feedback: {e}");
                    system::why(&e)
                })));
            }
            Task::Send(at, draft, lang) => self.send_report(at, &draft, lang),
            Task::SendWaiting => self.send_waiting(),
            Task::InstallOwn(desktop) => {
                let done = Place::of_player().and_then(|place| {
                    let (exe, version) = (std::env::current_exe()?, self.0.launcher);
                    let (home, beside) = (&self.0.home, self.0.beside);
                    setup::install(&place, home, &exe, beside, version, desktop)
                });
                log::info!("installed: {done:?}");
                let done = done.map(|shortcut| shortcut.as_ref().map(system::why));
                self.say(Event::SetUp(done.map_err(|e| system::why(&e))));
            }
            Task::BringGames => {
                let done =
                    std::env::current_exe().and_then(|exe| setup::bring_games(&self.0.home, &exe));
                log::info!("the games beside: {done:?}");
                self.say(Event::Brought(done.map_err(|e| system::why(&e))));
            }
            Task::RemoveOwn(with_saves) => {
                let ids = ports.iter().map(|port| port.id.as_str());
                let done = Place::of_player()
                    .and_then(|place| setup::remove(&place, &self.0.home, ids, with_saves));
                log::info!("removed: {done:?}");
                if let Ok(left) = done {
                    self.say(Event::Left(left));
                }
                self.say(Event::SetUp(
                    done.map(|_| None).map_err(|e| system::why(&e)),
                ));
            }
            Task::Keep(_)
            | Task::AskFolder(_)
            | Task::Load(..)
            | Task::StopLoading(_)
            | Task::Leave(_) => {
                log::error!("{task:?} is not for this thread");
            }
        }
    }

    fn address(&self, at: usize) -> Option<&str> {
        self.0.online.games.get(at)?.as_deref()
    }

    /// Asks the internet what versions there are, and keeps the answer: it is of use without a connection too. False when there is no
    /// one to ask.
    fn ask(&self, id: &str, address: Option<&str>) -> Result<bool, NotAsked> {
        // whom could it believe?
        let Some(address) = address.filter(|_| self.0.web.has_keys()) else {
            return Ok(false);
        };
        let text = self.0.web.list(id, address)?;
        // the list is read from the file it is kept in: to go on without it would be to say that there is nothing new
        self.keep_list(id, text.as_deref())
            .map(|()| true)
            .map_err(|e| {
                log::error!("{}: {e}", self.0.home.list(id).display());
                NotAsked::NotKept(system::why(&e))
            })
    }

    /// None is a list that was taken back.
    fn keep_list(&self, id: &str, text: Option<&str>) -> io::Result<()> {
        let file = self.0.home.list(id);
        let _held = self.lists();
        match text {
            Some(text) => shortly(|| put(&file, text)),
            None => match shortly(|| fs::remove_file(&file)) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                done => done,
            },
        }
    }

    fn lists(&self) -> impl Drop {
        (self.0.lists.lock()).unwrap_or_else(PoisonError::into_inner)
    }

    /// The list the internet gave last. It is compared with its signature again: it lay on the disk.
    fn kept(&self, id: &str) -> Option<Releases> {
        let file = self.0.home.list(id);
        let text = {
            let _held = self.lists();
            fs::read_to_string(&file).ok()?
        };
        (self.0.web.kept(id, &text).and_then(Releases::read))
            .inspect_err(|e| log::warn!("{}: {e}", file.display()))
            .ok()
    }

    /// What versions there are: those in the folder on the disk, and those of the internet.
    fn known(&self, id: &str) -> Listed {
        match (listed(&self.0.home.releases(id)), self.kept(id)) {
            (Listed::List(here), Some(there)) => Listed::List(here.and(there)),
            (_, Some(there)) => Listed::List(there),
            (here, None) => here,
        }
    }

    /// A version, and the places its file can be taken from: the folder on the disk if it is there, then the internet.
    fn places<'a>(
        &'a self,
        id: &str,
        address: Option<&'a str>,
        version: Version,
    ) -> Vec<(Release, Source<'a>)> {
        let folder = self.0.home.releases(id);
        let here = match listed(&folder) {
            Listed::List(list) => list.of(version).cloned(),
            _ => None,
        };
        let there = || {
            let source = Source::Web {
                web: &self.0.web,
                address: address?,
                parts: self.0.home.parts(),
                beside: folder.clone(),
            };
            Some((self.kept(id)?.of(version)?.clone(), source))
        };
        let is_here = |release: &Release| folder.join(&release.archive).is_file();
        let mut places = vec![];
        if let Some(release) = here.clone().filter(is_here) {
            places.push((release, Source::Folder(folder.clone())));
        }
        places.extend(there());
        // to say that the file is gone
        if let (true, Some(release)) = (places.is_empty(), here) {
            places.push((release, Source::Folder(folder)));
        }
        places
    }

    /// Does `deed` with a version from the first of its places, and with that from the next one when it is damaged there, or not all there.
    /// None when no list tells of that version.
    fn with_version(
        &self,
        id: &str,
        address: Option<&str>,
        version: Version,
        tell: &dyn Fn(u8),
        deed: impl Fn(&Release, &Source<'_>) -> Result<(), Failed>,
    ) -> Option<Result<(), Failed>> {
        let mut places = self.places(id, address, version).into_iter().peekable();
        while let Some((release, source)) = places.next() {
            match deed(&release, &source) {
                Err(e @ (Failed::Damaged(_) | Failed::Unread(_) | Failed::Missing))
                    if places.peek().is_some() =>
                {
                    log::warn!("{id}: {version} in {source}: {e}; there is another place");
                    // it begins anew
                    tell(0);
                }
                done => return Some(done),
            }
        }
        None
    }

    /// Tells what of the versions there are is on the disk already. The size on the card is counted with it, so it is told before the event
    /// that changes the card.
    fn tell_stock(&self, at: usize) {
        let (home, id) = (&self.0.home, &self.0.ports[at].id);
        let mut stock = Stock::new();
        for part in fs::read_dir(home.parts()).into_iter().flatten().flatten() {
            if let (Ok(name), Ok(about)) = (part.file_name().into_string(), part.metadata()) {
                stock.insert(name, about.len());
            }
        }
        let folder = home.releases(id);
        if let Listed::List(list) = self.known(id) {
            let pieces = (list.all.iter())
                .flat_map(|it| [it.own()].into_iter().chain(it.packs.iter().cloned()));
            for piece in pieces.filter(|piece| lies_in(&folder, piece)) {
                stock.insert(piece.sha256.to_ascii_lowercase(), u64::MAX);
            }
        }
        for pack in packs::all(&home.versions(id)) {
            stock.insert(pack, u64::MAX);
        }
        self.say(Event::Stock(at, stock));
    }

    /// The versions on the disk that can be started.
    fn builds(&self, at: usize) -> Vec<Build> {
        let all = versions(&self.0.home.versions(&self.0.ports[at].id));
        all.into_iter().map(|(build, _)| build).collect()
    }

    fn load(&self, at: usize, version: Version, stop: &AtomicBool) {
        let Inside { home, ports, .. } = &*self.0;
        let id = &ports[at].id;
        // it may be here already: the player went back from it
        let is_here = |builds: &[Build]| builds.iter().any(|build| build.version == version);
        let builds = self.builds(at);
        if is_here(&builds) {
            return self.say(Event::Loaded(at, builds));
        }
        // `with_version` reads the list anew: it may have changed since the launcher was opened
        log::info!("{id}: installing {version}");
        let (to, aside) = (home.versions(id), home.loading(id));
        let tell = |percent| self.say(Event::Loading(at, percent));
        let done = self.with_version(id, self.address(at), version, &tell, |release, source| {
            let install = || install::install(release, source, &to, &aside, stop, &tell);
            let mut done = install();
            let rest = home.leavings();
            // what an earlier one has left is being deleted, and takes the room for so long
            if matches!(done, Err(Failed::NoRoom(_))) && rest.exists() {
                let _ = install::cleared(&rest, LONG);
                done = install();
            }
            done?;
            self.free(id, release);
            Ok(())
        });
        let Some(done) = done else {
            log::warn!("{id}: version {version} is not in the list any more");
            let gone = system::why(&io::ErrorKind::NotFound.into());
            return self.say(Event::NotLoaded(at, NotLoaded::System(gone)));
        };
        // what came of it before it was stopped is not brought again
        self.tell_stock(at);
        self.say(match done {
            Ok(()) => {
                log::info!("{id}: {version} is installed");
                Event::Loaded(at, self.builds(at))
            }
            Err(failed) => match failed.why() {
                None => Event::Stopped(at),
                Some(why) => {
                    log::error!("{id}: {version}: {failed}");
                    Event::NotLoaded(at, why)
                }
            },
        });
    }

    /// The packs that came with the file that installed the launcher are in the version now, and would take their room twice. A launcher that
    /// is carried about whole keeps them: they may be given on from there.
    fn free(&self, id: &str, release: &Release) {
        let home = &self.0.home;
        if std::env::current_exe().is_ok_and(|exe| home.is_beside(&exe)) {
            return;
        }
        for pack in &release.packs {
            let file = home.releases(id).join(&pack.archive);
            if let Err(e) = shortly(|| fs::remove_file(&file))
                && e.kind() != io::ErrorKind::NotFound
            {
                log::warn!("{}: {e}", file.display());
            }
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

    /// What goes with feedback as "the logs", each with the name of its field: those of the game, and those of the launcher itself, without
    /// which it is not to be learned why an installation or an update came to nothing.
    fn all_logs(&self, at: usize) -> [(&'static str, PathBuf); 4] {
        let [last, before] = self.logs(at);
        let home = &self.0.home;
        [
            ("log", last),
            ("log_before", before),
            ("launcher_log", home.log()),
            ("launcher_log_before", home.log_before()),
        ]
    }

    /// The version whose program runs, started by a launcher that is closed since. Windows lets no one write to it then. The antivirus may
    /// have a program for a moment too, so it is asked more than once.
    fn running(&self, at: usize) -> Option<(Build, PathBuf)> {
        let all = versions(&self.0.home.versions(&self.0.ports[at].id));
        // a program that lies elsewhere may be started by anyone
        let all = all
            .into_iter()
            .filter(|(build, _)| is_inside(&build.run.exe))
            .map(|(build, app)| (app.join(&build.run.exe), build));
        all.into_iter().find_map(|(exe, build)| {
            let held = (0..5).all(|n| {
                if n > 0 {
                    std::thread::sleep(MOMENT / 5);
                }
                run::is_running(&exe)
            });
            held.then_some((build, exe))
        })
    }

    /// Tells of a game that was not started here, and when it is closed.
    fn watch(&self, at: usize, build: Build, exe: &Path) {
        log::info!("{}: {} runs already", self.0.ports[at].id, build.version);
        let watched = &self.0.turns[at].watched;
        watched.store(true, Ordering::Relaxed);
        self.say(Event::Runs(at, build));
        while run::is_running(exe) {
            std::thread::sleep(MOMENT);
        }
        log::info!("{}: it was closed", self.0.ports[at].id);
        self.say(Event::Closed(at));
        watched.store(false, Ordering::Relaxed);
    }

    /// Waits for the turn of a game. None when one that runs already is waited for: it is told of, and so is its end.
    fn turn(&self, at: usize) -> Option<impl Drop> {
        let turn = &self.0.turns[at];
        loop {
            match turn.held.try_lock() {
                Ok(held) => return Some(held),
                Err(TryLockError::Poisoned(held)) => return Some(held.into_inner()),
                Err(TryLockError::WouldBlock) if turn.watched.load(Ordering::Relaxed) => {
                    return None;
                }
                Err(TryLockError::WouldBlock) => std::thread::sleep(MOMENT / 20),
            }
        }
    }

    fn play(&self, at: usize, build: &Build, folder: &Path) {
        let port = &self.0.ports[at];
        // two of them would write into the same saves
        let Some(_turn) = self.turn(at) else { return };
        if let Some((build, exe)) = self.running(at) {
            return self.watch(at, build, &exe);
        }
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
                let code = child.wait().ok().and_then(run::code);
                log::info!("{} ended: {code:?}", port.id);
                note(&self.log(at), &ended(code));
                self.say(Event::Ended(at, code));
            }
            Err(e) => {
                log::error!("{} did not start: {e}", port.id);
                note(&self.log(at), &format!("{NOT_STARTED}: {e}"));
                self.say(Event::NotStarted(at, system::why(&e)));
            }
        }
    }

    fn start(&self, at: usize, build: &Build, app: &Path, original: &Path) -> io::Result<Child> {
        let Inside { home, ports, .. } = &*self.0;
        let (saves, [log, before]) = (home.saves(&ports[at].id), self.logs(at));
        fs::create_dir_all(&saves)?;
        fs::create_dir_all(log.parent().unwrap_or(home.path()))?;
        put_aside(&log, &before);
        let built = build.built.as_deref().unwrap_or("?");
        note(
            &log,
            &format!("{} {}, built {built}", ports[at].name, build.version),
        );
        let id = &ports[at].id;
        let wrote = saves::before(home, id, build.version)?;
        let start = build.run.start(&Places {
            app,
            original,
            saves: &saves,
        });
        log::info!("start {start:?}");
        // a log that cannot be written does not stand in the way of the game
        let log = (File::options().append(true).create(true).open(&log))
            .inspect_err(|e| log::warn!("{}: {e}", log.display()));
        run::game(&start, app, log.ok()).inspect_err(|_| saves::not_started(home, id, wrote))
    }

    fn show(&self, place: Shown) {
        let Inside { home, ports, .. } = &*self.0;
        let shown = match place {
            Shown::Original(at) => {
                original::find(&ports[at].original, chosen_of(home, &ports[at].id))
                    .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
                    .and_then(|found| run::show(&found.folder))
            }
            Shown::Saves(at) => {
                let saves = home.saves(&ports[at].id);
                fs::create_dir_all(&saves).and_then(|()| run::show(&saves))
            }
            Shown::Backups(at) => {
                let backups = home.backups(&ports[at].id);
                if !saves::are_copied(&backups) {
                    return self.say(Event::NoCopies);
                }
                run::show(&backups)
            }
            Shown::Log(at) => {
                let log = self.log(at);
                if !log.is_file() {
                    return self.say(Event::NoLog);
                }
                run::show(&log)
            }
            Shown::Logs(at) => {
                let of_game = self.log(at).parent().map(Path::to_owned);
                let of_game = of_game.filter(|folder| folder.is_dir());
                run::show(of_game.as_deref().unwrap_or(home.path()))
            }
            Shown::LastSave(at) => match self.last_save(at) {
                Some((file, _)) => run::point_at(&file),
                None => Err(io::ErrorKind::NotFound.into()),
            },
            Shown::Home => run::show(home.path()),
            Shown::Security => run::show_security(),
            Shown::Folder(folder) => run::show(&folder),
        };
        if let Err(e) = shown {
            log::warn!("not shown: {e}");
            self.say(Event::NotShown(system::why(&e)));
        }
    }

    /// The save written last, and its length.
    fn last_save(&self, at: usize) -> Option<(PathBuf, u64)> {
        let saves = self.0.home.saves(&self.0.ports[at].id);
        let all = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten();
        // those of another module lie in a folder of its name
        let modules = all(&saves).map(|entry| entry.path());
        let folders = modules.filter(|path| path.is_dir()).chain([saves.clone()]);
        let files = folders.flat_map(|folder| all(&folder).collect::<Vec<_>>());
        let files = files.filter_map(|entry| {
            let (path, about) = (entry.path(), entry.metadata().ok()?);
            let is_save = about.is_file() && path.extension().is_some_and(|x| x == "json");
            let written = about.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            is_save.then_some((written, path, about.len()))
        });
        files.max().map(|(_, path, size)| (path, size))
    }
}

/// How long a program is looked at before it is said to run, and how often after that.
const MOMENT: Duration = Duration::from_secs(1);

/// The list of versions in that folder.
fn listed(folder: &Path) -> Listed {
    let file = folder.join(LIST);
    let read = match fs::read_to_string(&file) {
        Ok(text) => Releases::read(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Listed::Nothing,
        Err(e) => Err(e.to_string()),
    };
    match read {
        Ok(list) => Listed::List(list),
        Err(e) => {
            log::warn!("{}: {e}", file.display());
            Listed::Unreadable
        }
    }
}

/// How each line of the launcher's own begins in the log of the game.
const NOTE: &str = "[launcher] ";

const ENDED_WELL: &str = "ended well";

/// How the line begins that says the game did not start.
const NOT_STARTED: &str = "did not start";

/// The version the log is of: its first line is the launcher's.
fn version_in(log: &Path, name: &str) -> Option<Version> {
    let mut line = String::new();
    let file = File::open(log).ok()?;
    io::BufReader::new(file.take(256))
        .read_line(&mut line)
        .ok()?;
    let rest = line.strip_prefix(NOTE)?.strip_prefix(name)?;
    rest.split(',').next()?.trim().parse().ok()
}

/// A line of the launcher's own in the log of the game: which version ran and how it ended go with feedback.
fn note(log: &Path, text: &str) {
    let file = File::options().append(true).create(true).open(log);
    if let Err(e) = file.and_then(|mut file| writeln!(file, "{NOTE}{text}")) {
        log::warn!("{}: {e}", log.display());
    }
}

fn ended(code: Option<i32>) -> String {
    match code {
        Some(0) => ENDED_WELL.to_owned(),
        // the codes of Windows are known by this look: 0xC0000005
        Some(code) => format!("ended with an error: {code} ({code:#010X})"),
        None => "was stopped by the system".to_owned(),
    }
}

/// The log of the last run becomes that of the run before: the player may start the game again before telling of a crash. A start that
/// came to nothing is not worth losing an older one for. When the file cannot be moved, the next run is written after it.
fn put_aside(log: &Path, before: &Path) {
    const LITTLE: u64 = 4096;
    let Ok(about) = log.metadata() else { return };
    let nothing = about.len() < LITTLE
        && fs::read_to_string(log).is_ok_and(|text| text.contains(&format!("{NOTE}{NOT_STARTED}")));
    let moved = match nothing {
        true => fs::remove_file(log),
        false => fs::rename(log, before),
    };
    if let Err(e) = moved {
        log::warn!("{}: {e}", log.display());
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
/// next choice of the player is written over it. When it cannot be copied either, that is told by `unread`.
pub fn settings(home: &Home) -> Settings {
    let file = home.settings();
    let never = AtomicBool::new(false);
    let read = match patiently(BLINK, &never, || fs::read_to_string(&file)) {
        Ok(text) => Settings::read(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e.to_string()),
    };
    read.unwrap_or_else(|e| {
        log::warn!("settings: {e}");
        let bad = file.with_extension("bad");
        match fs::copy(&file, &bad) {
            // it was only held, and has been let go since
            Ok(_) => (fs::read_to_string(&bad).ok())
                .and_then(|text| Settings::read(&text).ok())
                .unwrap_or_default(),
            Err(e) => {
                log::warn!("settings.bad: {e}");
                Settings {
                    unread: true,
                    ..Settings::default()
                }
            }
        }
    })
}

/// Written aside and put in place whole, when it is on the disk for sure: after a power cut there is the old one or the new one.
fn put(file: &Path, text: &str) -> io::Result<()> {
    fs::create_dir_all(file.parent().unwrap_or(file))?;
    let aside = file.with_extension("new");
    let mut new = File::create(&aside)?;
    new.write_all(text.as_bytes())?;
    new.sync_all()?;
    // an open file may not be given another name in Windows
    drop(new);
    fs::rename(aside, file)?;
    name_for_sure(file);
    Ok(())
}

/// A new name is in the folder above it, which Linux and macOS write down when they like. Windows does not open a folder so, and needs none
/// of it. What cannot be done here is no fault: the file itself is there.
fn name_for_sure(file: &Path) {
    if let Some(folder) = file.parent().and_then(|folder| File::open(folder).ok()) {
        let _ = folder.sync_all();
    }
}

/// Clears away what a launcher closed halfway has left. It may be thousands of files, and the window waits: they are moved away at once
/// and deleted meanwhile.
fn sweep(home: &Home, ports: &[Port]) {
    let old = home.leavings();
    let now = SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default();
    let away = |folder: &Path, name: &str| {
        fs::create_dir_all(&old)?;
        fs::rename(folder, old.join(format!("{name}-{}", now.as_nanos())))
    };
    let tell = |folder: &Path, done: io::Result<()>| {
        if let Err(e) = done {
            log::warn!("{}: {e}", folder.display());
        }
    };
    for port in ports {
        let rest = home.loading(&port.id);
        if rest.exists() {
            let done = away(&rest, &port.id).or_else(|_| fs::remove_dir_all(&rest));
            tell(&rest, done);
        }
        // a version was being put into the place of an older folder: the new one is there, or the older one is to come back
        let versions = home.versions(&port.id);
        for before in fs::read_dir(&versions).into_iter().flatten().flatten() {
            let name = before.file_name().to_string_lossy().into_owned();
            // what is called in another way is not the launcher's
            let version = name.strip_suffix(BEFORE);
            let Some(version) = version.filter(|it| it.parse::<Version>().is_ok()) else {
                continue;
            };
            let (before, place) = (before.path(), versions.join(version));
            let done = match place.exists() {
                true => away(&before, &format!("{}-{name}", port.id)),
                false => fs::rename(&before, place),
            };
            tell(&before, done);
        }
    }
    if old.exists() {
        std::thread::spawn(move || {
            if let Err(e) = install::clear(&old) {
                log::warn!("{}: {e}", old.display());
            }
        });
    }
}

/// Files that were begun and not asked for again since.
fn forget_old(parts: &Path) {
    const LONG: Duration = Duration::from_secs(14 * 24 * 60 * 60);
    for part in fs::read_dir(parts).into_iter().flatten().flatten() {
        let is_old = (part.metadata().and_then(|it| it.modified()))
            .is_ok_and(|day| day.elapsed().is_ok_and(|long| long > LONG));
        if is_old && let Err(e) = fs::remove_file(part.path()) {
            log::warn!("{}: {e}", part.path().display());
        }
    }
}

/// The versions of a game that can be started, each with its folder. The folder is called by the version: one with another name is a
/// copy, or is not all there yet.
fn versions(folder: &Path) -> Vec<(Build, PathBuf)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    (entries.map(|entry| entry.path()))
        .filter_map(|app| {
            let text = fs::read_to_string(app.join("game.toml")).ok()?;
            let build = Build::read(&text)
                .inspect_err(|e| log::warn!("{}: {e}", app.display()))
                .ok()?;
            let named = app.file_name()? == build.version.to_string().as_str();
            (named && app.join(&build.run.exe).is_file()).then_some((build, app))
        })
        .collect()
}

#[cfg(test)]
mod tests;
