//! The state of the launcher, what a deed of the player or an event changes in it, and what is to be done for it. The window shows the
//! state and says what the player did; the engine does the tasks and says what came of them.

use std::path::PathBuf;

use crate::build::{Build, Version};
use crate::card::{
    Asked, Card, Copy, Deed, Found, Game, Listed, Loading, Newer, NotAsked, NotLoaded, Store,
    Trouble,
};
use crate::port::Lang;
use crate::release::Stock;
use crate::report::{Draft, NotSent};
use crate::settings::Settings;
use crate::setup::{Left, Next, Setup, Stage, Step, What};
use crate::system::System;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Games,
    News,
    Thanks,
}

/// A window over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Report,
    Settings,
    /// What to allow when the system or the antivirus is in the way.
    Protection,
}

/// The launcher itself.
#[derive(Clone, Debug)]
pub struct Own {
    pub version: Version,
    /// A newer launcher is out; the player takes it when they want to.
    pub newer: Option<Version>,
    pub home: PathBuf,
    /// The program on the disk; while this one updates it, that which it takes the place of.
    pub exe: PathBuf,
    pub update: Update,
    pub system: System,
    /// The settings have a button that takes the launcher away: only when it is an installed one, and not in Windows, which has a list of
    /// programs for that.
    pub removes_itself: bool,
}

/// How far the launcher is with updating itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Update {
    #[default]
    No,
    /// In per cent.
    Loading(u8),
    /// The new one is being started; this one closes.
    Starting,
}

/// What the launcher would cut off if it started anew to update itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    Game,
    Installing,
    Report,
}

/// Why the system did not do what it was asked. Its own words go to the log of the launcher: they are in the language the system gives
/// them in, which need not be that of the launcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Gone,
    Denied,
    /// The antivirus has stopped it, or a rule of Windows for programs it does not know.
    Blocked,
    /// Another program holds the file.
    Busy,
    DiskFull,
    /// Another file has that name.
    Taken,
    /// Something else, by its number in the system when it has one.
    Other(Option<i32>),
}

impl Why {
    /// Could the player allow it?
    pub fn is_of_protection(self) -> bool {
        matches!(self, Why::Denied | Why::Blocked)
    }
}

/// A line at the bottom of the window: what came of a deed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    Saved(PathBuf),
    NotSaved(Why),
    /// It is saved and on its way.
    Sending,
    /// It is there under this number.
    Sent(u32),
    /// It is kept in that folder.
    NotSent(PathBuf, NotSent),
    NotShown(Why),
    NoLog,
    NotKept(Why),
    /// The version before is played again; the copies of the saves are those of this game.
    Back(Version, usize),
    NoCopies,
    /// The player asked for a newer version, and there is none.
    NothingNew,
    /// The player asked, and this one can be had.
    Out(Version),
    NotAsked(NotAsked),
    /// The launcher is not updated until that is over.
    OwnWaits(Busy),
    /// The launcher is not taken away now, for this is going on.
    NotRemoved(Busy),
    OwnNotLoaded(NotLoaded),
    /// This is the new version.
    Updated(Version),
}

/// What can go with feedback: how long the logs of the last two runs are together, and the name and length of the last save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attached {
    pub log: Option<u64>,
    pub save: Option<(String, u64)>,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub lang: Lang,
    pub page: Page,
    pub over: Option<Over>,
    pub games: Vec<Game>,
    /// The game feedback is about: the one started last.
    pub about: usize,
    pub own: Own,
    pub note: Option<Note>,
    pub attached: Attached,
    /// There is a letter that is not saved yet, in an open form or in one that was closed: only the window has its text.
    pub letter: bool,
    /// How many pieces of feedback were saved since the window was opened: by it the form knows that its own is.
    pub saved: usize,
    pub settings: Settings,
    /// The launcher is being installed or taken away: the window shows only that.
    pub setup: Option<Setup>,
}

/// Something the system is asked to show: a folder, a file or a window of its own.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Original(usize),
    Saves(usize),
    /// The copies of the saves made when the version changed.
    Backups(usize),
    Log(usize),
    /// The folder of the logs: feedback takes that of the run before too.
    Logs(usize),
    /// The last save of a game, as a file.
    LastSave(usize),
    Home,
    Folder(PathBuf),
    /// The window of the system for its protection. It is not offered in Linux: every Linux has its own.
    Security,
}

#[derive(Clone, Debug)]
pub enum Msg {
    Speak(Lang),
    Go(Page),
    Open(Over),
    Close,
    Do(usize, Deed),
    Show(Place),
    Send(Draft),
    UpdateOwn,
    /// Close this window and open the one that takes the launcher away.
    RemoveOwn,
    /// A button of the window that installs.
    Setup(Step),
    /// The box in the window that installs or removes.
    Tick(bool),
    /// The line at the bottom has been read.
    Forget,
    Happened(Event),
}

#[derive(Clone, Debug)]
pub enum Event {
    /// The computer was searched for the original of a game.
    Searched(usize, Option<Found>),
    /// The player chose a folder, or none; the name is of what the folder lacks.
    Chosen(usize, Option<(PathBuf, Option<String>)>),
    /// The versions of a game there are on the disk.
    Installed(usize, Vec<Build>),
    /// What of the versions in the list is on the disk already. It is told before what may change the size on the card.
    Stock(usize, Stock),
    /// What versions there are to be had: those known on the disk at first, then those of the internet too.
    Listed(usize, Listed),
    /// The internet has answered, or has not.
    Asked(usize, Result<(), NotAsked>),
    NotStarted(usize, Why),
    /// The version that was to be started is not on the disk any more.
    BuildGone(usize),
    /// The folder of the original is gone since it was found.
    OriginalGone(usize),
    Ended(usize, Option<i32>),
    /// It runs, though it was not started from this window: the launcher was closed meanwhile.
    Runs(usize, Build),
    /// That one was closed; how it ended is not known.
    Closed(usize),
    /// So much of a version is installed, in per cent.
    Loading(usize, u8),
    /// It is, and these are on the disk now.
    Loaded(usize, Vec<Build>),
    /// The player stopped it.
    Stopped(usize),
    NotLoaded(usize, NotLoaded),
    Attached(Attached),
    Saved(Result<PathBuf, Why>),
    /// It is saved, and now it is sent.
    Sending,
    Sent(Result<u32, (PathBuf, NotSent)>),
    /// What waited since an earlier time is there now; the last of it under this number.
    SentLate(u32),
    NotShown(Why),
    NoLog,
    /// The saves were not copied yet.
    NoCopies,
    NotKept(Why),
    /// What launchers there are to be had.
    OwnListed(Listed),
    /// So much of the new launcher is here, in per cent.
    OwnLoading(u8),
    OwnLoaded,
    /// It runs, and waits for this one to be closed.
    OwnStarted,
    OwnNotLoaded(NotLoaded),
    /// The versions of the games are taken along.
    Brought(Result<(), Why>),
    /// What there still is after removing.
    Left(Left),
    /// The launcher is installed or taken away; and why a shortcut was not made.
    SetUp(Result<Option<Why>, Why>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// Look for the original; the folder the player once chose is looked at first.
    Search(usize, Option<PathBuf>),
    LookAtDisk(usize),
    /// Does the game run already?
    LookIfRuns(usize),
    LookForNewer(usize),
    AskFolder(usize),
    Play(usize, Build, PathBuf),
    Load(usize, Version),
    StopLoading(usize),
    LookForOwn,
    /// Bring the program of a newer launcher.
    LoadOwn(Version),
    /// Start it; it takes the place of this one.
    StartOwn,
    /// Take the place of that program.
    ReplaceOwn(PathBuf),
    /// Take the versions of the games that lie beside this program to the launcher that is installed.
    BringGames,
    /// Install the launcher itself, with a shortcut on the desktop or without.
    InstallOwn(bool),
    /// Take the launcher away; with the saves, settings and feedback, or without.
    RemoveOwn(bool),
    /// Close the window.
    Leave(Next),
    Show(Place),
    LookAtFiles(usize),
    Save(usize, Draft, Lang),
    /// Save it, and send it.
    Send(usize, Draft, Lang),
    /// Send what could not be sent before.
    SendWaiting,
    Keep(Settings),
}

impl Model {
    /// The state at the start, and what is to be found out first.
    pub fn new(
        settings: Settings,
        windows: Lang,
        games: Vec<Game>,
        own: Own,
    ) -> (Model, Vec<Task>) {
        let model = Model {
            lang: settings.lang.unwrap_or(windows),
            page: Page::Games,
            over: None,
            games,
            about: 0,
            own,
            note: None,
            attached: Attached::default(),
            letter: false,
            saved: 0,
            settings,
            setup: None,
        };
        let tasks = (0..model.games.len())
            .flat_map(|at| {
                let disk = [
                    Task::LookIfRuns(at),
                    Task::LookAtDisk(at),
                    Task::LookForNewer(at),
                ];
                model.search(at).into_iter().chain(disk)
            })
            .chain([Task::LookForOwn, Task::SendWaiting])
            .collect();
        (model, tasks)
    }

    /// Is there an address feedback about that game is sent to?
    pub fn sends(&self) -> bool {
        let game = self.games.get(self.about);
        game.is_some_and(|game| game.port.feedback.is_some())
    }

    fn search(&self, at: usize) -> Option<Task> {
        let id = &self.games.get(at)?.port.id;
        Some(Task::Search(at, self.settings.originals.get(id).cloned()))
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Task> {
        match msg {
            Msg::Speak(lang) => {
                self.lang = lang;
                self.settings.lang = Some(lang);
                let removes =
                    |setup: Setup| setup.what == What::Remove && setup.stage != Stage::Asking;
                if self.setup.is_some_and(removes) {
                    // the settings may be gone already, and would be written anew
                    return vec![];
                }
                return vec![Task::Keep(self.settings.clone())];
            }
            Msg::Go(page) => {
                self.forget_folders();
                self.page = page;
                self.over = None;
            }
            // the window is about to be closed
            Msg::Open(_) if self.own.update == Update::Starting => {}
            Msg::Open(over) => {
                self.forget_folders();
                self.over = Some(over);
                self.note = None;
                if over == Over::Report {
                    self.attached = Attached::default();
                    return vec![Task::LookAtFiles(self.about)];
                }
            }
            Msg::Close => {
                self.forget_folders();
                self.over = None;
            }
            Msg::Do(game, deed) => return self.deed(game, deed),
            Msg::Show(place) => return vec![Task::Show(place)],
            Msg::Send(draft) if draft.is_told() => {
                self.over = None;
                // what is told next is about this one
                self.note = None;
                let (about, lang) = (self.about, self.lang);
                return vec![match self.sends() {
                    true => Task::Send(about, draft, lang),
                    false => Task::Save(about, draft, lang),
                }];
            }
            Msg::Send(_) => {}
            Msg::UpdateOwn => return self.update_own(),
            Msg::RemoveOwn => return self.remove_own(),
            Msg::Setup(step) => return self.step(step),
            Msg::Tick(ticked) => {
                if let Some(setup) = &mut self.setup {
                    setup.ticked = ticked;
                }
            }
            Msg::Forget => self.note = None,
            Msg::Happened(event) => return self.happened(event),
        }
        vec![]
    }

    fn update_own(&mut self) -> Vec<Task> {
        let Some(version) = self.own.newer else {
            return vec![];
        };
        if self.own.update != Update::No {
            return vec![];
        }
        if let Some(busy) = self.busy() {
            self.note = Some(Note::OwnWaits(busy));
            return vec![];
        }
        self.own.update = Update::Loading(0);
        self.note = None;
        vec![Task::LoadOwn(version)]
    }

    /// It asks before anything is taken away. What is going on is not cut off.
    fn remove_own(&mut self) -> Vec<Task> {
        if !self.own.removes_itself || self.own.update != Update::No {
            return vec![];
        }
        if let Some(busy) = self.busy() {
            self.over = None;
            self.note = Some(Note::NotRemoved(busy));
            return vec![];
        }
        vec![Task::Leave(Next::Remove)]
    }

    fn busy(&self) -> Option<Busy> {
        if self.games.iter().any(|game| game.running) {
            Some(Busy::Game)
        } else if self.games.iter().any(|game| game.loading.is_some()) {
            Some(Busy::Installing)
        } else {
            (self.letter || self.over == Some(Over::Report)).then_some(Busy::Report)
        }
    }

    fn step(&mut self, step: Step) -> Vec<Task> {
        let own = self.own.version;
        let Some(setup) = self.setup.as_mut().filter(|it| it.offers(step, own)) else {
            return vec![];
        };
        vec![match step {
            Step::Install if setup.what == What::Update => {
                setup.stage = Stage::Working;
                Task::ReplaceOwn(self.own.exe.clone())
            }
            Step::Install => {
                setup.stage = Stage::Working;
                Task::InstallOwn(setup.ticked)
            }
            Step::Remove => {
                setup.stage = Stage::Working;
                Task::RemoveOwn(setup.ticked)
            }
            // a newer game may have come with this file, though the launcher is the same
            Step::Open if setup.stage == Stage::Asking => {
                setup.stage = Stage::Working;
                Task::BringGames
            }
            Step::Open => Task::Leave(Next::Launcher),
            Step::ShowRest => Task::Show(Place::Home),
            Step::Close => Task::Leave(Next::Nothing),
        }]
    }

    fn deed(&mut self, at: usize, deed: Deed) -> Vec<Task> {
        if self.own.update == Update::Starting {
            // the window is about to be closed
            return vec![];
        }
        let Some(game) = self.games.get_mut(at) else {
            return vec![];
        };
        // another folder is chosen from the menu of the card too, whatever its buttons are
        let from_menu = match deed {
            Deed::ChooseFolder => !game.running,
            Deed::Back(version) => {
                !game.running && game.loading.is_none() && game.before() == Some(version)
            }
            Deed::Ask => game.can_ask(),
            _ => false,
        };
        if !from_menu && !game.card().offers(deed) {
            return vec![];
        }
        match deed {
            Deed::ChooseFolder if game.asking => vec![],
            Deed::ChooseFolder => {
                game.asking = true;
                vec![Task::AskFolder(at)]
            }
            Deed::Ask => {
                // after "Check again" the card itself says what came of it
                game.by_hand = game.card() != Card::Unasked;
                game.asked = Asked::Asking;
                (game.trouble, game.not_loaded) = (None, None);
                self.note = None;
                let own = (self.own.update == Update::No).then_some(Task::LookForOwn);
                [Task::LookForNewer(at)].into_iter().chain(own).collect()
            }
            Deed::Play => {
                let (Some(build), Some(found)) = (game.build.clone(), game.found()) else {
                    return vec![];
                };
                let folder = found.folder.clone();
                // from this moment: a second press must not start a second game
                game.running = true;
                // what was seen is forgotten; what stood behind it is told next
                if game.trouble.take().is_none() {
                    game.not_loaded = None;
                }
                self.about = at;
                vec![Task::Play(at, build, folder)]
            }
            Deed::Install | Deed::Update(_) => {
                let version = match (deed, game.newer) {
                    (Deed::Update(version), _) | (_, Newer::Out(version)) => version,
                    _ => return vec![],
                };
                // from this moment: a second press must not start a second one
                game.loading = Some(Loading {
                    version,
                    percent: 0,
                });
                (game.trouble, game.not_loaded) = (None, None);
                // forward again: what was said of going back is over
                if matches!(self.note, Some(Note::Back(_, of)) if of == at) {
                    self.note = None;
                }
                vec![Task::Load(at, version)]
            }
            Deed::Back(version) => {
                (game.trouble, game.not_loaded) = (None, None);
                (self.settings.versions).insert(game.port.id.clone(), version);
                self.choose(at);
                self.note = Some(Note::Back(version, at));
                vec![Task::Keep(self.settings.clone())]
            }
            Deed::Cancel => vec![Task::StopLoading(at)],
        }
    }

    fn happened(&mut self, event: Event) -> Vec<Task> {
        match event {
            Event::Attached(attached) => self.attached = attached,
            Event::Saved(Ok(folder)) => {
                self.saved += 1;
                self.note = Some(Note::Saved(folder));
            }
            Event::Saved(Err(why)) => self.note = Some(Note::NotSaved(why)),
            Event::Sending => {
                self.saved += 1;
                self.note = Some(Note::Sending);
            }
            Event::Sent(Ok(number)) => self.note = Some(Note::Sent(number)),
            Event::Sent(Err((folder, why))) => self.note = Some(Note::NotSent(folder, why)),
            // nobody waits for it: what is told already stays
            Event::SentLate(number) => {
                self.note.get_or_insert(Note::Sent(number));
            }
            Event::NotShown(why) => self.note = Some(Note::NotShown(why)),
            Event::NoLog => self.note = Some(Note::NoLog),
            Event::NoCopies => self.note = Some(Note::NoCopies),
            Event::NotKept(why) => self.note = Some(Note::NotKept(why)),
            Event::OwnListed(listed) => {
                let own = self.own.version;
                let newest = match &listed {
                    Listed::List(list) => list.newest_for(own).map(|release| release.version),
                    _ => None,
                };
                self.own.newer = newest.filter(|version| *version > own);
            }
            Event::OwnLoading(percent) => self.own.update = Update::Loading(percent),
            Event::OwnLoaded => {
                // the player has not been waiting idly
                if let Some(busy) = self.busy() {
                    self.own.update = Update::No;
                    self.note = Some(Note::OwnWaits(busy));
                    return vec![];
                }
                self.own.update = Update::Starting;
                return vec![Task::StartOwn];
            }
            Event::OwnStarted => return vec![Task::Leave(Next::Nothing)],
            Event::OwnNotLoaded(why) => {
                self.own.update = Update::No;
                self.note = Some(Note::OwnNotLoaded(why));
                if why.is_gone() {
                    return vec![Task::LookForOwn];
                }
            }
            Event::Brought(done) => {
                let Some(setup) = &mut self.setup else {
                    return vec![];
                };
                match done {
                    Ok(()) => {
                        setup.stage = Stage::Asking;
                        return vec![Task::Leave(Next::Launcher)];
                    }
                    Err(why) => setup.stage = Stage::NotBrought(why),
                }
            }
            Event::Left(left) => {
                if let Some(setup) = &mut self.setup {
                    setup.left = left;
                }
            }
            Event::SetUp(done) => {
                if let Some(setup) = &mut self.setup {
                    setup.stage = done.map_or_else(Stage::Failed, Stage::Done);
                    if setup.what == What::Update && done.is_ok() {
                        return vec![Task::Leave(Next::Updated)];
                    }
                }
            }
            Event::Searched(at, found) => self.with(at, |game| {
                // the player may have shown the folder before a slow search came to its end
                if game.copy == Copy::Looking {
                    game.copy = found.map_or(Copy::Missing, Copy::Found);
                }
            }),
            Event::Chosen(at, answer) => return self.chosen(at, answer),
            Event::Installed(at, builds) => {
                self.with(at, |game| {
                    game.builds = builds;
                    game.looked = true;
                });
                self.choose(at);
            }
            Event::Stock(at, stock) => self.with(at, |game| game.stock = stock),
            Event::Listed(at, listed) => {
                self.with(at, |game| game.listed = listed);
                self.choose(at);
            }
            Event::Asked(at, answer) => self.asked(at, answer),
            Event::Loading(at, percent) => self.with(at, |game| {
                if let Some(loading) = &mut game.loading {
                    loading.percent = percent;
                }
            }),
            Event::Loaded(at, builds) => {
                self.with(at, |game| {
                    game.loading = None;
                    game.builds = builds;
                });
                // the player asked for the new one: it is played from now on
                let held = (self.games.get(at))
                    .and_then(|game| self.settings.versions.remove(&game.port.id));
                self.choose(at);
                if held.is_some() {
                    return vec![Task::Keep(self.settings.clone())];
                }
            }
            Event::Stopped(at) => self.with(at, |game| game.loading = None),
            Event::NotStarted(at, why) => {
                self.with(at, |game| game.trouble = Some(Trouble::NotStarted(why)));
                self.over(at);
            }
            Event::BuildGone(at) => {
                self.over(at);
                return vec![Task::LookAtDisk(at)];
            }
            Event::OriginalGone(at) => {
                self.with(at, |game| game.copy = Copy::Looking);
                self.over(at);
                // it may be in a store too
                return self.search(at).into_iter().collect();
            }
            Event::Ended(at, code) => {
                if code != Some(0) {
                    self.with(at, |game| game.trouble = Some(Trouble::Crashed(code)));
                }
                self.over(at);
            }
            Event::Runs(at, build) => self.with(at, |game| {
                // the card tells of the one that runs
                game.build = Some(build);
                game.running = true;
            }),
            Event::Closed(at) => self.over(at),
            Event::NotLoaded(at, why) => {
                self.with(at, |game| {
                    game.loading = None;
                    game.not_loaded = Some(why);
                });
                if why.is_gone() {
                    return vec![Task::LookForNewer(at)];
                }
            }
        }
        vec![]
    }

    fn asked(&mut self, at: usize, answer: Result<(), NotAsked>) {
        self.with(at, |game| {
            game.asked = answer.map_or_else(Asked::No, |()| Asked::Yes);
        });
        self.choose(at);
        self.answer(at);
    }

    /// Tells the player who asked for a newer version what came of it. While the game runs it is not known what is newer.
    fn answer(&mut self, at: usize) {
        let Some(game) = self.games.get_mut(at).filter(|game| !game.running) else {
            return;
        };
        if game.asked == Asked::Asking || !std::mem::take(&mut game.by_hand) {
            return;
        }
        self.note = match (game.asked, game.newer, game.card()) {
            (Asked::No(why), ..) => Some(Note::NotAsked(why)),
            (_, Newer::No, _) => Some(Note::NothingNew),
            // the card says it
            (_, _, Card::Newer(_) | Card::Loading(_) | Card::Updating(_)) => return,
            (_, Newer::Out(version), _) => Some(Note::Out(version)),
            _ => return,
        };
    }

    /// The game does not run any more: a version that came meanwhile takes its turn.
    fn over(&mut self, at: usize) {
        self.with(at, |game| game.running = false);
        self.choose(at);
        self.answer(at);
    }

    /// Of the versions on the disk, the one that is played: that which the player went back to, else the newest. And what there is newer
    /// than it. The disk and the list are looked at at once, and either may answer first.
    fn choose(&mut self, at: usize) {
        let launcher = self.own.version;
        // while one runs, it is that one the card tells of
        let Some(game) = self.games.get_mut(at).filter(|game| !game.running) else {
            return;
        };
        let newest = game.builds.iter().max_by_key(|build| build.version);
        let held = self.settings.versions.get(&game.port.id);
        let held = held.and_then(|v| game.builds.iter().find(|build| build.version == *v));
        let build = held.or(newest).cloned();
        let have = build.as_ref().map(|build| build.version);
        let here = newest.map(|build| build.version);
        game.build = build;
        let list = match &game.listed {
            Listed::List(list) => Some(list),
            _ => None,
        };
        let out = list.and_then(|list| list.newest_for(launcher));
        let out = out.map(|release| release.version).max(here);
        let top = list.and_then(|list| list.newest()).map(|r| r.version);
        game.newer = match (out, top) {
            (Some(out), _) if Some(out) > have => Newer::Out(out),
            (_, Some(top)) if Some(top) > have => Newer::ForNewerLauncher(top),
            _ if game.listed == Listed::Unreadable || matches!(game.asked, Asked::No(_)) => {
                Newer::Unknown
            }
            _ => Newer::No,
        };
    }

    /// The player's answer about the folder. A wrong one takes nothing away: the game that was found stays found.
    fn chosen(&mut self, at: usize, answer: Option<(PathBuf, Option<String>)>) -> Vec<Task> {
        let Some(game) = self.games.get_mut(at) else {
            return vec![];
        };
        game.asking = false;
        match answer {
            None => vec![],
            Some((_, Some(file))) => {
                game.trouble = Some(Trouble::WrongFolder(file));
                vec![]
            }
            Some((folder, None)) => {
                game.trouble = None;
                game.copy = Copy::Found(Found {
                    folder: folder.clone(),
                    store: Store::Chosen,
                });
                (self.settings.originals).insert(game.port.id.clone(), folder);
                vec![Task::Keep(self.settings.clone())]
            }
        }
    }

    /// A wrong folder was told of and seen: a game that has a right one goes on as before.
    fn forget_folders(&mut self) {
        for game in &mut self.games {
            let wrong = matches!(game.trouble, Some(Trouble::WrongFolder(_)));
            if wrong && game.found().is_some() {
                game.trouble = None;
            }
        }
    }

    fn with(&mut self, at: usize, change: impl FnOnce(&mut Game)) {
        if let Some(game) = self.games.get_mut(at) {
            change(game);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::tests::{build, ready, version};
    use crate::release::{Release, Releases};

    fn model(game: Game) -> Model {
        let own = Own {
            version: version("0.1.0"),
            newer: None,
            home: "C:/L".into(),
            exe: "launcher.exe".into(),
            system: System::Windows,
            removes_itself: false,
            update: Update::No,
        };
        Model::new(Settings::default(), Lang::Ru, vec![game], own).0
    }

    fn told(text: &str) -> Draft {
        Draft {
            text: text.to_owned(),
            ..Draft::default()
        }
    }

    #[test]
    fn the_launcher_is_taken_away_from_its_settings_when_nothing_goes_on() {
        let mut model = model(ready());
        assert_eq!(model.update(Msg::RemoveOwn), []);
        model.own.removes_itself = true;
        assert_eq!(model.update(Msg::RemoveOwn), [Task::Leave(Next::Remove)]);
        model.games[0].running = true;
        assert_eq!(model.update(Msg::RemoveOwn), []);
        assert_eq!(model.note, Some(Note::NotRemoved(Busy::Game)));
    }

    #[test]
    fn the_language_is_that_of_windows_until_the_player_chooses() {
        let mut model = model(ready());
        assert_eq!((model.lang, model.settings.lang), (Lang::Ru, None));
        let tasks = model.update(Msg::Speak(Lang::En));
        assert_eq!(model.lang, Lang::En);
        assert_eq!(tasks, [Task::Keep(model.settings.clone())]);
        assert_eq!(model.settings.lang, Some(Lang::En));
    }

    #[test]
    fn the_launcher_is_installed_once_and_opened_after() {
        let mut model = model(ready());
        // the launcher itself has no such window
        assert_eq!(model.update(Msg::Setup(Step::Install)), []);
        model.setup = Some(Setup {
            what: What::Install(None),
            ticked: true,
            left: Left::Other,
            stage: Stage::Asking,
        });
        model.update(Msg::Tick(false));
        assert_eq!(model.update(Msg::Setup(Step::Open)), []);
        let tasks = model.update(Msg::Setup(Step::Install));
        assert_eq!(tasks, [Task::InstallOwn(false)]);
        // a second press does nothing
        assert_eq!(model.update(Msg::Setup(Step::Install)), []);
        model.update(Msg::Happened(Event::SetUp(Err(Why::DiskFull))));
        let tasks = model.update(Msg::Setup(Step::Install));
        assert_eq!(tasks, [Task::InstallOwn(false)]);
        model.update(Msg::Happened(Event::SetUp(Ok(None))));
        assert_eq!(
            model.update(Msg::Setup(Step::Open)),
            [Task::Leave(Next::Launcher)]
        );
    }

    #[test]
    fn the_saves_are_removed_only_when_the_box_is_ticked() {
        let mut model = model(ready());
        for ticked in [false, true] {
            model.setup = Some(Setup {
                what: What::Remove,
                ticked: false,
                left: Left::Other,
                stage: Stage::Asking,
            });
            if ticked {
                model.update(Msg::Tick(true));
            }
            // the launcher may stay after all
            let tasks = model.update(Msg::Speak(Lang::En));
            assert_eq!(tasks, [Task::Keep(model.settings.clone())]);
            let tasks = model.update(Msg::Setup(Step::Remove));
            assert_eq!(tasks, [Task::RemoveOwn(ticked)]);
            // nothing is written again that is being removed
            assert_eq!(model.update(Msg::Speak(Lang::Ru)), []);
        }
    }

    fn launchers(all: &[&str]) -> Msg {
        let all = all.iter().map(|number| Release {
            version: version(number),
            built: None,
            archive: "launcher.exe".to_owned(),
            size: 1,
            sha256: String::new(),
            unpacked: None,
            launcher: None,
            news: None,
            packs: vec![],
        });
        let list = Releases { all: all.collect() };
        Msg::Happened(Event::OwnListed(Listed::List(list)))
    }

    #[test]
    fn the_launcher_updates_itself_when_the_player_says_so() {
        let mut model = model(ready());
        let own = model.own.version;
        // its own version and an older one are nothing new
        model.update(launchers(&[&own.to_string(), "0.0.1"]));
        assert_eq!(model.own.newer, None);
        assert_eq!(model.update(Msg::UpdateOwn), []);
        model.update(launchers(&["9.0.0", "10.0.0", &own.to_string()]));
        assert_eq!(model.own.newer, Some(version("10.0.0")));

        let tasks = model.update(Msg::UpdateOwn);
        assert_eq!(tasks, [Task::LoadOwn(version("10.0.0"))]);
        // a second press is not a second one
        assert_eq!(model.update(Msg::UpdateOwn), []);
        assert_eq!(
            model.update(Msg::Happened(Event::OwnLoaded)),
            [Task::StartOwn]
        );
        // the window is about to be closed: no game is started now
        assert_eq!(model.update(Msg::Do(0, Deed::Play)), []);
        // and no letter begun
        assert_eq!(model.update(Msg::Open(Over::Report)), []);
        assert_eq!(model.over, None);
        let tasks = model.update(Msg::Happened(Event::OwnStarted));
        assert_eq!(tasks, [Task::Leave(Next::Nothing)]);
    }

    #[test]
    fn a_launcher_that_was_not_updated_works_on() {
        let mut model = model(ready());
        model.update(launchers(&["9.0.0"]));
        model.update(Msg::UpdateOwn);
        let failed = Event::OwnNotLoaded(NotLoaded::Damaged);
        assert_eq!(model.update(Msg::Happened(failed)), []);
        assert_eq!(model.note, Some(Note::OwnNotLoaded(NotLoaded::Damaged)));
        assert_eq!(model.update(Msg::UpdateOwn).len(), 1);
        assert_eq!(model.note, None);
        model.update(Msg::Happened(Event::OwnNotLoaded(NotLoaded::Damaged)));
        assert_eq!(model.update(Msg::Do(0, Deed::Play)).len(), 1);
    }

    #[test]
    fn an_update_cuts_off_neither_a_game_nor_a_letter() {
        let mut model = model(ready());
        model.update(launchers(&["9.0.0"]));
        model.update(Msg::Do(0, Deed::Play));
        assert_eq!(model.update(Msg::UpdateOwn), []);
        assert_eq!(model.note, Some(Note::OwnWaits(Busy::Game)));
        model.update(Msg::Happened(Event::Ended(0, Some(0))));
        // the player goes on while the new one is on its way
        assert_eq!(model.update(Msg::UpdateOwn).len(), 1);
        model.update(Msg::Open(Over::Report));
        assert_eq!(model.update(Msg::Happened(Event::OwnLoaded)), []);
        assert_eq!(model.note, Some(Note::OwnWaits(Busy::Report)));
        // a closed form keeps what was written in it, and so does one that is being saved
        model.update(Msg::Close);
        model.letter = true;
        assert_eq!(model.update(Msg::UpdateOwn), []);
        assert_eq!(model.note, Some(Note::OwnWaits(Busy::Report)));
        model.letter = false;
        assert_eq!(model.update(Msg::UpdateOwn).len(), 1);
    }

    #[test]
    fn the_new_launcher_takes_its_place_and_opens_or_says_why_not() {
        let mut model = model(ready());
        model.setup = Some(Setup {
            what: What::Update,
            ticked: false,
            left: Left::Other,
            stage: Stage::Working,
        });
        assert_eq!(
            model.update(Msg::Happened(Event::SetUp(Err(Why::Busy)))),
            []
        );
        let again = model.update(Msg::Setup(Step::Install));
        assert_eq!(again, [Task::ReplaceOwn(model.own.exe.clone())]);
        model.update(Msg::Happened(Event::SetUp(Err(Why::Busy))));
        // the version before is there all the same
        let tasks = model.update(Msg::Setup(Step::Open));
        assert_eq!(tasks, [Task::Leave(Next::Launcher)]);
        let tasks = model.update(Msg::Happened(Event::SetUp(Ok(None))));
        assert_eq!(tasks, [Task::Leave(Next::Updated)]);
    }

    #[test]
    fn the_folder_is_shown_when_something_is_left_in_it() {
        let mut model = model(ready());
        for left in [Left::Nothing, Left::Saves, Left::Other] {
            for ticked in [false, true] {
                model.setup = Some(Setup {
                    what: What::Remove,
                    ticked,
                    left: Left::Other,
                    stage: Stage::Working,
                });
                model.update(Msg::Happened(Event::Left(left)));
                model.update(Msg::Happened(Event::SetUp(Ok(None))));
                let rest = model.update(Msg::Setup(Step::ShowRest));
                assert_eq!(rest.is_empty(), left == Left::Nothing);
            }
        }
    }

    #[test]
    fn an_installed_launcher_gets_the_game_that_came_with_the_file() {
        let mut model = model(ready());
        let asking = Setup {
            what: What::Install(Some(model.own.version)),
            ticked: true,
            left: Left::Other,
            stage: Stage::Asking,
        };
        model.setup = Some(asking);
        assert_eq!(model.update(Msg::Setup(Step::Open)), [Task::BringGames]);
        let brought = |done| Msg::Happened(Event::Brought(done));
        assert_eq!(model.update(brought(Ok(()))), [Task::Leave(Next::Launcher)]);
        // told once; the launcher can be opened without it
        model.setup = Some(asking);
        model.update(Msg::Setup(Step::Open));
        assert_eq!(model.update(brought(Err(Why::DiskFull))), []);
        assert_eq!(
            model.update(Msg::Setup(Step::Open)),
            [Task::Leave(Next::Launcher)]
        );
    }

    #[test]
    fn the_folder_the_player_chose_is_looked_at_first() {
        let mut settings = Settings::default();
        settings.originals.insert("arcanum".into(), "D:/A".into());
        let own = model(ready()).own;
        let (_, tasks) = Model::new(settings, Lang::En, vec![ready()], own);
        assert_eq!(
            tasks,
            [
                Task::Search(0, Some("D:/A".into())),
                Task::LookIfRuns(0),
                Task::LookAtDisk(0),
                Task::LookForNewer(0),
                Task::LookForOwn,
                Task::SendWaiting
            ]
        );
    }

    #[test]
    fn two_presses_start_one_game() {
        let mut model = model(ready());
        let first = model.update(Msg::Do(0, Deed::Play));
        assert!(matches!(first[..], [Task::Play(0, _, _)]));
        assert_eq!(model.update(Msg::Do(0, Deed::Play)), []);
        assert_eq!(model.games[0].card(), Card::Running);
    }

    #[test]
    fn a_game_that_ended_well_is_ready_again() {
        let mut model = model(ready());
        model.update(Msg::Do(0, Deed::Play));
        model.update(Msg::Happened(Event::Ended(0, Some(0))));
        assert_eq!(
            (model.games[0].card(), &model.games[0].trouble),
            (Card::Ready, &None)
        );
    }

    #[test]
    fn a_crash_is_told_and_forgotten_at_the_next_start() {
        let mut model = model(ready());
        model.update(Msg::Do(0, Deed::Play));
        model.update(Msg::Happened(Event::Ended(0, Some(101))));
        assert_eq!(model.games[0].trouble, Some(Trouble::Crashed(Some(101))));
        assert_eq!(model.games[0].card(), Card::Ready);
        model.update(Msg::Do(0, Deed::Play));
        assert_eq!(model.games[0].trouble, None);
    }

    #[test]
    fn an_original_that_is_gone_is_asked_for() {
        let mut model = model(ready());
        model.update(Msg::Do(0, Deed::Play));
        // first it is looked for in the stores again
        let tasks = model.update(Msg::Happened(Event::OriginalGone(0)));
        assert_eq!(tasks, [Task::Search(0, None)]);
        assert_eq!(model.games[0].card(), Card::Looking);
        model.update(Msg::Happened(Event::Searched(0, None)));
        assert_eq!(model.games[0].card(), Card::NoOriginal);
    }

    #[test]
    fn a_slow_search_does_not_undo_the_choice_of_the_player() {
        let mut model = model(Game {
            copy: Copy::Looking,
            ..ready()
        });
        model.update(Msg::Do(0, Deed::ChooseFolder));
        model.update(Msg::Happened(Event::Chosen(0, Some(("D:/A".into(), None)))));
        model.update(Msg::Happened(Event::Searched(0, None)));
        assert_eq!(
            model.games[0].found().unwrap().folder,
            PathBuf::from("D:/A")
        );
    }

    #[test]
    fn the_right_folder_is_kept_and_a_wrong_one_takes_nothing_away() {
        let mut model = model(Game {
            copy: Copy::Missing,
            ..ready()
        });
        assert_eq!(
            model.update(Msg::Do(0, Deed::ChooseFolder)),
            [Task::AskFolder(0)]
        );
        // the window that asks is open already
        assert_eq!(model.update(Msg::Do(0, Deed::ChooseFolder)), []);
        let wrong = Event::Chosen(0, Some(("D:/".into(), Some("tig.dat".into()))));
        assert_eq!(model.update(Msg::Happened(wrong.clone())), []);
        assert_eq!(model.games[0].card(), Card::NoOriginal);
        assert_eq!(
            model.games[0].trouble,
            Some(Trouble::WrongFolder("tig.dat".into()))
        );

        model.update(Msg::Do(0, Deed::ChooseFolder));
        let right = Event::Chosen(0, Some(("D:/Arcanum".into(), None)));
        let tasks = model.update(Msg::Happened(right));
        assert_eq!(tasks, [Task::Keep(model.settings.clone())]);
        assert_eq!(
            model.settings.originals["arcanum"],
            PathBuf::from("D:/Arcanum")
        );
        assert_eq!(
            (model.games[0].card(), &model.games[0].trouble),
            (Card::Ready, &None)
        );

        // from the menu or the settings: the folder that was right stays, and the wrong one is told of until the player goes on
        model.update(Msg::Do(0, Deed::ChooseFolder));
        model.update(Msg::Happened(wrong));
        assert_eq!(model.games[0].card(), Card::Ready);
        assert_eq!(
            model.settings.originals["arcanum"],
            PathBuf::from("D:/Arcanum")
        );
        assert!(model.games[0].trouble.is_some());
        model.update(Msg::Close);
        assert_eq!(model.games[0].trouble, None);
    }

    #[test]
    fn a_window_that_was_closed_without_an_answer_can_be_opened_again() {
        let mut model = model(ready());
        model.update(Msg::Do(0, Deed::ChooseFolder));
        model.update(Msg::Happened(Event::Chosen(0, None)));
        assert_eq!(
            model.update(Msg::Do(0, Deed::ChooseFolder)),
            [Task::AskFolder(0)]
        );
    }

    #[test]
    fn an_update_is_loaded_only_when_the_player_says_so() {
        let mut model = model(ready());
        let update = || Msg::Do(0, Deed::Update(version("0.3.1")));
        // nowhere to take it from
        assert_eq!(model.update(update()), []);
        model.update(Msg::Happened(Event::Listed(0, list(&["0.3.0", "0.3.1"]))));
        assert_eq!(model.update(Msg::Do(0, Deed::Install)), []);
        assert_eq!(model.update(update()), [Task::Load(0, version("0.3.1"))]);
        // a second press does not start a second one
        assert_eq!(model.update(update()), []);
        // and the old one is still played
        assert!(matches!(
            model.update(Msg::Do(0, Deed::Play))[..],
            [Task::Play(0, _, _)]
        ));
    }

    fn list(numbers: &[&str]) -> Listed {
        let all = numbers.iter().map(|number| Release {
            version: version(number),
            built: None,
            archive: "a.zip".to_owned(),
            size: 1,
            sha256: String::new(),
            unpacked: None,
            launcher: None,
            news: None,
            packs: vec![],
        });
        Listed::List(Releases { all: all.collect() })
    }

    #[test]
    fn a_version_that_is_installed_is_played_and_the_one_before_can_be() {
        let mut model = model(ready());
        model.update(Msg::Happened(Event::Listed(0, list(&["0.3.1"]))));
        model.update(Msg::Do(0, Deed::Update(version("0.3.1"))));
        model.update(Msg::Happened(Event::Loading(0, 45)));
        assert_eq!(model.games[0].loading.unwrap().percent, 45);
        let both = vec![build("0.3.0"), build("0.3.1")];
        assert_eq!(model.update(Msg::Happened(Event::Loaded(0, both))), []);
        assert_eq!(model.games[0].card(), Card::Ready);
        assert_eq!(model.games[0].build, Some(build("0.3.1")));

        // back, and it is remembered
        let back = Deed::Back(version("0.3.0"));
        let tasks = model.update(Msg::Do(0, back));
        assert_eq!(tasks, [Task::Keep(model.settings.clone())]);
        assert_eq!(model.games[0].build, Some(build("0.3.0")));
        assert_eq!(model.games[0].card(), Card::Newer(version("0.3.1")));
        assert_eq!(model.settings.versions["arcanum"], version("0.3.0"));
        // there is none before it
        assert_eq!(model.update(Msg::Do(0, back)), []);

        // and forward again
        model.update(Msg::Do(0, Deed::Update(version("0.3.1"))));
        let both = vec![build("0.3.1"), build("0.3.0")];
        let tasks = model.update(Msg::Happened(Event::Loaded(0, both)));
        assert_eq!(tasks, [Task::Keep(model.settings.clone())]);
        assert_eq!(model.games[0].build, Some(build("0.3.1")));
        assert!(model.settings.versions.is_empty());
    }

    #[test]
    fn a_version_that_was_not_installed_takes_nothing_away() {
        for (event, trouble) in [
            (Event::Stopped(0), None),
            (
                Event::NotLoaded(0, NotLoaded::Damaged),
                Some(Trouble::NotLoaded(NotLoaded::Damaged)),
            ),
        ] {
            let mut model = model(ready());
            model.update(Msg::Happened(Event::Listed(0, list(&["0.3.1"]))));
            model.update(Msg::Do(0, Deed::Update(version("0.3.1"))));
            assert_eq!(
                model.update(Msg::Do(0, Deed::Cancel)),
                [Task::StopLoading(0)]
            );
            model.update(Msg::Happened(event));
            assert_eq!(model.games[0].card(), Card::Newer(version("0.3.1")));
            assert_eq!(model.games[0].wrong(), trouble);
            // the next try forgets the trouble
            model.update(Msg::Do(0, Deed::Update(version("0.3.1"))));
            assert_eq!(model.games[0].wrong(), None);
        }
    }

    #[test]
    fn an_update_that_comes_during_a_game_waits_for_its_end() {
        let mut model = model(ready());
        model.update(Msg::Happened(Event::Listed(0, list(&["0.3.1"]))));
        model.update(Msg::Do(0, Deed::Update(version("0.3.1"))));
        model.update(Msg::Do(0, Deed::Play));
        let both = vec![build("0.3.0"), build("0.3.1")];
        model.update(Msg::Happened(Event::Loaded(0, both)));
        assert_eq!(model.games[0].card(), Card::Running);
        assert_eq!(model.games[0].build, Some(build("0.3.0")));
        model.update(Msg::Happened(Event::Ended(0, Some(0))));
        assert_eq!(model.games[0].card(), Card::Ready);
        assert_eq!(model.games[0].build, Some(build("0.3.1")));
    }

    #[test]
    fn no_trouble_hides_another_for_good() {
        let damaged = Some(Trouble::NotLoaded(NotLoaded::Damaged));
        let crashed = Some(Trouble::Crashed(Some(101)));
        for (code, first) in [(0, &damaged), (101, &crashed)] {
            let mut model = model(ready());
            model.update(Msg::Happened(Event::Listed(0, list(&["0.3.1"]))));
            model.update(Msg::Do(0, Deed::Update(version("0.3.1"))));
            model.update(Msg::Do(0, Deed::Play));
            model.update(Msg::Happened(Event::NotLoaded(0, NotLoaded::Damaged)));
            model.update(Msg::Happened(Event::Ended(0, Some(code))));
            assert_eq!(&model.games[0].wrong(), first);
            // the crash was seen; the update that failed is told after it, and once
            model.update(Msg::Do(0, Deed::Play));
            model.update(Msg::Happened(Event::Ended(0, Some(0))));
            let next = if code == 0 { &None } else { &damaged };
            assert_eq!(&model.games[0].wrong(), next);
        }
    }

    #[test]
    fn the_line_about_going_back_goes_with_going_forward() {
        let mut model = model(ready());
        let both = vec![build("0.3.0"), build("0.3.1")];
        model.update(Msg::Happened(Event::Installed(0, both)));
        model.update(Msg::Do(0, Deed::Back(version("0.3.0"))));
        assert_eq!(model.note, Some(Note::Back(version("0.3.0"), 0)));
        model.update(Msg::Do(0, Deed::Update(version("0.3.1"))));
        assert_eq!(model.note, None);
    }

    #[test]
    fn the_disk_and_the_list_may_answer_in_any_order() {
        for disk_first in [true, false] {
            let mut model = model(Game {
                builds: vec![],
                build: None,
                looked: false,
                ..ready()
            });
            let disk = Event::Installed(0, vec![build("0.3.0")]);
            let mut events = [disk, Event::Listed(0, list(&["0.3.1", "0.2.0"]))];
            if !disk_first {
                events.reverse();
            }
            for event in events {
                model.update(Msg::Happened(event));
            }
            assert_eq!(model.games[0].card(), Card::Newer(version("0.3.1")));
        }
    }

    #[test]
    fn a_version_for_a_newer_launcher_is_told_of_and_not_offered() {
        let mut model = model(ready());
        let Listed::List(mut all) = list(&["0.3.0", "0.4.0"]) else {
            unreachable!()
        };
        all.all[1].launcher = Some(version("9.0.0"));
        model.update(Msg::Happened(Event::Listed(0, Listed::List(all))));
        let game = &model.games[0];
        assert_eq!(game.newer, Newer::ForNewerLauncher(version("0.4.0")));
        assert_eq!(game.card(), Card::Ready);
        model.update(Msg::Happened(Event::Listed(0, Listed::Unreadable)));
        assert_eq!(model.games[0].card(), Card::Unchecked);
    }

    #[test]
    fn feedback_is_saved_when_there_is_a_word_in_it() {
        let mut model = model(ready());
        model.games[0].port.feedback = None;
        assert_eq!(
            model.update(Msg::Open(Over::Report)),
            [Task::LookAtFiles(0)]
        );
        assert_eq!(model.update(Msg::Send(told(" "))), []);
        assert_eq!(model.over, Some(Over::Report));
        assert_eq!(
            model.update(Msg::Send(told("да"))),
            [Task::Save(0, told("да"), Lang::Ru)]
        );
        assert_eq!(model.over, None);
        model.update(Msg::Happened(Event::Saved(Ok("C:/L/reports/0001".into()))));
        assert_eq!(model.note, Some(Note::Saved("C:/L/reports/0001".into())));
    }

    #[test]
    fn feedback_is_sent_where_there_is_an_address() {
        let mut model = model(ready());
        model.games[0].port.feedback = Some("https://x/".to_owned());
        model.update(Msg::Open(Over::Report));
        let tasks = model.update(Msg::Send(told("да")));
        assert_eq!(tasks, [Task::Send(0, told("да"), Lang::Ru)]);
        model.update(Msg::Happened(Event::Sending));
        assert_eq!(model.note, Some(Note::Sending));
        let kept = ("C:/L/reports/0001".into(), NotSent::NoConnection);
        model.update(Msg::Happened(Event::Sent(Err(kept.clone()))));
        assert_eq!(model.note, Some(Note::NotSent(kept.0, kept.1)));
        // what is sent late takes the place of nothing
        model.update(Msg::Happened(Event::SentLate(3)));
        assert!(matches!(model.note, Some(Note::NotSent(..))));
        model.note = None;
        model.update(Msg::Happened(Event::SentLate(3)));
        assert_eq!(model.note, Some(Note::Sent(3)));
    }

    /// The launcher was closed while the game ran, and opened again.
    #[test]
    fn a_game_that_runs_already_is_not_started_again() {
        let mut model = model(ready());
        model.update(Msg::Happened(Event::Runs(0, build("0.2.0"))));
        assert_eq!(model.games[0].card(), Card::Running);
        // the disk is looked at after that
        let builds = vec![build("0.2.0"), build("0.3.0")];
        model.update(Msg::Happened(Event::Installed(0, builds)));
        let running = model.games[0].build.as_ref().map(|it| it.version);
        assert_eq!(running, Some(version("0.2.0")));
        assert_eq!(model.update(Msg::Do(0, Deed::Play)), []);
        model.update(Msg::Happened(Event::Closed(0)));
        let next = model.games[0].build.as_ref().map(|it| it.version);
        assert_eq!(next, Some(version("0.3.0")));
        assert_eq!(
            (model.games[0].card(), model.games[0].wrong()),
            (Card::Ready, None)
        );
    }

    #[test]
    fn what_the_player_could_allow_is_told_apart() {
        let mut game = ready();
        for (trouble, is_blocked) in [
            (Trouble::NotStarted(Why::Blocked), true),
            (Trouble::NotStarted(Why::Gone), true),
            (Trouble::NotStarted(Why::DiskFull), false),
            (Trouble::NotLoaded(NotLoaded::NoConnection), true),
            (Trouble::NotLoaded(NotLoaded::System(Why::Denied)), true),
            (Trouble::NotLoaded(NotLoaded::System(Why::Gone)), false),
            (Trouble::Crashed(None), false),
        ] {
            game.trouble = Some(trouble.clone());
            assert_eq!(game.is_blocked(), is_blocked, "{trouble:?}");
        }
    }

    #[test]
    fn a_message_about_a_game_there_is_not_does_nothing() {
        let mut model = model(ready());
        assert_eq!(model.update(Msg::Do(7, Deed::Play)), []);
        assert_eq!(model.update(Msg::Happened(Event::Ended(7, None))), []);
        assert_eq!(model.games[0].card(), Card::Ready);
    }

    #[test]
    fn without_an_answer_the_game_is_played_and_can_be_asked_for() {
        let mut model = model(ready());
        let no = Err(NotAsked::NoConnection);
        model.update(Msg::Happened(Event::Asked(0, no)));
        assert_eq!(model.games[0].card(), Card::Unchecked);
        // no one has asked aloud, so nothing is said aloud
        assert_eq!(model.note, None);
        // what is known of a newer version is not forgotten for that
        model.update(Msg::Happened(Event::Listed(0, list(&["0.4.0"]))));
        assert_eq!(model.games[0].card(), Card::Newer(version("0.4.0")));

        let mut bare = ready();
        (bare.build, bare.builds, bare.asked) = (None, vec![], Asked::Asking);
        let mut model = self::model(bare);
        assert_eq!(model.games[0].card(), Card::Asking);
        model.update(Msg::Happened(Event::Asked(0, no)));
        assert_eq!(model.games[0].card(), Card::Unasked);
        let tasks = model.update(Msg::Do(0, Deed::Ask));
        assert_eq!(tasks, [Task::LookForNewer(0), Task::LookForOwn]);
        assert_eq!(model.games[0].card(), Card::Asking);
        // a second press while it is asked
        assert_eq!(model.update(Msg::Do(0, Deed::Ask)), []);
        model.update(Msg::Happened(Event::Listed(0, list(&["0.4.0"]))));
        model.update(Msg::Happened(Event::Asked(0, Ok(()))));
        assert_eq!(model.games[0].card(), Card::Installable(version("0.4.0")));
        assert_eq!(model.note, None);
    }

    #[test]
    fn who_asks_is_answered() {
        let mut model = model(ready());
        let ask = |model: &mut Model, listed: Listed, answer| {
            assert!(!model.update(Msg::Do(0, Deed::Ask)).is_empty());
            // the game can be played meanwhile
            assert!(model.games[0].card().offers(Deed::Play));
            model.update(Msg::Happened(Event::Listed(0, listed)));
            model.update(Msg::Happened(Event::Asked(0, answer)));
            model.note.take()
        };
        let same = || list(&["0.3.0"]);
        assert_eq!(ask(&mut model, same(), Ok(())), Some(Note::NothingNew));
        let no = NotAsked::NoConnection;
        assert_eq!(ask(&mut model, same(), Err(no)), Some(Note::NotAsked(no)));
        // the card says it
        assert_eq!(ask(&mut model, list(&["0.4.0"]), Ok(())), None);
        assert_eq!(model.games[0].card(), Card::Newer(version("0.4.0")));
    }

    #[test]
    fn it_is_not_asked_in_the_middle_of_something() {
        let mut model = model(ready());
        model.games[0].running = true;
        assert_eq!(model.update(Msg::Do(0, Deed::Ask)), []);
        model.games[0].running = false;
        model.games[0].loading = Some(Loading {
            version: version("0.4.0"),
            percent: 3,
        });
        assert_eq!(model.update(Msg::Do(0, Deed::Ask)), []);
        model.games[0].loading = None;
        // the new launcher is on its way: there is nothing to ask about it
        model.own.update = Update::Loading(7);
        assert_eq!(model.update(Msg::Do(0, Deed::Ask)), [Task::LookForNewer(0)]);
    }

    #[test]
    fn who_asks_is_answered_whatever_the_card_shows() {
        let no = NotAsked::NoConnection;
        let mut bare = ready();
        (bare.build, bare.builds) = (None, vec![]);
        bare.listed = list(&["0.4.0"]);
        bare.newer = Newer::Out(version("0.4.0"));
        let mut lost = ready();
        lost.copy = Copy::Missing;
        for game in [bare, lost] {
            let mut model = model(game);
            for (answer, note) in [
                (Err(no), Note::NotAsked(no)),
                (Ok(()), Note::Out(version("0.4.0"))),
            ] {
                assert!(!model.update(Msg::Do(0, Deed::Ask)).is_empty());
                model.update(Msg::Happened(Event::Listed(0, list(&["0.4.0"]))));
                model.update(Msg::Happened(Event::Asked(0, answer)));
                assert_eq!(model.note.take(), Some(note));
            }
        }
    }

    #[test]
    fn who_plays_meanwhile_is_answered_after_the_game() {
        for (there, note) in [("0.4.0", None), ("0.3.0", Some(Note::NothingNew))] {
            let mut model = model(ready());
            model.update(Msg::Do(0, Deed::Ask));
            model.update(Msg::Do(0, Deed::Play));
            model.update(Msg::Happened(Event::Listed(0, list(&[there]))));
            model.update(Msg::Happened(Event::Asked(0, Ok(()))));
            assert_eq!(model.note, None);
            model.update(Msg::Happened(Event::Ended(0, Some(0))));
            assert_eq!(model.note, note);
            assert_eq!(model.games[0].newer == Newer::No, note.is_some());
        }
        // the game ended before the answer came
        let mut model = model(ready());
        model.update(Msg::Do(0, Deed::Ask));
        model.update(Msg::Do(0, Deed::Play));
        model.update(Msg::Happened(Event::Ended(0, Some(0))));
        assert_eq!(model.note, None);
        model.update(Msg::Happened(Event::Asked(0, Ok(()))));
        assert_eq!(model.note, Some(Note::NothingNew));
    }

    #[test]
    fn a_version_that_is_gone_is_not_offered_for_ever() {
        let mut model = model(ready());
        for gone in [
            NotLoaded::Withdrawn,
            NotLoaded::Missing,
            NotLoaded::System(Why::Gone),
        ] {
            let own = model.update(Msg::Happened(Event::OwnNotLoaded(gone)));
            assert_eq!(own, [Task::LookForOwn]);
            assert_eq!(model.note, Some(Note::OwnNotLoaded(gone)));
            let game = model.update(Msg::Happened(Event::NotLoaded(0, gone)));
            assert_eq!(game, [Task::LookForNewer(0)]);
        }
        let lost = NotLoaded::NoConnection;
        assert_eq!(model.update(Msg::Happened(Event::OwnNotLoaded(lost))), []);
        assert_eq!(model.update(Msg::Happened(Event::NotLoaded(0, lost))), []);
    }
}
