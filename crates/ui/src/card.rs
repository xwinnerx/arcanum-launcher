//! The card of a game: its cover, what is known of it, its buttons and its menu.

use egui::emath::GuiRounding as _;
use egui::epaint::RectShape;
use egui::{Align2, Area, Color32, CornerRadius, Order, Rect, Sense, StrokeKind, Ui, pos2, vec2};
use launcher_core::card::{
    Asked, Card, Copy, Deed, Game, Newer, NotAsked, NotLoaded, Store, Trouble,
};
use launcher_core::model::{Model, Msg, Over, Page, Place};
use launcher_core::words::Words;

use crate::cover::Cover;
use crate::draw::{self, Button, Hand, Icon, SMALL};
use crate::theme::{self, Accent, Weight};
use crate::{Scene, id};

pub const HIGH: f32 = 424.0;
const COVER: f32 = 239.0;
const NAME: Hand = Hand::new(Weight::Semibold, 18.0, theme::TEXT);
const ABOUT: Hand = Hand::new(Weight::Regular, 13.0, theme::MUTED).lines(19.0);

pub fn show(
    ui: &Ui,
    rect: Rect,
    at: usize,
    cover: Option<&mut Cover>,
    menu: &mut Option<(usize, Rect)>,
    scene: &mut Scene<'_>,
) {
    let (model, words) = (scene.model, scene.words);
    let game = &model.games[at];
    let accent = Accent::from(game.port.colours);
    let state = game.card();
    draw::panel(ui.painter(), rect);
    if let Some(cover) = cover {
        picture(ui, rect, &game.port.id, cover);
    }

    let inner = Rect::from_min_max(
        pos2(rect.left() + 17.0, rect.top() + 1.0 + COVER + 14.0),
        pos2(rect.right() - 17.0, rect.bottom() - 17.0),
    );
    let name = pos2(inner.left(), inner.top() + 15.0);
    draw::text(
        ui.painter(),
        name,
        Align2::LEFT_CENTER,
        &game.port.name,
        NAME,
    );
    let more = Rect::from_min_size(pos2(inner.right() - 34.0, inner.top()), vec2(34.0, 30.0));
    if draw::icon_button(ui, id(("more", at)), more, Icon::Dots, words.more) {
        *menu = match menu.take() {
            Some((open, _)) if open == at => None,
            _ => Some((at, more)),
        };
        // opened by a key, it is gone through by the keys
        if menu.is_some() && !ui.input(|i| i.pointer.any_click()) {
            ui.data_mut(|d| d.insert_temp(id("by keys"), true));
        }
    } else if let Some((_, button)) = menu.as_mut().filter(|(open, _)| *open == at) {
        // the page may have been scrolled or the window stretched
        *button = more;
    }

    if let Card::Loading(loading) | Card::Updating(loading) = state {
        let track = Rect::from_min_size(inner.min + vec2(0.0, 48.0), vec2(inner.width(), 6.0));
        ui.painter().rect_filled(track, 3, theme::LINE);
        let share = f32::from(loading.percent.min(100)) / 100.0;
        let done = track.with_max_x(track.left() + track.width() * share);
        ui.painter().rect_filled(done, 3, accent.fill);
        let text = words.loading(loading.version, loading.percent);
        let line = pos2(inner.left(), track.bottom() + 8.0);
        draw::cut(ui.painter(), line, inner.width(), &text, SMALL);
    } else {
        let about = match state {
            // no one has to buy the original for a game that is not there
            Card::NoOriginal if !game.is_not_out() => &game.port.need,
            _ => &game.port.about,
        };
        let (from, width) = (inner.min + vec2(0.0, 34.0), inner.width());
        draw::wrapped(ui.painter(), from, width, 2, about.of(model.lang), ABOUT);
    }
    status(ui, inner, at, state, accent, scene);
    buttons(ui, inner, at, state, accent, scene);
}

fn picture(ui: &Ui, card: Rect, name: &str, cover: &mut Cover) {
    let rect = Rect::from_min_size(
        card.min + vec2(1.0, 1.0),
        vec2(card.width() - 2.0, COVER - 1.0),
    )
    .round_to_pixels(ui.pixels_per_point());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let (texture, uv) = cover.texture(ui.ctx(), name, rect.size());
    let round = CornerRadius {
        nw: theme::ROUND_CARD - 1,
        ne: theme::ROUND_CARD - 1,
        sw: 0,
        se: 0,
    };
    let shape = RectShape::filled(rect, round, Color32::WHITE).with_texture(texture, uv);
    ui.painter().add(shape);
    let under = card.x_range().shrink(1.0);
    ui.painter()
        .hline(under, rect.bottom() + 0.5, theme::line());
}

/// The line under the words about the game: its version, or what is wrong.
fn status(ui: &Ui, inner: Rect, at: usize, state: Card, accent: Accent, scene: &mut Scene<'_>) {
    let game = &scene.model.games[at];
    let words = scene.words;
    let warn = SMALL.coloured(theme::WARN);
    let error = SMALL.coloured(theme::ERROR);
    let trouble = game.wrong();
    let (texts, link) = match (&trouble, state) {
        (Some(trouble), _) => {
            // the logs are attached to the form already
            let broken = matches!(trouble, Trouble::Crashed(_) | Trouble::NotStarted(_));
            let tell = match game.is_blocked() {
                true => Some((words.what_to_do, Msg::Open(Over::Protection))),
                false => broken.then_some((words.tell, Msg::Open(Over::Report))),
            };
            (vec![(told(trouble, words), error)], tell)
        }
        (None, Card::Looking) => (vec![(words.looking.to_owned(), SMALL)], None),
        (None, Card::NoOriginal) => {
            let why = match game.is_not_out() {
                true => words.not_installed,
                false => words.no_original,
            };
            (vec![(why.to_owned(), warn)], None)
        }
        // how much is loaded is told under the progress bar: here only a missing original is told of
        (None, Card::Loading(_) | Card::Updating(_)) if game.copy == Copy::Missing => {
            (vec![(words.no_original.to_owned(), warn)], None)
        }
        (None, Card::Loading(_) | Card::Updating(_)) => return,
        (None, Card::Asking) => (vec![(words.asking.to_owned(), SMALL)], None),
        (None, Card::NotInstalled | Card::Unasked) => {
            let why = match (game.newer, game.asked) {
                (Newer::ForNewerLauncher(version), _) => {
                    capital(&words.for_newer_launcher(version))
                }
                (_, Asked::No(why)) => not_asked(why, words).to_owned(),
                (Newer::Unknown, _) => words.no_list.to_owned(),
                _ => words.not_installed.to_owned(),
            };
            (vec![(why, warn)], None)
        }
        (None, Card::Installable(version)) => {
            // before the button is pressed: it may take an hour, and room on the disk
            let size = game.to_bring(version).map(|size| words.size(size));
            let text = [
                Some(words.version_only(version)),
                size,
                Some(original(game, words)),
            ];
            let text: Vec<String> = text.into_iter().flatten().collect();
            (vec![(text.join(" · "), SMALL)], None)
        }
        (None, Card::Newer(version)) => {
            let have = game.build.as_ref().map(|b| words.version_only(b.version));
            let have = format!("{} · {} ", have.unwrap_or_default(), words.out());
            let mut texts = vec![
                (have, SMALL),
                (version.to_string(), SMALL.coloured(accent.fill)),
            ];
            if let Some(size) = game.to_bring(version) {
                texts.push((format!(" · {}", words.size(size)), SMALL));
            }
            (texts, Some((words.whats_new, Msg::Go(Page::News))))
        }
        (None, _) => {
            // with a warning after it there is no room for the day
            let bare = state == Card::Unchecked || matches!(game.newer, Newer::ForNewerLauncher(_));
            let version = game.build.as_ref().map(|build| match bare {
                true => words.version_only(build.version),
                false => words.version(build),
            });
            let mut texts = vec![(version.unwrap_or_default(), SMALL)];
            if state == Card::Unchecked {
                texts.push((" · ".to_owned(), SMALL));
                texts.push((words.unchecked.to_owned(), warn));
            }
            if let Newer::ForNewerLauncher(version) = game.newer {
                texts.push((" · ".to_owned(), SMALL));
                texts.push((words.for_newer_launcher(version), warn));
            }
            (texts, None)
        }
    };
    let separator = " · ";
    let room = link.as_ref().map_or(0.0, |(name, _)| {
        draw::width(ui, separator, SMALL) + draw::width(ui, name, SMALL)
    });
    let from = inner.min + vec2(0.0, 80.0);
    let borrowed: Vec<(&str, Hand)> = texts.iter().map(|(t, h)| (t.as_str(), *h)).collect();
    let line = draw::line(ui.painter(), from, inner.width() - room, &borrowed);
    if trouble.is_some() {
        // a long one is cut off: the whole of it is told under the mouse
        ui.interact(line, id(("trouble", at)), Sense::hover())
            .on_hover_text(&texts[0].0);
    }
    if let Some((name, msg)) = link {
        let dot = draw::text(
            ui.painter(),
            line.right_top(),
            Align2::LEFT_TOP,
            separator,
            SMALL,
        );
        let (hand, hot) = (SMALL.coloured(accent.fill), accent.hot);
        let place = dot.right_top();
        if draw::link(
            ui,
            id(("status", at)),
            place,
            Align2::LEFT_TOP,
            name,
            hand,
            hot,
        ) {
            scene.say(msg);
        }
    }
}

pub(crate) fn not_asked(why: NotAsked, words: &Words) -> &'static str {
    match why {
        NotAsked::NoConnection => words.no_connection,
        NotAsked::Refused => words.no_list,
        NotAsked::NotKept(_) => words.list_not_kept,
    }
}

/// Words that stand alone and not after others.
pub(crate) fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(letters).collect()
}

fn told(trouble: &Trouble, words: &Words) -> String {
    match trouble {
        Trouble::Crashed(_) => words.crashed.to_owned(),
        Trouble::NotStarted(why) => words.not_started(*why),
        Trouble::WrongFolder(file) => words.wrong_folder(file),
        Trouble::NotLoaded(NotLoaded::Damaged) => words.damaged.to_owned(),
        Trouble::NotLoaded(NotLoaded::NoConnection) => words.connection_lost.to_owned(),
        Trouble::NotLoaded(NotLoaded::Withdrawn) => words.withdrawn.to_owned(),
        Trouble::NotLoaded(NotLoaded::Missing) => words.missing.to_owned(),
        Trouble::NotLoaded(NotLoaded::NoRoom(bytes)) => words.no_room(*bytes),
        Trouble::NotLoaded(NotLoaded::System(why)) => {
            format!("{}: {}", words.not_loaded, words.why(*why))
        }
    }
}

fn original(game: &Game, words: &Words) -> String {
    let from = match game.found() {
        Some(found) => match found.store {
            Store::Gog => "GOG".to_owned(),
            Store::Steam => "Steam".to_owned(),
            Store::Chosen => found.folder.display().to_string(),
        },
        None => String::new(),
    };
    format!("{}: {from}", words.original)
}

fn buttons(ui: &Ui, inner: Rect, at: usize, state: Card, accent: Accent, scene: &mut Scene<'_>) {
    const GAP: f32 = 10.0;
    let words = scene.words;
    let row = inner.with_min_y(inner.bottom() - theme::BUTTON);
    let off = match state {
        Card::Looking | Card::Asking => Some(words.wait),
        Card::Running => Some(words.running),
        Card::NotInstalled => Some(words.install),
        _ => None,
    };
    if let Some(name) = off {
        draw::button_off(ui, row, name);
        return;
    }
    let deeds = state.deeds();
    let half = (row.width() - GAP) / 2.0;
    let (left, right) = match (deeds.plain, deeds.main) {
        (Some(_), Some(_)) => (
            row.with_max_x(row.left() + half),
            row.with_min_x(row.right() - half),
        ),
        _ => (row, row),
    };
    for (deed, rect, kind) in [
        (deeds.plain, left, Button::Plain),
        (deeds.main, right, Button::Main(accent)),
    ] {
        let Some(deed) = deed else { continue };
        let name = match deed {
            Deed::ChooseFolder => words.choose_folder.to_owned(),
            Deed::Ask => words.ask_again.to_owned(),
            Deed::Install => words.install.to_owned(),
            Deed::Cancel => words.cancel.to_owned(),
            Deed::Play => words.play.to_owned(),
            Deed::Update(version) => words.update_to(version),
            Deed::Back(version) => words.back_to(version),
        };
        // "Play" is one button wherever it stands
        let what = match deed {
            Deed::ChooseFolder => "folder",
            Deed::Ask => "ask",
            Deed::Install => "install",
            Deed::Cancel => "cancel",
            Deed::Play => "play",
            Deed::Update(_) => "update",
            Deed::Back(_) => "back",
        };
        if draw::button(ui, id((what, at)), rect, kind, &name) {
            scene.say(Msg::Do(at, deed));
        }
    }
}

/// The menu under the button of a card.
pub fn menu(ui: &Ui, open: &mut Option<(usize, Rect)>, scene: &mut Scene<'_>) {
    const ROW: f32 = 36.0;
    let Some((at, button)) = *open else { return };
    let items = items(scene.model, at, scene.words);
    let width = (items.iter())
        .map(|(name, _)| draw::width(ui, name, draw::BODY))
        .fold(180.0, f32::max)
        + 32.0;
    let size = vec2(width, ROW * items.len() as f32 + 12.0);
    let window = ui.ctx().viewport_rect();
    let mut from = pos2(button.right() - width, button.bottom() + 6.0);
    if from.y + size.y > window.bottom() - 8.0 {
        from.y = button.top() - 6.0 - size.y;
    }
    from.x = from.x.max(window.left() + 8.0);
    let mut chosen = None;
    let area = Area::new(id("menu"))
        .order(Order::Foreground)
        .fixed_pos(from)
        .constrain(false)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::CLICK);
            let painter = ui.painter();
            painter.add(theme::menu_shadow().as_shape(rect, theme::ROUND_CARD));
            let stroke = theme::line();
            painter.rect(
                rect,
                theme::ROUND_CARD,
                theme::PANEL,
                stroke,
                StrokeKind::Inside,
            );
            for (n, (name, msg)) in items.into_iter().enumerate() {
                let from = rect.min + vec2(6.0, 6.0 + ROW * n as f32);
                let row = Rect::from_min_size(from, vec2(width - 12.0, ROW));
                let response = draw::pressable(ui, id(("item", n)), row, &name);
                if response.hovered() {
                    ui.painter()
                        .rect_filled(row, theme::ROUND_BUTTON, theme::HOVER);
                }
                let text = row.left_center() + vec2(10.0, 0.0);
                draw::text(ui.painter(), text, Align2::LEFT_CENTER, &name, draw::BODY);
                draw::focus_ring(ui, &response, row.shrink(3.0));
                if response.clicked() {
                    chosen = Some(msg);
                }
            }
        });
    let outside = ui.input(|i| {
        let pressed = i.pointer.any_pressed();
        let at = i.pointer.interact_pos();
        pressed && at.is_some_and(|p| !area.response.rect.contains(p) && !button.contains(p))
    });
    // in the first frame of the menu nothing in it can be chosen yet
    let first = id(("item", 0_usize));
    if ui.data(|d| d.get_temp::<bool>(id("by keys")).is_some()) {
        if ui.memory(|m| m.has_focus(first)) {
            ui.data_mut(|d| d.remove::<bool>(id("by keys")));
        } else {
            ui.memory_mut(|m| m.request_focus(first));
            ui.ctx().request_repaint();
        }
    }
    if outside || chosen.is_some() {
        *open = None;
    }
    if let Some(msg) = chosen {
        scene.say(msg);
    }
}

fn items(model: &Model, at: usize, words: &Words) -> Vec<(String, Msg)> {
    let game = &model.games[at];
    let mut items = Vec::new();
    if game.found().is_some() {
        items.push((
            words.original_folder.to_owned(),
            Msg::Show(Place::Original(at)),
        ));
    }
    items.push((words.saves_folder.to_owned(), Msg::Show(Place::Saves(at))));
    items.push((words.game_log.to_owned(), Msg::Show(Place::Log(at))));
    if game.can_ask() {
        items.push((words.ask.to_owned(), Msg::Do(at, Deed::Ask)));
    }
    if !game.running {
        let another = words.another_folder.to_owned();
        items.push((another, Msg::Do(at, Deed::ChooseFolder)));
        if let Some(version) = game.before().filter(|_| game.loading.is_none()) {
            items.push((words.back_to(version), Msg::Do(at, Deed::Back(version))));
        }
    }
    items
}
