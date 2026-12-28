//! The player's own copy of the original: where GOG and Steam have put it, and whether a folder is it.

use std::path::{Path, PathBuf};

use launcher_core::card::{Found, Store};
use launcher_core::port::Original;
use launcher_core::steam;

#[cfg(windows)]
use crate::registry::{self, Root};

/// What a folder lacks to be that of the original; none when it is the one.
pub fn lacks(original: &Original, folder: &Path) -> Option<String> {
    let file = |name: &str| inside(folder, name).is_some_and(|it| it.is_file());
    let dir = |name: &str| inside(folder, name).is_some_and(|it| it.is_dir());
    original.lacks(file, dir).map(str::to_owned)
}

/// A path in the folder, however its letters are written on the disk: the game was made for Windows, where `Modules` and `modules` are one.
fn inside(folder: &Path, name: &str) -> Option<PathBuf> {
    let straight = folder.join(name);
    if cfg!(windows) || straight.exists() {
        return Some(straight);
    }
    name.split('/').try_fold(folder.to_owned(), |at, part| {
        let all = std::fs::read_dir(at).ok()?.flatten();
        let is_it = |it: &std::fs::DirEntry| {
            let here = it.file_name();
            here.to_str()
                .is_some_and(|it| it.eq_ignore_ascii_case(part))
        };
        all.into_iter().find(is_it).map(|it| it.path())
    })
}

/// The copy on this computer: the folder the player chose, then the stores'. A folder that is not the game is passed by.
pub fn find(original: &Original, chosen: Option<PathBuf>) -> Option<Found> {
    let chosen = chosen.map(|folder| (folder, Store::Chosen));
    let gog = original.gog.iter().flat_map(|id| gog(id));
    let steam = steam_folders(&original.steam);
    (chosen.into_iter())
        .chain(gog.map(|folder| (folder, Store::Gog)))
        .chain(steam.into_iter().map(|folder| (folder, Store::Steam)))
        .find(|(folder, _)| lacks(original, folder).is_none())
        .map(|(folder, store)| Found { folder, store })
}

#[cfg(windows)]
fn gog(id: &str) -> Option<PathBuf> {
    let keys = [
        format!(r"SOFTWARE\WOW6432Node\GOG.com\Games\{id}"),
        format!(r"SOFTWARE\GOG.com\Games\{id}"),
    ];
    (keys.iter())
        .find_map(|key| registry::text(Root::Machine, key, "path"))
        .map(PathBuf::from)
}

/// No program of GOG's own is asked there. Heroic writes down where it has put a game; the installer of GOG run by Wine puts it on the disk
/// `C:` that Wine keeps.
#[cfg(not(windows))]
fn gog(id: &str) -> Vec<PathBuf> {
    let Ok(player) = crate::folders::player() else {
        return vec![];
    };
    in_heroic(&player, id)
        .into_iter()
        .chain([
            player.join(".wine/drive_c/GOG Games/Arcanum"),
            player.join("GOG Games/Arcanum"),
        ])
        .collect()
}

#[cfg(any(not(windows), test))]
fn in_heroic(player: &Path, id: &str) -> Vec<PathBuf> {
    const PLACES: [&str; 3] = [
        ".config/heroic",
        ".var/app/com.heroicgameslauncher.hgl/config/heroic",
        "Library/Application Support/heroic",
    ];
    let lists = PLACES.map(|place| player.join(place).join("gog_store/installed.json"));
    let texts = lists
        .iter()
        .filter_map(|list| std::fs::read_to_string(list).ok());
    let folders = texts.filter_map(|text| launcher_core::heroic::folder(&text, id));
    folders.map(PathBuf::from).collect()
}

/// Steam in each of the ways it is installed. The game itself is for Windows, and Steam for Linux brings it all the same (Proton).
#[cfg(not(windows))]
fn steam_folders(ids: &[u32]) -> Vec<PathBuf> {
    const PLACES: [&str; 5] = [
        ".local/share/Steam",
        ".steam/steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        "snap/steam/common/.local/share/Steam",
        "Library/Application Support/Steam",
    ];
    let player = crate::folders::player().ok();
    let places = player
        .iter()
        .flat_map(|player| PLACES.map(|place| player.join(place)));
    places.flat_map(|steam| in_libraries(&steam, ids)).collect()
}

#[cfg(windows)]
fn steam_folders(ids: &[u32]) -> Vec<PathBuf> {
    match registry::text(Root::User, r"Software\Valve\Steam", "SteamPath") {
        Some(steam) => in_libraries(Path::new(&steam), ids),
        None => Vec::new(),
    }
}

/// The folders of the games in all the libraries of the Steam that is in `steam`.
fn in_libraries(steam: &Path, ids: &[u32]) -> Vec<PathBuf> {
    let list = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf"));
    let mut libraries = vec![steam.to_owned()];
    libraries
        .extend((steam::values(&list.unwrap_or_default(), "path").into_iter()).map(Into::into));
    let mut folders = Vec::new();
    for library in &libraries {
        for id in ids {
            let apps = library.join("steamapps");
            let about = std::fs::read_to_string(apps.join(format!("appmanifest_{id}.acf")));
            let names = steam::values(&about.unwrap_or_default(), "installdir");
            folders.extend(names.first().map(|name| apps.join("common").join(name)));
        }
    }
    folders
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A folder for one test, gone when it ends.
    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Temp {
            let folder =
                std::env::temp_dir().join(format!("launcher-{}-{name}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Temp(folder)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn original() -> Original {
        Original {
            files: vec!["tig.dat".to_owned(), "modules/Arcanum.dat".to_owned()],
            dirs: vec!["data/proto".to_owned()],
            gog: vec![],
            steam: vec![500810],
        }
    }

    fn game(folder: &Path) {
        for dir in ["modules", "data/proto"] {
            fs::create_dir_all(folder.join(dir)).unwrap();
        }
        for file in ["tig.dat", "modules/Arcanum.dat"] {
            fs::write(folder.join(file), "").unwrap();
        }
    }

    #[test]
    fn a_folder_is_known_however_its_letters_are_written() {
        let temp = Temp::new("letters");
        fs::create_dir_all(temp.0.join("Modules")).unwrap();
        fs::create_dir_all(temp.0.join("Data/Proto")).unwrap();
        for file in ["TIG.DAT", "Modules/arcanum.dat"] {
            fs::write(temp.0.join(file), "").unwrap();
        }
        assert_eq!(lacks(&original(), &temp.0), None);
    }

    #[test]
    fn a_game_heroic_has_put_there_is_found() {
        let temp = Temp::new("heroic");
        let place = temp.0.join(".config/heroic/gog_store");
        fs::create_dir_all(&place).unwrap();
        let list = r#"{"installed":[{"platform":"windows","is_dlc":false,"install_path":"/g/Arcanum","appName":"1207658829"}]}"#;
        fs::write(place.join("installed.json"), list).unwrap();
        assert_eq!(
            in_heroic(&temp.0, "1207658829"),
            [PathBuf::from("/g/Arcanum")]
        );
        assert!(in_heroic(&temp.0, "1").is_empty());
    }

    #[test]
    fn a_folder_is_known_by_what_is_in_it() {
        let temp = Temp::new("known");
        assert_eq!(lacks(&original(), &temp.0).as_deref(), Some("tig.dat"));
        game(&temp.0);
        assert_eq!(lacks(&original(), &temp.0), None);
        assert_eq!(
            lacks(&original(), Path::new("")).as_deref(),
            Some("tig.dat")
        );
    }

    #[test]
    fn the_chosen_folder_is_taken_while_the_game_is_in_it() {
        let temp = Temp::new("chosen");
        game(&temp.0);
        let no_store = Original {
            steam: vec![],
            ..original()
        };
        let found = find(&no_store, Some(temp.0.clone())).unwrap();
        assert_eq!((found.folder, found.store), (temp.0.clone(), Store::Chosen));
        assert_eq!(find(&no_store, Some(temp.0.join("data"))), None);
    }

    #[test]
    fn a_game_in_another_library_of_steam_is_found() {
        let temp = Temp::new("steam");
        let (steam, other) = (temp.0.join("Steam"), temp.0.join("Игры"));
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(other.join("steamapps")).unwrap();
        let path = other.display().to_string().replace('\\', "\\\\");
        let list = format!("\"libraryfolders\" {{ \"1\" {{ \"path\" \"{path}\" }} }}");
        fs::write(steam.join("steamapps/libraryfolders.vdf"), list).unwrap();
        let about = "\"AppState\" { \"appid\" \"500810\" \"installdir\" \"Arcanum\" }";
        fs::write(other.join("steamapps/appmanifest_500810.acf"), about).unwrap();
        assert_eq!(
            in_libraries(&steam, &[500810]),
            [other.join("steamapps/common/Arcanum")]
        );
        assert!(in_libraries(&temp.0.join("nowhere"), &[500810]).is_empty());
    }
}
