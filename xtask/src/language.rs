//! Russian for the game: made by a tool of its project from the same commit the program is built from, so that what is being worked on
//! there does not get in. It is in a pack of its own, as the pictures are: without it the game speaks its own language.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::game::Game;
use crate::packs::{Files, walk};

const CODE: &str = "ru";
/// The player's copy of this computer: the words are put into its texts, and the letters into its fonts. It is only read.
const ORIGINAL: &str = "../arcanum/Arcanum";
/// The typefaces the letters are made after, each in a folder with its licence.
const FACES: &str = "../arcanum/ext-tools/fonts";
/// What makes the letters: it names the typefaces it takes.
const MAKER: &str = "tools/letters.js";

/// The variable that tells the game where the languages are.
pub const PLACE: (&str, &str) = ("ARC_LANGUAGES", "{app}/languages");

pub fn make(root: &Path, game: &Game) -> Result<Files, String> {
    let say = |what: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", what.display());
    // the tool looks for the typefaces beside the project, and for the game where a build of every day puts it
    let (beside, faces) = (root.join("target"), root.join(FACES));
    // it makes the letters anew only when it has changed itself, and does not see that a typeface has
    for old in ["ext-tools/fonts", "game-source/target/language"] {
        let old = beside.join(old);
        if old.exists() {
            fs::remove_dir_all(&old).map_err(|e| say(&old, &e))?;
        }
    }
    let mut all = vec![];
    walk(&faces, "ext-tools/fonts", &mut all)?;
    all.push((
        game.exe.clone(),
        "game-source/target/release/arc-dat.exe".to_owned(),
    ));
    for (from, to) in all {
        let to = beside.join(to);
        let folder = to.parent().unwrap_or(&beside);
        fs::create_dir_all(folder).map_err(|e| say(folder, &e))?;
        fs::copy(&from, &to).map_err(|e| say(&to, &e))?;
    }
    let original = std::path::absolute(root.join(ORIGINAL)).map_err(|e| e.to_string())?;
    let done = Command::new("node")
        .args(["tools/language.js", "--lang", CODE, "--game"])
        .arg(&original)
        .current_dir(&game.sources)
        .status();
    match done {
        Ok(status) if status.success() => {}
        Ok(_) => return Err("the language was not made".to_owned()),
        Err(e) => return Err(format!("node: {e}")),
    }
    let maker = game.sources.join(MAKER);
    let maker = fs::read_to_string(&maker).map_err(|e| say(&maker, &e))?;
    files(&beside.join("languages").join(CODE), &faces, &maker)
}

/// The files of the language with the names they have in the folder of a version, and the licences of the typefaces.
fn files(language: &Path, faces: &Path, maker: &str) -> Result<Files, String> {
    let to = format!("languages/{CODE}");
    let mut files = vec![];
    walk(language, &to, &mut files)?;
    for part in ["language.cfg", "letters.txt", "game/own.txt"] {
        let name = format!("{to}/{part}");
        if !files.iter().any(|(_, it)| *it == name) {
            return Err(format!("{}: no {part}", language.display()));
        }
    }
    let named = named(maker);
    if named.is_empty() {
        return Err(format!("{MAKER}: it names no typeface"));
    }
    for face in named {
        let licence = faces.join(face).join("OFL.txt");
        if !licence.is_file() {
            return Err(format!("{}: it is not there", licence.display()));
        }
        files.push((licence, format!("{to}/letters/{face}.txt")));
    }
    Ok(files)
}

/// The folders of the typefaces the maker takes: it writes them as `"podkova/Podkova.ttf"`.
fn named(maker: &str) -> BTreeSet<&str> {
    let words = maker.split('"').filter(|word| word.ends_with(".ttf"));
    words
        .filter_map(|word| Some(word.split_once('/')?.0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_goes_with_the_licences_of_the_typefaces_it_took() {
        let folder = std::env::temp_dir().join(format!("launcher-language-{}", std::process::id()));
        let put = |name: &str| {
            let file = folder.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, name).unwrap();
        };
        for name in [
            "language.cfg",
            "letters.txt",
            "game/own.txt",
            "game/dlg/1.dlg",
        ] {
            put(&format!("ru/{name}"));
        }
        for face in ["podkova", "ptmono", "forum"] {
            put(&format!("fonts/{face}/OFL.txt"));
        }
        let maker = r#"A: ["podkova/Podkova.ttf"], B: ["ptmono/PTM55FT.ttf"]"#;
        let of = |maker: &str| files(&folder.join("ru"), &folder.join("fonts"), maker);
        let mut names: Vec<_> = of(maker).unwrap().into_iter().map(|(_, it)| it).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "languages/ru/game/dlg/1.dlg",
                "languages/ru/game/own.txt",
                "languages/ru/language.cfg",
                "languages/ru/letters.txt",
                "languages/ru/letters/podkova.txt",
                "languages/ru/letters/ptmono.txt",
            ]
        );
        // one the maker takes that is not there
        let gone = format!("{maker}, C: [\"kurale/Kurale.ttf\"]");
        assert!(of(&gone).unwrap_err().contains("kurale"));
        // letters that are made otherwise now
        assert!(of("no faces").is_err());
        fs::remove_file(folder.join("fonts/ptmono/OFL.txt")).unwrap();
        assert!(of(maker).unwrap_err().contains("OFL.txt"));
        // half of a language is none
        put("fonts/ptmono/OFL.txt");
        fs::remove_file(folder.join("ru/language.cfg")).unwrap();
        assert!(of(maker).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
