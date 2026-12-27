//! The frames of the launcher without a window, the states of the card in both languages: for checking by eye and against the approved
//! pictures. What stands in them is made up here; nothing of the player's is read.

use std::path::Path;

use egui::{ColorImage, Event, RawInput, Rect, Vec2, ViewportInfo, pos2, vec2};
use launcher_core::build::{Build, Run, Version};
use launcher_core::card::{Copy, Found, Game, Loading, Newer, Store, Trouble};
use launcher_core::model::{Attached, Model, Note, Over, Own, Page, Why};
use launcher_core::port::Lang;
use launcher_core::report::Draft;
use launcher_core::settings::Settings;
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

fn version(text: &str) -> Version {
    text.parse().expect("written here")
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
    ("not_here", |m, _| {
        game(m).build = None;
        m.loads = false;
    }),
    ("install", |m, _| game(m).build = None),
    ("loading", |m, _| {
        let version = version("0.3.1");
        game(m).build = None;
        game(m).loading = Some(Loading {
            version,
            percent: 45,
        });
    }),
    ("ready", |_, _| ()),
    ("newer", |m, _| game(m).newer = Newer::Out(version("0.3.1"))),
    ("unchecked", |m, _| game(m).newer = Newer::Unknown),
    ("running", |m, _| game(m).running = true),
    ("crashed", |m, _| {
        game(m).trouble = Some(Trouble::Crashed(Some(101)))
    }),
    ("not_started", |m, _| {
        game(m).trouble = Some(Trouble::NotStarted(Why::Denied));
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
        game(m).newer = Newer::Out(version("0.3.1"));
        game(m).trouble = Some(Trouble::NotLoaded);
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
        game(m).newer = Newer::Out(version("0.3.1"));
        m.own.newer = Some(version("0.2.0"));
    }),
    shot("update_small_en", |m, _| {
        game(m).newer = Newer::Out(version("0.3.1"));
        m.own.newer = Some(version("0.2.0"));
    })
    .sized(SMALL)
    .en(),
    shot("menu", |_, v| v.open_menu(0)),
    shot("news", |m, _| m.page = Page::News),
    shot("news_small_en", |m, _| m.page = Page::News)
        .sized(SMALL)
        .en(),
    shot("thanks", |m, _| m.page = Page::Thanks),
    shot("thanks_en", |m, _| m.page = Page::Thanks).en(),
    shot("feedback", form),
    shot("feedback_small_en", form).sized(SMALL).en(),
    shot("feedback_empty", |m, _| m.over = Some(Over::Report)),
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

pub fn write(folder: &Path) -> Done {
    std::fs::create_dir_all(folder)?;
    let (games, covers) = ports::all()?;
    let stage = |set: Set, lang| {
        let mut model = ready(games.clone(), lang);
        let mut view = View::new(covers.clone());
        set(&mut model, &mut view);
        (model, view)
    };
    let picture = |shot: &Shot| {
        let (model, mut view) = stage(shot.set, shot.lang);
        let frame = taken(&model, &mut view, shot.size, shot.mouse);
        raster::write(&frame, &folder.join(format!("{}.png", shot.name)))
    };
    let states = |name: &str, lang| {
        let cards: Vec<ColorImage> = (STATES.iter())
            .map(|(_, set)| {
                let (model, mut view) = stage(*set, lang);
                card_of(&taken(&model, &mut view, WIDE, None))
            })
            .collect();
        raster::write(&sheet(&cards, 4), &folder.join(format!("{name}.png")))
    };
    // a few at a time: whoever else works on this computer goes on working
    const TOGETHER: usize = 6;
    std::thread::scope(|scope| {
        let mut parts = vec![
            scope.spawn(|| states("states", Lang::Ru)),
            scope.spawn(|| states("states_en", Lang::En)),
        ];
        let picture = &picture;
        for part in SHOTS.chunks(SHOTS.len().div_ceil(TOGETHER)) {
            parts.push(scope.spawn(move || part.iter().try_for_each(picture)));
        }
        (parts.into_iter()).try_for_each(|part| part.join().expect("a frame is drawn"))
    })?;
    Ok(())
}

/// Arcanum bought on GOG, version 0.3.0 on the disk.
fn ready(mut games: Vec<Game>, lang: Lang) -> Model {
    let game = &mut games[0];
    game.copy = Copy::Found(Found {
        folder: r"C:\GOG Games\Arcanum".into(),
        store: Store::Gog,
    });
    game.looked = true;
    game.build = Some(Build {
        version: version("0.3.0"),
        built: None,
        run: Run {
            exe: String::new(),
            args: vec![],
            env: Default::default(),
        },
    });
    let own = Own {
        version: launcher::version(),
        newer: None,
        home: r"C:\Launcher\home".into(),
    };
    let (mut model, _) = Model::new(Settings::default(), lang, games, own);
    model.loads = true;
    model
}

fn taken(model: &Model, view: &mut View, size: Vec2, mouse: Option<egui::Pos2>) -> ColorImage {
    let ctx = egui::Context::default();
    launcher::dress(&ctx);
    let mut textures = raster::Textures::default();
    // the first pass finds out the sizes, the second knows what the mouse is over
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
            let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
            let dots = (size * SCALE).round();
            return raster::draw(
                [dots.x as usize, dots.y as usize],
                SCALE,
                &shapes,
                &textures,
            );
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
