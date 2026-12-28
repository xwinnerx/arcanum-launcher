//! What the system says of itself: its language, its version, its fonts, the folder of the player.

use std::io;
#[cfg(any(windows, target_os = "macos"))]
use std::path::Path;
use std::path::PathBuf;
#[cfg(not(windows))]
use std::process::Command;

use launcher_core::model::Why;
use launcher_core::port::Lang;

#[cfg(windows)]
use crate::registry::{self, Root};

/// What an error of the system comes down to for the player.
pub fn why(e: &io::Error) -> Why {
    // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION
    const HELD: [i32; 2] = [32, 33];
    // a virus, a rule for programs, and Smart App Control with its reasons (ERROR_SYSTEM_INTEGRITY_…)
    const STOPPED: [i32; 12] = [
        225, 226, 1260, 4551, 4556, 4557, 4558, 4559, 4580, 4581, 4582, 4583,
    ];
    match (e.kind(), e.raw_os_error()) {
        (_, Some(code)) if cfg!(windows) && STOPPED.contains(&code) => Why::Blocked,
        (io::ErrorKind::NotFound, _) => Why::Gone,
        (io::ErrorKind::PermissionDenied, _) => Why::Denied,
        (io::ErrorKind::StorageFull, _) => Why::DiskFull,
        (io::ErrorKind::ResourceBusy | io::ErrorKind::ExecutableFileBusy, _) => Why::Busy,
        (io::ErrorKind::AlreadyExists, _) => Why::Taken,
        (_, Some(code)) if cfg!(windows) && HELD.contains(&code) => Why::Busy,
        (_, code) => Why::Other(code),
    }
}

/// The language Windows speaks: that chosen by the player, else that it was installed in.
#[cfg(windows)]
pub fn language() -> Lang {
    let desktop = r"Control Panel\Desktop";
    let chosen = registry::list(Root::User, desktop, "PreferredUILanguages");
    let cached = format!(r"{desktop}\MuiCached");
    let installed = || registry::list(Root::User, &cached, "MachinePreferredUILanguages");
    let place = || registry::text(Root::User, r"Control Panel\International", "LocaleName");
    let first = (chosen.into_iter().next())
        .or_else(|| installed().into_iter().next())
        .or_else(place);
    of_tag(&first.unwrap_or_default())
}

/// The first of the languages the player has chosen in the settings.
#[cfg(target_os = "macos")]
pub fn language() -> Lang {
    let all = said("/usr/bin/defaults", &["read", "-g", "AppleLanguages"]).unwrap_or_default();
    // a list in brackets, each on a line of its own: `"ru-RU",`
    let mut words = all.split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
    of_tag(words.find(|word| !word.is_empty()).unwrap_or_default())
}

/// That of the messages, by the variables every program there heeds, the strongest first.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn language() -> Lang {
    let names = ["LC_ALL", "LC_MESSAGES", "LANG"];
    let set = names.map(|name| std::env::var(name).unwrap_or_default());
    of_tag(set.iter().find(|it| !it.is_empty()).map_or("", |it| it))
}

/// What a program of the system says.
#[cfg(not(windows))]
fn said(program: &str, args: &[&str]) -> Option<String> {
    let done = Command::new(program).args(args).output();
    let done = done
        .inspect_err(|e| log::warn!("{program}: {e}"))
        .ok()
        .filter(|done| done.status.success())?;
    let text = String::from_utf8(done.stdout).ok()?;
    Some(text.trim().to_owned()).filter(|text| !text.is_empty())
}

/// The language of the launcher nearest to `ru-RU`, `ru_RU.UTF-8` or `de-DE`.
fn of_tag(tag: &str) -> Lang {
    match tag.split(['-', '_', '.']).next() {
        Some(tongue) if tongue.eq_ignore_ascii_case("ru") => Lang::Ru,
        _ => Lang::En,
    }
}

/// `Windows 11 (26300)`. The registry of Windows 11 calls it 10, so it is told by its build.
#[cfg(windows)]
pub fn version() -> String {
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    match registry::text(Root::Machine, key, "CurrentBuildNumber") {
        Some(build) => {
            let eleven = build.parse::<u32>().is_ok_and(|n| n >= 22000);
            format!("Windows {} ({build})", if eleven { 11 } else { 10 })
        }
        None => std::env::consts::OS.to_owned(),
    }
}

/// `macOS 15.5 (aarch64)`.
#[cfg(target_os = "macos")]
pub fn version() -> String {
    let version = said("/usr/bin/sw_vers", &["-productVersion"]).unwrap_or_default();
    format!("macOS {version} ({})", std::env::consts::ARCH)
}

/// `Debian GNU/Linux 12 (bookworm), wayland`: how a window behaves depends on who draws it.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn version() -> String {
    let places = ["/etc/os-release", "/usr/lib/os-release"];
    let text = places
        .iter()
        .find_map(|file| std::fs::read_to_string(file).ok());
    let name = text.and_then(|text| {
        let mut lines = text.lines();
        let name = lines.find_map(|line| line.strip_prefix("PRETTY_NAME="))?;
        Some(name.trim_matches(['"', '\'']).to_owned())
    });
    let name = name.unwrap_or_else(|| "Linux".to_owned());
    match std::env::var("XDG_SESSION_TYPE") {
        Ok(drawn) if !drawn.is_empty() => format!("{name}, {drawn}"),
        _ => name,
    }
}

/// `C:\Users\<name>`: what is taken out of the logs that are given away.
pub fn profile() -> String {
    let player = crate::folders::player().unwrap_or_default();
    player.display().to_string()
}

/// The three weights of the font of the system, as files: regular, semibold, bold.
pub fn fonts() -> [Option<Vec<u8>>; 3] {
    font_files().map(|file| {
        let file = file?;
        (std::fs::read(&file))
            .inspect_err(|e| log::warn!("font {}: {e}", file.display()))
            .ok()
    })
}

#[cfg(windows)]
fn font_files() -> [Option<PathBuf>; 3] {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let folder = Path::new(&windows).join("Fonts");
    ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf"].map(|name| Some(folder.join(name)))
}

/// The font of the system itself is one file for all weights, of which only the first would be seen.
#[cfg(target_os = "macos")]
fn font_files() -> [Option<PathBuf>; 3] {
    let folder = Path::new("/System/Library/Fonts/Supplemental");
    ["Arial.ttf", "Arial Bold.ttf", "Arial Bold.ttf"].map(|name| Some(folder.join(name)))
}

/// What the system would take for a text in Russian without serifs. A file with several weights in it is passed by for one of a single
/// weight, for the first would be seen always.
#[cfg(not(any(windows, target_os = "macos")))]
fn font_files() -> [Option<PathBuf>; 3] {
    ["regular", "semibold", "bold"].map(|weight| {
        let wanted = format!(
            "sans-serif:lang=ru:style={weight}:weight={}",
            weight_of(weight)
        );
        let ask = |more: &str| {
            let wanted = format!("{wanted}{more}");
            said("fc-match", &["-f", "%{file}", &wanted]).map(PathBuf::from)
        };
        let is_plain = |file: &PathBuf| {
            let kind = file.extension().and_then(|kind| kind.to_str());
            kind.is_some_and(|kind| ["ttf", "otf"].contains(&kind.to_ascii_lowercase().as_str()))
        };
        ask(":variable=false")
            .filter(is_plain)
            .or_else(|| ask("").filter(is_plain))
    })
}

/// As `fontconfig` counts them.
#[cfg(not(any(windows, target_os = "macos")))]
fn weight_of(weight: &str) -> u32 {
    match weight {
        "semibold" => 180,
        "bold" => 200,
        _ => 80,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_there_is_no_translation_for_is_english() {
        for (tag, lang) in [
            ("ru-RU", Lang::Ru),
            ("RU", Lang::Ru),
            ("de-DE", Lang::En),
            ("", Lang::En),
            ("run", Lang::En),
            ("ru_RU.UTF-8", Lang::Ru),
            ("C.UTF-8", Lang::En),
        ] {
            assert_eq!(of_tag(tag), lang, "{tag}");
        }
    }
}
