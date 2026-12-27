//! A game as its port describes it: `ports/<id>/port.toml` and `news.toml`. The launcher knows nothing else about a game.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Ru,
    #[default]
    En,
}

/// A text in both languages: a port that lacks one of them is not read.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    ru: String,
    en: String,
}

impl Text {
    pub fn of(&self, lang: Lang) -> &str {
        match lang {
            Lang::Ru => &self.ru,
            Lang::En => &self.en,
        }
    }
}

/// A colour written `#D08A62`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Rgb(pub [u8; 3]);

impl TryFrom<String> for Rgb {
    type Error = String;

    fn try_from(text: String) -> Result<Rgb, String> {
        let digits = (text.strip_prefix('#'))
            .filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()));
        let number = digits.and_then(|d| u32::from_str_radix(d, 16).ok());
        let [_, r, g, b] =
            (number.ok_or_else(|| format!("{text:?} is no colour like #D08A62"))?).to_be_bytes();
        Ok(Rgb([r, g, b]))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    /// The name of its folders.
    pub id: String,
    pub name: String,
    pub about: Text,
    /// What is said while the player's own copy of the original is not found.
    pub need: Text,
    pub colours: Colours,
    pub original: Original,
    /// Where its versions are on the internet: the address the names of the list and of the files are put after.
    #[serde(default)]
    pub releases: Option<String>,
    /// The address feedback is sent to; without one it is only saved.
    #[serde(default)]
    pub feedback: Option<String>,
    /// Whose game it is, and whose work goes with the port.
    pub origin: Text,
    #[serde(default)]
    pub thanks: Vec<Thanks>,
}

/// The colours of a game's main button.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colours {
    pub accent: Rgb,
    pub hot: Rgb,
    pub pressed: Rgb,
    pub ink: Rgb,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thanks {
    pub who: String,
    pub what: Text,
}

/// How the folder of the original game is known, and where the stores have it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Original {
    pub files: Vec<String>,
    pub dirs: Vec<String>,
    pub gog: Vec<String>,
    pub steam: Vec<u32>,
}

impl Original {
    /// What a folder lacks to be that of the original; `file` and `dir` tell whether it has one of that name.
    pub fn lacks(&self, file: impl Fn(&str) -> bool, dir: impl Fn(&str) -> bool) -> Option<&str> {
        let files = self.files.iter().find(|name| !file(name));
        let dirs = || self.dirs.iter().find(|name| !dir(name));
        files.or_else(dirs).map(String::as_str)
    }
}

/// One entry of what is new, the newest first in its file.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct News {
    pub title: Text,
    pub lines: Vec<Text>,
}

/// The news in the list of versions: written for launchers newer than this one too, so what it does not know there is passed by, and
/// news it cannot make out are none.
pub(crate) fn news_of_any_launcher<'de, D: serde::Deserializer<'de>>(
    from: D,
) -> Result<Option<News>, D::Error> {
    #[derive(Deserialize)]
    struct AnyText {
        ru: String,
        en: String,
    }
    #[derive(Deserialize)]
    struct AnyNews {
        title: AnyText,
        lines: Vec<AnyText>,
    }
    let text = |AnyText { ru, en }| Text { ru, en };
    let news = toml::Value::deserialize(from)?.try_into::<AnyNews>().ok();
    Ok(news.map(|news| News {
        title: text(news.title),
        lines: news.lines.into_iter().map(text).collect(),
    }))
}

impl Port {
    pub fn read(text: &str) -> Result<Port, String> {
        let port: Port = toml::from_str(text).map_err(|e| e.to_string())?;
        match (&port.releases, &port.feedback) {
            (Some(it), _) if !(it.starts_with("https://") && it.ends_with('/')) => {
                Err(format!("{it:?} is no address like https://…/"))
            }
            (_, Some(it)) if !it.starts_with("https://") => {
                Err(format!("{it:?} is no address like https://…"))
            }
            _ => Ok(port),
        }
    }
}

impl News {
    pub fn read(text: &str) -> Result<Vec<News>, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct File {
            news: Vec<News>,
        }
        let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
        Ok(file.news)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORT: &str = include_str!("../../../ports/arcanum/port.toml");
    const NEWS: &str = include_str!("../../../ports/arcanum/news.toml");

    #[test]
    fn the_port_of_arcanum_is_read() {
        let port = Port::read(PORT).unwrap();
        assert_eq!(
            (port.id.as_str(), port.name.as_str()),
            ("arcanum", "Arcanum")
        );
        assert_eq!(port.colours.accent, Rgb([0xD0, 0x8A, 0x62]));
        assert_ne!(port.about.of(Lang::Ru), port.about.of(Lang::En));
        assert_eq!(
            (port.original.gog.as_slice(), port.original.steam.as_slice()),
            (&["1207658829".to_owned()][..], &[500810][..])
        );
    }

    #[test]
    fn the_news_of_arcanum_are_in_both_languages() {
        let news = News::read(NEWS).unwrap();
        assert!(news.len() >= 2);
        for line in news.iter().flat_map(|n| n.lines.iter().chain([&n.title])) {
            assert!(
                !line.of(Lang::Ru).is_empty() && !line.of(Lang::En).is_empty(),
                "{line:?}"
            );
        }
    }

    #[test]
    fn a_folder_without_one_of_the_files_is_not_the_original() {
        let original = Port::read(PORT).unwrap().original;
        assert_eq!(original.lacks(|_| true, |_| true), None);
        assert_eq!(
            original.lacks(|f| f != "tig.dat", |_| true),
            Some("tig.dat")
        );
        assert_eq!(original.lacks(|_| true, |_| false), Some("data/proto"));
    }

    #[test]
    fn a_text_in_one_language_is_refused() {
        assert!(toml::from_str::<Text>("ru = \"да\"").is_err());
    }

    #[test]
    fn a_colour_is_six_digits() {
        assert_eq!(
            Rgb::try_from("#FFDC82".to_owned()),
            Ok(Rgb([255, 220, 130]))
        );
        for wrong in ["FFDC82", "#FFDC8", "#FFDC8G", "#+FDC82", ""] {
            assert!(Rgb::try_from(wrong.to_owned()).is_err(), "{wrong}");
        }
    }
}
