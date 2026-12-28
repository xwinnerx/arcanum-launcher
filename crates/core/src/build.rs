//! One version of a game as it lies on the disk: `games/<id>/<version>/game.toml` says what it is and how it is started.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::system::System;

/// `0.3.1`: three numbers, compared as numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version([u32; 3]);

impl FromStr for Version {
    type Err = String;

    fn from_str(text: &str) -> Result<Version, String> {
        let numbers: Option<Vec<u32>> = text.split('.').map(|n| n.parse().ok()).collect();
        let three = numbers.and_then(|n| <[u32; 3]>::try_from(n).ok());
        three
            .map(Version)
            .ok_or_else(|| format!("{text:?} is no version like 0.3.1"))
    }
}

impl Version {
    /// The words a program tells its version by. Every program of Windows carries them among its resources (VS_FIXEDFILEINFO); the launcher
    /// for another system has them as they are.
    pub fn words(self) -> [u8; 16] {
        const SIGNATURE: u32 = 0xFEEF_04BD;
        const OF_THE_BLOCK: u32 = 0x0001_0000;
        let [major, minor, patch] = self.0;
        let words = [SIGNATURE, OF_THE_BLOCK, (major << 16) | minor, patch << 16];
        let mut all = [0; 16];
        for (four, word) in all.as_chunks_mut().0.iter_mut().zip(words) {
            *four = word.to_le_bytes();
        }
        all
    }

    /// Is this program for that system and of this version, by its own word?
    pub fn is_of(self, program: &[u8], system: System) -> bool {
        let words = self.words();
        system.is_program(program) && program.windows(words.len()).any(|part| part == words)
    }
}

impl TryFrom<String> for Version {
    type Error = String;

    fn try_from(text: String) -> Result<Version, String> {
        text.parse()
    }
}

impl From<Version> for String {
    fn from(version: Version) -> String {
        version.to_string()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

/// A field or a mark the launcher does not know is an error: a version made for a newer launcher must not be started half understood.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    pub version: Version,
    /// The day it was built, `2026-12-27`: versions of a game in the making change slower than its builds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<String>,
    /// How many packs go with it. A list that names fewer was written by a launcher that does not know of them.
    #[serde(default, skip_serializing_if = "is_none")]
    pub packs: usize,
    pub run: Run,
}

fn is_none(packs: &usize) -> bool {
    *packs == 0
}

/// The command that starts the game. In its arguments and variables `{app}` is the folder of this version, `{original}` that of the
/// player's own copy and `{saves}` that of the saved games.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub exe: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

pub struct Places<'a> {
    pub app: &'a Path,
    pub original: &'a Path,
    pub saves: &'a Path,
}

/// A program ready to be started.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub exe: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(String, OsString)>,
}

impl Build {
    pub fn read(text: &str) -> Result<Build, String> {
        let build: Build = toml::from_str(text).map_err(|e| e.to_string())?;
        let run = &build.run;
        match (run.args.iter().chain(run.env.values())).find_map(|text| unknown_mark(text)) {
            Some(mark) => Err(format!("{mark} is not known to this launcher")),
            None => Ok(build),
        }
    }
}

impl Run {
    pub fn start(&self, places: &Places<'_>) -> Start {
        Start {
            exe: places.app.join(&self.exe),
            args: self.args.iter().map(|a| filled(a, places)).collect(),
            env: (self.env.iter())
                .map(|(name, value)| (name.clone(), filled(value, places)))
                .collect(),
        }
    }
}

const MARKS: [&str; 3] = ["{app}", "{original}", "{saves}"];

/// The first `{word}` in the text that is none of the marks.
fn unknown_mark(text: &str) -> Option<&str> {
    text.match_indices('{').find_map(|(from, _)| {
        let mark = &text[from..=from + text[from..].find('}')?];
        let word = &mark[1..mark.len() - 1];
        let is_word = !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase());
        (is_word && !MARKS.contains(&mark)).then_some(mark)
    })
}

/// The text with the places put in. A path goes in as the system has it, a letter no text can hold too.
fn filled(text: &str, places: &Places<'_>) -> OsString {
    let marks = MARKS
        .into_iter()
        .zip([places.app, places.original, places.saves]);
    let mut out = OsString::new();
    let mut rest = text;
    while let Some((at, mark, place)) = (marks.clone())
        .filter_map(|(mark, place)| rest.find(mark).map(|at| (at, mark, place)))
        .min_by_key(|(at, ..)| *at)
    {
        out.push(&rest[..at]);
        out.push(place);
        rest = &rest[at + mark.len()..];
    }
    out.push(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        text.parse().unwrap()
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(version("0.10.0") > version("0.9.12"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert_eq!(version("0.3.1").to_string(), "0.3.1");
        for wrong in ["", "1", "1.2", "1.2.3.4", "1.2.x", "v1.2.3", "1.2.-3"] {
            assert!(wrong.parse::<Version>().is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_places_are_put_into_the_command() {
        let build = Build::read(
            r#"
            version = "0.1.0"
            [run]
            exe = "arc-dat.exe"
            args = ["game", "--game", "{original}", "--saves", "{saves}"]
            env = { ARC_HD_ART = "{app}/hd", ARC_HD_MOVIES = "" }
            "#,
        )
        .unwrap();
        let start = build.run.start(&Places {
            app: Path::new("C:/L/games/arcanum/0.1.0"),
            original: Path::new("D:/Игры/Arcanum {saves}"),
            saves: Path::new("C:/L/data/arcanum/saves"),
        });
        assert_eq!(start.exe, Path::new("C:/L/games/arcanum/0.1.0/arc-dat.exe"));
        // a folder that is called like a mark is still a folder
        assert_eq!(start.args[2], "D:/Игры/Arcanum {saves}");
        assert_eq!(start.args[4], "C:/L/data/arcanum/saves");
        assert_eq!(
            start.env,
            [
                (
                    "ARC_HD_ART".to_owned(),
                    "C:/L/games/arcanum/0.1.0/hd".into()
                ),
                ("ARC_HD_MOVIES".to_owned(), "".into()),
            ]
        );
    }

    #[test]
    fn a_version_for_a_newer_launcher_is_not_read() {
        let of = |more: &str, arg: &str| {
            Build::read(&format!(
                "version = \"0.2.0\"\n{more}\n[run]\nexe = \"a.exe\"\nargs = [\"{arg}\"]"
            ))
        };
        assert!(of("", "{saves}/{}/{A b}").is_ok());
        assert!(of("layers = 1", "{saves}").is_err());
        assert!(of("", "{saves}/{lang}").unwrap_err().contains("{lang}"));
    }

    #[test]
    fn a_build_is_written_as_it_is_read() {
        let build = Build {
            version: version("0.1.0"),
            built: Some("2026-12-27".to_owned()),
            packs: 6,
            run: Run {
                exe: "arc-dat.exe".to_owned(),
                args: vec!["game".to_owned()],
                env: BTreeMap::new(),
            },
        };
        assert_eq!(Build::read(&toml::to_string(&build).unwrap()), Ok(build));
    }
}
