//! The engine on a folder of its own: nothing here touches the files of the player or opens a window.

use std::sync::mpsc::{Receiver, channel};

use launcher_core::build::Run;
use launcher_core::port::Lang;
use launcher_core::report::Draft;

use super::*;

struct Stage {
    folder: PathBuf,
    engine: Engine,
    events: Receiver<Event>,
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Stage {
    fn new(name: &str) -> Stage {
        let folder =
            std::env::temp_dir().join(format!("launcher-engine-{}-{name}", std::process::id()));
        fs::create_dir_all(folder.join("original")).unwrap();
        fs::write(folder.join("original/game.dat"), "").unwrap();
        let mut port = Port::read(include_str!("../../../ports/arcanum/port.toml")).unwrap();
        port.original.files = vec!["game.dat".to_owned()];
        port.original.dirs = vec![];
        let (say, events) = channel();
        let home = Home::at(folder.join("home"));
        let engine = Engine::new(home, vec![port], "0.1.0".parse().unwrap(), move |event| {
            say.send(event).unwrap();
        });
        Stage {
            folder,
            engine,
            events,
        }
    }

    /// Puts a version on the disk that runs a command of the system's.
    fn install(&self, version: &str, command: &str) -> Build {
        let app = self.engine.0.home.versions("arcanum").join(version);
        fs::create_dir_all(&app).unwrap();
        let shell = std::env::var("ComSpec").unwrap();
        fs::write(app.join("game.cmd"), command).unwrap();
        let build = Build {
            version: version.parse().unwrap(),
            built: None,
            run: Run {
                exe: shell,
                args: ["/c", r".\game.cmd", "{saves}"].map(str::to_owned).to_vec(),
                env: [("ORIGINAL".to_owned(), "{original}".to_owned())].into(),
            },
        };
        fs::write(app.join("game.toml"), toml_of(&build)).unwrap();
        build
    }

    fn next(&self) -> Event {
        self.events.recv_timeout(Duration::from_secs(20)).unwrap()
    }

    fn play(&self, build: &Build) -> Event {
        let folder = self.folder.join("original");
        self.engine.run(Task::Play(0, build.clone(), folder));
        self.next()
    }
}

fn toml_of(build: &Build) -> String {
    let run = &build.run;
    format!(
        "version = \"{}\"\n[run]\nexe = '{}'\nargs = {:?}\nenv = {{ ORIGINAL = \"{{original}}\" }}\n",
        build.version, run.exe, run.args
    )
}

#[test]
fn of_two_versions_the_newer_is_played() {
    let stage = Stage::new("newer");
    stage.engine.run(Task::LookAtDisk(0));
    assert!(matches!(stage.next(), Event::Installed(0, None)));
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
    let Event::Installed(0, Some(build)) = stage.next() else {
        panic!()
    };
    assert_eq!(build, newer);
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

/// The game `cargo xtask dist` has put beside the launcher, started the way "Play" starts it, but told to draw its menu to a file.
#[test]
#[ignore = "needs dist/ and the original on this computer"]
fn the_built_game_draws_its_menu() {
    let stage = Stage::new("real");
    let port = Port::read(include_str!("../../../ports/arcanum/port.toml")).unwrap();
    let found = original::find(&port.original, None).expect("the original");
    let dist = Home::at(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist/home"));
    let (mut build, app) = newest(&dist.versions("arcanum")).expect("cargo xtask dist");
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
    // the cut falls into the name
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
