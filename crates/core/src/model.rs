//! The state of the launcher, what a deed of the player or an event changes in it, and what is to be done for it. The window shows the
//! state and says what the player did; the engine does the tasks and says what came of them.

use std::path::PathBuf;

use crate::build::{Build, Version};
use crate::card::{Copy, Deed, Found, Game, Store, Trouble};
use crate::port::Lang;
use crate::report::Draft;
use crate::settings::Settings;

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
}

/// The launcher itself.
#[derive(Clone, Debug)]
pub struct Own {
    pub version: Version,
    /// A newer launcher is out; the player takes it when they want to.
    pub newer: Option<Version>,
    pub home: PathBuf,
}

/// Why the system did not do what it was asked. Its own words go to the log of the launcher: they are in the language of Windows, not
/// in that of the launcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Gone,
    Denied,
    /// Another program holds the file.
    Busy,
    DiskFull,
    /// Something else, by its number in the system when it has one.
    Other(Option<i32>),
}

/// A line at the bottom of the window: what came of a deed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    Saved(PathBuf),
    NotSaved(Why),
    NotShown(Why),
    NoLog,
    NotKept(Why),
}

/// What can go with feedback: how long the log is, and the name and length of the last save.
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
    /// There is a place new versions come from. Without one nothing is offered to install.
    pub loads: bool,
    pub settings: Settings,
}

/// Something to look at in Explorer.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Original(usize),
    Saves(usize),
    Log(usize),
    /// The folder of the logs: feedback takes that of the run before too.
    Logs(usize),
    /// The last save of a game, as a file.
    LastSave(usize),
    Home,
    Folder(PathBuf),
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
    /// The version of a game there is on the disk.
    Installed(usize, Option<Build>),
    NotStarted(usize, Why),
    /// The version that was to be started is not on the disk any more.
    BuildGone(usize),
    /// The folder of the original is gone since it was found.
    OriginalGone(usize),
    Ended(usize, Option<i32>),
    NotLoaded(usize),
    Attached(Attached),
    Saved(Result<PathBuf, Why>),
    NotShown(Why),
    NoLog,
    NotKept(Why),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    /// Look for the original; the folder the player once chose is looked at first.
    Search(usize, Option<PathBuf>),
    LookAtDisk(usize),
    AskFolder(usize),
    Play(usize, Build, PathBuf),
    /// Get a version, the newest one when none is named.
    Load(usize, Option<Version>),
    StopLoading(usize),
    LoadOwn,
    Show(Place),
    LookAtFiles(usize),
    Save(usize, Draft, Lang),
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
            loads: false,
            settings,
        };
        let tasks = (0..model.games.len())
            .flat_map(|at| model.search(at).into_iter().chain([Task::LookAtDisk(at)]))
            .collect();
        (model, tasks)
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
                return vec![Task::Keep(self.settings.clone())];
            }
            Msg::Go(page) => {
                self.forget_folders();
                self.page = page;
                self.over = None;
            }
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
                return vec![Task::Save(self.about, draft, self.lang)];
            }
            Msg::Send(_) => {}
            Msg::UpdateOwn => return vec![Task::LoadOwn],
            Msg::Forget => self.note = None,
            Msg::Happened(event) => return self.happened(event),
        }
        vec![]
    }

    fn deed(&mut self, at: usize, deed: Deed) -> Vec<Task> {
        if matches!(deed, Deed::Install | Deed::Update(_)) && !self.loads {
            return vec![];
        }
        let Some(game) = self.games.get_mut(at) else {
            return vec![];
        };
        // another folder is chosen from the menu of the card too, whatever its buttons are
        let from_menu = deed == Deed::ChooseFolder && !game.running;
        if !from_menu && !game.card().offers(deed) {
            return vec![];
        }
        match deed {
            Deed::ChooseFolder if game.asking => vec![],
            Deed::ChooseFolder => {
                game.asking = true;
                vec![Task::AskFolder(at)]
            }
            Deed::Play => {
                let (Some(build), Some(found)) = (game.build.clone(), game.found()) else {
                    return vec![];
                };
                let folder = found.folder.clone();
                // from this moment: a second press must not start a second game
                game.running = true;
                game.trouble = None;
                self.about = at;
                vec![Task::Play(at, build, folder)]
            }
            Deed::Install => vec![Task::Load(at, None)],
            Deed::Update(version) => vec![Task::Load(at, Some(version))],
            Deed::Cancel => vec![Task::StopLoading(at)],
        }
    }

    fn happened(&mut self, event: Event) -> Vec<Task> {
        match event {
            Event::Attached(attached) => self.attached = attached,
            Event::Saved(Ok(folder)) => self.note = Some(Note::Saved(folder)),
            Event::Saved(Err(why)) => self.note = Some(Note::NotSaved(why)),
            Event::NotShown(why) => self.note = Some(Note::NotShown(why)),
            Event::NoLog => self.note = Some(Note::NoLog),
            Event::NotKept(why) => self.note = Some(Note::NotKept(why)),
            Event::Searched(at, found) => self.with(at, |game| {
                // the player may have shown the folder before a slow search came to its end
                if game.copy == Copy::Looking {
                    game.copy = found.map_or(Copy::Missing, Copy::Found);
                }
            }),
            Event::Chosen(at, answer) => return self.chosen(at, answer),
            Event::Installed(at, build) => self.with(at, |game| {
                game.build = build;
                game.looked = true;
            }),
            Event::NotStarted(at, why) => self.with(at, |game| {
                game.running = false;
                game.trouble = Some(Trouble::NotStarted(why));
            }),
            Event::BuildGone(at) => {
                self.with(at, |game| game.running = false);
                return vec![Task::LookAtDisk(at)];
            }
            Event::OriginalGone(at) => {
                self.with(at, |game| {
                    game.running = false;
                    game.copy = Copy::Looking;
                });
                // it may be in a store too
                return self.search(at).into_iter().collect();
            }
            Event::Ended(at, code) => self.with(at, |game| {
                game.running = false;
                game.trouble = (code != Some(0)).then_some(Trouble::Crashed(code));
            }),
            Event::NotLoaded(at) => self.with(at, |game| {
                game.loading = None;
                game.trouble = Some(Trouble::NotLoaded);
            }),
        }
        vec![]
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
    use crate::card::Card;
    use crate::card::tests::{ready, version};

    fn model(game: Game) -> Model {
        let own = Own {
            version: version("0.1.0"),
            newer: None,
            home: "C:/L".into(),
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
    fn the_language_is_that_of_windows_until_the_player_chooses() {
        let mut model = model(ready());
        assert_eq!((model.lang, model.settings.lang), (Lang::Ru, None));
        let tasks = model.update(Msg::Speak(Lang::En));
        assert_eq!(model.lang, Lang::En);
        assert_eq!(tasks, [Task::Keep(model.settings.clone())]);
        assert_eq!(model.settings.lang, Some(Lang::En));
    }

    #[test]
    fn the_folder_the_player_chose_is_looked_at_first() {
        let mut settings = Settings::default();
        settings.originals.insert("arcanum".into(), "D:/A".into());
        let own = model(ready()).own;
        let (_, tasks) = Model::new(settings, Lang::En, vec![ready()], own);
        assert_eq!(
            tasks,
            [Task::Search(0, Some("D:/A".into())), Task::LookAtDisk(0)]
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
        model.games[0].newer = crate::card::Newer::Out(version("0.3.1"));
        // nowhere to take it from
        assert_eq!(model.update(Msg::Do(0, Deed::Update(version("0.3.1")))), []);
        model.loads = true;
        assert_eq!(model.update(Msg::Do(0, Deed::Install)), []);
        let tasks = model.update(Msg::Do(0, Deed::Update(version("0.3.1"))));
        assert_eq!(tasks, [Task::Load(0, Some(version("0.3.1")))]);
        // and the old one is still played
        assert!(matches!(
            model.update(Msg::Do(0, Deed::Play))[..],
            [Task::Play(0, _, _)]
        ));
    }

    #[test]
    fn feedback_is_saved_when_there_is_a_word_in_it() {
        let mut model = model(ready());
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
    fn a_message_about_a_game_there_is_not_does_nothing() {
        let mut model = model(ready());
        assert_eq!(model.update(Msg::Do(7, Deed::Play)), []);
        assert_eq!(model.update(Msg::Happened(Event::Ended(7, None))), []);
        assert_eq!(model.games[0].card(), Card::Ready);
    }
}
