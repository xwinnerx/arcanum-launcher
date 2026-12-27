//! What the system says of itself: its language, its version, its fonts, the folder of the player.

use std::io;
use std::path::PathBuf;

use launcher_core::model::Why;
use launcher_core::port::Lang;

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
        (io::ErrorKind::ResourceBusy, _) => Why::Busy,
        (io::ErrorKind::AlreadyExists, _) => Why::Taken,
        (_, Some(code)) if cfg!(windows) && HELD.contains(&code) => Why::Busy,
        (_, code) => Why::Other(code),
    }
}

/// The language Windows speaks: that chosen by the player, else that it was installed in.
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

/// The language of the launcher nearest to `ru-RU` or `de-DE`.
fn of_tag(tag: &str) -> Lang {
    match tag.split('-').next() {
        Some(tongue) if tongue.eq_ignore_ascii_case("ru") => Lang::Ru,
        _ => Lang::En,
    }
}

/// `Windows 11 (26300)`. The registry of Windows 11 calls it 10, so it is told by its build.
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

/// `C:\Users\<name>`: what is taken out of the logs that are given away.
pub fn profile() -> String {
    std::env::var("USERPROFILE").unwrap_or_default()
}

/// The three weights of the font of Windows, as files: regular, semibold, bold.
pub fn fonts() -> [Option<Vec<u8>>; 3] {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let folder = PathBuf::from(windows).join("Fonts");
    ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf"].map(|name| {
        (std::fs::read(folder.join(name)))
            .inspect_err(|e| log::warn!("font {name}: {e}"))
            .ok()
    })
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
        ] {
            assert_eq!(of_tag(tag), lang, "{tag}");
        }
    }
}
