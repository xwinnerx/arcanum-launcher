//! Feedback: what the player writes, the letter made of it, and the name of the player taken out of what is attached.

use crate::build::Version;
use crate::port::Lang;
use crate::words::Words;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Bug,
    Idea,
    Translation,
}

/// The form as the player filled it in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub kind: Kind,
    pub text: String,
    pub contact: String,
    /// Attach the logs of the game's last two runs, and its last save.
    pub log: bool,
    pub save: bool,
}

impl Default for Draft {
    fn default() -> Draft {
        Draft {
            kind: Kind::Bug,
            text: String::new(),
            contact: String::new(),
            log: true,
            save: false,
        }
    }
}

impl Draft {
    /// Is there anything to save? A form without a word is not feedback.
    pub fn is_told(&self) -> bool {
        !self.text.trim().is_empty()
    }
}

/// What the launcher adds: which versions the words are about, and on what system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub game: String,
    /// The version as the card tells it; none when the game is not on the disk.
    pub version: Option<String>,
    pub launcher: Version,
    pub system: String,
}

impl Kind {
    pub fn name(self, words: &Words) -> &'static str {
        match self {
            Kind::Bug => words.bug,
            Kind::Idea => words.idea,
            Kind::Translation => words.translation,
        }
    }

    /// What the form asks for.
    pub fn question(self, words: &Words) -> &'static str {
        match self {
            Kind::Bug => words.what_happened,
            Kind::Idea => words.what_idea,
            Kind::Translation => words.what_translation,
        }
    }
}

/// The text of the letter: the words of the player first.
pub fn letter(draft: &Draft, facts: &Facts, lang: Lang) -> String {
    let words = Words::of(lang);
    let mut lines = vec![
        format!("{}: {}", words.feedback, draft.kind.name(words)),
        String::new(),
        draft.text.trim().to_owned(),
        String::new(),
    ];
    if !draft.contact.trim().is_empty() {
        lines.push(format!(
            "{}: {}",
            words.letter_contact,
            draft.contact.trim()
        ));
    }
    let version = facts.version.as_deref().unwrap_or("—");
    lines.push(format!("{}: {}, {version}", words.letter_game, facts.game));
    lines.push(format!("{}: {}", words.letter_launcher, facts.launcher));
    lines.push(format!("{}: {}", words.letter_system, facts.system));
    lines.push(String::new());
    lines.join("\r\n")
}

/// The text with the player's own folder (`C:\Users\<name>`) named by the variable of Windows, whichever way its slashes lean and
/// however often they are doubled, and with a folder elsewhere that is called by the name (`D:\Games\<name>`) named the same way. The
/// name outside of a path stays: it may be a word like any other.
pub fn anonymous(text: &str, profile: &str) -> String {
    let parts: Vec<Vec<char>> = (profile.split(['\\', '/']))
        .filter(|p| !p.is_empty())
        .map(|p| p.chars().collect())
        .collect();
    let letters: Vec<char> = text.chars().collect();
    // a disk alone is nobody's folder
    if parts.len() < 2 {
        return text.to_owned();
    }
    let name = &parts[parts.len() - 1];
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < letters.len() {
        match folder_ends(&letters[at..], &parts) {
            Some(len) => {
                out.push_str("%USERPROFILE%");
                at += len;
            }
            None if at > 0 && slash(&letters[at - 1]) && is_folder(&letters[at..], name) => {
                out.push_str("%USERNAME%");
                at += name.len();
            }
            None => {
                out.push(letters[at]);
                at += 1;
            }
        }
    }
    out
}

fn slash(c: &char) -> bool {
    matches!(c, '\\' | '/')
}

/// Does the text start with this name, whole?
fn is_folder(text: &[char], name: &[char]) -> bool {
    let same = |(a, b): (&char, &char)| a == b || a.to_lowercase().eq(b.to_lowercase());
    let goes_on = text.get(name.len()).is_some_and(|c| c.is_alphanumeric());
    text.len() >= name.len() && text.iter().zip(name).all(same) && !goes_on
}

/// How many letters the folder takes when the text starts with it.
fn folder_ends(text: &[char], parts: &[Vec<char>]) -> Option<usize> {
    let mut at = 0;
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            let slashes = text[at..].iter().take_while(|c| slash(c)).count();
            if slashes == 0 {
                return None;
            }
            at += slashes;
        }
        let here = text.get(at..at + part.len())?;
        let same = |(a, b): (&char, &char)| a == b || a.to_lowercase().eq(b.to_lowercase());
        if !here.iter().zip(part).all(same) {
            return None;
        }
        at += part.len();
    }
    // `C:\Users\anna` is not the folder of `C:\Users\ann`; what goes on with a sign may be the end of a sentence
    let goes_on = text.get(at).is_some_and(|c| c.is_alphanumeric());
    (!goes_on).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = r"C:\Users\Анна";

    #[test]
    fn the_name_of_the_player_does_not_leave_the_computer() {
        for (text, clean) in [
            (
                r"read C:\Users\Анна\saves\1.json",
                r"read %USERPROFILE%\saves\1.json",
            ),
            (
                r"no such folder C:\Users\Анна.",
                "no such folder %USERPROFILE%.",
            ),
            (r"C:\Users\Анна-2\x", r"%USERPROFILE%-2\x"),
            (
                "shot: wrote c:/users/анна/x.bmp",
                "shot: wrote %USERPROFILE%/x.bmp",
            ),
            (
                r#""C:\\Users\\АННА\\AppData""#,
                r#""%USERPROFILE%\\AppData""#,
            ),
            (r"C:\Users\Анна", "%USERPROFILE%"),
            (
                r"C:\Users\Анна C:\Users\Анна",
                "%USERPROFILE% %USERPROFILE%",
            ),
            (r"D:\Games\анна\x", r"D:\Games\%USERNAME%\x"),
        ] {
            assert_eq!(anonymous(text, HOME), clean);
        }
    }

    #[test]
    fn other_folders_stay_as_they_are() {
        for text in [
            r"C:\Users\Аннабель\x",
            r"D:\Users\Аннабель",
            r"C:\Users",
            "Анна",
            "",
        ] {
            assert_eq!(anonymous(text, HOME), text);
        }
        // without a folder of the player there is nothing to look for
        for none in ["", "C:", r"C:\"] {
            assert_eq!(anonymous(r"C:\Games", none), r"C:\Games");
        }
    }

    #[test]
    fn a_letter_says_who_what_and_where() {
        let draft = Draft {
            text: "  Пропала музыка.\n".to_owned(),
            contact: "@anna".to_owned(),
            ..Draft::default()
        };
        let facts = Facts {
            game: "Arcanum".to_owned(),
            version: Some("Версия 0.1.0".to_owned()),
            launcher: "0.1.0".parse().unwrap(),
            system: "Windows 10.0.26300".to_owned(),
        };
        let letter = letter(&draft, &facts, Lang::Ru);
        assert_eq!(
            letter,
            "Отзыв: Ошибка\r\n\r\nПропала музыка.\r\n\r\nКак связаться: @anna\r\nИгра: Arcanum, Версия 0.1.0\r\n\
             Лаунчер: 0.1.0\r\nСистема: Windows 10.0.26300\r\n"
        );
    }

    #[test]
    fn a_form_without_a_word_is_no_feedback() {
        assert!(!Draft::default().is_told());
        let blank = Draft {
            text: " \n\t".to_owned(),
            ..Draft::default()
        };
        assert!(!blank.is_told());
    }
}
