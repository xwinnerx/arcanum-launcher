//! The licences of the libraries a program is built with, in one file that goes out beside it. The list is what cargo builds the program
//! from, the texts are those the libraries came with.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use launcher_core::system::System;

use crate::{Done, dist};

const APACHE: &str = "Apache License";
/// Some libraries only name this licence; its text is the same for all.
const MOZILLA: &str = include_str!("../../licences/MPL-2.0.txt");
/// AccessKit is made after Chromium in part and names this licence, but the libraries come without its text.
const CHROMIUM: &str = include_str!("../../licences/chromium.txt");

/// These come without the text, which lies only in the projects of their authors.
const GIVEN: [(&str, &str); 5] = [
    (
        "av-metrics",
        include_str!("../../licences/crates/av-metrics.txt"),
    ),
    (
        "dispatch",
        include_str!("../../licences/crates/dispatch.txt"),
    ),
    ("objc2", include_str!("../../licences/crates/objc2.txt")),
    ("mutants", include_str!("../../licences/crates/mutants.txt")),
    (
        "simd_helpers",
        include_str!("../../licences/crates/simd_helpers.txt"),
    ),
];

/// What the licences are collected for.
pub struct Program<'a> {
    /// The folder of its project.
    pub project: &'a Path,
    pub package: &'a str,
    /// What is switched on besides its own defaults, by commas.
    pub features: &'a str,
    /// More than one where a program is made of halves.
    pub targets: &'a [&'a str],
}

impl<'a> Program<'a> {
    /// The launcher or the game: with their own defaults, for Windows.
    pub fn ours(project: &'a Path, package: &'a str) -> Self {
        Self::on(System::Windows, project, package)
    }

    pub fn on(system: System, project: &'a Path, package: &'a str) -> Self {
        Self {
            project,
            package,
            features: "",
            targets: match system {
                System::Windows => &["x86_64-pc-windows-msvc"],
                System::Linux => &["x86_64-unknown-linux-gnu"],
                System::Mac => &dist::MACS,
            },
        }
    }
}

struct Library {
    name: String,
    licence: String,
    from: String,
    texts: Vec<String>,
}

/// Those of the launcher for each system. The launcher is built with the file of its own.
pub fn launcher(root: &Path) -> Done {
    for (system, name) in [
        (System::Windows, "launcher.txt"),
        (System::Linux, "launcher-linux.txt"),
        (System::Mac, "launcher-macos.txt"),
    ] {
        let program = Program::on(system, root, "launcher");
        write(&program, &root.join("licences").join(name))?;
    }
    Ok(())
}

/// Writes `file` for that program.
pub fn write(program: &Program, file: &Path) -> Done {
    let libraries = libraries(program)?;
    fs::write(file, letter(program.package, &libraries)?)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    println!("{}: {} libraries", file.display(), libraries.len());
    Ok(())
}

fn libraries(program: &Program) -> Result<Vec<Library>, String> {
    let out = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--locked",
            "--package",
            program.package,
            "--edges",
            "normal",
        ])
        .args(["--features", program.features])
        .args(
            program
                .targets
                .iter()
                .flat_map(|target| ["--target", target]),
        )
        .args(["--prefix", "none", "--no-dedupe"])
        .args(["--format", "{p}|{l}|{r}"])
        .current_dir(program.project)
        .output()
        .map_err(|e| format!("cargo tree: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let sources = sources()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
    lines.sort_unstable();
    lines.dedup();
    let mut libraries = Vec::new();
    for line in lines {
        let mut parts = line.split('|');
        let (Some(what), Some(licence), Some(from)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(format!("cargo tree: {line:?}"));
        };
        // the parts of the project itself stand there with their folder
        if [":\\", ":/", " (/"].iter().any(|it| what.contains(it)) {
            continue;
        }
        let mut words = what.split_whitespace();
        let name = words.next().unwrap_or_default();
        let version = words.next().unwrap_or_default().trim_start_matches('v');
        let folder = (sources.iter().map(|s| s.join(format!("{name}-{version}"))))
            .find(|folder| folder.is_dir())
            .ok_or_else(|| format!("{name} {version}: its sources are not on this computer"))?;
        let mut texts = texts(&folder);
        if texts.is_empty() && licence == "MPL-2.0" {
            texts.push(MOZILLA.trim_matches('\n').to_owned());
        }
        if texts.is_empty() {
            // all of these are parts of one project
            let of_objc2 =
                name.starts_with("objc2") || ["block2", "dispatch2", "objc-sys"].contains(&name);
            let whose = if of_objc2 { "objc2" } else { name };
            let given = GIVEN.iter().filter(|(of, _)| *of == whose);
            texts.extend(
                given.map(|(_, text)| text.replace('\r', "").trim_matches('\n').to_owned()),
            );
        }
        if name.starts_with("accesskit") && names_chromium(&folder.join("src")) {
            texts.push(CHROMIUM.trim_matches('\n').to_owned());
        }
        if licence.is_empty() || (texts.is_empty() && !licence.contains("Apache-2.0")) {
            return Err(format!(
                "{name} {version} ({licence}): no text of its licence"
            ));
        }
        libraries.push(Library {
            name: format!("{name} {version}"),
            licence: licence.to_owned(),
            from: from.to_owned(),
            texts,
        });
    }
    Ok(libraries)
}

/// Do the sources in this folder say that they are made after those of Chromium?
fn names_chromium(folder: &Path) -> bool {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    files
        .map(|file| file.path())
        .any(|file| match file.is_dir() {
            true => names_chromium(&file),
            false => fs::read_to_string(file).is_ok_and(|text| text.contains("LICENSE.chromium")),
        })
}

/// The folders cargo keeps the sources of libraries in.
fn sources() -> Result<Vec<PathBuf>, String> {
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home.map_or_else(
        || Ok(PathBuf::from(dist::user()?).join(".cargo")),
        Ok::<_, String>,
    )?;
    let all = home.join("registry/src");
    let entries = fs::read_dir(&all).map_err(|e| format!("{}: {e}", all.display()))?;
    Ok(entries.flatten().map(|entry| entry.path()).collect())
}

/// The licences that lie in the folder of a library, those of its fonts too.
fn texts(folder: &Path) -> Vec<String> {
    const NAMES: [&str; 6] = [
        "license",
        "licence",
        "copying",
        "copyright",
        "notice",
        "unlicense",
    ];
    let files = |folder: &Path| -> Vec<PathBuf> {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut files: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
        files.sort();
        files
    };
    let mut found = Vec::new();
    for path in files(folder) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = name.to_lowercase();
        if NAMES.iter().any(|start| name.starts_with(start)) {
            if path.is_dir() {
                found.extend(files(&path));
            } else {
                found.push(path);
            }
        }
    }
    let fonts = files(&folder.join("fonts")).into_iter();
    found.extend(fonts.filter(|file| file.extension().is_some_and(|x| x == "txt")));
    (found.iter())
        .filter(|file| file.extension().is_none_or(|x| x != "rs"))
        .filter_map(|file| fs::read_to_string(file).ok())
        .map(|text| text.replace("\r\n", "\n").trim_matches('\n').to_owned())
        .filter(|text| !text.is_empty())
        .collect()
}

/// Each text once, under the names of all the libraries that have it.
fn letter(package: &str, libraries: &[Library]) -> Result<String, String> {
    let line = "=".repeat(80);
    let mut of: BTreeMap<String, (&str, Vec<&str>)> = BTreeMap::new();
    for library in libraries {
        for text in &library.texts {
            // the same words are often broken into lines differently
            let same = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let (_, names) = of.entry(same).or_insert((text, vec![]));
            if names.last() != Some(&library.name.as_str()) {
                names.push(&library.name);
            }
        }
    }
    // the words of Chromium are for what was taken from there, not for the library itself
    let is_bare = |library: &&Library| {
        let mut texts = library.texts.iter();
        texts.all(|text| text == CHROMIUM.trim_matches('\n'))
    };
    let bare: Vec<&str> = (libraries.iter())
        .filter(is_bare)
        .map(|library| library.name.as_str())
        .collect();
    let mut texts: Vec<(&str, Vec<&str>)> = of.into_values().collect();
    if !bare.is_empty() {
        let apache = (texts.iter_mut())
            .filter(|(text, _)| text.trim_start().starts_with(APACHE))
            .max_by_key(|(_, names)| names.len())
            .ok_or("no library has the text of the Apache License")?;
        apache.1.extend(&bare);
        apache.1.sort_unstable();
    }
    texts.sort_by(|a, b| a.1.cmp(&b.1));

    let mut out = format!("The program {package} is built with the work of others. Thank you.\n");
    out.push_str("\nThe libraries, their licences and where their sources are:\n\n");
    for Library {
        name,
        licence,
        from,
        ..
    } in libraries
    {
        out.push_str(&format!("{name}: {licence}\n    {from}\n"));
    }
    out.push_str(
        "The Rust standard library: MIT OR Apache-2.0\n    https://github.com/rust-lang/rust\n",
    );
    if !bare.is_empty() {
        let bare = bare.join(", ");
        out.push_str(&format!("\nTaken under the Apache License 2.0, as they come without a text of their own: {bare}.\n"));
    }
    for (text, names) in texts {
        out.push_str(&format!(
            "\n{line}\n{}\n{line}\n\n{text}\n",
            names.join(", ")
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_stands_once_and_no_library_is_without_one() {
        let library = |name: &str, texts: &[&str]| Library {
            name: name.to_owned(),
            licence: "MIT OR Apache-2.0".to_owned(),
            from: String::new(),
            texts: texts.iter().map(|t| (*t).to_owned()).collect(),
        };
        let all = [
            library("a 1", &["Apache License\nwords", "MIT of a"]),
            library("b 1", &["Apache License words"]),
            library("c 1", &[]),
        ];
        let text = letter("x", &all).unwrap();
        assert_eq!(text.matches("Apache License\nwords").count(), 1);
        assert!(text.contains("\na 1, b 1, c 1\n"), "{text}");
        assert!(letter("x", &all[2..]).is_err());
    }

    /// What it is made after asks for its own words, and what it adds is under the Apache License all the same.
    #[test]
    fn what_is_made_after_chromium_says_so() {
        let mut texts = BTreeMap::new();
        let launcher = Program::ours(Path::new(env!("CARGO_MANIFEST_DIR")), "launcher");
        for library in libraries(&launcher).unwrap() {
            texts.insert(library.name.clone(), library.texts.concat());
        }
        let of = |start: &str| {
            let found = texts.iter().find(|(name, _)| name.starts_with(start));
            found.unwrap().1.contains("The Chromium Authors")
        };
        assert!(of("accesskit ") && of("accesskit_consumer ") && of("accesskit_windows "));
        assert!(!of("egui "));

        let library = |name: &str, text: &str| Library {
            name: name.to_owned(),
            licence: "MIT OR Apache-2.0".to_owned(),
            from: String::new(),
            texts: vec![text.to_owned()],
        };
        let all = [
            library("a 1", CHROMIUM.trim_matches('\n')),
            library("b 1", "Apache License"),
        ];
        let text = letter("x", &all).unwrap();
        assert!(text.contains("\na 1, b 1\n"), "{text}");
        assert!(
            text.contains("\na 1\n") && text.contains("Chromium"),
            "{text}"
        );
    }
}
