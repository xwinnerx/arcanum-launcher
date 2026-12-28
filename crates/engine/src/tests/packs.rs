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
        // it goes by itself when it is installed
        let _ = fs::remove_file(releases.join(&archive.archive));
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
    assert_eq!(builds.len(), 1);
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
    assert_eq!(builds.len(), 2);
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
    let there = || stage.pack("people.zip", &[("hd/a.art", "a"), ("hd/b.art", "bb")]);
    let people = there();
    for (version, next, spoil) in [
        ("0.2.0", "0.3.0", None),
        ("0.3.0", "0.4.0", Some("another length")),
    ] {
        there();
        stage.with_packs(version, &[&people]);
        installed(stage.load(version).0);
        let file = stage.in_version(version, "hd/b.art");
        fs::remove_file(&file).unwrap();
        if let Some(text) = spoil {
            fs::write(&file, text).unwrap();
        }
        // only this one is left to look in: the one before lacks that file too
        let before = stage.in_version("0.2.0", "");
        if version != "0.2.0" {
            fs::remove_dir_all(before).unwrap();
        }
        there();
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
        &stage.pack("a.zip", &[(capitals("game.exe"), "a")]),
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

/// The launcher was closed at the moment the old folder was moved away and the new one was not there yet.
#[test]
fn what_was_put_aside_still_gives_its_packs() {
    let stage = Stage::new("packs-aside");
    let people = stage.pack("people.zip", &[("hd/a.art", "a")]);
    stage.with_packs("0.2.0", &[&people]);
    installed(stage.load("0.2.0").0);
    let place = stage.in_version("0.2.0", "");
    fs::rename(&place, place.with_file_name("0.2.0.before")).unwrap();
    stage.take_away(&people);
    assert_eq!(installed(stage.load("0.2.0").0).len(), 1);
    assert_eq!(stage.text_in("0.2.0", "hd/a.art"), "a");
    assert_eq!(stage.folders(), ["0.2.0"]);
}

#[test]
fn files_taken_from_another_version_are_on_the_way_too() {
    let stage = Stage::new("packs-way");
    let names: Vec<String> = (0..300).map(|n| format!("hd/{n}.art")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "a")).collect();
    let people = stage.pack("people.zip", &files);
    stage.with_packs("0.2.0", &[&people]);
    installed(stage.load("0.2.0").0);
    stage.with_packs("0.3.0", &[&people]);
    let (event, told) = stage.load("0.3.0");
    installed(event);
    assert!(told.is_sorted() && told.last() == Some(&100), "{told:?}");
    assert!(told.len() > 50, "{told:?}");
}

/// After a power cut the list of a pack may be there and have nothing, or not all, in it.
#[test]
fn a_list_that_is_cut_short_is_not_believed() {
    let stage = Stage::new("packs-list");
    let people = stage.pack("people.zip", &[("hd/a.art", "a"), ("hd/b.art", "b")]);
    let list = format!("packs/{}.txt", people.sha256);
    for (version, next, lines) in [("0.2.0", "0.3.0", 0), ("0.4.0", "0.5.0", 1)] {
        stage.pack("people.zip", &[("hd/a.art", "a"), ("hd/b.art", "b")]);
        stage.with_packs(version, &[&people]);
        installed(stage.load(version).0);
        let folder = stage.engine.0.home.versions("arcanum");
        for other in stage.folders().iter().filter(|it| *it != version) {
            fs::remove_dir_all(folder.join(other)).unwrap();
        }
        let list = stage.in_version(version, &list);
        let text = fs::read_to_string(&list).unwrap();
        let text: String = text.split_inclusive('\n').take(lines).collect();
        fs::write(&list, text).unwrap();
        stage.pack("people.zip", &[("hd/a.art", "a"), ("hd/b.art", "b")]);
        stage.with_packs(next, &[&people]);
        installed(stage.load(next).0);
        assert_eq!(stage.text_in(next, "hd/b.art"), "b", "{next}");
    }
}

#[test]
fn a_pack_of_another_version_writes_over_nothing() {
    let stage = Stage::new("packs-over");
    let people = stage.pack("people.zip", &[("hd/a.art", "a")]);
    stage.with_packs("0.2.0", &[&people]);
    installed(stage.load("0.2.0").0);
    let text = about("0.3.0");
    let files = [
        ("game.toml", text.as_str()),
        ("game.exe", "MZ"),
        ("hd/a.art", "b"),
    ];
    let packs = vec![people];
    let release = publish(&stage, "0.3.0", &files);
    list(&stage, &Release { packs, ..release });
    let (event, _) = stage.load("0.3.0");
    assert!(is_damaged(&event), "{event:?}");
    assert_eq!(stage.folders(), ["0.2.0"]);
    assert_eq!(stage.text_in("0.2.0", "hd/a.art"), "a");
}

/// The list of an older launcher names no packs: without the pictures the game would start and look like the original. The lists of what
/// they were made of are in the archive of the version itself, so the folders of the pictures are there all the same.
#[test]
fn a_version_without_its_packs_is_not_installed() {
    let stage = Stage::new("packs-named");
    let text = "packs = 1\n".to_owned()
        + &about("0.2.0")
        + "env = { HD = \"{app}/hd/art\", PLAYER = \"{app}/ffmpeg.exe\", NONE = \"\" }\n";
    let files = [
        ("game.toml", text.as_str()),
        ("game.exe", "MZ"),
        ("hd/art/made-of.txt", "a"),
    ];
    let release = publish(&stage, "0.2.0", &files);
    let (event, _) = stage.load("0.2.0");
    assert!(is_damaged(&event), "{event:?}");
    let packs = vec![stage.pack("art.zip", &[("hd/art/a.art", "a")])];
    list(&stage, &Release { packs, ..release });
    // the antivirus has taken the player of the movies: the game does without it
    installed(stage.load("0.2.0").0);
}

/// They are in the version then, and would take their room twice.
#[test]
fn packs_that_came_with_the_launcher_go_when_they_are_installed() {
    let stage = Stage::new("packs-go");
    let people = stage.pack("people.zip", &[("hd/a.art", "a")]);
    let release = stage.with_packs("0.2.0", &[&people]);
    installed(stage.load("0.2.0").0);
    let releases = stage.engine.0.home.releases("arcanum");
    assert!(!releases.join(&people.archive).exists());
    assert!(releases.join(&release.archive).is_file());
}

#[test]
fn what_was_copied_before_the_disk_was_full_does_not_stay() {
    let stage = Stage::new("packs-half");
    let people = stage.pack("people.zip", &[("hd/a.art", "a")]);
    let walls = stage.pack("walls.zip", &[("hd/b.art", "b")]);
    stage.with_packs("0.2.0", &[&people, &walls]);
    // the last of them cannot be copied
    stage.take_away(&walls);
    let home = &stage.engine.0.home;
    let beside = stage.folder.join("download/releases");
    fs::create_dir_all(&beside).unwrap();
    fs::rename(home.releases("arcanum"), beside.join("arcanum")).unwrap();
    assert!(setup::bring_games(home, &stage.folder.join("download/setup.exe")).is_err());
    let left = fs::read_dir(home.releases("arcanum")).into_iter().flatten();
    assert_eq!(left.count(), 0);
    // and what was to be copied is as it was
    assert!(beside.join("arcanum/people.zip").is_file());
}

#[test]
fn the_folder_that_was_there_comes_back_when_the_new_one_does_not_come() {
    let stage = Stage::new("packs-back");
    let versions = stage.engine.0.home.versions("arcanum");
    let place = versions.join("0.2.0");
    fs::create_dir_all(&place).unwrap();
    fs::write(place.join("a.art"), "a").unwrap();
    let never = AtomicBool::new(false);
    // there is nothing to be moved there
    let nothing = stage.folder.join("nothing");
    let aside = &stage.folder;
    assert!(install::put(&nothing, &versions, "0.2.0", aside, &never).is_err());
    assert_eq!(stage.folders(), ["0.2.0"]);
    assert_eq!(fs::read_to_string(place.join("a.art")).unwrap(), "a");
}

/// The antivirus took a file of the version there is, and the archives it was installed from are not in the folder of the launcher any
/// more.
#[test]
fn a_pack_that_is_not_whole_is_taken_from_beside_the_setup() {
    let stage = Stage::new("packs-repair");
    let people = || stage.pack("people.zip", &[("hd/a.art", "a"), ("hd/b.art", "b")]);
    stage.with_packs("0.2.0", &[&people()]);
    installed(stage.load("0.2.0").0);
    fs::remove_file(stage.in_version("0.2.0", "hd/b.art")).unwrap();
    let home = &stage.engine.0.home;
    fs::remove_dir_all(home.releases("arcanum")).unwrap();
    stage.with_packs("0.3.0", &[&people()]);
    let beside = stage.folder.join("download/releases");
    fs::create_dir_all(&beside).unwrap();
    fs::rename(home.releases("arcanum"), beside.join("arcanum")).unwrap();
    setup::bring_games(home, &stage.folder.join("download/setup.exe")).unwrap();
    installed(stage.load("0.3.0").0);
    assert_eq!(stage.text_in("0.3.0", "hd/b.art"), "b");
}

/// The packs that came with the setup file go when they are in a version. Without that version there is nothing left to install it from,
/// and the player is told what to do.
#[test]
fn a_version_that_was_thrown_away_is_not_simply_gone() {
    let stage = Stage::new("packs-thrown-away");
    let people = stage.pack("people.zip", &[("hd/a.art", "a")]);
    stage.with_packs("0.2.0", &[&people]);
    installed(stage.load("0.2.0").0);
    fs::remove_dir_all(stage.in_version("0.2.0", "")).unwrap();
    let (event, _) = stage.load("0.2.0");
    let missing = matches!(event, Event::NotLoaded(0, NotLoaded::Missing));
    assert!(missing, "{event:?}");
    // the setup file brings them again
    stage.pack("people.zip", &[("hd/a.art", "a")]);
    installed(stage.load("0.2.0").0);
}

/// A bad spot on the disk: the pack is not taken from there again and again.
#[test]
fn a_shared_file_that_cannot_be_read_is_brought_the_next_time() {
    let stage = Stage::new("packs-unread");
    let people = stage.pack("people.zip", &[("hd/a.art", "a")]);
    stage.with_packs("0.2.0", &[&people]);
    installed(stage.load("0.2.0").0);
    let versions = stage.engine.0.home.versions("arcanum");
    let here = crate::packs::find(&versions, &people).unwrap();
    // a folder in its place can be neither given another name nor read
    let file = stage.in_version("0.2.0", "hd/a.art");
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    let to = stage.folder.join("to");
    let done = here.share(&people, &to, || Ok(()));
    assert!(matches!(done, Err(Failed::Unread(_))), "{done:?}");
    assert!(
        !stage
            .in_version("0.2.0", &format!("packs/{}.txt", people.sha256))
            .exists()
    );
}
