//! The versions of a game there are to be had: `versions.toml` in the place they come from, each with its archive.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::build::Version;
use crate::port::{self, News};

/// The list. What a newer launcher writes there besides is passed by: this one has to see at least that there is something newer.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Releases {
    #[serde(default, rename = "version")]
    pub all: Vec<Release>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Release {
    pub version: Version,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<String>,
    /// The name of the archive, a file beside the list; how long it is, and its SHA-256.
    pub archive: String,
    pub size: u64,
    pub sha256: String,
    /// As in [`Piece::unpacked`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpacked: Option<u64>,
    /// The oldest launcher that can start this version; any when none is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launcher: Option<Version>,
    #[serde(
        default,
        deserialize_with = "port::news_of_any_launcher",
        skip_serializing_if = "Option::is_none"
    )]
    pub news: Option<News>,
    /// What is large and seldom changes, in archives of its own: pictures, movies. They are unpacked into the folder of the version, and
    /// one that another version on the disk has is not brought again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packs: Vec<Piece>,
}

/// One file of a version, beside the list; how long it is, and its SHA-256.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Piece {
    pub archive: String,
    pub size: u64,
    pub sha256: String,
    /// How much room on a disk is taken by what is in it; not told by a list that was made before launcher 0.1.9.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpacked: Option<u64>,
}

/// What files take on a disk, about: the last piece of a file is seldom full, so a whole piece more is counted for each.
pub fn on_disk(bytes: u64, files: usize) -> u64 {
    const PIECE: u64 = 4096;
    bytes.saturating_add(files as u64 * PIECE)
}

/// What of the files of versions is on the disk already: how many bytes, by the SHA-256 in small letters. `u64::MAX` is all of it.
pub type Stock = BTreeMap<String, u64>;

impl Release {
    /// The archive with the program itself.
    pub fn own(&self) -> Piece {
        Piece {
            archive: self.archive.clone(),
            size: self.size,
            sha256: self.sha256.clone(),
            unpacked: self.unpacked,
        }
    }

    /// How much of it has still to be brought.
    pub fn to_bring(&self, stock: &Stock) -> u64 {
        let rest = |piece: &Piece| {
            let have = stock.get(&piece.sha256.to_ascii_lowercase());
            piece.size.saturating_sub(have.copied().unwrap_or(0))
        };
        let packs = self.packs.iter().map(rest);
        packs.fold(rest(&self.own()), u64::saturating_add)
    }
}

impl Releases {
    pub fn read(text: &str) -> Result<Releases, String> {
        let list: Releases = toml::from_str(text).map_err(|e| e.to_string())?;
        for release in &list.all {
            [release.own()]
                .iter()
                .chain(&release.packs)
                .try_for_each(Piece::check)?;
        }
        Ok(list)
    }

    pub fn write(&self) -> Result<String, String> {
        toml::to_string(self).map_err(|e| e.to_string())
    }

    /// Both lists in one. A version that is in both is taken from the first.
    pub fn and(mut self, more: Releases) -> Releases {
        for release in more.all {
            if self.of(release.version).is_none() {
                self.all.push(release);
            }
        }
        self
    }

    pub fn of(&self, version: Version) -> Option<&Release> {
        self.all.iter().find(|release| release.version == version)
    }

    pub fn newest(&self) -> Option<&Release> {
        self.all.iter().max_by_key(|release| release.version)
    }

    /// The newest one this launcher can start.
    pub fn newest_for(&self, launcher: Version) -> Option<&Release> {
        (self.all.iter())
            .filter(|release| release.launcher.is_none_or(|oldest| oldest <= launcher))
            .max_by_key(|release| release.version)
    }
}

impl Piece {
    fn check(&self) -> Result<(), String> {
        let name = &self.archive;
        if name.contains('/') || !is_inside(name) {
            return Err(format!("{name:?} is no name of an archive"));
        }
        let digits = self.sha256.bytes();
        if digits.len() != 64 || !digits.clone().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("{name}: {:?} is no SHA-256", self.sha256));
        }
        Ok(())
    }
}

/// Does a path from an archive stay in the folder it is unpacked to, on Windows too? The parts of it are divided by `/`.
pub fn is_inside(path: &str) -> bool {
    const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];
    const NUMBERS: &[char] = &['1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³'];
    let is_name = |part: &str| {
        let stem = part.split('.').next().unwrap_or_default().to_lowercase();
        // superscripts are numbers to Windows too
        let numbered = |device: &str| {
            let number = stem.strip_prefix(device).map(str::trim_end);
            number.is_some_and(|n| n.chars().count() == 1 && n.contains(NUMBERS))
        };
        let device = DEVICES.contains(&stem.trim_end()) || numbered("com") || numbered("lpt");
        let odd = |c: char| c.is_control() || r#"\:*?"<>|"#.contains(c);
        !part.is_empty() && !device && !part.contains(odd) && !part.ends_with(['.', ' '])
    };
    path.split('/').all(is_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(more: &str) -> Result<Releases, String> {
        Releases::read(&format!(
            "[[version]]\nversion = \"0.2.0\"\narchive = \"a-0.2.0.zip\"\nsize = 7\nsha256 = \"{}\"\n{more}",
            "a1".repeat(32)
        ))
    }

    #[test]
    fn the_newest_is_that_which_this_launcher_can_start() {
        let mut releases = list("colour = \"what a newer launcher knows\"").unwrap();
        let newer = Release {
            version: "0.10.0".parse().unwrap(),
            launcher: Some("0.5.0".parse().unwrap()),
            ..releases.all[0].clone()
        };
        releases.all.push(newer);
        let of = |launcher: &str| {
            let release = releases.newest_for(launcher.parse().unwrap());
            release.unwrap().version.to_string()
        };
        assert_eq!(
            (of("0.4.9"), of("0.5.0")),
            ("0.2.0".into(), "0.10.0".into())
        );
        assert_eq!(releases.newest().unwrap().version.to_string(), "0.10.0");
        assert_eq!(releases.all[0].unpacked, None);
        releases.all[0].unpacked = Some(9);
        assert_eq!(Releases::read(&releases.write().unwrap()), Ok(releases));
    }

    /// Launchers that are given out cannot be changed any more: what is added to the list later must not make it unreadable to them.
    #[test]
    fn news_a_newer_launcher_knows_more_of_are_read_all_the_same() {
        let news = |title: &str| {
            let news = format!(
                "[version.news]\nlink = \"x\"\n{title}\nlines = [{{ ru = \"а\", en = \"a\" }}]\n"
            );
            list(&news).unwrap().all[0].news.clone()
        };
        let read = news("title = { ru = \"т\", en = \"t\", de = \"d\" }").unwrap();
        assert_eq!((read.title.of(port::Lang::En), read.lines.len()), ("t", 1));
        // news it cannot make out are left out, not the version
        assert_eq!(news("title = 7"), None);
    }

    #[test]
    fn a_list_that_leads_out_of_its_folder_is_refused() {
        for wrong in ["../a.zip", "b/a.zip", "C:a.zip", "", "a.zip:x"] {
            let text = list("").unwrap().write().unwrap();
            let text = text.replace("a-0.2.0.zip", wrong);
            assert!(Releases::read(&text).is_err(), "{wrong}");
        }
        assert!(Releases::read(&list("").unwrap().write().unwrap().replace("a1", "zz")).is_err());
        assert_eq!(Releases::read(""), Ok(Releases::default()));
    }

    #[test]
    fn the_packs_of_a_version_are_looked_at_as_its_archive_is() {
        let packs = |name: &str, sum: &str| {
            let pack = format!(
                "[[version.packs]]\narchive = \"{name}\"\nsize = 5\nsha256 = \"{}\"\nof = \"a newer launcher\"\n",
                sum.repeat(32)
            );
            list(&pack)
        };
        let releases = packs("pictures.zip", "b2").unwrap();
        assert_eq!(releases.all[0].packs[0].size, 5);
        assert_eq!(Releases::read(&releases.write().unwrap()), Ok(releases));
        assert!(packs("../pictures.zip", "b2").is_err());
        assert!(packs("pictures.zip", "zz").is_err());
    }

    #[test]
    fn what_is_on_the_disk_is_not_brought_again() {
        let mut release = list("").unwrap().all.remove(0);
        let pack = |size: u64, sum: &str| Piece {
            archive: format!("{sum}.zip"),
            size,
            sha256: sum.repeat(32),
            unpacked: None,
        };
        // the digits are the same in either letters
        release.packs = vec![pack(100, "b2"), pack(1000, "C3")];
        let mut stock = Stock::new();
        assert_eq!(release.to_bring(&stock), 1107);
        stock.insert("c3".repeat(32), u64::MAX);
        assert_eq!(release.to_bring(&stock), 107);
        // a part of it came before the player stopped it
        stock.insert("b2".repeat(32), 60);
        assert_eq!(release.to_bring(&stock), 47);
    }

    #[test]
    fn a_path_stays_in_its_folder() {
        for right in [
            "game.toml",
            "hd/art/menu.png",
            "Имя файла.txt",
            "..a/b",
            "console.txt",
            "hd/comb.png",
            "come.txt",
            "com.txt",
            "lpta",
        ] {
            assert!(is_inside(right), "{right}");
        }
        for wrong in [
            "",
            "/a",
            "a/",
            "a//b",
            "..",
            "a/../b",
            "./a",
            r"a\b",
            r"..\a",
            "C:/a",
            "a:b",
            "nul",
            "a/CON.txt",
            "com1",
            "LPT².txt",
            "a.",
            "a ",
            "a\nb",
        ] {
            assert!(!is_inside(wrong), "{wrong:?}");
        }
    }
}
