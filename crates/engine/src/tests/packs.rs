//! Versions whose pictures come in archives of their own.

use super::*;

impl Stage {
    /// Puts an archive into the folder versions come from.
    fn pack(&self, archive: &str, files: &[(&str, &str)]) -> Piece {
        let folder = self.engine.0.home.releases("arcanum");
        fs::create_dir_all(&folder).unwrap();
        let bytes = zipped(files);
        fs::write(folder.join(archive), &bytes).unwrap();
        piece(archive, &bytes)
    }

    /// Lists a version with these packs, and only it.
    fn with_packs(&self, version: &str, packs: &[&Piece]) -> Release {
        let text = about(version);
        let files = [("game.toml", text.as_str()), ("game.exe", "MZ")];
        let release = Release {
            packs: packs.iter().map(|pack| (*pack).clone()).collect(),
            ..publish(self, version, &files)
        };
        list(self, &release);
        release
    }

    fn in_version(&self, version: &str, file: &str) -> PathBuf {
        let versions = self.engine.0.home.versions("arcanum");
        versions.join(version).join(file)
    }

    fn text_in(&self, version: &str, file: &str) -> String {
        fs::read_to_string(self.in_version(version, file)).unwrap()
    }

    fn take_away(&self, archive: &Piece) {
        let releases = self.engine.0.home.releases("arcanum");
        fs::remove_file(releases.join(&archive.archive)).unwrap();
    }
}

fn installed(event: Event) -> Vec<Build> {
    match event {
        Event::Loaded(0, builds) => builds,
        event => panic!("{event:?}"),
    }
}

fn is_damaged(event: &Event) -> bool {
    matches!(event, Event::NotLoaded(0, NotLoaded::Damaged))
}

#[test]
fn the_packs_are_put_into_the_folder_of_the_version() {
    let stage = Stage::new("packs");
    let people = stage.pack("people.zip", &[("hd/world/critter/а.art", "a")]);
    let walls = stage.pack("walls.zip", &[("hd/world/wall/b.art", "b")]);
    stage.with_packs("0.2.0", &[&people, &walls]);
    let (event, told) = stage.load("0.2.0");
    let builds = installed(event);
    // what is there is known, for the size on the card to be right
    assert!(builds[0].has(&people) && builds[0].has(&walls));
    assert!(told.is_sorted() && told.last() == Some(&100), "{told:?}");
    assert_eq!(stage.text_in("0.2.0", "hd/world/critter/а.art"), "a");
    assert_eq!(stage.text_in("0.2.0", "hd/world/wall/b.art"), "b");
    assert_eq!(stage.folders(), ["0.2.0"]);
}

#[test]
fn a_pack_that_is_here_already_is_not_asked_for() {
    let stage = Stage::new("packs-again");
    let people = stage.pack("people.zip", &[("hd/a.art", "a"), ("hd/b.art", "b")]);
    stage.with_packs("0.2.0", &[&people]);
    installed(stage.load("0.2.0").0);
    // there is nowhere to take it from any more
    stage.take_away(&people);
    let walls = stage.pack("walls.zip", &[("hd/c.art", "c")]);
    stage.with_packs("0.3.0", &[&people, &walls]);
    let builds = installed(stage.load("0.3.0").0);
    let newest = builds.iter().max_by_key(|build| build.version).unwrap();
    assert!(newest.has(&people) && newest.has(&walls));
    for (file, text) in [("hd/a.art", "a"), ("hd/b.art", "b"), ("hd/c.art", "c")] {
        assert_eq!(stage.text_in("0.3.0", file), text);
    }
    // the version before may be thrown away: the new one does not lean on it
    fs::remove_dir_all(stage.in_version("0.2.0", "")).unwrap();
    assert_eq!(stage.text_in("0.3.0", "hd/a.art"), "a");
    // and what one version shares with another takes no room twice: the next one finds it in this
    stage.with_packs("0.4.0", &[&people]);
    assert_eq!(installed(stage.load("0.4.0").0).len(), 2);
}

#[test]
fn a_pack_with_a_file_missing_is_brought_again() {
    let stage = Stage::new("packs-holes");
    let people = stage.pack("people.zip", &[("hd/a.art", "a"), ("hd/b.art", "bb")]);
    for (version, next, spoil) in [
        ("0.2.0", "0.3.0", None),
        ("0.3.0", "0.4.0", Some("another length")),
    ] {
        stage.with_packs(version, &[&people]);
        installed(stage.load(version).0);
        let file = stage.in_version(version, "hd/b.art");
        fs::remove_file(&file).unwrap();
        if let Some(text) = spoil {
            fs::write(&file, text).unwrap();
        }
        // the one before is whole, and would be taken instead
        let before = stage.in_version("0.2.0", "");
        if version != "0.2.0" {
            fs::remove_dir_all(before).unwrap();
        }
        stage.with_packs(next, &[&people]);
        installed(stage.load(next).0);
        assert_eq!(stage.text_in(next, "hd/b.art"), "bb", "{next}");
    }
}

/// The antivirus takes the program away, and the player installs the same version again: gigabytes are not brought for it.
#[test]
fn a_version_without_its_program_still_gives_its_packs() {
    let stage = Stage::new("packs-no-program");
    let people = stage.pack("people.zip", &[("hd/a.art", "a")]);
    stage.with_packs("0.2.0", &[&people]);
    installed(stage.load("0.2.0").0);
    fs::remove_file(stage.in_version("0.2.0", "game.exe")).unwrap();
    stage.take_away(&people);
    assert_eq!(installed(stage.load("0.2.0").0).len(), 1);
    assert_eq!(stage.text_in("0.2.0", "hd/a.art"), "a");
}

#[test]
fn a_pack_that_is_not_as_the_list_says_is_not_installed() {
    let stage = Stage::new("packs-damaged");
    let refused = |what: &str, pack: &Piece| {
        stage.with_packs("0.2.0", &[pack]);
        let (event, _) = stage.load("0.2.0");
        assert!(is_damaged(&event), "{what}: {event:?}");
        assert!(stage.folders().is_empty(), "{what}");
    };
    let right = stage.pack("a.zip", &[("hd/a.art", "a")]);
    let sha256 = sum(b"another");
    refused("another sum", &Piece { sha256, ..right });
    refused("a way out", &stage.pack("a.zip", &[("../../a.art", "a")]));
    // neither the program nor what is written of the packs can be put there by one
    refused(
        "over the program",
        &stage.pack("a.zip", &[("GAME.exe", "a")]),
    );
    let odd = stage.pack("a.zip", &[("packs/a.txt", "a")]);
    refused("into the folder of the lists", &odd);
}

#[test]
fn the_packs_beside_the_file_that_installs_go_with_it() {
    let stage = Stage::new("packs-beside");
    let people = stage.pack("people.zip", &[("hd/a.art", "a")]);
    stage.with_packs("0.2.0", &[&people]);
    let home = &stage.engine.0.home;
    let beside = stage.folder.join("download/releases");
    fs::create_dir_all(&beside).unwrap();
    fs::rename(home.releases("arcanum"), beside.join("arcanum")).unwrap();
    setup::bring_games(home, &stage.folder.join("download/setup.exe")).unwrap();
    installed(stage.load("0.2.0").0);
    assert_eq!(stage.text_in("0.2.0", "hd/a.art"), "a");
}
