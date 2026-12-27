//! What the launcher remembers of the player's choices: `settings.toml`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::port::Lang;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    /// None while the player has not chosen: the language of Windows then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<Lang>,
    /// The folder of the original the player pointed at, by the id of the game.
    pub originals: BTreeMap<String, PathBuf>,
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
        assert_eq!(Settings::read(&settings.write().unwrap()), Ok(settings));
    }

    #[test]
    fn an_empty_file_is_a_first_start() {
        assert_eq!(Settings::read(""), Ok(Settings::default()));
        assert_eq!(Settings::default().lang, None);
    }
}
