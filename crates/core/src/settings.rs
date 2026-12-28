//! What the launcher remembers of the player's choices: `settings.toml`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::build::Version;
use crate::port::Lang;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    /// None while the player has not chosen: the language of the system then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<Lang>,
    /// The folder of the original the player pointed at, by the id of the game.
    pub originals: BTreeMap<String, PathBuf>,
    /// The version the player went back to; of a game that is not here the newest is played.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub versions: BTreeMap<String, Version>,
    /// The file is there, but could be neither read nor copied: these are not what it holds, and it is not to be written over.
    #[serde(skip)]
    pub unread: bool,
}

impl Settings {
    pub fn read(text: &str) -> Result<Settings, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn write(&self) -> Result<String, String> {
        toml::to_string(self).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_written_as_they_are_read() {
        let mut settings = Settings {
            lang: Some(Lang::Ru),
            ..Settings::default()
        };
        (settings.originals).insert("arcanum".to_owned(), r"D:\Игры\Arcanum".into());
        (settings.versions).insert("arcanum".to_owned(), "0.1.0".parse().unwrap());
        assert_eq!(Settings::read(&settings.write().unwrap()), Ok(settings));
    }

    #[test]
    fn an_empty_file_is_a_first_start() {
        assert_eq!(Settings::read(""), Ok(Settings::default()));
        assert_eq!(Settings::default().lang, None);
    }
}
