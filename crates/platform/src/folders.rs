//! Where each system keeps what is the player's own.

use std::io;
use std::path::PathBuf;

#[cfg(not(windows))]
use crate::ID;

fn of_variable(name: &str) -> io::Result<PathBuf> {
    (std::env::var_os(name).filter(|it| !it.is_empty()))
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other(format!("{name} is not set")))
}

/// The player's own folder, `C:\Users\<name>` or `/home/<name>`.
pub fn player() -> io::Result<PathBuf> {
    of_variable(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

/// Where the versions of the games, the saves and the settings lie.
#[cfg(windows)]
pub fn home() -> io::Result<PathBuf> {
    Ok(of_variable("LOCALAPPDATA")?.join("Launcher"))
}

#[cfg(target_os = "macos")]
pub fn home() -> io::Result<PathBuf> {
    Ok(player()?.join("Library/Application Support").join(ID))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn home() -> io::Result<PathBuf> {
    Ok(data()?.join(ID))
}

/// `$XDG_DATA_HOME`. One that is no whole path is passed by, as the "XDG Base Directory Specification" says.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn data() -> io::Result<PathBuf> {
    match of_variable("XDG_DATA_HOME") {
        Ok(folder) if folder.is_absolute() => Ok(folder),
        _ => Ok(player()?.join(".local/share")),
    }
}

/// The desktop, which every language calls otherwise. `user-dirs.dirs` says where it is, or that there is none.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn desktop() -> io::Result<Option<PathBuf>> {
    let player = player()?;
    let settings = match of_variable("XDG_CONFIG_HOME") {
        Ok(folder) if folder.is_absolute() => folder,
        _ => player.join(".config"),
    };
    let text = std::fs::read_to_string(settings.join("user-dirs.dirs")).unwrap_or_default();
    Ok(desktop_in(&text, &player))
}

/// `XDG_DESKTOP_DIR="$HOME/Рабочий стол"`: a path in the player's folder, or a whole one.
#[cfg(any(test, not(any(windows, target_os = "macos"))))]
fn desktop_in(text: &str, player: &std::path::Path) -> Option<PathBuf> {
    let lines = text.lines().filter_map(|line| line.trim().split_once('='));
    let said = lines.rev().find(|(name, _)| *name == "XDG_DESKTOP_DIR");
    let Some((_, value)) = said else {
        return Some(player.join("Desktop"));
    };
    let value = value.trim().trim_matches('"');
    match value.strip_prefix("$HOME") {
        // the folder of the player itself means there is none
        Some(rest) if rest.trim_matches('/').is_empty() => None,
        Some(rest) => Some(player.join(rest.trim_matches('/'))),
        None => value.starts_with('/').then(|| PathBuf::from(value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_desktop_is_where_the_system_says() {
        let of = |text: &str| desktop_in(text, Path::new("/home/anna"));
        let there = |path: &str| Some(PathBuf::from(path));
        assert_eq!(
            of("# a word\nXDG_DESKTOP_DIR=\"$HOME/Рабочий стол\"\nXDG_MUSIC_DIR=\"$HOME/a\"\n"),
            there("/home/anna/Рабочий стол")
        );
        assert_eq!(of("XDG_DESKTOP_DIR=\"/data/desk\""), there("/data/desk"));
        assert_eq!(of(""), there("/home/anna/Desktop"));
        for none in ["XDG_DESKTOP_DIR=\"$HOME/\"", "XDG_DESKTOP_DIR=\"x\""] {
            assert_eq!(of(none), None, "{none}");
        }
    }
}
