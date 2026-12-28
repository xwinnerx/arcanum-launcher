//! A folder with the program, and shortcuts to it.

use std::borrow::Cow;
use std::io;
use std::path::{Path, PathBuf};

use launcher_core::NAME;
use launcher_core::build::Version;

use crate::ID;

pub const FOLDER: &str = ID;
pub const PROGRAM: &str = "launcher.exe";
pub const LICENCES: &str = "licences.txt";
/// The folder in it with the icon, and how the name of its file ends.
pub const PICTURES: &str = "";
pub const PICTURE: &str = ".ico";
/// The folders in it that are the launcher's own, those inside first.
pub const FOLDERS: &[&str] = &[""];

pub fn link_name() -> String {
    format!("{NAME}.lnk")
}

/// A shortcut to the program in the file `at`.
pub fn link(at: &Path, program: &Path, icon: &Path) -> io::Result<()> {
    crate::installed::write(at, &super::link::to(program, icon, NAME))
}

/// Does this shortcut lead to the launcher? One of the same name may be another program's. The folder is looked for and not the whole
/// path: Windows leaves that out when it writes a shortcut anew, for another icon.
pub fn is_link(file: &Path) -> bool {
    let id: Vec<u8> = ID.encode_utf16().flat_map(u16::to_le_bytes).collect();
    std::fs::read(file).is_ok_and(|bytes| bytes.windows(id.len()).any(|part| part == id))
}

/// Nothing is sealed here.
pub fn seal(_: &Path) {}

pub fn unseal(_: &Path) {}

/// A folder that is there already is written over file by file.
pub fn set_aside(_: &Path) -> Option<PathBuf> {
    None
}

pub fn picture(ico: &[u8]) -> Cow<'_, [u8]> {
    ico.into()
}

/// What else lies in the folder, for the system to know the program by.
pub fn papers(_: Version, _: &str) -> Vec<(PathBuf, String)> {
    vec![]
}
