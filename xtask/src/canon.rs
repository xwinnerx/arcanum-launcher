//! The rules of ARCHITECTURE.md that a search in the sources can check.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Done;

/// Words that may not stand in the sources of a crate, and why.
struct Rule {
    crates: &'static [&'static str],
    words: &'static [&'static str],
    why: &'static str,
}

const RULES: &[Rule] = &[
    Rule {
        crates: &["core"],
        words: &[
            "std::fs",
            "std::net",
            "std::process",
            "std::env",
            "std::thread",
            "SystemTime",
            "Instant::",
            "log::",
            "ureq",
        ],
        why: "core only decides: no disk, network, programs, threads or clock",
    },
    Rule {
        crates: &["ui"],
        words: &[
            "std::fs",
            "std::net",
            "std::process",
            "std::env",
            "std::thread",
            "ureq",
        ],
        why: "ui only shows: no disk, network or programs",
    },
    Rule {
        crates: &["core", "engine", "ui", "app"],
        words: &[
            "cfg(windows)",
            "cfg(not(windows))",
            "target_os",
            "std::os::",
            "winreg",
        ],
        why: "what is the system's own lives in platform",
    },
    Rule {
        crates: &["core", "platform", "engine", "ui", "app"],
        words: &["println!", "eprintln!", "print!(", "dbg!"],
        why: "nothing prints: log::* only",
    },
    Rule {
        crates: &["app", "ui"],
        words: &["from_rgb(0x", "from_gray(", "from_black_alpha(", "rgb(0x"],
        why: "a colour is named in theme.rs",
    },
];

/// The crates each may use.
const LAYERS: &[(&str, &[&str])] = &[
    ("core", &[]),
    ("platform", &["core"]),
    ("engine", &["core", "platform"]),
    ("ui", &["core"]),
    ("app", &["core", "platform", "engine", "ui"]),
];

pub fn check(root: &Path) -> Done {
    let mut wrong = Vec::new();
    for (name, may) in LAYERS {
        layers(root, name, may, &mut wrong);
        for file in sources(&root.join("crates").join(name).join("src")) {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            search(name, &file, &text, &mut wrong);
        }
    }
    for file in documents(root) {
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if let Some(line) = text.lines().position(russian) {
            wrong.push(format!(
                "{}:{}: documents are in English",
                file.display(),
                line + 1
            ));
        }
    }
    if wrong.is_empty() {
        println!("canon: ok");
        return Ok(());
    }
    Err(wrong.join("\n"))
}

fn layers(root: &Path, name: &str, may: &[&str], wrong: &mut Vec<String>) {
    let file = root.join("crates").join(name).join("Cargo.toml");
    let text = fs::read_to_string(&file).unwrap_or_default();
    for (other, _) in LAYERS.iter().filter(|(other, _)| !may.contains(other)) {
        if text
            .lines()
            .any(|line| line.starts_with(&format!("launcher-{other}")))
        {
            wrong.push(format!("{}: {name} may not use {other}", file.display()));
        }
    }
}

fn search(name: &str, file: &Path, text: &str, wrong: &mut Vec<String>) {
    let is_theme = file.ends_with("theme.rs");
    // the tests are at the end of a file, and may do what they need
    let code = text
        .lines()
        .take_while(|line| !line.starts_with("mod tests"));
    for (number, line) in code.enumerate() {
        let line = line.split("//").next().unwrap_or_default();
        for rule in RULES.iter().filter(|rule| rule.crates.contains(&name)) {
            let colour = rule.why.contains("theme.rs");
            if (colour && is_theme) || !rule.words.iter().any(|word| line.contains(word)) {
                continue;
            }
            let at = format!("{}:{}", file.display(), number + 1);
            wrong.push(format!("{at}: {}: {}", rule.why, line.trim()));
        }
        let words = name == "ui" || (name == "app" && !file.ends_with("shots.rs"));
        if words && line.contains('"') && russian(line) {
            let at = format!("{}:{}", file.display(), number + 1);
            wrong.push(format!(
                "{at}: words live in core/src/words.rs: {}",
                line.trim()
            ));
        }
    }
}

fn russian(line: &str) -> bool {
    line.chars()
        .any(|c| ('а'..='я').contains(&c) || ('А'..='Я').contains(&c))
}

/// The documents of the project: those beside its Cargo.toml and all of docs/.
fn documents(root: &Path) -> Vec<PathBuf> {
    let beside = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path());
    let mut files: Vec<PathBuf> = beside.filter(|path| path.is_file()).collect();
    files.extend(all_files(&root.join("docs")));
    files.retain(|file| file.extension().is_some_and(|x| x == "md"));
    files
}

fn sources(folder: &Path) -> Vec<PathBuf> {
    let mut files = all_files(folder);
    files.retain(|file| file.extension().is_some_and(|x| x == "rs") && !file.ends_with("tests.rs"));
    files
}

fn all_files(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(all_files(&path));
        } else {
            files.push(path);
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, file: &str, text: &str) -> usize {
        let mut wrong = Vec::new();
        search(name, Path::new(file), text, &mut wrong);
        wrong.len()
    }

    #[test]
    fn what_breaks_a_rule_is_found() {
        assert_eq!(found("core", "x.rs", "use std::fs;"), 1);
        assert_eq!(found("ui", "x.rs", "let a = \"Играть\";"), 1);
        assert_eq!(found("ui", "x.rs", "Color32::from_black_alpha(9)"), 1);
        assert_eq!(found("engine", "x.rs", "println!(\"\")"), 1);
    }

    #[test]
    fn what_keeps_the_rules_passes() {
        assert_eq!(found("engine", "x.rs", "use std::fs;"), 0);
        assert_eq!(
            found(
                "core",
                "x.rs",
                "// std::fs is not used\nmod tests {\nuse std::fs;"
            ),
            0
        );
        assert_eq!(found("ui", "theme.rs", "rgb(0x0F1014)"), 0);
    }
}
