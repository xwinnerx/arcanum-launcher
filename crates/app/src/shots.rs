//! The frames of the launcher without a window, the states of the card in both languages: for checking by eye and against the approved
//! pictures. What stands in them is made up here; nothing of the player's is read.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use egui::{ColorImage, Event, RawInput, Rect, Shape, Vec2, ViewportInfo, pos2, vec2};
use launcher_core::build::{Build, Run, Version};
use launcher_core::card::{
    Asked, Copy, Found, Game, Listed, Loading, Newer, NotAsked, NotLoaded, Store, Trouble,
};
use launcher_core::model::{Attached, Busy, Model, Note, Over, Own, Page, Update, Why};
use launcher_core::port::Lang;
use launcher_core::release::{Release, Releases};
use launcher_core::report::{Draft, NotSent};
use launcher_core::settings::Settings;
use launcher_core::setup::{Left, Setup, Stage, What};
use launcher_core::system::System;
use launcher_platform::HERE;
use launcher_ui::{View, theme};

use crate::{Done, launcher, ports, raster};

const SCALE: f32 = 2.0;
const WIDE: Vec2 = Vec2::new(theme::WINDOW[0], theme::WINDOW[1]);
const SMALL: Vec2 = Vec2::new(theme::WINDOW_MIN[0], theme::WINDOW_MIN[1]);

/// What a frame changes in the state and the window.
type Set = fn(&mut Model, &mut View);

/// One frame: how the state and the window differ from a game that is ready to be played.
struct Shot {
    name: &'static str,
    size: Vec2,
    lang: Lang,
    set: Set,
    mouse: Option<egui::Pos2>,
}

const fn shot(name: &'static str, set: Set) -> Shot {
    Shot {
        name,
        size: WIDE,
        lang: Lang::Ru,
        set,
        mouse: None,
    }
}

impl Shot {
    const fn en(self) -> Shot {
        Shot {
            lang: Lang::En,
            ..self
        }
    }

    const fn sized(self, size: Vec2) -> Shot {
        Shot { size, ..self }
    }

    const fn under(self, x: f32, y: f32) -> Shot {
        Shot {
            mouse: Some(pos2(x, y)),
            ..self
        }
    }
}

fn game(model: &mut Model) -> &mut Game {
    &mut model.games[0]
}

/// A newer version is to be had, and it is a large one.
fn out(model: &mut Model) {
    let version = version("0.3.1");
    let release = Release {
        version,
        built: None,
        archive: "arcanum-0.3.1.zip".to_owned(),
        size: 3_640_205_836,
        sha256: String::new(),
        unpacked: None,
        launcher: None,
        news: None,
        packs: vec![],
    };
    let game = game(model);
    game.listed = Listed::List(Releases { all: vec![release] });
    game.newer = Newer::Out(version);
}

/// The player went back from the newer version: it is on the disk.
fn gone_back(model: &mut Model) {
    out(model);
    let game = game(model);
    let newer = game.builds.first().cloned().map(|build| Build {
        version: version("0.3.1"),
        ..build
    });
    game.builds.extend(newer);
}

fn version(text: &str) -> Version {
    text.parse().expect("written here")
}

fn kept() -> Note {
    Note::NotSent("reports/0001".into(), NotSent::NoConnection)
}

fn form(model: &mut Model, view: &mut View) {
    model.over = Some(Over::Report);
    model.attached = Attached {
        log: Some(12_000),
        save: Some(("Таррант, утро".to_owned(), 1_468_000)),
    };
    let text = match model.lang {
        Lang::Ru => "После загрузки сохранения пропала музыка. Помогает только перезапуск игры.",
        Lang::En => "After loading a save the music is gone. Only restarting the game helps.",
    };
    view.draft(Draft {
        text: text.to_owned(),
        ..Draft::default()
    });
}

/// The card in all its states, one after another: they make a sheet too.
const STATES: &[(&str, Set)] = &[
    ("looking", |m, _| game(m).copy = Copy::Looking),
    ("no_original", |m, _| game(m).copy = Copy::Missing),
    ("not_out_and_no_original", |m, _| {
        game(m).copy = Copy::Missing;
        game(m).build = None;
    }),
    ("not_here", |m, _| game(m).build = None),
    ("asking", |m, _| {
        game(m).build = None;
        game(m).asked = Asked::Asking;
    }),
    ("no_connection", |m, _| {
        game(m).build = None;
        game(m).asked = Asked::No(NotAsked::NoConnection);
    }),
    ("install", |m, _| {
        game(m).build = None;
        out(m);
    }),
    ("loading", |m, _| {
        let version = version("0.3.1");
        game(m).build = None;
        game(m).loading = Some(Loading {
            version,
            percent: 45,
        });
    }),
    ("ready", |_, _| ()),
    ("newer", |m, _| out(m)),
    ("unchecked", |m, _| game(m).newer = Newer::Unknown),
    ("running", |m, _| game(m).running = true),
    ("crashed", |m, _| {
        game(m).trouble = Some(Trouble::Crashed(Some(101)))
    }),
    ("not_started", |m, _| {
        game(m).trouble = Some(Trouble::NotStarted(Why::Denied));
    }),
    ("not_started_busy", |m, _| {
        game(m).trouble = Some(Trouble::NotStarted(Why::Busy));
    }),
    ("not_started_gone", |m, _| {
        game(m).trouble = Some(Trouble::NotStarted(Why::Gone));
    }),
    ("not_started_other", |m, _| {
        game(m).trouble = Some(Trouble::NotStarted(Why::Other(Some(1392))));
    }),
    ("updating", |m, _| {
        game(m).loading = Some(Loading {
            version: version("0.3.1"),
            percent: 45,
        });
    }),
    ("wrong_folder", |m, _| {
        game(m).copy = Copy::Missing;
        game(m).trouble = Some(Trouble::WrongFolder("modules/Arcanum.dat".to_owned()));
    }),
    ("not_loaded", |m, _| {
        out(m);
        game(m).trouble = Some(Trouble::NotLoaded(NotLoaded::Damaged));
    }),
    ("connection_lost", |m, _| {
        out(m);
        game(m).trouble = Some(Trouble::NotLoaded(NotLoaded::NoConnection));
    }),
    ("disk_full", |m, _| {
        out(m);
        game(m).trouble = Some(Trouble::NotLoaded(NotLoaded::System(Why::DiskFull)));
    }),
    ("no_room", |m, _| {
        game(m).build = None;
        out(m);
        game(m).trouble = Some(Trouble::NotLoaded(NotLoaded::NoRoom(8_740_000_000)));
    }),
    ("blocked", |m, _| {
        game(m).trouble = Some(Trouble::NotStarted(Why::Blocked));
    }),
    ("files_gone", |m, _| {
        game(m).build = None;
        out(m);
        game(m).trouble = Some(Trouble::NotLoaded(NotLoaded::Missing));
    }),
    ("for_newer_launcher", |m, _| {
        game(m).newer = Newer::ForNewerLauncher(version("0.4.0"));
    }),
    ("updating_after_a_crash", |m, _| {
        game(m).loading = Some(Loading {
            version: version("0.3.1"),
            percent: 45,
        });
        game(m).trouble = Some(Trouble::Crashed(Some(101)));
    }),
    ("loading_without_the_original", |m, _| {
        game(m).copy = Copy::Missing;
        game(m).build = None;
        game(m).loading = Some(Loading {
            version: version("0.3.1"),
            percent: 45,
        });
    }),
    ("no_list", |m, _| {
        game(m).build = None;
        game(m).newer = Newer::Unknown;
    }),
    ("not_here_for_newer_launcher", |m, _| {
        game(m).build = None;
        game(m).newer = Newer::ForNewerLauncher(version("0.4.0"));
    }),
];

const SHOTS: &[Shot] = &[
    shot("main", |_, _| ()),
    shot("main_en", |_, _| ()).en(),
    shot("main_16x9", |_, _| ()).sized(vec2(1280.0, 720.0)),
    shot("main_small", |_, _| ()).sized(SMALL),
    shot("main_small_en", |_, _| ()).sized(SMALL).en(),
    shot("main_big", |_, _| ()).sized(vec2(1472.0, 880.0)),
    shot("main_play", |_, _| ()).under(230.0, 492.0),
    shot("update", |m, _| {
        out(m);
        m.own.newer = Some(version("0.2.0"));
    }),
    shot("update_small_en", |m, _| {
        out(m);
        m.own.newer = Some(version("0.2.0"));
    })
    .sized(SMALL)
    .en(),
    shot("own_loading", |m, _| {
        m.own.newer = Some(version("0.2.0"));
        m.own.update = Update::Loading(42);
    }),
    shot("own_waits_small_en", |m, _| {
        m.own.newer = Some(version("0.2.0"));
        m.note = Some(Note::OwnWaits(Busy::Installing));
    })
    .sized(SMALL)
    .en(),
    shot("own_waits_small", |m, _| {
        m.own.newer = Some(version("0.2.0"));
        m.note = Some(Note::OwnWaits(Busy::Installing));
    })
    .sized(SMALL),
    shot("own_damaged", |m, _| {
        m.own.newer = Some(version("0.2.0"));
        m.note = Some(Note::OwnNotLoaded(NotLoaded::Damaged));
    }),
    shot("own_no_connection_small", |m, _| {
        m.own.newer = Some(version("0.2.0"));
        m.note = Some(Note::OwnNotLoaded(NotLoaded::NoConnection));
    })
    .sized(SMALL),
    shot("own_no_connection_small_en", |m, _| {
        m.own.newer = Some(version("0.2.0"));
        m.note = Some(Note::OwnNotLoaded(NotLoaded::NoConnection));
    })
    .sized(SMALL)
    .en(),
    shot("nothing_new", |m, _| m.note = Some(Note::NothingNew)),
    shot("list_not_kept_small", |m, _| {
        game(m).build = None;
        let why = NotAsked::NotKept(Why::DiskFull);
        game(m).asked = Asked::No(why);
        m.note = Some(Note::NotAsked(why));
    })
    .sized(SMALL),
    shot("out_small_en", |m, _| {
        game(m).build = None;
        out(m);
        m.note = Some(Note::Out(version("0.3.1")));
    })
    .sized(SMALL)
    .en(),
    shot("own_updated", |m, _| {
        m.note = Some(Note::Updated(version("0.2.0")))
    }),
    shot("menu", |m, v| {
        with_before(m);
        v.open_menu(0);
    }),
    shot("back", |m, _| {
        gone_back(m);
        m.note = Some(Note::Back(version("0.3.0"), 0));
    }),
    shot("back_small_en", |m, _| {
        gone_back(m);
        m.note = Some(Note::Back(version("0.3.0"), 0));
    })
    .sized(SMALL)
    .en(),
    shot("news", |m, _| m.page = Page::News),
    shot("news_small_en", |m, _| m.page = Page::News)
        .sized(SMALL)
        .en(),
    shot("thanks", |m, _| m.page = Page::Thanks),
    shot("thanks_en", |m, _| m.page = Page::Thanks).en(),
    shot("feedback", form),
    shot("feedback_small_en", form).sized(SMALL).en(),
    shot("feedback_empty", |m, _| m.over = Some(Over::Report)),
    shot("feedback_only_saved", |m, v| {
        game(m).port.feedback = None;
        form(m, v);
    }),
    shot("feedback_large_save", |m, v| {
        form(m, v);
        m.attached.save = Some(("Таррант, утро".to_owned(), 9_800_000));
    })
    .sized(SMALL),
    shot("sent", |m, _| m.note = Some(Note::Sent(27))),
    shot("not_sent_small", |m, _| m.note = Some(kept())).sized(SMALL),
    shot("not_sent_small_en", |m, _| m.note = Some(kept()))
        .sized(SMALL)
        .en(),
    shot("protection", |m, _| m.over = Some(Over::Protection)),
    shot("protection_small_en", |m, _| {
        m.over = Some(Over::Protection)
    })
    .sized(SMALL)
    .en(),
    shot("not_kept", |m, _| m.note = Some(Note::NotKept(Why::Denied))),
    shot("settings", |m, _| m.over = Some(Over::Settings)),
    shot("settings_en", |m, _| m.over = Some(Over::Settings)).en(),
    shot("settings_wrong", |m, _| {
        m.over = Some(Over::Settings);
        game(m).trouble = Some(Trouble::WrongFolder("arcanum1.dat".to_owned()));
    }),
    shot("saved", |m, _| {
        m.note = Some(Note::Saved("reports/0001".into()))
    }),
    shot("not_shown", |m, _| m.note = Some(Note::NotShown(Why::Gone))),
    shot("feedback_not_shown", |m, v| {
        form(m, v);
        m.note = Some(Note::NotShown(Why::Gone));
    })
    .sized(SMALL),
];

/// The windows that install and remove the launcher, one after another.
fn setups() -> Vec<Setup> {
    let own = launcher::version();
    let [older, newer] = ["0.0.9", "9.0.0"].map(version);
    let asking = [None, Some(older), Some(own), Some(newer)];
    let asking = asking.map(|have| (What::Install(have), Stage::Asking));
    let rest = [
        (What::Install(None), Stage::Working),
        (What::Install(None), Stage::Done(None)),
        (What::Install(None), Stage::Done(Some(Why::Denied))),
        (What::Install(None), Stage::Failed(Why::DiskFull)),
        (What::Install(Some(own)), Stage::NotBrought(Why::DiskFull)),
        (What::Update, Stage::Working),
        (What::Update, Stage::Failed(Why::Busy)),
        (What::Remove, Stage::Asking),
        (What::Remove, Stage::Failed(Why::Busy)),
        (What::Remove, Stage::Working),
        (What::Remove, Stage::Done(None)),
    ];
    let all = asking.into_iter().chain(rest);
    let all = all.map(|(what, stage)| Setup {
        what,
        // the saves stay unless the player says otherwise
        ticked: what != What::Remove,
        left: Left::Saves,
        stage,
    });
    let removed = |ticked, left, stage| Setup {
        what: What::Remove,
        ticked,
        left,
        stage,
    };
    let with_saves = [
        removed(true, Left::Nothing, Stage::Asking),
        removed(true, Left::Nothing, Stage::Done(None)),
        removed(true, Left::Other, Stage::Done(None)),
    ];
    all.chain(with_saves).collect()
}

pub fn write(folder: &Path) -> Done {
    std::fs::create_dir_all(folder)?;
    let (games, covers) = ports::all()?;
    let stage = |set: Set, lang| {
        let mut model = ready(games.clone(), lang);
        let mut view = View::new(covers.clone());
        set(&mut model, &mut view);
        (model, view)
    };
    let cut = Mutex::new(BTreeSet::new());
    let taken = |name: &str, model: &Model, view: &mut View, size, mouse| {
        let (frame, texts) = taken(model, view, size, mouse);
        let mut cut = cut.lock().unwrap_or_else(PoisonError::into_inner);
        cut.extend((texts.into_iter()).map(|text| format!("{name}: {text}")));
        frame
    };
    let picture = |shot: &Shot| {
        let (model, mut view) = stage(shot.set, shot.lang);
        let frame = taken(shot.name, &model, &mut view, shot.size, shot.mouse);
        raster::write(&frame, &folder.join(format!("{}.png", shot.name)))
    };
    let states = |name: &str, lang| {
        let cards: Vec<ColorImage> = (STATES.iter())
            .map(|(_, set)| {
                let (model, mut view) = stage(*set, lang);
                card_of(&taken(name, &model, &mut view, WIDE, None))
            })
            .collect();
        raster::write(&sheet(&cards, 4), &folder.join(format!("{name}.png")))
    };
    let installing = |name: &str, lang| {
        let windows: Vec<ColorImage> = (setups().into_iter())
            .map(|setup| {
                let (mut model, mut view) = stage(|_, _| (), lang);
                model.setup = Some(setup);
                taken(name, &model, &mut view, Vec2::from(theme::SETUP), None)
            })
            .collect();
        raster::write(&sheet(&windows, 4), &folder.join(format!("{name}.png")))
    };
    // the single frames in so many threads, beside the four of the sheets: whoever else works on this computer goes on working
    const TOGETHER: usize = 6;
    std::thread::scope(|scope| {
        let mut parts = vec![
            scope.spawn(|| states("states", Lang::Ru)),
            scope.spawn(|| states("states_en", Lang::En)),
            scope.spawn(|| installing("setup", Lang::Ru)),
            scope.spawn(|| installing("setup_en", Lang::En)),
        ];
        let picture = &picture;
        for part in SHOTS.chunks(SHOTS.len().div_ceil(TOGETHER)) {
            parts.push(scope.spawn(move || part.iter().try_for_each(picture)));
        }
        (parts.into_iter()).try_for_each(|part| part.join().expect("a frame is drawn"))
    })?;
    // `cargo xtask shots` looks into it: an error here would open a window
    let cut = cut.into_inner().unwrap_or_else(PoisonError::into_inner);
    let all: Vec<String> = cut.into_iter().collect();
    Ok(std::fs::write(folder.join("cut.txt"), all.join("\n"))?)
}

/// The texts of a frame whose end was cut off.
fn cut_off(shape: &Shape, texts: &mut Vec<String>) {
    match shape {
        Shape::Vec(all) => all.iter().for_each(|shape| cut_off(shape, texts)),
        Shape::Text(text) if text.galley.elided => texts.push(text.galley.text().to_owned()),
        _ => {}
    }
}

/// Arcanum bought on GOG, version 0.3.0 on the disk.
fn ready(mut games: Vec<Game>, lang: Lang) -> Model {
    let game = &mut games[0];
    game.copy = Copy::Found(Found {
        folder: r"C:\GOG Games\Arcanum".into(),
        store: Store::Gog,
    });
    game.looked = true;
    game.asked = Asked::Yes;
    game.builds = vec![build("0.3.0")];
    game.build = Some(build("0.3.0"));
    let own = Own {
        version: launcher::version(),
        newer: None,
        home: r"C:\Launcher\home".into(),
        exe: r"C:\Launcher\launcher.exe".into(),
        system: HERE,
        removes_itself: HERE != System::Windows,
        update: Update::No,
    };
    Model::new(Settings::default(), lang, games, own).0
}

fn build(number: &str) -> Build {
    Build {
        version: version(number),
        built: Some("2026-12-27".to_owned()),
        packs: 0,
        run: Run {
            exe: String::new(),
            args: vec![],
            env: Default::default(),
        },
    }
}

/// The version before is still on the disk.
fn with_before(model: &mut Model) {
    game(model).builds.push(build("0.2.0"));
}

/// A frame, and what of its texts had no room.
fn taken(
    model: &Model,
    view: &mut View,
    size: Vec2,
    mouse: Option<egui::Pos2>,
) -> (ColorImage, Vec<String>) {
    let ctx = egui::Context::default();
    launcher::dress(&ctx);
    let mut textures = raster::Textures::default();
    // the first passes find out the sizes and what the mouse is over; the picture is of the fourth
    for time in 0.. {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
            time: Some(f64::from(time)),
            events: mouse.map(Event::PointerMoved).into_iter().collect(),
            ..RawInput::default()
        };
        let info = ViewportInfo {
            native_pixels_per_point: Some(SCALE),
            ..ViewportInfo::default()
        };
        input.viewports.insert(input.viewport_id, info);
        let out = ctx.run_ui(input, |ui| drop(view.show(ui, model)));
        textures.take(out.textures_delta);
        if time == 3 {
            let mut texts = vec![];
            for clipped in &out.shapes {
                cut_off(&clipped.shape, &mut texts);
            }
            let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
            let dots = (size * SCALE).round();
            let dots = [dots.x as usize, dots.y as usize];
            return (raster::draw(dots, SCALE, &shapes, &textures), texts);
        }
    }
    unreachable!("the loop ends by itself")
}

/// The first card of a frame of the usual size.
fn card_of(frame: &ColorImage) -> ColorImage {
    let [left, top, wide, high] = [40, 108, 384, 424].map(|n: usize| n * SCALE as usize);
    let rows = (top..top + high).flat_map(|y| &frame.pixels()[y * frame.width() + left..][..wide]);
    ColorImage::new([wide, high], rows.copied().collect())
}

/// Pictures of one size put side by side.
fn sheet(pictures: &[ColorImage], columns: usize) -> ColorImage {
    const GAP: usize = 40;
    let [w, h] = pictures[0].resolution();
    let rows = pictures.len().div_ceil(columns);
    let size = [columns * (w + GAP) + GAP, rows * (h + GAP) + GAP];
    let mut whole = ColorImage::new(size, vec![theme::BG; size[0] * size[1]]);
    for (at, picture) in pictures.iter().enumerate() {
        let (left, top) = (
            GAP + at % columns * (w + GAP),
            GAP + at / columns * (h + GAP),
        );
        for (y, row) in picture.pixels().chunks_exact(w).enumerate() {
            let from = (top + y) * size[0] + left;
            whole.pixels_mut()[from..from + w].copy_from_slice(row);
        }
    }
    whole
}
