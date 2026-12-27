//! A game on its card: what is known of it, and what the card shows and offers for that.

use std::path::PathBuf;

use crate::build::{Build, Version};
use crate::model::Why;
use crate::port::{News, Port};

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
    /// Nothing asked, nothing to say.
    #[default]
    No,
    /// Asked and not answered: there is no network.
    Unknown,
    Out(Version),
}

/// A version on its way to the disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loading {
    pub version: Version,
    pub percent: u8,
}

/// What went wrong last; it is gone with the next deed that succeeds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The game ended by itself with this code; none when the system stopped it.
    Crashed(Option<i32>),
    NotStarted(Why),
    /// The folder the player chose has no such file.
    WrongFolder(String),
    /// The download broke off.
    NotLoaded,
}

/// All that is known of a game.
#[derive(Clone, Debug)]
pub struct Game {
    pub port: Port,
    pub news: Vec<News>,
    pub copy: Copy,
    pub build: Option<Build>,
    /// The disk was looked at for a version: until then there is nothing to say of it.
    pub looked: bool,
    pub newer: Newer,
    pub loading: Option<Loading>,
    pub running: bool,
    /// The window that asks for a folder is open.
    pub asking: bool,
    pub trouble: Option<Trouble>,
}

/// The state of the card (ARCHITECTURE.md, "States of the card").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Looking,
    NoOriginal,
    NotInstalled,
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
    Install,
    Cancel,
    Play,
    Update(Version),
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
            build: None,
            looked: false,
            newer: Newer::No,
            loading: None,
            running: false,
            asking: false,
            trouble: None,
        }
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
            return Card::NotInstalled;
        };
        match self.newer {
            Newer::Out(version) if version > build.version => Card::Newer(version),
            Newer::Unknown => Card::Unchecked,
            _ => Card::Ready,
        }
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
            Card::Looking | Card::Running => only(None),
            Card::NoOriginal => only(Some(Deed::ChooseFolder)),
            Card::NotInstalled => only(Some(Deed::Install)),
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

    /// Arcanum, bought on GOG, with version 0.3.0 on the disk.
    pub(crate) fn ready() -> Game {
        let port = Port::read(include_str!("../../../ports/arcanum/port.toml")).unwrap();
        Game {
            copy: Copy::Found(Found {
                folder: "C:/GOG Games/Arcanum".into(),
                store: Store::Gog,
            }),
            build: Some(Build {
                version: version("0.3.0"),
                built: None,
                run: Run {
                    exe: "arc-dat.exe".to_owned(),
                    args: vec![],
                    env: Default::default(),
                },
            }),
            looked: true,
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
}
