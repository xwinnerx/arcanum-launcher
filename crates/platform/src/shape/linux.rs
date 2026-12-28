//! A folder with the program, and entries that lead to it ("Desktop Entry Specification" of freedesktop.org): in the menu of programs, and
//! on the desktop where there is one.

use std::borrow::Cow;
use std::io;
use std::path::{Path, PathBuf};

use launcher_core::NAME;
use launcher_core::build::Version;
use launcher_core::port::Lang;
use launcher_core::words::Words;

use super::ico;
use crate::ID;
use crate::installed::REMOVE;

pub const FOLDER: &str = ID;
pub const PROGRAM: &str = "launcher";
pub const LICENCES: &str = "licences.txt";
/// What is known of the launcher that is installed.
pub const RECORD: &str = "installed.txt";
/// The folder in it with the icon, and how the name of its file ends.
pub const PICTURES: &str = "";
pub const PICTURE: &str = ".png";
/// The folders in it that are the launcher's own, those inside first.
pub const FOLDERS: &[&str] = &[""];

/// Named as the window calls itself: by that the system finds the icon of the window.
pub fn link_name() -> String {
    format!("{ID}.desktop")
}

/// An entry for the program in the file `at`. It may be opened from the desktop only when it may be run.
pub fn link(at: &Path, program: &Path, icon: &Path) -> io::Result<()> {
    crate::installed::write(at, entry(program, icon).as_bytes())?;
    crate::run::may_run(at)
}

fn entry(program: &Path, icon: &Path) -> String {
    let (program, icon) = (started(program), icon.display());
    let [ru, en] = [Lang::Ru, Lang::En].map(Words::of);
    format!(
        "[Desktop Entry]\nType=Application\nName={NAME}\nComment={}\nComment[ru]={}\nExec={program}\nIcon={icon}\n\
         Terminal=false\nCategories=Game;\nStartupWMClass={ID}\nActions=remove;\n\n\
         [Desktop Action remove]\nName={}\nName[ru]={}\nExec={program} {REMOVE}\n",
        en.setup_comment, ru.setup_comment, en.remove_own, ru.remove_own
    )
}

/// What stands in `Exec`. The menus of GNOME and others look for the program before they read `%%` as one sign, and do not find it: there
/// another program, which every system has, starts it.
fn started(program: &Path) -> String {
    let program = quoted(program);
    match program.contains('%') {
        true => format!("/usr/bin/env {program}"),
        false => program,
    }
}

/// A path as `Exec` takes it: in quotes with four signs marked, and then as any text there, whose own marks are doubled.
fn quoted(path: &Path) -> String {
    let mut out = String::from("\"");
    for letter in path.display().to_string().chars() {
        match letter {
            '"' | '`' | '$' => out.extend(["\\\\", letter.encode_utf8(&mut [0; 4])]),
            '\\' => out.push_str(r"\\\\"),
            '%' => out.push_str("%%"),
            _ => out.push(letter),
        }
    }
    out.push('"');
    out
}

/// Does this entry lead to the launcher? One of the same name may be another program's.
pub fn is_link(file: &Path) -> bool {
    let program = format!("/{ID}/{PROGRAM}\"");
    std::fs::read_to_string(file).is_ok_and(|text| text.contains(&program))
}

/// Nothing is sealed here.
pub fn seal(_: &Path) {}

pub fn unseal(_: &Path) {}

/// A folder that is there already is written over file by file.
pub fn set_aside(_: &Path) -> Option<PathBuf> {
    None
}

pub fn picture(all: &[u8]) -> Cow<'_, [u8]> {
    ico::largest(all).unwrap_or_default().into()
}

/// What else lies in the folder, for the system to know the program by.
pub fn papers(_: Version, _: &str) -> Vec<(PathBuf, String)> {
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_written_as_the_menu_reads_it() {
        for (path, written) in [
            ("/home/anna/a", r#""/home/anna/a""#),
            ("/home/Анна Б/a", r#""/home/Анна Б/a""#),
            ("/h/100%/$a`\"", r#""/h/100%%/\\$a\\`\\"""#),
            (r"/h/a\b", r#""/h/a\\\\b""#),
        ] {
            assert_eq!(quoted(Path::new(path)), written);
        }
        assert_eq!(started(Path::new("/a b")), r#""/a b""#);
        assert_eq!(started(Path::new("/100%")), r#"/usr/bin/env "/100%%""#);
    }

    #[test]
    fn an_entry_of_another_program_is_not_ours() {
        let folder = std::env::temp_dir().join(format!("launcher-entry-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(link_name());
        let program = folder.join(FOLDER).join(PROGRAM);
        link(&file, &program, &folder.join("i.png")).unwrap();
        assert!(is_link(&file));
        std::fs::write(&file, "[Desktop Entry]\nExec=\"/usr/bin/launcher\"\n").unwrap();
        assert!(!is_link(&file) && !is_link(&folder.join("none")));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
