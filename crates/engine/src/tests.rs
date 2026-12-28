//! The engine on a folder of its own: nothing here touches the files of the player or opens a window.

use std::cell::RefCell;
use std::sync::mpsc::{Receiver, channel};

use launcher_core::OWN;
use launcher_core::build::Run;
use launcher_core::model::Why;
use launcher_core::port::Lang;
use launcher_core::release::{Piece, Release, Stock};
use launcher_core::report::Draft;
use launcher_core::setup::Left;
use launcher_core::system::System;
use launcher_platform::installed::link_name;
use launcher_platform::{HERE, PROGRAM};

use super::*;

mod feedback;
mod online;
mod packs;

struct Stage {
    folder: PathBuf,
    engine: Engine,
    events: Receiver<Event>,
    /// What was told last of what is on the disk.
    stock: RefCell<Stock>,
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Stage {
    fn new(name: &str) -> Stage {
        Stage::online(name, Online::default())
    }

    fn online(name: &str, online: Online) -> Stage {
        let folder =
            std::env::temp_dir().join(format!("launcher-engine-{}-{name}", std::process::id()));
        fs::create_dir_all(folder.join("original")).unwrap();
        fs::write(folder.join("original/game.dat"), "").unwrap();
        let mut port = Port::read(include_str!("../../../ports/arcanum/port.toml")).unwrap();
        port.original.files = vec!["game.dat".to_owned()];
        port.original.dirs = vec![];
        // no test writes into the table of the owner
        port.feedback = None;
        let (say, events) = channel();
        let home = Home::at(folder.join("home"));
        let engine = Engine::new(
            home,
            vec![port],
            "0.1.0".parse().unwrap(),
            Beside::default(),
            online,
            move |event| {
                say.send(event).unwrap();
            },
        );
        Stage {
            folder,
            engine,
            events,
            stock: RefCell::default(),
        }
    }

    /// Puts a version on the disk that runs a command of the system's.
    fn install(&self, version: &str, command: &str) -> Build {
        let app = self.engine.0.home.versions("arcanum").join(version);
        fs::create_dir_all(&app).unwrap();
        let (shell, args) = match cfg!(windows) {
            true => (std::env::var("ComSpec").unwrap(), vec!["/c", r".\game.cmd"]),
            false => ("/bin/sh".to_owned(), vec!["./game.cmd"]),
        };
        fs::write(app.join("game.cmd"), in_shell(command)).unwrap();
        let build = Build {
            version: version.parse().unwrap(),
            built: None,
            packs: 0,
            run: Run {
                exe: shell,
                args: (args.into_iter().chain(["{saves}"]))
                    .map(str::to_owned)
                    .collect(),
                env: [("ORIGINAL".to_owned(), "{original}".to_owned())].into(),
            },
        };
        fs::write(app.join("game.toml"), toml_of(&build)).unwrap();
        build
    }

    /// The next event but for what is told beside each: see `Stage::stock`.
    fn next(&self) -> Event {
        loop {
            match self.events.recv_timeout(Duration::from_secs(20)).unwrap() {
                Event::Stock(0, stock) => *self.stock.borrow_mut() = stock,
                event => return event,
            }
        }
    }

    fn play(&self, build: &Build) -> Event {
        let folder = self.folder.join("original");
        self.engine.run(Task::Play(0, build.clone(), folder));
        self.next()
    }
}

/// The commands are written for the shell of Windows. For another one a few letters of them are changed.
fn in_shell(command: &str) -> String {
    if cfg!(windows) {
        return command.to_owned();
    }
    let changes = [
        ("\r", ""),
        ("@", ""),
        ("\\", "/"),
        ("%1", "\"$1\""),
        ("%ORIGINAL%", "$ORIGINAL"),
        ("%USERPROFILE%", "$HOME"),
    ];
    (changes.iter()).fold(command.to_owned(), |text, (from, to)| {
        text.replace(from, to)
    })
}

/// Not in Windows the program is these tests themselves under another name, which run only this one. A copy of a program of the system would
/// not do, for macOS ends it at once.
const WAITS: [&str; 2] = ["--exact", "tests::waits_when_it_is_told_to"];
/// Says until when: `input` is until the input is closed, and else it is half a minute.
const UNTIL: &str = "LAUNCHER_WAITS";

#[test]
fn waits_when_it_is_told_to() {
    match std::env::var(UNTIL).as_deref() {
        Ok("input") => drop(io::stdin().read_to_end(&mut vec![])),
        Ok(_) => std::thread::sleep(Duration::from_secs(30)),
        Err(_) => {}
    }
}

/// A program at that place which runs until its input is closed.
fn that_waits(to: &Path) -> std::process::Child {
    let (program, args) = match cfg!(windows) {
        true => (
            PathBuf::from(std::env::var("ComSpec").unwrap()),
            vec!["/d", "/c", "set /p x="],
        ),
        false => (std::env::current_exe().unwrap(), WAITS.to_vec()),
    };
    fs::copy(program, to).unwrap();
    let mut command = std::process::Command::new(to);
    command.args(args).env(UNTIL, "input");
    command
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

/// The same file for a system that does not tell large letters from small ones.
fn capitals(name: &str) -> &str {
    match HERE {
        System::Linux => name,
        _ => "GAME.exe",
    }
}

/// How a program for this system begins.
fn begins() -> &'static [u8] {
    let all: [&[u8]; 3] = [b"MZ", b"\x7fELF", &[0xCF, 0xFA, 0xED, 0xFE]];
    all.into_iter().find(|it| HERE.is_program(it)).unwrap()
}

fn toml_of(build: &Build) -> String {
    let run = &build.run;
    format!(
        "version = \"{}\"\n[run]\nexe = '{}'\nargs = {:?}\nenv = {{ ORIGINAL = \"{{original}}\" }}\n",
        build.version, run.exe, run.args
    )
}

#[test]
fn only_whole_versions_are_found() {
    let stage = Stage::new("newer");
    stage.engine.run(Task::LookAtDisk(0));
    assert!(matches!(stage.next(), Event::Installed(0, builds) if builds.is_empty()));
    stage.install("0.9.0", "");
    let newer = stage.install("0.10.0", "");
    // a copy, or a version that is not all there yet, is not started
    let part = stage.install("0.12.0", "");
    let folder = stage.engine.0.home.versions("arcanum");
    fs::rename(folder.join("0.12.0"), folder.join("0.12.0.part")).unwrap();
    assert!(part.version > newer.version);
    // a folder without a program is no version
    fs::create_dir_all(stage.engine.0.home.versions("arcanum").join("0.11.0")).unwrap();
    stage.engine.run(Task::LookAtDisk(0));
    let Event::Installed(0, builds) = stage.next() else {
        panic!()
    };
    assert_eq!(builds.len(), 2);
    assert!(builds.contains(&newer));
}

#[test]
fn a_game_is_told_the_folders_and_its_words_are_kept() {
    let stage = Stage::new("told");
    let build = stage.install(
        "0.1.0",
        "@echo saves %1\r\n@echo original %ORIGINAL% 1>&2\r\n",
    );
    assert!(matches!(stage.play(&build), Event::Ended(0, Some(0))));
    let log = fs::read_to_string(stage.engine.log(0)).unwrap();
    assert!(log.contains("saves") && log.contains("original"), "{log}");
    assert!(stage.engine.0.home.saves("arcanum").is_dir());
    // the second run has a log of its own, the first one's is kept
    assert!(matches!(stage.play(&build), Event::Ended(0, Some(0))));
    assert!(
        stage
            .engine
            .log(0)
            .with_file_name("game-before.log")
            .is_file()
    );
}

#[test]
fn a_crash_comes_with_its_code() {
    let stage = Stage::new("crash");
    let build = stage.install("0.1.0", "@exit 101\r\n");
    assert!(matches!(stage.play(&build), Event::Ended(0, Some(101))));
    // and the log, which goes with feedback, says what ran and how it ended
    let log = fs::read_to_string(stage.engine.log(0)).unwrap();
    assert!(log.contains("Arcanum 0.1.0"), "{log}");
    assert!(log.contains("error: 101 (0x00000065)"), "{log}");
}

#[test]
fn a_start_that_came_to_nothing_does_not_cost_the_log_of_a_crash() {
    let stage = Stage::new("nothing");
    let crash = stage.install("0.1.0", "@echo crash\r\n@exit 101\r\n");
    stage.play(&crash);
    let app = stage.engine.0.home.versions("arcanum").join("0.1.0");
    // a program that is no program
    fs::write(app.join("no.exe"), "").unwrap();
    let mut broken = crash.clone();
    broken.run.exe = "no.exe".to_owned();
    fs::write(app.join("game.toml"), toml::to_string(&broken).unwrap()).unwrap();
    for _ in 0..2 {
        assert!(matches!(stage.play(&broken), Event::NotStarted(0, _)));
    }
    let [last, before] = stage
        .engine
        .logs(0)
        .map(|log| fs::read_to_string(log).unwrap());
    assert!(last.contains(NOT_STARTED), "{last}");
    assert!(before.contains("crash"), "{before}");
}

#[test]
fn a_version_or_an_original_that_is_gone_is_not_started() {
    let stage = Stage::new("gone");
    let build = stage.install("0.1.0", "");
    fs::remove_dir_all(stage.engine.0.home.versions("arcanum")).unwrap();
    assert!(matches!(stage.play(&build), Event::BuildGone(0)));
    fs::remove_file(stage.folder.join("original/game.dat")).unwrap();
    assert!(matches!(stage.play(&build), Event::OriginalGone(0)));
}

/// The launcher was closed while the game ran: the one that is opened next sees it, and so does "Play".
#[test]
fn a_game_that_runs_is_seen_and_not_started_twice() {
    let stage = Stage::new("runs");
    let mut build = stage.install("0.1.0", "@echo started\r\n");
    // the program has to lie in the folder of the version, as that of a game does
    let app = stage.engine.0.home.versions("arcanum").join("0.1.0");
    let (long, args) = match cfg!(windows) {
        true => (
            Path::new(&build.run.exe).with_file_name("ping.exe"),
            vec!["-n", "30", "127.0.0.1"],
        ),
        false => (std::env::current_exe().unwrap(), WAITS.to_vec()),
    };
    fs::copy(long, app.join("game.exe")).unwrap();
    build.run.env.insert(UNTIL.to_owned(), "30".to_owned());
    build.run.exe = "game.exe".to_owned();
    build.run.args = args.into_iter().map(str::to_owned).collect();
    fs::write(app.join("game.toml"), toml::to_string(&build).unwrap()).unwrap();
    // nothing runs yet
    stage.engine.work(Task::LookIfRuns(0));
    assert!(stage.events.try_recv().is_err());

    let original = stage.folder.join("original");
    let mut child = stage.engine.start(0, &build, &app, &original).unwrap();
    let log = fs::read(stage.engine.log(0)).unwrap();
    stage.engine.run(Task::LookIfRuns(0));
    stage
        .engine
        .run(Task::Play(0, build.clone(), original.clone()));
    assert!(matches!(stage.next(), Event::Runs(0, it) if it.version == build.version));
    // it was not begun anew
    assert!(fs::read(stage.engine.log(0)).unwrap().starts_with(&log));
    assert!(stage.events.try_recv().is_err());
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(matches!(stage.next(), Event::Closed(0)));
    // of the two that saw it only one tells of its end: the other could take a new game for it
    std::thread::sleep(Duration::from_millis(1500));
    assert!(stage.events.try_recv().is_err());
}

/// Where files cannot have two names more is copied.
#[test]
fn what_is_to_be_free_is_told_by_the_disk() {
    let folder = PathBuf::from("releases");
    let of = |size: u64| Piece {
        archive: "none.zip".to_owned(),
        size,
        sha256: "a1".repeat(32),
        unpacked: None,
    };
    let source = Source::Folder(folder);
    assert_eq!(
        (source.rest(&of(7), true), source.rest(&of(7), false)),
        (0, 7)
    );
    let stage = Stage::new("links");
    assert!(install::can_link(&stage.folder));
    assert_eq!(fs::read_dir(&stage.folder).unwrap().count(), 1);
}

/// Nothing is said of a damaged archive when the antivirus has taken the program out of the folder a moment after it was written.
#[test]
fn a_program_that_was_taken_away_is_told_of_as_such() {
    let stage = Stage::new("taken");
    let text = about("0.2.0");
    let release = publish(&stage, "0.2.0", &[("game.toml", &text), ("game.exe", "MZ")]);
    let folder = stage.folder.join("version");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), text).unwrap();
    let why = |was_there: bool| {
        let done = install::check(&release, &folder, |_| was_there);
        done.unwrap_err().why()
    };
    assert_eq!(why(true), Some(NotLoaded::System(Why::Blocked)));
    assert_eq!(why(false), Some(NotLoaded::Damaged));
}

/// No disk has so much room: it is told before anything is brought.
#[test]
fn too_little_room_is_told_at_once() {
    let stage = Stage::new("room");
    let text = about("0.2.0");
    let release = publish(&stage, "0.2.0", &[("game.toml", &text), ("game.exe", "MZ")]);
    let huge = Piece {
        size: 1 << 50,
        ..release.own()
    };
    let packs = vec![Piece {
        archive: "huge.zip".to_owned(),
        ..huge
    }];
    list(&stage, &Release { packs, ..release });
    let (event, told) = stage.load("0.2.0");
    let no_room = matches!(event, Event::NotLoaded(0, NotLoaded::NoRoom(bytes)) if bytes > 1 << 50);
    assert!(no_room && told.is_empty(), "{event:?} {told:?}");
    assert!(stage.folders().is_empty());
}

/// The list says how much comes out of an archive: it is not guessed then.
#[test]
fn how_much_room_a_version_takes_is_told_by_the_list() {
    let stage = Stage::new("room-told");
    let text = about("0.2.0");
    let release = publish(&stage, "0.2.0", &[("game.toml", &text), ("game.exe", "MZ")]);
    let unpacked = Some(1 << 50);
    list(
        &stage,
        &Release {
            unpacked,
            ..release
        },
    );
    let (event, told) = stage.load("0.2.0");
    let no_room =
        matches!(event, Event::NotLoaded(0, NotLoaded::NoRoom(bytes)) if bytes >= 1 << 50);
    assert!(no_room && told.is_empty(), "{event:?} {told:?}");
}

/// The game keeps the saves of another module in a folder of its name.
#[test]
fn the_last_save_may_be_that_of_another_module() {
    let stage = Stage::new("module");
    let saves = stage.engine.0.home.saves("arcanum");
    let save = |name: &str, day: u64| {
        let file = saves.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{}").unwrap();
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(day * 24 * 60 * 60);
        (File::options().write(true).open(file).unwrap())
            .set_modified(time)
            .unwrap();
    };
    let last = || {
        let (file, _) = stage.engine.last_save(0).unwrap();
        file.strip_prefix(&saves).unwrap().to_owned()
    };
    save("main.json", 10);
    save("Vormantown/town.json", 20);
    save("Vormantown/deeper/none.json", 30);
    assert_eq!(last(), Path::new("Vormantown").join("town.json"));
    save("main.json", 40);
    assert_eq!(last(), Path::new("main.json"));
}

#[test]
fn feedback_is_saved_with_what_was_attached() {
    let stage = Stage::new("feedback");
    let home = &stage.engine.0.home;
    fs::create_dir_all(home.saves("arcanum")).unwrap();
    fs::write(home.saves("arcanum").join("Таррант.json"), "{}").unwrap();
    fs::write(home.saves("arcanum").join("settings.cfg"), "").unwrap();
    fs::create_dir_all(stage.engine.log(0).parent().unwrap()).unwrap();
    let profile = launcher_platform::system::profile();
    fs::write(stage.engine.log(0), format!("read {profile}\\x")).unwrap();

    stage.engine.run(Task::LookAtFiles(0));
    let Event::Attached(files) = stage.next() else {
        panic!()
    };
    assert_eq!(files.save, Some(("Таррант".to_owned(), 2)));
    assert!(files.log.is_some());

    let draft = Draft {
        text: "Пропала музыка".to_owned(),
        save: true,
        ..Draft::default()
    };
    for number in ["0001", "0002"] {
        stage.engine.run(Task::Save(0, draft.clone(), Lang::Ru));
        let Event::Saved(Ok(folder)) = stage.next() else {
            panic!()
        };
        assert_eq!(folder, home.reports().join(number));
        let letter = fs::read_to_string(folder.join("letter.txt")).unwrap();
        assert!(letter.contains("Пропала музыка"));
        assert_eq!(
            fs::read_to_string(folder.join("game.log")).unwrap(),
            r"read %USERPROFILE%\x"
        );
        assert!(folder.join("Таррант.json").is_file());
    }
}

#[test]
fn a_log_is_attached_only_when_the_player_says_so() {
    let stage = Stage::new("no-log");
    fs::create_dir_all(stage.engine.log(0).parent().unwrap()).unwrap();
    fs::write(stage.engine.log(0), "x").unwrap();
    let draft = Draft {
        text: "Идея".to_owned(),
        log: false,
        ..Draft::default()
    };
    stage.engine.run(Task::Save(0, draft, Lang::Ru));
    let Event::Saved(Ok(folder)) = stage.next() else {
        panic!()
    };
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn settings_outlive_the_launcher() {
    let stage = Stage::new("settings");
    let home = &stage.engine.0.home;
    assert_eq!(settings(home), Settings::default());
    let kept = Settings {
        lang: Some(Lang::En),
        ..Settings::default()
    };
    stage.engine.run(Task::Keep(kept.clone()));
    assert_eq!(settings(home), kept);
    fs::write(home.settings(), "lang = 7").unwrap();
    assert_eq!(settings(home), Settings::default());
    let aside = fs::read_to_string(home.settings().with_extension("bad"));
    assert_eq!(aside.unwrap(), "lang = 7");
}

/// A file of settings that is there and cannot be read is not written over: what the player had chosen is in it. A folder in its place is a
/// file no one can read, in every system.
#[test]
fn settings_that_could_not_be_read_are_not_lost() {
    let stage = Stage::new("settings-held");
    let file = stage.engine.0.home.settings();
    fs::create_dir_all(&file).unwrap();
    let read = settings(&stage.engine.0.home);
    assert!(read.unread);
    let mine = Settings {
        lang: Some(Lang::En),
        ..read
    };
    stage.engine.run(Task::Keep(mine.clone()));
    assert!(matches!(stage.next(), Event::NotKept(_)));
    assert!(file.is_dir());
    // whoever held it has let it go
    fs::remove_dir(&file).unwrap();
    let old = "lang = \"ru\"\n[originals]\narcanum = \"/games/arcanum\"\n";
    fs::write(&file, old).unwrap();
    let bad = file.with_extension("bad");
    stage.engine.run(Task::Keep(mine.clone()));
    assert_eq!(fs::read_to_string(&bad).unwrap(), old);
    assert_eq!(settings(&stage.engine.0.home).lang, Some(Lang::En));
    // and the copy is not written over by the next choice
    stage
        .engine
        .run(Task::Keep(Settings { lang: None, ..mine }));
    assert_eq!(fs::read_to_string(&bad).unwrap(), old);
    assert_eq!(settings(&stage.engine.0.home).lang, None);
}

/// The antivirus holds the file for a moment just when the player chooses.
#[test]
#[cfg(windows)]
fn settings_that_are_held_for_a_moment_are_kept() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let stage = Stage::new("settings-moment");
    let home = &stage.engine.0.home;
    stage.engine.run(Task::Keep(Settings::default()));
    let new = home.settings().with_extension("new");
    let held = File::options()
        .read(true)
        .share_mode(0)
        .open(home.settings())
        .unwrap();
    let gone = std::thread::spawn(move || {
        // it is let go only when the new ones wait to take its place
        while !new.exists() {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(150));
        drop(held);
    });
    let mine = Settings {
        lang: Some(Lang::En),
        ..Settings::default()
    };
    stage.engine.keep(&mine, crate::patience::LONG).unwrap();
    gone.join().unwrap();
    assert_eq!(settings(home), mine);
}

/// The game `cargo xtask dist` has put beside the launcher, started the way "Play" starts it, but told to draw its menu to a file.
#[test]
#[ignore = "needs dist/ and the original on this computer"]
fn the_built_game_draws_its_menu() {
    let stage = Stage::new("real");
    let port = Port::read(include_str!("../../../ports/arcanum/port.toml")).unwrap();
    let found = original::find(&port.original, None).expect("the original");
    let dist = Home::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist/home"));
    let here = versions(&dist.versions("arcanum")).into_iter();
    let (mut build, app) = here
        .max_by_key(|(build, _)| build.version)
        .expect("cargo xtask dist");
    let shot = stage.folder.join("menu.bmp");
    build.run.exe = app.join(&build.run.exe).display().to_string();
    let more = ["--screen", "menu", "--shot", shot.to_str().unwrap()];
    build.run.args.extend(more.map(str::to_owned));

    let here = stage.engine.0.home.versions("arcanum").join("0.1.0");
    fs::create_dir_all(&here).unwrap();
    fs::write(here.join("game.toml"), toml::to_string(&build).unwrap()).unwrap();
    let mut child = stage.engine.start(0, &build, &here, &found.folder).unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(0));
    assert!(shot.metadata().unwrap().len() > 100_000);
}

#[test]
fn the_log_of_a_crash_goes_with_feedback_after_the_next_start_too() {
    let stage = Stage::new("before");
    let crash = stage.install("0.1.0", "@echo crash\r\n@exit 101\r\n");
    stage.play(&crash);
    let well = stage.install("0.1.0", "@echo well\r\n");
    stage.play(&well);
    let draft = Draft {
        text: "Упала".to_owned(),
        ..Draft::default()
    };
    stage.engine.run(Task::Save(0, draft, Lang::Ru));
    let Event::Saved(Ok(folder)) = stage.next() else {
        panic!()
    };
    for (name, word) in [("game-before.log", "crash"), ("game.log", "well")] {
        assert!(
            fs::read_to_string(folder.join(name))
                .unwrap()
                .contains(word),
            "{name}"
        );
    }
}

#[test]
fn of_a_long_log_no_half_of_a_path_is_left() {
    let stage = Stage::new("long");
    let log = stage.engine.log(0);
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    // the cut falls into the path, right before the name
    let mut text = r"C:\Users\Anna\x".to_owned();
    text.push('\n');
    text.push_str(&"y".repeat(1024 * 1024 - 8));
    fs::write(&log, text).unwrap();
    let draft = Draft {
        text: "Долго".to_owned(),
        ..Draft::default()
    };
    stage.engine.run(Task::Save(0, draft, Lang::Ru));
    let Event::Saved(Ok(folder)) = stage.next() else {
        panic!()
    };
    assert!(
        !fs::read_to_string(folder.join("game.log"))
            .unwrap()
            .contains("nna")
    );
}

/// An archive of a version, and the list that tells of it, in the place versions come from.
fn publish(stage: &Stage, version: &str, files: &[(&str, &str)]) -> Release {
    let folder = stage.engine.0.home.releases("arcanum");
    fs::create_dir_all(&folder).unwrap();
    let archive = format!("arcanum-{version}.zip");
    let bytes = zipped(files);
    fs::write(folder.join(&archive), &bytes).unwrap();
    let release = Release {
        version: version.parse().unwrap(),
        built: None,
        archive,
        size: bytes.len() as u64,
        sha256: sum(&bytes),
        unpacked: None,
        launcher: None,
        news: None,
        packs: vec![],
    };
    list(stage, &release);
    release
}

fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(io::Cursor::new(vec![]));
    for (name, text) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn piece(archive: &str, bytes: &[u8]) -> Piece {
    Piece {
        archive: archive.to_owned(),
        size: bytes.len() as u64,
        sha256: sum(bytes),
        unpacked: None,
    }
}

fn sum(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    let sum = sha2::Sha256::digest(bytes);
    sum.iter().map(|b| format!("{b:02x}")).collect()
}

fn list(stage: &Stage, release: &Release) {
    let all = vec![release.clone()];
    let file = (stage.engine.0.home.releases("arcanum")).join(LIST);
    fs::write(file, Releases { all }.write().unwrap()).unwrap();
}

fn about(version: &str) -> String {
    format!("version = \"{version}\"\n[run]\nexe = \"game.exe\"\n")
}

impl Stage {
    /// The letter of feedback without the launcher's own version, which is a version too.
    fn letter(&self) -> String {
        let draft = Draft {
            text: "x".to_owned(),
            ..Draft::default()
        };
        self.engine.run(Task::Save(0, draft, Lang::En));
        let folder = match self.next() {
            Event::Saved(Ok(folder)) => folder,
            event => panic!("{event:?}"),
        };
        let letter = fs::read_to_string(folder.join("letter.txt")).unwrap();
        let lines = letter.lines().filter(|line| !line.contains("auncher"));
        lines.collect::<Vec<_>>().join("\n")
    }

    /// Installs a version; what came of it in the end, and the per cents told before.
    fn load(&self, version: &str) -> (Event, Vec<u8>) {
        self.engine.run(Task::Load(0, version.parse().unwrap()));
        let mut told = vec![];
        loop {
            match self.next() {
                Event::Loading(0, percent) => told.push(percent),
                event => return (event, told),
            }
        }
    }

    /// The names of the versions' folders, and that nothing is left aside.
    fn folders(&self) -> Vec<String> {
        assert!(!self.engine.0.home.loading("arcanum").exists());
        let folder = self.engine.0.home.versions("arcanum");
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut names: Vec<String> = entries
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

#[test]
fn a_version_is_installed_from_its_archive() {
    let stage = Stage::new("install");
    stage.engine.run(Task::LookForNewer(0));
    assert!(matches!(stage.next(), Event::Listed(0, Listed::Nothing)));
    assert!(matches!(stage.next(), Event::Asked(0, Ok(()))));
    let text = about("0.2.0");
    let files = [
        ("game.toml", text.as_str()),
        ("game.exe", "MZ"),
        ("hd/art/меню.txt", "x"),
    ];
    publish(&stage, "0.2.0", &files);
    stage.engine.run(Task::LookForNewer(0));
    assert!(matches!(stage.next(), Event::Listed(0, Listed::List(list)) if list.all.len() == 1));
    assert!(matches!(stage.next(), Event::Asked(0, Ok(()))));

    // what is left there of an earlier try, which is no version, does not stand in the way
    let place = stage.engine.0.home.versions("arcanum").join("0.2.0");
    fs::create_dir_all(&place).unwrap();
    fs::write(place.join("rest"), "").unwrap();
    let (event, told) = stage.load("0.2.0");
    assert!(matches!(event, Event::Loaded(0, builds) if builds.len() == 1));
    assert!(told.is_sorted() && told.last() == Some(&100), "{told:?}");
    assert_eq!(stage.folders(), ["0.2.0"]);
    assert_eq!(
        fs::read_to_string(place.join("hd/art/меню.txt")).unwrap(),
        "x"
    );
    assert!(!place.join("rest").exists());
    // once more there is nothing to do
    let (event, told) = stage.load("0.2.0");
    assert!(matches!(event, Event::Loaded(0, _)) && told.is_empty());
}

#[test]
fn what_is_not_as_the_list_says_is_not_installed() {
    let stage = Stage::new("damaged");
    let (right, other) = (about("0.2.0"), about("0.3.0"));
    let exe = ("game.exe", "MZ");
    let refused = |what: &str| {
        let (event, _) = stage.load("0.2.0");
        let damaged = matches!(event, Event::NotLoaded(0, NotLoaded::Damaged));
        assert!(damaged, "{what}: {event:?}");
        assert!(stage.folders().is_empty(), "{what}");
    };
    // one byte is another
    let release = publish(&stage, "0.2.0", &[("game.toml", &right), exe]);
    let file = stage
        .engine
        .0
        .home
        .releases("arcanum")
        .join(&release.archive);
    let mut bytes = fs::read(&file).unwrap();
    bytes[40] ^= 1;
    fs::write(&file, &bytes).unwrap();
    refused("another sum");
    fs::write(&file, &bytes[..bytes.len() - 1]).unwrap();
    refused("another size");
    // a sound archive, and of the same length, but not the one the list tells of: only the sum can know
    let release = publish(&stage, "0.2.0", &[("game.toml", &right), exe]);
    let sha256 = sum(b"another");
    list(
        &stage,
        &Release {
            sha256,
            ..release.clone()
        },
    );
    refused("another sum of a sound archive");
    // it is no archive, though the sum is right
    fs::write(&file, "no archive").unwrap();
    let sha256 = sum(b"no archive");
    list(
        &stage,
        &Release {
            size: 10,
            sha256,
            ..release
        },
    );
    refused("no archive");

    publish(
        &stage,
        "0.2.0",
        &[("game.toml", &right), exe, ("../../out.txt", "x")],
    );
    refused("a way out");
    let home = &stage.engine.0.home;
    assert!(!home.loading("arcanum").with_file_name("out.txt").exists());
    // in Linux they are two files
    if HERE != System::Linux {
        let twice = [("game.toml", right.as_str()), exe, ("GAME.exe", "x")];
        publish(&stage, "0.2.0", &twice);
        refused("one name in other letters");
    }
    publish(&stage, "0.2.0", &[("game.toml", &other), exe]);
    refused("another version");
    publish(&stage, "0.2.0", &[("game.toml", &right)]);
    refused("no program");
    publish(&stage, "0.2.0", &[exe]);
    refused("no game.toml");
}

/// The game itself, and a program in a pack that is said to be one. All else stays what it is.
#[test]
#[cfg(unix)]
fn programs_may_be_started() {
    use std::os::unix::fs::PermissionsExt as _;
    let stage = Stage::new("rights");
    let text = about("0.2.0");
    let mut zip = zip::ZipWriter::new(io::Cursor::new(vec![]));
    let plain = zip::write::SimpleFileOptions::default();
    let program = plain.unix_permissions(0o755).system(zip::System::Unix);
    for (name, how) in [("player/ffmpeg", program), ("player/words.txt", plain)] {
        zip.start_file(name, how).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    let release = publish(&stage, "0.2.0", &[("game.toml", &text), ("game.exe", "MZ")]);
    let archive = "player.zip".to_owned();
    fs::write(
        stage.engine.0.home.releases("arcanum").join(&archive),
        &bytes,
    )
    .unwrap();
    let (size, sha256) = (bytes.len() as u64, sum(&bytes));
    let packs = vec![Piece {
        archive,
        size,
        sha256,
        unpacked: None,
    }];
    list(&stage, &Release { packs, ..release });
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, _)));
    let place = stage.engine.0.home.versions("arcanum").join("0.2.0");
    let may = |name: &str| {
        let rights = fs::metadata(place.join(name)).unwrap().permissions();
        rights.mode() & 0o111 != 0
    };
    assert!(may("game.exe") && may("player/ffmpeg"));
    assert!(!may("player/words.txt") && !may("game.toml"));
}

#[test]
fn an_archive_that_is_gone_is_told_of() {
    let stage = Stage::new("no-archive");
    let text = about("0.2.0");
    let release = publish(&stage, "0.2.0", &[("game.toml", &text), ("game.exe", "MZ")]);
    fs::remove_file(
        stage
            .engine
            .0
            .home
            .releases("arcanum")
            .join(release.archive),
    )
    .unwrap();
    // and one that no list tells of
    let gone = NotLoaded::System(Why::Gone);
    for (version, why) in [("0.2.0", NotLoaded::Missing), ("0.7.0", gone)] {
        let (event, _) = stage.load(version);
        let told = matches!(event, Event::NotLoaded(0, it) if it == why);
        assert!(told, "{version}: {event:?}");
    }
}

#[test]
fn installing_is_stopped_and_leaves_nothing() {
    let stage = Stage::new("stop");
    let (text, big) = (about("0.2.0"), "x".repeat(3_000_000));
    let files = [("game.toml", text.as_str()), ("game.exe", &big)];
    publish(&stage, "0.2.0", &files);
    // both are said at once: the second may not be lost
    stage.engine.run(Task::Load(0, "0.2.0".parse().unwrap()));
    stage.engine.run(Task::StopLoading(0));
    let event = loop {
        match stage.next() {
            Event::Loading(..) => (),
            event => break event,
        }
    };
    assert!(matches!(event, Event::Stopped(0)), "{event:?}");
    assert!(stage.folders().is_empty());
    // and the next try is not stopped by it
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, _)));
}

#[test]
fn the_saves_are_copied_when_the_version_changes() {
    let stage = Stage::new("backup");
    let home = &stage.engine.0.home;
    let copies = || {
        let entries = fs::read_dir(home.backups("arcanum")).into_iter().flatten();
        let mut names: Vec<String> = (entries.flatten())
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    let old = stage.install("0.1.0", "");
    stage.play(&old);
    // there was nothing to copy, and the same version makes no copy
    fs::create_dir_all(home.saves("arcanum").join("pictures")).unwrap();
    fs::write(home.saves("arcanum").join("pictures/1.png"), "old").unwrap();
    stage.play(&old);
    assert!(copies().is_empty(), "{:?}", copies());
    // the new version writes over the save as soon as it starts: the copy has to be there before
    let over = "@echo new> %1\\pictures\\1.png\r\n";
    let new = stage.install("0.2.0", over);
    stage.play(&new);
    let save = fs::read_to_string(home.saves("arcanum").join("pictures/1.png"));
    assert_eq!(save.unwrap().trim(), "new");
    assert_eq!(copies(), ["0001-0.1.0"]);
    let copy = home.backups("arcanum").join("0001-0.1.0/pictures/1.png");
    assert_eq!(fs::read_to_string(copy).unwrap(), "old");
    stage.play(&new);
    stage.play(&old);
    assert_eq!(copies(), ["0001-0.1.0", "0002-0.2.0"]);
}

#[test]
fn without_a_copy_of_the_saves_another_version_is_not_started() {
    let stage = Stage::new("no-copy");
    let home = &stage.engine.0.home;
    let old = stage.install("0.1.0", "");
    stage.play(&old);
    let save = home.saves("arcanum").join("1.json");
    fs::write(&save, "old").unwrap();
    // a file stands where the copies should go
    fs::write(home.backups("arcanum"), "").unwrap();
    let new = stage.install("0.2.0", "@echo new> %1\\1.json\r\n");
    assert!(matches!(stage.play(&new), Event::NotStarted(0, _)));
    assert_eq!(fs::read_to_string(&save).unwrap(), "old");
    assert_eq!(
        fs::read_to_string(home.last_version("arcanum")).unwrap(),
        "0.1.0"
    );
    // feedback about it names the version that was to be started
    assert!(stage.letter().contains("0.2.0"));
    // the old one is played as before, and the new one when there is room for the copy
    assert!(matches!(stage.play(&old), Event::Ended(0, Some(0))));
    fs::remove_file(home.backups("arcanum")).unwrap();
    assert!(matches!(stage.play(&new), Event::Ended(0, Some(0))));
    let copy = home.backups("arcanum").join("0001-0.1.0/1.json");
    assert_eq!(fs::read_to_string(copy).unwrap(), "old");
}

#[test]
fn a_version_that_did_not_start_wrote_no_saves() {
    let stage = Stage::new("not-started");
    let home = &stage.engine.0.home;
    let copies = || fs::read_dir(home.backups("arcanum")).map_or(0, |all| all.count());
    let old = stage.install("0.1.0", "");
    stage.play(&old);
    fs::write(home.saves("arcanum").join("1.json"), "old").unwrap();
    let mut broken = stage.install("0.2.0", "");
    let app = home.versions("arcanum").join("0.2.0");
    fs::write(app.join("no.exe"), "").unwrap();
    broken.run.exe = "no.exe".to_owned();
    fs::write(app.join("game.toml"), toml::to_string(&broken).unwrap()).unwrap();
    // one copy, however many times it is tried
    for _ in 0..2 {
        assert!(matches!(stage.play(&broken), Event::NotStarted(0, _)));
        assert_eq!(copies(), 1);
    }
    // the old one has nothing to copy, but what it writes now is copied anew
    stage.play(&old);
    assert_eq!(copies(), 1);
    stage.play(&broken);
    assert!(home.backups("arcanum").join("0002-0.1.0").is_dir());
}

#[test]
fn feedback_names_the_version_that_ran_though_it_is_gone() {
    let stage = Stage::new("ran-gone");
    let old = stage.install("0.1.0", "");
    stage.install("0.2.0", "");
    assert!(stage.letter().contains("0.2.0"), "nothing has run yet");
    stage.play(&old);
    fs::remove_dir_all(stage.engine.0.home.versions("arcanum").join("0.1.0")).unwrap();
    let letter = stage.letter();
    assert!(
        letter.contains("0.1.0") && !letter.contains("0.2.0"),
        "{letter}"
    );
}

#[test]
fn what_a_closed_launcher_left_is_cleared_away() {
    let stage = Stage::new("rest");
    let home = stage.engine.0.home.clone();
    fs::create_dir_all(home.loading("arcanum").join("version")).unwrap();
    fs::write(home.loading("arcanum").join("archive.zip"), "half").unwrap();
    let ports = stage.engine.0.ports.clone();
    Engine::new(
        home.clone(),
        ports,
        "0.1.0".parse().unwrap(),
        Beside::default(),
        Online::default(),
        |_| (),
    );
    assert!(!home.loading("arcanum").exists());
    // it is deleted meanwhile
    for _ in 0..100 {
        if !home.leavings().exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("it is still there");
}

/// Only what is called as the launcher calls it is its own.
#[test]
fn a_folder_the_launcher_does_not_know_stays() {
    let stage = Stage::new("rest-foreign");
    let home = stage.engine.0.home.clone();
    let versions = home.versions("arcanum");
    let names = ["my mod", "my mod.before", "notes.before"];
    for name in names {
        fs::create_dir_all(versions.join(name)).unwrap();
        fs::write(versions.join(name).join("a.txt"), name).unwrap();
    }
    let ports = stage.engine.0.ports.clone();
    let version = "0.1.0".parse().unwrap();
    let online = Online::default();
    Engine::new(home, ports, version, Beside::default(), online, |_| ());
    assert_eq!(stage.folders(), names);
}

/// It was closed after the old folder of a version was moved away: before the new one was there, and after.
#[test]
fn a_folder_that_was_moved_away_does_not_stay_there() {
    let stage = Stage::new("rest-before");
    let home = stage.engine.0.home.clone();
    let versions = home.versions("arcanum");
    for name in ["0.2.0", "0.2.0.before", "0.3.0.before"] {
        fs::create_dir_all(versions.join(name)).unwrap();
        fs::write(versions.join(name).join("a.art"), name).unwrap();
    }
    let ports = stage.engine.0.ports.clone();
    let version = "0.1.0".parse().unwrap();
    let online = Online::default();
    Engine::new(home, ports, version, Beside::default(), online, |_| ());
    assert_eq!(stage.folders(), ["0.2.0", "0.3.0"]);
    let of = |name: &str| fs::read_to_string(versions.join(name).join("a.art")).unwrap();
    assert_eq!(
        (of("0.2.0"), of("0.3.0")),
        ("0.2.0".to_owned(), "0.3.0.before".to_owned())
    );
}

#[test]
fn there_is_nothing_to_show_before_the_first_copy() {
    let stage = Stage::new("no-copies");
    stage.engine.run(Task::Show(Shown::Backups(0)));
    assert!(matches!(stage.next(), Event::NoCopies));
    assert!(!stage.engine.0.home.backups("arcanum").exists());
}

/// What `cargo xtask pack` has put into dist/ is what the engine installs.
#[test]
#[ignore = "needs a version packed into dist/"]
fn the_packed_version_is_installed() {
    let stage = Stage::new("packed");
    let dist = Home::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist/home"));
    let (from, to) = (
        dist.releases("arcanum"),
        stage.engine.0.home.releases("arcanum"),
    );
    fs::create_dir_all(&to).unwrap();
    for entry in fs::read_dir(from).expect("cargo xtask pack").flatten() {
        // gigabytes: the same files under another name will do
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        fs::hard_link(&from, &to)
            .or_else(|_| fs::copy(from, to).map(drop))
            .unwrap();
    }
    let Listed::List(list) = listed(&stage.engine.0.home.releases("arcanum")) else {
        panic!("no list")
    };
    let version = list.newest().unwrap().version.to_string();
    let begun = std::time::Instant::now();
    let (event, _) = stage.load(&version);
    assert!(matches!(event, Event::Loaded(0, _)), "{event:?}");
    println!("installed in {:?}", begun.elapsed());
    assert_eq!(stage.folders(), [version.as_str()]);
    // whatever it is told of is there
    let home = &stage.engine.0.home;
    let (build, app) = versions(&home.versions("arcanum")).remove(0);
    let start = build.run.start(&Places {
        app: &app,
        original: Path::new(""),
        saves: Path::new(""),
    });
    for (name, value) in start.env.iter().filter(|(_, value)| !value.is_empty()) {
        assert!(Path::new(value).exists(), "{name}: {}", value.display());
    }
}

/// Where a file cannot have two names it is copied, and another program may hold it for a moment. Here it has all the names it can have.
#[test]
#[cfg(windows)]
fn a_shared_file_that_is_held_for_a_moment_is_waited_for() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let stage = Stage::new("packs-held");
    let home = &stage.engine.0.home;
    let bytes = zipped(&[("hd/a.art", "a")]);
    let offer = |version: &str| {
        let text = about(version);
        let release = publish(&stage, version, &[("game.toml", &text), ("game.exe", "MZ")]);
        fs::write(home.releases("arcanum").join("people.zip"), &bytes).unwrap();
        let packs = vec![piece("people.zip", &bytes)];
        list(&stage, &Release { packs, ..release });
    };
    offer("0.2.0");
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, _)));
    let versions = home.versions("arcanum");
    let file = versions.join("0.2.0/hd/a.art");
    let mut names = 0;
    while fs::hard_link(&file, stage.folder.join(format!("name-{names}"))).is_ok() {
        names += 1;
    }
    let held = File::options()
        .read(true)
        .share_mode(0)
        .open(&file)
        .unwrap();
    let other = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        drop(held);
    });
    offer("0.3.0");
    let (event, _) = stage.load("0.3.0");
    assert!(matches!(event, Event::Loaded(0, _)), "{event:?}");
    assert_eq!(
        fs::read_to_string(versions.join("0.3.0/hd/a.art")).unwrap(),
        "a"
    );
    other.join().unwrap();
}

/// The launcher installed into the folder of the stage, under a key of its own in the registry.
struct Own<'a>(&'a Stage, Place, String);

impl<'a> Own<'a> {
    fn new(stage: &'a Stage, name: &str) -> Own<'a> {
        let key = format!(r"Software\launcher-own-{}-{name}", std::process::id());
        let place = Place::at(&stage.folder.join("windows"), &key);
        fs::create_dir_all(stage.folder.join("download")).unwrap();
        fs::write(stage.exe(), "program").unwrap();
        Own(stage, place, key)
    }

    fn install(&self) {
        let version = "0.1.0".parse().unwrap();
        let home = &self.0.engine.0.home;
        let done = setup::install(
            &self.1,
            home,
            &self.0.exe(),
            Beside::default(),
            version,
            true,
        );
        assert!(done.unwrap().is_none());
    }

    fn remove(&self) -> io::Result<()> {
        self.remove_with(false).map(drop)
    }

    fn remove_with(&self, saves: bool) -> io::Result<Left> {
        setup::remove(
            &self.1,
            &self.0.engine.0.home,
            ["arcanum"].into_iter(),
            saves,
        )
    }
}

impl Drop for Own<'_> {
    fn drop(&mut self) {
        if cfg!(windows) {
            let _ = std::process::Command::new("reg.exe")
                .args(["delete", &format!(r"HKCU\{}", self.2), "/f"])
                .output();
        }
    }
}

impl Stage {
    /// Where the player has downloaded the launcher to.
    fn exe(&self) -> PathBuf {
        self.folder.join("download/setup.exe")
    }
}

#[test]
fn the_launcher_is_installed_with_the_versions_beside_it() {
    let stage = Stage::new("own-install");
    let own = Own::new(&stage, "install");
    let text = about("0.2.0");
    publish(&stage, "0.2.0", &[("game.toml", &text), ("game.exe", "MZ")]);
    let releases = stage.engine.0.home.releases("arcanum");
    let beside = stage.folder.join("download/releases/arcanum");
    fs::create_dir_all(beside.parent().unwrap()).unwrap();
    fs::rename(&releases, &beside).unwrap();
    let first = setup::to_install(&own.1);
    assert_eq!(first.what, launcher_core::setup::What::Install(None));

    own.install();
    assert_eq!(fs::read_to_string(own.1.exe()).unwrap(), "program");
    // and the game is installed from what came with it
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, _)));
    let again = setup::to_install(&own.1);
    let version = Some("0.1.0".parse().unwrap());
    assert_eq!(again.what, launcher_core::setup::What::Install(version));
}

#[test]
fn an_older_file_does_not_hide_a_newer_game() {
    let stage = Stage::new("own-older");
    let home = &stage.engine.0.home;
    let (releases, exe) = (home.releases("arcanum"), stage.exe());
    let beside = exe.with_file_name("releases").join("arcanum");
    fs::create_dir_all(beside.parent().unwrap()).unwrap();
    for version in ["0.2.0", "0.1.0"] {
        // each file comes with the one version it was made with
        let aside = stage.folder.join("aside");
        let there = releases.exists();
        if there {
            fs::rename(&releases, &aside).unwrap();
        }
        let text = about(version);
        publish(&stage, version, &[("game.toml", &text), ("game.exe", "MZ")]);
        let _ = fs::remove_dir_all(&beside);
        fs::rename(&releases, &beside).unwrap();
        if there {
            fs::rename(&aside, &releases).unwrap();
        }
        setup::bring_games(home, &exe).unwrap();
    }
    let Listed::List(list) = listed(&stage.engine.0.home.releases("arcanum")) else {
        panic!("no list");
    };
    let versions: Vec<String> = (list.all.iter()).map(|it| it.version.to_string()).collect();
    assert_eq!(versions, ["0.2.0", "0.1.0"]);
    // a damaged copy of the same length is copied again
    let copy = releases.join(&list.of("0.1.0".parse().unwrap()).unwrap().archive);
    let whole = fs::read(&copy).unwrap();
    // the copy is another name of the file it came from: only this one is damaged
    fs::remove_file(&copy).unwrap();
    fs::write(&copy, vec![0; whole.len()]).unwrap();
    setup::bring_games(home, &exe).unwrap();
    assert_eq!(fs::read(&copy).unwrap(), whole);
    assert!(matches!(stage.load("0.2.0").0, Event::Loaded(0, _)));
}

#[test]
fn without_its_game_the_launcher_is_not_installed() {
    let stage = Stage::new("own-torn");
    let own = Own::new(&stage, "torn");
    let text = about("0.2.0");
    publish(&stage, "0.2.0", &[("game.toml", &text), ("game.exe", "MZ")]);
    let home = &stage.engine.0.home;
    let releases = home.releases("arcanum");
    let beside = stage.folder.join("download/releases/arcanum");
    fs::create_dir_all(&beside).unwrap();
    // the archive has not come
    fs::rename(releases.join(LIST), beside.join(LIST)).unwrap();
    fs::remove_dir_all(&releases).unwrap();
    let version = "0.1.0".parse().unwrap();
    let refused = setup::install(&own.1, home, &stage.exe(), Beside::default(), version, true);
    assert_eq!(system::why(&refused.unwrap_err()), Why::Gone);
    assert!(own.1.version().is_none() && !own.1.folder().exists());
    assert!(!releases.join(LIST).exists());
}

/// What this run has brought goes again when it comes to nothing: there would be no launcher to tell of it, or to take it away.
#[test]
fn a_setup_that_failed_leaves_no_archives() {
    let stage = Stage::new("own-half");
    let own = Own::new(&stage, "half");
    let home = &stage.engine.0.home;
    let releases = home.releases("arcanum");
    let beside = stage.folder.join("download/releases/arcanum");
    let publish_beside = |version: &str| {
        let aside = stage.folder.join("aside");
        let there = releases.exists();
        if there {
            fs::rename(&releases, &aside).unwrap();
        }
        let text = about(version);
        publish(&stage, version, &[("game.toml", &text), ("game.exe", "MZ")]);
        let _ = fs::remove_dir_all(&beside);
        fs::create_dir_all(beside.parent().unwrap()).unwrap();
        fs::rename(&releases, &beside).unwrap();
        if there {
            fs::rename(&aside, &releases).unwrap();
        }
    };
    let install = || {
        let version = "0.1.0".parse().unwrap();
        setup::install(&own.1, home, &stage.exe(), Beside::default(), version, true)
    };
    let names = || -> Vec<String> {
        let all = fs::read_dir(&releases).into_iter().flatten().flatten();
        let mut all: Vec<_> = all
            .map(|it| it.file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    };

    publish_beside("0.2.0");
    // something stands where the list is written
    let taken = releases.join("versions.new");
    fs::create_dir_all(&taken).unwrap();
    assert!(install().is_err());
    assert_eq!(names(), ["versions.new"]);
    fs::remove_dir_all(&releases).unwrap();

    // and where the folder of the programs is
    let programs = stage.folder.join("windows/Programs");
    fs::create_dir_all(programs.parent().unwrap()).unwrap();
    fs::write(&programs, "").unwrap();
    assert!(install().is_err());
    assert_eq!(names(), [""; 0]);
    fs::remove_file(&programs).unwrap();
    assert!(install().unwrap().is_none());
    assert_eq!(names(), ["arcanum-0.2.0.zip", LIST]);

    // what was there before stays, and is told of as before
    let list = fs::read_to_string(releases.join(LIST)).unwrap();
    publish_beside("0.3.0");
    fs::remove_dir_all(&programs).unwrap();
    fs::write(&programs, "").unwrap();
    assert!(install().is_err());
    assert_eq!(names(), ["arcanum-0.2.0.zip", LIST]);
    assert_eq!(fs::read_to_string(releases.join(LIST)).unwrap(), list);
    // the next one brings it all the same
    fs::remove_file(&programs).unwrap();
    assert!(install().unwrap().is_none());
    let all = ["arcanum-0.2.0.zip", "arcanum-0.3.0.zip", LIST];
    assert_eq!(names(), all);
}

/// At its start the launcher deletes what an interrupted one has left, on a thread of its own. Two that delete one folder deny it to each
/// other, and it may take long.
#[test]
#[cfg(windows)]
fn removing_waits_for_what_is_being_deleted() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let stage = Stage::new("own-meanwhile");
    let own = Own::new(&stage, "meanwhile");
    own.install();
    let rest = stage.engine.0.home.leavings().join("arcanum-1");
    fs::create_dir_all(&rest).unwrap();
    fs::write(rest.join("a.art"), "a").unwrap();
    let held = File::options()
        .read(true)
        .share_mode(1)
        .open(rest.join("a.art"))
        .unwrap();
    let other = std::thread::spawn(move || {
        std::thread::sleep(patience::SHORT + Duration::from_millis(1500));
        drop(held);
    });
    own.remove().unwrap();
    assert!(!rest.exists());
    other.join().unwrap();
}

#[test]
fn removing_the_launcher_leaves_the_saves() {
    let stage = Stage::new("own-remove");
    let own = Own::new(&stage, "remove");
    own.install();
    let home = &stage.engine.0.home;
    let build = stage.install("0.1.0", "");
    stage.play(&build);
    let save = home.saves("arcanum").join("1.json");
    fs::write(&save, "save").unwrap();
    fs::create_dir_all(home.reports().join("0001")).unwrap();
    fs::write(home.settings(), "").unwrap();

    own.remove().unwrap();
    assert!(!own.1.folder().exists() && own.1.version().is_none());
    assert!(!home.versions("arcanum").exists() && !home.loading("arcanum").exists());
    assert_eq!(fs::read_to_string(save).unwrap(), "save");
    assert!(home.reports().join("0001").is_dir() && home.settings().is_file());
    // and nothing else
    assert!(!home.game_log("arcanum").exists());
    let mut rest: Vec<_> = (fs::read_dir(home.path()).unwrap().flatten())
        .map(|entry| entry.file_name())
        .collect();
    rest.sort();
    assert_eq!(rest, ["data", "reports", "settings.toml"]);
}

#[test]
fn removing_with_the_saves_leaves_nothing() {
    let stage = Stage::new("own-all");
    let own = Own::new(&stage, "all");
    let text = about("0.2.0");
    publish(&stage, "0.2.0", &[("game.toml", &text), ("game.exe", "MZ")]);
    own.install();
    let home = &stage.engine.0.home;
    let build = stage.install("0.1.0", "");
    stage.play(&build);
    fs::write(home.saves("arcanum").join("1.json"), "save").unwrap();
    fs::create_dir_all(home.reports().join("0001")).unwrap();
    fs::write(home.settings(), "").unwrap();
    // from the internet, and one list that was being written
    fs::create_dir_all(home.parts()).unwrap();
    fs::write(home.parts().join("0a"), "half").unwrap();
    fs::create_dir_all(home.list(OWN).parent().unwrap()).unwrap();
    for list in [home.list(OWN), home.list("arcanum").with_extension("new")] {
        fs::write(list, "").unwrap();
    }
    // as in the launcher itself: both are open while it removes
    let lock = home.take().unwrap().unwrap();
    let log = File::create(home.log()).unwrap();
    assert_eq!(own.remove_with(true).unwrap(), Left::Nothing);
    assert!(!home.path().exists(), "{:?}", fs::read_dir(home.path()));
    drop((lock, log));
    // once more there is nothing to do
    own.remove_with(true).unwrap();
}

#[test]
fn what_the_launcher_does_not_know_stays() {
    let stage = Stage::new("own-foreign");
    let own = Own::new(&stage, "foreign");
    let home = &stage.engine.0.home;
    own.install();
    // the player's own folders, beside the saves too, which are empty
    fs::create_dir_all(home.saves("arcanum")).unwrap();
    let foreign = ["foreign/file.txt", "data/arcanum/my saves/1.json"];
    let foreign = foreign.map(|file| home.path().join(file));
    for file in &foreign {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    for with_saves in [false, true] {
        assert_eq!(own.remove_with(with_saves).unwrap(), Left::Other);
        assert!(foreign.iter().all(|file| file.is_file()));
        assert!(!home.saves("arcanum").exists());
    }
}

/// Another way to a folder.
#[cfg(windows)]
fn link(to: &Path, at: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .args([at, to])
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
}

#[cfg(not(windows))]
fn link(to: &Path, at: &Path) {
    std::os::unix::fs::symlink(to, at).unwrap();
}

#[test]
fn a_link_to_the_saves_stays_with_them() {
    let stage = Stage::new("own-link");
    let own = Own::new(&stage, "link");
    let home = &stage.engine.0.home;
    own.install();
    let save = home.saves("arcanum").join("1.json");
    fs::create_dir_all(save.parent().unwrap()).unwrap();
    fs::write(&save, "save").unwrap();
    // the player has moved the folder to another place
    let (data, moved) = (
        home.path().join("data"),
        home.path().with_extension("moved"),
    );
    let _ = fs::remove_dir_all(&moved);
    fs::rename(&data, &moved).unwrap();
    link(&moved, &data);
    let left = own.remove_with(false);
    let is_there = save.is_file();
    let _ = fs::remove_dir(&data).or_else(|_| fs::remove_file(&data));
    fs::remove_dir_all(&moved).unwrap();
    assert_eq!(left.unwrap(), Left::Saves);
    assert!(is_there);
}

#[test]
#[cfg(windows)]
fn what_could_not_be_removed_can_be_removed_again() {
    use std::os::windows::fs::OpenOptionsExt as _;
    const NOT_TO_BE_DELETED: u32 = 3;
    let stage = Stage::new("own-held");
    let own = Own::new(&stage, "held");
    let home = &stage.engine.0.home;
    own.install();
    let save = home.saves("arcanum").join("1.json");
    let letter = home.reports().join("0001/letter.txt");
    for file in [&save, &letter] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    let held = File::options()
        .read(true)
        .share_mode(NOT_TO_BE_DELETED)
        .open(&letter)
        .unwrap();
    own.remove_with(true).unwrap_err();
    assert!(own.1.exe().is_file() && save.is_file());
    drop(held);
    assert_eq!(own.remove_with(true).unwrap(), Left::Nothing);
    assert!(!own.1.exe().exists());
}

#[test]
fn while_the_game_runs_nothing_is_removed() {
    let stage = Stage::new("own-busy");
    let own = Own::new(&stage, "busy");
    own.install();
    let mut build = stage.install("0.1.0", "");
    let app = stage.engine.0.home.versions("arcanum").join("0.1.0");
    build.run.exe = "game.exe".to_owned();
    fs::write(app.join("game.toml"), toml::to_string(&build).unwrap()).unwrap();
    // a program of that folder runs in it
    let mut game = that_waits(&app.join("game.exe"));
    let refused = own.remove().unwrap_err();
    assert_eq!(system::why(&refused), Why::Busy);
    assert!(own.1.exe().is_file() && own.1.version().is_some());
    assert!(app.join("game.toml").is_file());
    drop(game.stdin.take());
    game.wait().unwrap();
    own.remove().unwrap();
    assert!(!own.1.folder().exists());
}

/// What a program says of its version, as the build of the launcher writes it.
fn program(version: &str) -> Vec<u8> {
    let numbers: Vec<u32> = version.split('.').map(|n| n.parse().unwrap()).collect();
    let mut bytes = [begins(), b" program "].concat();
    let block = [
        0xFEEF_04BD,
        0x0001_0000,
        (numbers[0] << 16) | numbers[1],
        numbers[2] << 16,
    ];
    bytes.extend(block.into_iter().flat_map(u32::to_le_bytes));
    bytes
}

/// Puts a launcher where the stage looks for new ones; the list says it is `version`.
fn publish_own(stage: &Stage, version: &str, bytes: &[u8]) -> Release {
    let folder = stage.engine.0.home.releases(OWN);
    fs::create_dir_all(&folder).unwrap();
    let release = Release {
        version: version.parse().unwrap(),
        built: None,
        archive: "new-setup.exe".to_owned(),
        size: bytes.len() as u64,
        sha256: sum(bytes),
        unpacked: None,
        launcher: None,
        news: None,
        packs: vec![],
    };
    fs::write(folder.join(&release.archive), bytes).unwrap();
    let list = Releases {
        all: vec![release.clone()],
    };
    fs::write(folder.join(LIST), list.write().unwrap()).unwrap();
    release
}

impl Stage {
    fn load_own(&self, version: &str) -> Event {
        self.engine.run(Task::LoadOwn(version.parse().unwrap()));
        loop {
            match self.next() {
                Event::OwnLoading(_) => {}
                event => return event,
            }
        }
    }
}

#[test]
fn a_new_launcher_is_found_and_brought_whole() {
    let stage = Stage::new("own-new");
    let home = &stage.engine.0.home;
    // what the last update left
    let rest = home.loading(OWN);
    fs::create_dir_all(&rest).unwrap();
    fs::write(rest.join(PROGRAM), "old").unwrap();
    stage.engine.run(Task::LookForOwn);
    assert!(matches!(stage.next(), Event::OwnListed(Listed::Nothing)));
    assert!(!rest.exists());
    publish_own(&stage, "0.2.0", &program("0.2.0"));
    stage.engine.run(Task::LookForOwn);
    assert!(matches!(stage.next(), Event::OwnListed(Listed::List(list)) if list.all.len() == 1));

    assert!(matches!(stage.load_own("0.2.0"), Event::OwnLoaded));
    assert_eq!(fs::read(rest.join(PROGRAM)).unwrap(), program("0.2.0"));
    // one that has gone from the list meanwhile
    let gone = stage.load_own("0.3.0");
    assert!(matches!(
        gone,
        Event::OwnNotLoaded(NotLoaded::System(Why::Gone))
    ));
}

#[test]
fn a_launcher_that_is_not_what_the_list_says_is_not_brought() {
    let stage = Stage::new("own-bad");
    let home = &stage.engine.0.home;
    let damaged = |stage: &Stage| {
        let said = stage.load_own("0.2.0");
        assert!(
            matches!(said, Event::OwnNotLoaded(NotLoaded::Damaged)),
            "{said:?}"
        );
        assert!(!stage.engine.0.home.loading(OWN).exists());
    };
    // another version, and no program at all
    publish_own(&stage, "0.2.0", &program("0.1.0"));
    damaged(&stage);
    publish_own(&stage, "0.2.0", &program("0.2.0")[2..]);
    damaged(&stage);
    // longer, and changed in one byte
    let release = publish_own(&stage, "0.2.0", &program("0.2.0"));
    let file = home.releases(OWN).join(&release.archive);
    let mut bytes = fs::read(&file).unwrap();
    bytes[5] ^= 1;
    fs::write(&file, &bytes).unwrap();
    damaged(&stage);
    bytes.push(0);
    fs::write(&file, &bytes).unwrap();
    damaged(&stage);
    fs::remove_file(&file).unwrap();
    assert!(matches!(
        stage.load_own("0.2.0"),
        Event::OwnNotLoaded(NotLoaded::System(Why::Gone))
    ));
}

#[test]
fn an_installed_launcher_is_replaced_by_the_new_one() {
    let stage = Stage::new("own-replaced");
    let own = Own::new(&stage, "replaced");
    let home = &stage.engine.0.home;
    own.install();
    let new = home.loading(OWN).join(PROGRAM);
    fs::create_dir_all(new.parent().unwrap()).unwrap();
    fs::write(&new, "new program").unwrap();
    // the player has thrown the shortcut away: it does not come back
    let shortcut = stage.folder.join("windows/Desktop").join(link_name());
    fs::remove_file(&shortcut).unwrap();
    let target = own.1.exe();
    let version: Version = "0.2.0".parse().unwrap();
    let beside = Beside {
        icon: b"new icon",
        ..Default::default()
    };
    own::replace(&own.1, home, &new, &target, beside, version).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"new program");
    assert_eq!(own.1.version(), Some(version));
    assert!(!shortcut.exists());
    let in_menu = stage.folder.join("windows/Menu").join(link_name());
    assert!(HERE == System::Mac || in_menu.is_file());
    // removing takes along what updates have left
    publish_own(&stage, "0.3.0", &program("0.3.0"));
    assert_eq!(own.remove_with(true).unwrap(), Left::Nothing);
}

#[test]
fn a_launcher_that_is_still_closing_is_waited_for() {
    let stage = Stage::new("own-carried");
    let own = Own::new(&stage, "carried");
    let home = &stage.engine.0.home;
    let new = stage.folder.join("new.exe");
    fs::write(&new, "new program").unwrap();
    // it is carried about with its folder `home`, and runs
    let target = stage.folder.join("launcher.exe");
    let mut runs = that_waits(&target);
    let version = "0.2.0".parse().unwrap();
    let done = std::thread::scope(|scope| {
        let place = &own.1;
        let (new, target) = (&new, &target);
        let waits =
            scope.spawn(move || own::replace(place, home, new, target, Beside::default(), version));
        std::thread::sleep(Duration::from_millis(400));
        assert!(!waits.is_finished());
        drop(runs.stdin.take());
        runs.wait().unwrap();
        waits.join().unwrap()
    });
    done.unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"new program");
    assert!(stage.folder.join("licences.txt").is_file());
    // the system is not told of it
    assert!(own.1.version().is_none());
}

#[test]
fn no_other_program_is_written_over() {
    let stage = Stage::new("own-other");
    let own = Own::new(&stage, "other");
    own.install();
    let home = &stage.engine.0.home;
    fs::create_dir_all(stage.folder.join("other")).unwrap();
    let other = stage.folder.join("other/program.exe");
    fs::write(&other, "other").unwrap();
    let version: Version = "0.2.0".parse().unwrap();
    for target in [&other, &stage.folder.join("other/none.exe")] {
        let refused = own::replace(
            &own.1,
            home,
            &stage.exe(),
            target,
            Beside::default(),
            version,
        );
        assert_eq!(refused.unwrap_err().kind(), io::ErrorKind::NotFound);
    }
    assert_eq!(fs::read(&other).unwrap(), b"other");
}
