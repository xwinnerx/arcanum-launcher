//! The player's own copy of the original: where GOG and Steam have put it, and whether a folder is it.

use std::path::{Path, PathBuf};

use launcher_core::card::{Found, Store};
use launcher_core::port::Original;
use launcher_core::steam;

use crate::registry::{self, Root};

/// What a folder lacks to be that of the original; none when it is the one.
pub fn lacks(original: &Original, folder: &Path) -> Option<String> {
    let file = |name: &str| folder.join(name).is_file();
    let dir = |name: &str| folder.join(name).is_dir();
    original.lacks(file, dir).map(str::to_owned)
}

/// The copy on this computer: the folder the player chose, then the stores'. A folder that is not the game is passed by.
pub fn find(original: &Original, chosen: Option<PathBuf>) -> Option<Found> {
    let chosen = chosen.map(|folder| (folder, Store::Chosen));
    let gog = original.gog.iter().filter_map(|id| gog(id));
    let steam = steam_folders(&original.steam);
    (chosen.into_iter())
        .chain(gog.map(|folder| (folder, Store::Gog)))
        .chain(steam.into_iter().map(|folder| (folder, Store::Steam)))
        .find(|(folder, _)| lacks(original, folder).is_none())
        .map(|(folder, store)| Found { folder, store })
}

fn gog(id: &str) -> Option<PathBuf> {
    let keys = [
        format!(r"SOFTWARE\WOW6432Node\GOG.com\Games\{id}"),
        format!(r"SOFTWARE\GOG.com\Games\{id}"),
    ];
    (keys.iter())
        .find_map(|key| registry::text(Root::Machine, key, "path"))
        .map(PathBuf::from)
}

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
