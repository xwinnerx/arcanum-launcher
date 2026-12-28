//! The window without a window: presses and letters are given to it, and what it says is looked at.

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, pos2, vec2};
use launcher_core::build::{Build, Run};
use launcher_core::card::{Asked, Copy, Deed, Found, Game, Newer, NotAsked, Store, Trouble};
use launcher_core::model::{Model, Msg, Note, Over, Own, Page, Why};
use launcher_core::port::{Lang, Port};
use launcher_core::settings::Settings;

use crate::View;

struct Window {
    ctx: Context,
    view: View,
    model: Model,
    time: f64,
    /// What stands in the window.
    texts: Vec<String>,
}

fn collect(shape: &Shape, texts: &mut Vec<String>) {
    match shape {
        Shape::Text(text) => texts.push(text.galley.text().to_owned()),
        Shape::Vec(all) => all.iter().for_each(|shape| collect(shape, texts)),
        _ => {}
    }
}

impl Window {
    fn new() -> Window {
        let port = Port::read(include_str!("../../../ports/arcanum/port.toml")).unwrap();
        let mut game = Game::new(port, vec![]);
        game.copy = Copy::Found(Found {
            folder: "C:/A".into(),
            store: Store::Gog,
        });
        game.looked = true;
        game.build = Some(Build {
            version: "0.3.0".parse().unwrap(),
            built: None,
            packs: 0,
            run: Run {
                exe: String::new(),
                args: vec![],
                env: Default::default(),
            },
        });
        let own = Own {
            version: "0.1.0".parse().unwrap(),
            newer: None,
            home: "C:/L".into(),
            exe: "C:/L/launcher.exe".into(),
            system: launcher_core::system::System::Windows,
            removes_itself: false,
            update: Default::default(),
        };
        let (model, _) = Model::new(Settings::default(), Lang::Ru, vec![game], own);
        let ctx = Context::default();
        crate::theme::Fonts::default().install(&ctx);
        crate::theme::install(&ctx);
        let mut window = Window {
            ctx,
            view: View::new(vec![]),
            model,
            time: 0.0,
            texts: vec![],
        };
        window.frame(vec![]);
        window
    }

    fn frame(&mut self, events: Vec<Event>) -> Vec<Msg> {
        // a press held for long is no click
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
            time: Some(self.time),
            events,
            ..RawInput::default()
        };
        let mut said = vec![];
        let (view, model) = (&mut self.view, &self.model);
        let mut out = self
            .ctx
            .run_ui(input, |ui| said.extend(view.show(ui, model)));
        // nobody draws them here
        out.textures_delta.clear();
        self.texts.clear();
        for shape in &out.shapes {
            collect(&shape.shape, &mut self.texts);
        }
        said
    }

    fn press(&mut self, x: f32, y: f32) -> Vec<Msg> {
        let pos = pos2(x, y);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos)]);
        let mut said = self.frame(vec![button(true)]);
        said.extend(self.frame(vec![button(false)]));
        said
    }
}

/// The middle of the button of the first card, and a place in its right half, where "Update" stands.
const PLAY: (f32, f32) = (232.0, 494.0);
const UPDATE: (f32, f32) = (330.0, 494.0);

#[test]
fn play_is_one_press() {
    let mut window = Window::new();
    let said = window.press(PLAY.0, PLAY.1);
    assert!(matches!(said[..], [Msg::Do(0, Deed::Play)]), "{said:?}");
}

#[test]
fn beside_an_update_the_old_version_is_played() {
    let mut window = Window::new();
    let newer = "0.3.1".parse().unwrap();
    window.model.games[0].newer = Newer::Out(newer);
    window.frame(vec![]);
    let said = window.press(130.0, PLAY.1);
    assert!(matches!(said[..], [Msg::Do(0, Deed::Play)]), "{said:?}");
    let said = window.press(UPDATE.0, UPDATE.1);
    assert!(
        matches!(said[..], [Msg::Do(0, Deed::Update(v))] if v == newer),
        "{said:?}"
    );
}

/// Who has no original must not buy one for a game that is not there.
#[test]
fn a_remake_that_is_not_out_is_told_of_before_the_original_is() {
    let mut window = Window::new();
    let game = &mut window.model.games[0];
    (game.copy, game.build, game.asked) = (Copy::Missing, None, Asked::Yes);
    window.frame(vec![]);
    let need = window.model.games[0].port.need.of(Lang::Ru).to_owned();
    let says = |window: &Window, text: &str| window.texts.iter().any(|it| it == text);
    let words = launcher_core::words::Words::of(Lang::Ru);
    assert!(says(&window, words.not_installed), "{:?}", window.texts);
    assert!(!says(&window, words.no_original) && !says(&window, &need));
    // the folder can be shown all the same
    let said = window.press(PLAY.0, PLAY.1);
    assert!(
        matches!(said[..], [Msg::Do(0, Deed::ChooseFolder)]),
        "{said:?}"
    );

    // it is out, or no one knows
    for (asked, newer) in [
        (Asked::Yes, Newer::Out("0.3.1".parse().unwrap())),
        (Asked::No(NotAsked::NoConnection), Newer::No),
        (Asked::Asking, Newer::No),
    ] {
        let game = &mut window.model.games[0];
        (game.asked, game.newer) = (asked, newer);
        window.frame(vec![]);
        assert!(says(&window, words.no_original) && says(&window, &need));
        assert!(!says(&window, words.not_installed));
    }
}

#[test]
fn a_running_game_has_no_button() {
    let mut window = Window::new();
    window.model.games[0].running = true;
    assert!(window.press(PLAY.0, PLAY.1).is_empty());
}

#[test]
fn what_windows_stops_leads_to_what_can_be_allowed() {
    let mut window = Window::new();
    let words = launcher_core::words::Words::of(Lang::Ru);
    let says = |window: &Window, text: &str| window.texts.iter().any(|it| it == text);
    for (why, helps) in [
        (Why::Denied, true),
        (Why::Blocked, true),
        (Why::DiskFull, false),
    ] {
        window.model.games[0].trouble = Some(Trouble::NotStarted(why));
        window.frame(vec![]);
        assert_eq!(says(&window, words.what_to_do), helps, "{why:?}");
        assert_eq!(says(&window, words.tell), !helps, "{why:?}");
    }
    window.model.games[0].trouble = None;
    window.model.over = Some(Over::Protection);
    window.frame(vec![]);
    assert!(says(&window, words.protection_folders) && says(&window, words.open_security));
}

#[test]
fn the_page_under_a_window_is_not_pressed() {
    let mut window = Window::new();
    window.model.over = Some(Over::Settings);
    let said = window.press(130.0, PLAY.1);
    assert!(matches!(said[..], [Msg::Close]), "{said:?}");
}

#[test]
fn feedback_is_written_and_handed_over() {
    let mut window = Window::new();
    window.model.over = Some(Over::Report);
    window.frame(vec![]);
    // the button is off while nothing is written
    assert!(window.press(840.0, 631.0).is_empty());
    window.press(640.0, 370.0);
    window.frame(vec![Event::Text("Пропала музыка".to_owned())]);
    let said = window.press(840.0, 631.0);
    let [Msg::Send(draft)] = &said[..] else {
        panic!("{said:?}");
    };
    assert_eq!(draft.text, "Пропала музыка");
    // not saved: the words are still there; saved: the form is empty
    window.model.note = Some(Note::NotSaved(Why::Denied));
    window.frame(vec![]);
    assert!(window.view.draft.is_told());
    window.press(840.0, 631.0);
    window.model.note = None;
    window.frame(vec![]);
    assert!(window.view.draft.is_told());
    window.model.saved += 1;
    window.frame(vec![]);
    assert!(!window.view.draft.is_told());
}

#[test]
fn feedback_that_is_on_its_way_leaves_the_form() {
    let mut window = Window::new();
    window.model.games[0].port.feedback = Some("https://x/".to_owned());
    window.model.over = Some(Over::Report);
    window.frame(vec![]);
    let words = launcher_core::words::Words::of(Lang::Ru);
    let says = |window: &Window, text: &str| window.texts.iter().any(|it| it == text);
    assert!(says(&window, words.send) && !says(&window, words.keep));
    window.press(640.0, 370.0);
    window.frame(vec![Event::Text("Пропала музыка".to_owned())]);
    let said = window.press(840.0, 631.0);
    assert!(matches!(said[..], [Msg::Send(_)]), "{said:?}");
    assert!(window.view.draft.is_told());
    // that one from before is there says nothing of this one
    window.model.note = Some(Note::Sent(1));
    window.frame(vec![]);
    assert!(window.view.draft.is_told());
    window.model.saved += 1;
    window.frame(vec![]);
    assert!(!window.view.draft.is_told());
}

#[test]
fn the_other_language_and_the_news_are_one_press_away() {
    let mut window = Window::new();
    let ctx = window.ctx.clone();
    let place = |name: &str| ctx.read_response(crate::id(name)).unwrap().rect.center();
    let (english, news) = (place("EN"), place("Новости"));
    let said = window.press(english.x, english.y);
    assert!(matches!(said[..], [Msg::Speak(Lang::En)]), "{said:?}");
    let said = window.press(news.x, news.y);
    assert!(matches!(said[..], [Msg::Go(Page::News)]), "{said:?}");
}

#[test]
fn the_menu_of_a_card_opens_and_closes() {
    let mut window = Window::new();
    let more = window
        .ctx
        .read_response(crate::id(("more", 0_usize)))
        .unwrap();
    let at = more.rect.center();
    assert!(window.press(at.x, at.y).is_empty());
    window.frame(vec![]);
    assert!(window.view.menu.is_some());
    // the last line of it, pressed just under "Play"
    let said = window.press(at.x - 60.0, at.y + 153.0);
    assert!(
        matches!(said[..], [Msg::Do(0, Deed::ChooseFolder)]),
        "{said:?}"
    );
    assert!(window.view.menu.is_none());
    window.press(at.x, at.y);
    window.press(at.x, at.y);
    assert!(window.view.menu.is_none());
}

#[test]
fn the_whole_of_a_field_is_pressed_and_written_in() {
    let mut window = Window::new();
    window.model.over = Some(Over::Report);
    window.frame(vec![]);
    let write = |window: &mut Window, text: &str| {
        window.frame(vec![Event::Text(text.to_owned())]);
    };
    // at once, without a press
    write(&mut window, "а");
    // the edges of the big field, then of the small one
    for (x, y, text) in [
        (640.0, 337.0, "б"),
        (370.0, 370.0, "в"),
        (640.0, 411.0, "г"),
    ] {
        window.press(x, y);
        write(&mut window, text);
    }
    assert_eq!(
        window.view.draft.text.chars().count(),
        4,
        "{:?}",
        window.view.draft.text
    );
    for (y, text) in [(450.0, "1"), (482.0, "2")] {
        window.press(640.0, y);
        write(&mut window, text);
    }
    assert_eq!(window.view.draft.contact.len(), 2);
}

fn key(key: egui::Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn tab_comes_to_play_before_it_comes_to_close() {
    let mut window = Window::new();
    let mut way = vec![];
    for _ in 0..16 {
        window.frame(vec![key(egui::Key::Tab)]);
        way.extend(window.ctx.memory(|m| m.focused()));
    }
    let place = |id| way.iter().position(|on| *on == id).expect("is reached");
    let close = place(crate::id(("window", 2_usize)));
    assert!(place(crate::id(("play", 0_usize))) < close);
    assert!(place(crate::id("feedback")) < close);
}

#[test]
fn a_menu_opened_by_a_key_is_gone_through_by_the_keys() {
    let mut window = Window::new();
    let more = crate::id(("more", 0_usize));
    window.ctx.memory_mut(|m| m.request_focus(more));
    window.frame(vec![]);
    window.frame(vec![key(egui::Key::Enter)]);
    window.frame(vec![]);
    let on = |window: &Window| window.ctx.memory(|m| m.focused());
    assert_eq!(on(&window), Some(crate::id(("item", 0_usize))));
    window.frame(vec![key(egui::Key::Escape)]);
    window.frame(vec![]);
    assert!(window.view.menu.is_none());
    assert_eq!(on(&window), Some(more));
}

#[test]
fn a_message_goes_before_the_form_it_lies_on() {
    let mut window = Window::new();
    window.model.over = Some(Over::Settings);
    window.model.note = Some(Note::NoLog);
    let said = window.frame(vec![key(egui::Key::Escape)]);
    assert!(matches!(said[..], [Msg::Forget]), "{said:?}");
}

#[test]
fn a_crash_leads_to_feedback() {
    let mut window = Window::new();
    window.model.games[0].trouble = Some(Trouble::Crashed(None));
    window.frame(vec![]);
    let link = window.ctx.read_response(crate::id(("status", 0_usize)));
    let at = link.unwrap().rect.center();
    let said = window.press(at.x, at.y);
    assert!(matches!(said[..], [Msg::Open(Over::Report)]), "{said:?}");
}

#[test]
fn tab_stops_only_where_something_is_pressed() {
    let mut window = Window::new();
    window.model.over = Some(Over::Settings);
    window.frame(vec![]);
    for _ in 0..40 {
        window.frame(vec![key(egui::Key::Tab)]);
        let on = window.ctx.memory(|m| m.focused());
        for silent in ["bar", "veil", "form"] {
            assert_ne!(on, Some(crate::id(silent)), "{silent}");
        }
        for edge in 0..8_usize {
            assert_ne!(on, Some(crate::id(("edge", edge))));
        }
    }
}

#[test]
fn the_window_that_installs_says_what_is_pressed() {
    use launcher_core::setup::{Setup, Stage, Step, What};
    let mut window = Window::new();
    window.model.setup = Some(Setup {
        what: What::Install(None),
        ticked: true,
        left: launcher_core::setup::Left::Other,
        stage: Stage::Asking,
    });
    window.frame(vec![]);
    // the one button lies along the bottom of the window, the box to tick over it
    let said = window.press(640.0, 800.0 - 48.0);
    assert!(matches!(said[..], [Msg::Setup(Step::Install)]), "{said:?}");
    let said = window.press(37.0, 800.0 - 28.0 - 40.0 - 26.0);
    assert!(matches!(said[..], [Msg::Tick(false)]), "{said:?}");
    // while it works there is nothing to press
    window.model.setup.as_mut().unwrap().stage = Stage::Working;
    window.frame(vec![]);
    assert!(window.press(640.0, 800.0 - 48.0).is_empty());
}

#[test]
fn the_launcher_is_updated_from_the_bar() {
    let mut window = Window::new();
    let find = |window: &mut Window| {
        let mut said = vec![];
        // along the bar, wherever the button stands
        for x in (700..1140).step_by(10) {
            said.extend(window.press(x as f32, 36.0));
        }
        said.iter().any(|msg| matches!(msg, Msg::UpdateOwn))
    };
    assert!(!find(&mut window));
    window.model.own.newer = Some("0.2.0".parse().unwrap());
    assert!(find(&mut window));
    window.model.own.update = launcher_core::model::Update::Loading(40);
    assert!(!find(&mut window), "it is on its way already");
}

#[test]
fn a_letter_in_a_closed_form_is_not_forgotten() {
    let mut window = Window::new();
    assert!(!window.view.has_letter());
    window.model.over = Some(Over::Report);
    window.frame(vec![]);
    window.frame(vec![]);
    window.frame(vec![Event::Text("Пропала музыка".to_owned())]);
    window.model.over = None;
    window.frame(vec![]);
    assert!(window.view.has_letter());
}
