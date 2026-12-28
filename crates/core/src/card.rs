//! A game on its card: what is known of it, and what the card shows and offers for that.

use std::path::PathBuf;

use crate::build::{Build, Version};
use crate::model::Why;
use crate::port::{News, Port};
use crate::release::{Releases, Stock};

/// Where the player's own copy of the original was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    Gog,
    Steam,
    /// The player pointed at the folder.
    Chosen,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub folder: PathBuf,
    pub store: Store,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Copy {
    #[default]
    Looking,
    Missing,
    Found(Found),
}

/// What is known of newer versions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Newer {
    /// None is known of: there is none, there is no one to ask, or the answer has not come yet.
    #[default]
    No,
    /// None is known of, but there may be one: the list on the disk cannot be read, or the internet gave none that could be kept.
    Unknown,
    Out(Version),
    /// There is one, but not for this launcher.
    ForNewerLauncher(Version),
}

/// Has the internet told what versions there are?
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Asked {
    #[default]
    Asking,
    /// It has, or there is no one to ask.
    Yes,
    No(NotAsked),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAsked {
    NoConnection,
    /// What came is no list signed by the owner.
    Refused,
    /// It came, but could not be written to the disk.
    NotKept(Why),
}

/// What the place versions come from has said.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Listed {
    /// Nothing yet, or there is no such place.
    #[default]
    Nothing,
    Unreadable,
    List(Releases),
}

/// A version on its way to the disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loading {
    pub version: Version,
    pub percent: u8,
}

/// What went wrong last; it is forgotten when the player plays, installs, updates, goes back or asks again, however that ends, or shows the
/// right folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The game ended with this code, which is not 0; none when its end could not be learned.
    Crashed(Option<i32>),
    NotStarted(Why),
    /// The folder the player chose has no such file.
    WrongFolder(String),
    /// A version was not installed.
    NotLoaded(NotLoaded),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotLoaded {
    /// The archive is not what the list says of it.
    Damaged,
    /// What came before the connection was lost is kept.
    NoConnection,
    /// The file is not on the server any more.
    Withdrawn,
    /// The archives that came with the setup file are not on the disk any more, and no other place has the version.
    Missing,
    /// So many bytes have to be free on the disk.
    NoRoom(u64),
    System(Why),
}

impl NotLoaded {
    /// The list told of what is not there any more: it is an old one.
    pub(crate) fn is_gone(self) -> bool {
        matches!(
            self,
            NotLoaded::Withdrawn | NotLoaded::Missing | NotLoaded::System(Why::Gone)
        )
    }
}

/// All that is known of a game.
#[derive(Clone, Debug)]
pub struct Game {
    pub port: Port,
    pub news: Vec<News>,
    pub copy: Copy,
    /// All the versions on the disk, and of them the one that is played.
    pub builds: Vec<Build>,
    pub build: Option<Build>,
    /// The disk was looked at for a version: until then there is nothing to say of it.
    pub looked: bool,
    pub listed: Listed,
    /// What of the versions in the list is on the disk already.
    pub stock: Stock,
    pub asked: Asked,
    /// The player wants to be told what the internet says, whatever it is.
    pub by_hand: bool,
    pub newer: Newer,
    pub loading: Option<Loading>,
    pub running: bool,
    /// The window that asks for a folder is open.
    pub asking: bool,
    pub trouble: Option<Trouble>,
    /// A version was not installed. It may come while another trouble is told, or during a game, and waits until it can be seen.
    pub not_loaded: Option<NotLoaded>,
}

/// The state of the card (ARCHITECTURE.md, "States of the card").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Looking,
    NoOriginal,
    /// It is not installed, and what versions there are is still being asked.
    Asking,
    /// The same, and there was no answer.
    Unasked,
    /// And there is nowhere to install it from.
    NotInstalled,
    Installable(Version),
    Loading(Loading),
    /// A newer version is on its way, and the one there is can be played.
    Updating(Loading),
    Ready,
    Newer(Version),
    Unchecked,
    Running,
}

/// What a button of the card does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    ChooseFolder,
    /// Ask what versions there are; it is in the menu of the card too.
    Ask,
    Install,
    Cancel,
    Play,
    Update(Version),
    /// Play the version before again; it is in the menu of the card.
    Back(Version),
}

/// The buttons of the card: the main one, and on its left a plain one when there are two things to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deeds {
    pub plain: Option<Deed>,
    pub main: Option<Deed>,
}

impl Game {
    pub fn new(port: Port, news: Vec<News>) -> Game {
        Game {
            port,
            news,
            copy: Copy::Looking,
            builds: vec![],
            build: None,
            looked: false,
            listed: Listed::Nothing,
            stock: Stock::new(),
            asked: Asked::Asking,
            by_hand: false,
            newer: Newer::No,
            loading: None,
            running: false,
            asking: false,
            trouble: None,
            not_loaded: None,
        }
    }

    /// Has it to do with what the system or the antivirus lets the launcher do?
    pub fn is_blocked(&self) -> bool {
        let why = match self.wrong() {
            Some(Trouble::NotLoaded(NotLoaded::NoConnection)) => return true,
            // the antivirus may have taken the program away
            Some(Trouble::NotStarted(Why::Gone)) => return true,
            Some(Trouble::NotLoaded(NotLoaded::System(why)) | Trouble::NotStarted(why)) => why,
            _ => return false,
        };
        why.is_of_protection()
    }

    /// What the line of the card tells of.
    pub fn wrong(&self) -> Option<Trouble> {
        let not_loaded = || self.not_loaded.map(Trouble::NotLoaded);
        self.trouble.clone().or_else(not_loaded)
    }

    pub fn card(&self) -> Card {
        if self.running {
            return Card::Running;
        }
        if let Some(loading) = self.loading {
            let playable = self.build.is_some() && self.found().is_some();
            return match playable {
                true => Card::Updating(loading),
                false => Card::Loading(loading),
            };
        }
        match self.copy {
            Copy::Looking => return Card::Looking,
            Copy::Missing => return Card::NoOriginal,
            Copy::Found(_) if !self.looked => return Card::Looking,
            Copy::Found(_) => {}
        }
        let Some(build) = &self.build else {
            return match (self.newer, self.asked) {
                (Newer::Out(version), _) => Card::Installable(version),
                (_, Asked::Asking) => Card::Asking,
                (_, Asked::No(_)) => Card::Unasked,
                (_, Asked::Yes) => Card::NotInstalled,
            };
        };
        match self.newer {
            Newer::Out(version) if version > build.version => Card::Newer(version),
            Newer::Unknown => Card::Unchecked,
            _ => Card::Ready,
        }
    }

    /// Is it known that there is no version of the game yet, on the disk or on the internet?
    pub fn is_not_out(&self) -> bool {
        self.looked && self.build.is_none() && self.newer == Newer::No && self.asked == Asked::Yes
    }

    /// How much has to be brought for that version, as far as the list tells; none when it is all here.
    pub fn to_bring(&self, version: Version) -> Option<u64> {
        let Listed::List(list) = &self.listed else {
            return None;
        };
        // the player went back from it
        let is_here = self.builds.iter().any(|build| build.version == version);
        let size = list.of(version)?.to_bring(&self.stock);
        (!is_here && size > 0).then_some(size)
    }

    /// Can the internet be asked now for what there is?
    pub fn can_ask(&self) -> bool {
        !self.running && self.loading.is_none() && self.asked != Asked::Asking
    }

    /// The version before the one that is played, while it is still on the disk.
    pub fn before(&self) -> Option<Version> {
        let now = self.build.as_ref()?.version;
        let all = self.builds.iter().map(|build| build.version);
        all.filter(|version| *version < now).max()
    }

    /// What is new, the newest first: what came with the versions, then what the launcher knew when it was built.
    pub fn all_news(&self) -> impl Iterator<Item = &News> {
        let mut listed: Vec<_> = match &self.listed {
            Listed::List(list) => list.all.iter().collect(),
            _ => vec![],
        };
        listed.sort_by_key(|release| std::cmp::Reverse(release.version));
        let listed = listed.into_iter().filter_map(|r| r.news.as_ref());
        // two versions, or a version and the launcher, may tell of the same
        let mut all: Vec<&News> = vec![];
        for news in listed.chain(&self.news) {
            if !all.contains(&news) {
                all.push(news);
            }
        }
        all.into_iter()
    }

    pub fn found(&self) -> Option<&Found> {
        match &self.copy {
            Copy::Found(found) => Some(found),
            _ => None,
        }
    }
}

impl Card {
    pub fn deeds(self) -> Deeds {
        let only = |main| Deeds { plain: None, main };
        match self {
            Card::Looking | Card::Running | Card::Asking | Card::NotInstalled => only(None),
            Card::Unasked => only(Some(Deed::Ask)),
            Card::NoOriginal => only(Some(Deed::ChooseFolder)),
            Card::Installable(_) => only(Some(Deed::Install)),
            Card::Loading(_) => Deeds {
                plain: Some(Deed::Cancel),
                main: None,
            },
            Card::Updating(_) => Deeds {
                plain: Some(Deed::Cancel),
                main: Some(Deed::Play),
            },
            Card::Ready | Card::Unchecked => only(Some(Deed::Play)),
            // the player updates when they want to: the version they have is played as before
            Card::Newer(version) => Deeds {
                plain: Some(Deed::Play),
                main: Some(Deed::Update(version)),
            },
        }
    }

    /// Does the card offer this deed now? A press that comes late, on a card that has changed since, does nothing.
    pub fn offers(self, deed: Deed) -> bool {
        let Deeds { plain, main } = self.deeds();
        plain == Some(deed) || main == Some(deed)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::build::Run;

    pub(crate) fn version(text: &str) -> Version {
        text.parse().unwrap()
    }

    pub(crate) fn build(number: &str) -> Build {
        Build {
            version: version(number),
            built: None,
            packs: 0,
            run: Run {
                exe: "arc-dat.exe".to_owned(),
                args: vec![],
                env: Default::default(),
            },
        }
    }

    /// Arcanum, bought on GOG, with version 0.3.0 on the disk.
    pub(crate) fn ready() -> Game {
        let port = Port::read(include_str!("../../../ports/arcanum/port.toml")).unwrap();
        Game {
            copy: Copy::Found(Found {
                folder: "C:/GOG Games/Arcanum".into(),
                store: Store::Gog,
            }),
            builds: vec![build("0.3.0")],
            build: Some(build("0.3.0")),
            looked: true,
            asked: Asked::Yes,
            ..Game::new(port, vec![])
        }
    }

    #[test]
    fn an_update_never_takes_play_away() {
        let game = Game {
            newer: Newer::Out(version("0.3.1")),
            ..ready()
        };
        let card = game.card();
        assert_eq!(card, Card::Newer(version("0.3.1")));
        assert!(card.offers(Deed::Play));
        assert!(card.offers(Deed::Update(version("0.3.1"))));
        // and while it is on its way
        let loading = Some(Loading {
            version: version("0.3.1"),
            percent: 45,
        });
        let card = Game { loading, ..game }.card();
        assert!(card.offers(Deed::Play) && card.offers(Deed::Cancel));
        // there is nothing to play yet when it is the first one
        let first = Game {
            loading,
            build: None,
            ..ready()
        };
        assert!(!first.card().offers(Deed::Play) && first.card().offers(Deed::Cancel));
    }

    #[test]
    fn the_version_there_is_and_an_older_one_are_no_update() {
        for out in ["0.3.0", "0.2.9"] {
            let game = Game {
                newer: Newer::Out(version(out)),
                ..ready()
            };
            assert_eq!(game.card(), Card::Ready, "{out}");
        }
    }

    #[test]
    fn the_same_news_are_told_once() {
        let news = News::read(include_str!("../../../ports/arcanum/news.toml")).unwrap();
        let release = |number: &str, news: &News| crate::release::Release {
            version: version(number),
            built: None,
            archive: "a.zip".to_owned(),
            size: 1,
            sha256: String::new(),
            unpacked: None,
            launcher: None,
            news: Some(news.clone()),
            packs: vec![],
        };
        // the launcher is older than the first of the news
        let game = Game {
            listed: Listed::List(Releases {
                all: vec![
                    release("0.3.1", &news[0]),
                    release("0.3.2", &news[0]),
                    release("0.3.0", &news[1]),
                ],
            }),
            news: news[1..].to_vec(),
            ..ready()
        };
        assert!(game.all_news().eq(&news));
    }

    #[test]
    fn without_a_network_the_game_is_played() {
        let game = Game {
            newer: Newer::Unknown,
            ..ready()
        };
        assert_eq!(game.card(), Card::Unchecked);
        assert!(game.card().offers(Deed::Play));
    }

    #[test]
    fn a_game_without_the_original_asks_for_its_folder() {
        let game = Game {
            copy: Copy::Missing,
            ..ready()
        };
        assert_eq!(game.card(), Card::NoOriginal);
        assert!(game.card().offers(Deed::ChooseFolder) && !game.card().offers(Deed::Play));
    }

    #[test]
    fn nothing_is_said_before_the_disk_was_looked_at() {
        assert_eq!(
            Game {
                looked: false,
                ..ready()
            }
            .card(),
            Card::Looking
        );
        assert_eq!(
            Game {
                build: None,
                ..ready()
            }
            .card(),
            Card::NotInstalled
        );
        let game = Game {
            build: None,
            newer: Newer::Out(version("0.3.1")),
            ..ready()
        };
        assert_eq!(game.card(), Card::Installable(version("0.3.1")));
        assert!(game.card().offers(Deed::Install));
        assert!(!Card::NotInstalled.offers(Deed::Install));
    }

    #[test]
    fn a_running_game_is_not_started_again() {
        let game = Game {
            running: true,
            newer: Newer::Out(version("0.3.1")),
            ..ready()
        };
        assert_eq!(game.card(), Card::Running);
        assert!(
            !game.card().offers(Deed::Play) && !game.card().offers(Deed::Update(version("0.3.1")))
        );
    }

    #[test]
    fn a_trouble_leaves_the_buttons_as_they_are() {
        let game = Game {
            trouble: Some(Trouble::Crashed(Some(101))),
            ..ready()
        };
        assert!(game.card().offers(Deed::Play));
    }

    #[test]
    fn the_size_is_of_what_is_still_to_be_brought() {
        let mut game = ready();
        let version = version("0.3.1");
        let release = crate::release::Release {
            version,
            built: None,
            archive: "a.zip".to_owned(),
            size: 10,
            sha256: "a1".repeat(32),
            unpacked: None,
            launcher: None,
            news: None,
            packs: vec![],
        };
        assert_eq!(game.to_bring(version), None);
        game.listed = Listed::List(Releases { all: vec![release] });
        assert_eq!(game.to_bring(version), Some(10));
        game.stock.insert("a1".repeat(32), 4);
        assert_eq!(game.to_bring(version), Some(6));
        // only the unpacking is left
        game.stock.insert("a1".repeat(32), 10);
        assert_eq!(game.to_bring(version), None);
        // the player went back from it: it is here
        game.stock.clear();
        game.builds = vec![build("0.3.1")];
        assert_eq!(game.to_bring(version), None);
    }
}
