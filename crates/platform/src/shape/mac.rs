//! A bundle: the folder `Winner Remake.app`, which Finder shows as a program. The system finds it by itself, so only the desktop gets a
//! link to it.

use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use launcher_core::NAME;
use launcher_core::build::Version;

use super::ico;

pub const FOLDER: &str = "Winner Remake.app";
pub const PROGRAM: &str = "Contents/MacOS/launcher";
pub const LICENCES: &str = "Contents/Resources/licences.txt";
/// What is known of the launcher that is installed.
pub const RECORD: &str = "Contents/Resources/installed.txt";
/// The folder in it with the icon, and how the name of its file ends.
pub const PICTURES: &str = "Contents/Resources";
pub const PICTURE: &str = ".icns";
/// The folders in it that are the launcher's own, those inside first.
pub const FOLDERS: &[&str] = &["Contents/MacOS", "Contents/Resources", "Contents", ""];

pub fn link_name() -> String {
    NAME.to_owned()
}

/// Seals the bundle, with the name of no one: macOS calls a program that is not sealed damaged. `codesign` is a part of every macOS.
pub fn seal(folder: &Path) {
    let mut codesign = std::process::Command::new("/usr/bin/codesign");
    let done = (codesign.args(["--force", "--sign", "-"]).arg(folder)).output();
    if !done.as_ref().is_ok_and(|done| done.status.success()) {
        log::warn!("codesign: {done:?}");
    }
}

/// Takes away what sealing has put there.
pub fn unseal(folder: &Path) {
    let seal = folder.join("Contents/_CodeSignature");
    if let Err(e) = fs::remove_dir_all(&seal)
        && e.kind() != io::ErrorKind::NotFound
    {
        log::warn!("{}: {e}", seal.display());
    }
}

/// A bundle the player has unpacked there themselves carries the mark of a download, and macOS starts such a one from another place. It is
/// put aside, for the bundle to be made anew without it.
pub fn set_aside(folder: &Path) -> Option<PathBuf> {
    let aside = folder.with_extension("app.before");
    let _ = fs::remove_dir_all(&aside);
    let is_ours = folder.join(PROGRAM).is_file();
    (is_ours && fs::rename(folder, &aside).is_ok()).then_some(aside)
}

/// A link to the bundle of the program.
pub fn link(at: &Path, program: &Path, _: &Path) -> io::Result<()> {
    let bundle = program.ancestors().nth(3).unwrap_or(program);
    if is_link(at) {
        fs::remove_file(at)?;
    }
    std::os::unix::fs::symlink(bundle, at)
}

/// Does this link lead to the launcher? One of the same name may be another program's.
pub fn is_link(file: &Path) -> bool {
    fs::read_link(file).is_ok_and(|to| to.ends_with(FOLDER))
}

/// An icon of macOS: `icns`, its length, and the pictures, each with its kind and length.
pub fn picture(all: &[u8]) -> Cow<'_, [u8]> {
    let Some(png) = ico::largest(all) else {
        return [].as_slice().into();
    };
    // 256 dots, as PNG
    let kind = b"ic08";
    let long = |length: usize| (length as u32).to_be_bytes();
    let mut out = b"icns".to_vec();
    out.extend(long(16 + png.len()));
    out.extend(kind);
    out.extend(long(8 + png.len()));
    out.extend(png);
    out.into()
}

/// What else lies in the folder, for the system to know the program by.
pub fn papers(version: Version, icon: &str) -> Vec<(PathBuf, String)> {
    let texts = [
        ("CFBundleExecutable", "launcher"),
        ("CFBundleIdentifier", "io.github.xwinnerx.arcanum-launcher"),
        ("CFBundleName", NAME),
        ("CFBundleDisplayName", NAME),
        ("CFBundlePackageType", "APPL"),
        ("CFBundleInfoDictionaryVersion", "6.0"),
        ("CFBundleShortVersionString", &version.to_string()),
        ("CFBundleVersion", &version.to_string()),
        ("CFBundleIconFile", icon),
        ("LSApplicationCategoryType", "public.app-category.games"),
        ("LSMinimumSystemVersion", "11.0"),
    ]
    .map(|(name, value)| format!("\t<key>{name}</key>\n\t<string>{value}</string>\n"));
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{}\
         \t<key>NSHighResolutionCapable</key>\n\t<true/>\n</dict>\n</plist>\n",
        texts.concat()
    );
    vec![(PathBuf::from("Contents/Info.plist"), text)]
}
