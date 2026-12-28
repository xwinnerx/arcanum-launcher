//! What opens over a page: the form of feedback, the settings, the line that says what came of a deed.

use egui::text::LayoutJob;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, Frame, Margin, Rect, Sense, Stroke, StrokeKind,
    TextEdit, Ui, UiBuilder, Vec2, pos2, vec2,
};
use launcher_core::card::{Deed, NotAsked, NotLoaded, Trouble};
use launcher_core::model::{Busy, Msg, Note, Over, Page, Place, Why};
use launcher_core::report::{Draft, Kind, NotSent, SAVE_MOST};
use launcher_core::system::System;

use crate::card::capital;
use crate::draw::{self, BODY, Button, HEADING, Hand, SMALL};
use crate::theme::{self, ACCENT, Weight};
use crate::{Scene, id};

/// Pressed by the mouse, passed by with Tab: there is nothing to press there for the keyboard.
const PRESSED: Sense = Sense::CLICK.union(Sense::DRAG);
const FORM: f32 = 600.0;
const PAD: f32 = 25.0;
const HIGH: f32 = 36.0;
const FIELD: Hand = Hand::new(Weight::Bold, 12.0, theme::MUTED);

/// The window over the page; true when the form was handed over.
pub fn show(
    ui: &mut Ui,
    below: Rect,
    over: Over,
    draft: &mut Draft,
    scene: &mut Scene<'_>,
) -> bool {
    ui.painter().rect_filled(below, 0, theme::VEIL);
    let veil = ui.interact(below, id("veil"), PRESSED);
    let high = match over {
        Over::Report => 478.0,
        Over::Settings => {
            let more = usize::from(scene.model.own.removes_itself);
            204.0 + 58.0 * (scene.model.games.len() + more) as f32
        }
        Over::Protection => 420.0,
    };
    let rect = Rect::from_center_size(below.center(), vec2(FORM, high));
    ui.painter()
        .add(theme::shadow().as_shape(rect, theme::ROUND_CARD));
    draw::panel(ui.painter(), rect);
    // a press on the window itself is not one beside it
    ui.interact(rect, id("form"), PRESSED);
    if veil.clicked() {
        scene.say(Msg::Close);
    }
    let inner = rect.shrink2(vec2(PAD, 19.0));
    match over {
        Over::Report => report(ui, inner, draft, scene),
        Over::Settings => {
            settings(ui, inner, scene);
            false
        }
        Over::Protection => {
            protection(ui, inner, scene);
            false
        }
    }
}

fn report(ui: &mut Ui, inner: Rect, draft: &mut Draft, scene: &mut Scene<'_>) -> bool {
    let words = scene.words;
    let painter = ui.painter().clone();
    draw::text(
        &painter,
        inner.min,
        Align2::LEFT_TOP,
        words.feedback,
        HEADING,
    );
    let note = inner.min + vec2(0.0, 30.0);
    let (goes, name) = match scene.model.sends() {
        true => (words.feedback_goes, words.send),
        false => (words.feedback_note, words.keep),
    };
    draw::cut(&painter, note, inner.width(), goes, SMALL);
    kinds(ui, inner.min + vec2(0.0, 60.0), draft, scene);

    let mut y = inner.top() + 105.0;
    draw::text(
        &painter,
        pos2(inner.left(), y),
        Align2::LEFT_TOP,
        draft.kind.question(words),
        FIELD,
    );
    y += 21.0;
    let area = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 80.0));
    field(ui, area, "told", &mut draft.text, "", true);
    y = area.bottom() + 12.0;
    draw::text(
        &painter,
        pos2(inner.left(), y),
        Align2::LEFT_TOP,
        words.contact,
        FIELD,
    );
    y += 21.0;
    let line = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 38.0));
    field(
        ui,
        line,
        "contact",
        &mut draft.contact,
        words.contact_hint,
        false,
    );

    y = line.bottom() + 12.0;
    draw::text(
        &painter,
        pos2(inner.left(), y),
        Align2::LEFT_TOP,
        words.attach,
        FIELD,
    );
    y += 21.0;
    y = attached(ui, inner, y, draft, scene);
    if scene.model.attached.log.is_some() {
        draw::cut(
            &painter,
            pos2(inner.left(), y + 2.0),
            inner.width(),
            words.anonymous,
            SMALL,
        );
    }

    let row = inner.with_min_y(inner.bottom() - HIGH);
    let width = draw::width(ui, name, draw::LABEL) + 32.0;
    let save = row.with_min_x(row.right() - width);
    let told = draft.is_told();
    let mut sent = false;
    if !told {
        draw::button_off(ui, save, name);
    } else if draw::button(ui, id("save"), save, Button::Main(ACCENT), name) {
        scene.say(Msg::Send(draft.clone()));
        sent = true;
    }
    let width = draw::width(ui, words.cancel, draw::LABEL) + 28.0;
    let right = save.left() - 8.0;
    let cancel = Rect::from_x_y_ranges(right - width..=right, row.y_range());
    if draw::button(ui, id("cancel form"), cancel, Button::Plain, words.cancel) {
        scene.say(Msg::Close);
    }
    sent
}

/// What the feedback is: one of three.
fn kinds(ui: &Ui, from: egui::Pos2, draft: &mut Draft, scene: &Scene<'_>) {
    const ROUND: u8 = theme::ROUND_BUTTON;
    let hand = Hand::new(Weight::Semibold, 13.0, theme::MUTED);
    let kinds = [Kind::Bug, Kind::Idea, Kind::Translation];
    let mut left = from.x;
    for kind in kinds {
        let name = kind.name(scene.words);
        let width = draw::width(ui, name, hand) + 36.0;
        let rect = Rect::from_min_size(pos2(left, from.y), vec2(width, 32.0));
        left = rect.right();
        let round = match kind {
            Kind::Bug => CornerRadius {
                nw: ROUND,
                sw: ROUND,
                ne: 0,
                se: 0,
            },
            Kind::Idea => CornerRadius::ZERO,
            Kind::Translation => CornerRadius {
                ne: ROUND,
                se: ROUND,
                nw: 0,
                sw: 0,
            },
        };
        let response = draw::pressable(ui, id(("kind", kind.name(scene.words))), rect, name);
        let (fill, ink) = match (draft.kind == kind, response.hovered()) {
            (true, _) => (ACCENT.fill, ACCENT.ink),
            (_, true) => (theme::HOVER, theme::TEXT),
            _ => (Color32::TRANSPARENT, theme::MUTED),
        };
        ui.painter().rect_filled(rect, round, fill);
        let centre = rect.center();
        draw::text(
            ui.painter(),
            centre,
            Align2::CENTER_CENTER,
            name,
            hand.coloured(ink),
        );
        draw::focus_ring(ui, &response, rect);
        if response.clicked() {
            draft.kind = kind;
        }
    }
    let whole = Rect::from_min_max(from, pos2(left, from.y + 32.0));
    (ui.painter()).rect_stroke(whole, ROUND, theme::line(), StrokeKind::Inside);
}

/// The field the words go to: the player writes at once, without pressing it first.
pub fn begin(ui: &Ui) {
    ui.memory_mut(|m| m.request_focus(id(("field", "told"))));
}

/// A field to write in.
fn field(ui: &mut Ui, rect: Rect, name: &str, text: &mut String, hint: &str, many: bool) {
    let hand = Hand::new(Weight::Regular, 14.0, theme::TEXT).lines(20.0);
    let edit = id(("field", name));
    let focused = ui.memory(|m| m.has_focus(edit));
    let hovered = ui.rect_contains_pointer(rect);
    let line = match (focused, hovered) {
        (true, _) => ACCENT.fill,
        (_, true) => theme::LINE_LIT,
        _ => theme::LINE,
    };
    let stroke = Stroke::new(1.0, line);
    let round = theme::ROUND_BUTTON;
    ui.painter()
        .rect(rect, round, theme::BG, stroke, StrokeKind::Inside);
    let inside = rect.shrink2(vec2(13.0, 9.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(inside).id_salt(name));
    child.set_clip_rect(rect.shrink(1.0));
    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, width: f32| {
        let width = if many { width } else { f32::INFINITY };
        let mut job: LayoutJob = draw::pieces(&[(text.as_str(), hand)], width);
        job.break_on_newline = many;
        ui.painter().layout_job(job)
    };
    let edit_of = |text| {
        let edit_text = if many {
            TextEdit::multiline(text).desired_rows(3)
        } else {
            TextEdit::singleline(text)
        };
        edit_text
            .id(edit)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .font(Weight::Regular.font(14.0))
            .desired_width(inside.width())
    };
    if many {
        egui::ScrollArea::vertical()
            .id_salt((name, "roll"))
            .auto_shrink(false)
            .show(&mut child, |ui| {
                ui.add(edit_of(text).layouter(&mut layouter))
            });
    } else {
        child.add(edit_of(text).layouter(&mut layouter));
    }
    if text.is_empty() && !hint.is_empty() {
        let hand = hand.coloured(theme::OFF_TEXT);
        draw::cut(ui.painter(), inside.min, inside.width(), hint, hand);
    }
    // the whole of the box is the field, not only its lines
    if ui.rect_contains_pointer(rect) {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
        // and when the button is let go: the library takes a press beside the lines for one beside the field
        if ui.input(|i| i.pointer.primary_pressed() || i.pointer.primary_clicked()) {
            ui.memory_mut(|m| m.request_focus(edit));
        }
    }
}

/// What can go with the words; where the next line begins.
fn attached(ui: &Ui, inner: Rect, y: f32, draft: &mut Draft, scene: &mut Scene<'_>) -> f32 {
    const ROW: f32 = 34.0;
    let (words, about) = (scene.words, scene.model.about);
    let sends = scene.model.sends();
    let files = &scene.model.attached;
    if files.log.is_none() && files.save.is_none() {
        let hand = BODY.coloured(theme::MUTED);
        let at = pos2(inner.left(), y + 2.0);
        draw::cut(
            ui.painter(),
            at,
            inner.width(),
            words.nothing_to_attach,
            hand,
        );
        return y + ROW;
    }
    let mut y = y;
    let mut row = |name: &str, size: u64, on: &mut bool, place: Place| {
        ui.painter().hline(inner.x_range(), y + 0.5, theme::line());
        let box_at = pos2(inner.left(), y + 7.0);
        let (words_at, _) = draw::check(ui, id(("attach", &place)), box_at, on, name, ACCENT);
        let size_at = pos2(words_at.right() + 10.0, y + 17.0);
        let stays = matches!(place, Place::LastSave(_)) && sends && size > SAVE_MOST;
        let (size, hand) = match stays {
            true => (
                format!("{}, {}", words.size(size), words.too_large),
                SMALL.coloured(theme::WARN),
            ),
            false => (words.size(size), SMALL),
        };
        draw::text(ui.painter(), size_at, Align2::LEFT_CENTER, &size, hand);
        let view = pos2(inner.right(), y + 17.0);
        let hand = SMALL.coloured(ACCENT.fill);
        let link = id(("view", &place));
        if draw::link(
            ui,
            link,
            view,
            Align2::RIGHT_CENTER,
            words.view,
            hand,
            ACCENT.hot,
        ) {
            scene.said.push(Msg::Show(place));
        }
        y += ROW;
    };
    if let Some(size) = files.log {
        row(words.game_logs, size, &mut draft.log, Place::Logs(about));
    }
    if let Some((name, size)) = &files.save {
        // a long name leaves room for the size and the link
        let short: String = match name.chars().count() {
            0..=36 => name.clone(),
            _ => name.chars().take(35).chain(['…']).collect(),
        };
        let name = words.save(&short);
        row(&name, *size, &mut draft.save, Place::LastSave(about));
    }
    y
}

/// What to allow, and where. The launcher turns nothing off by itself.
fn protection(ui: &Ui, inner: Rect, scene: &mut Scene<'_>) {
    let words = scene.words;
    let painter = ui.painter();
    draw::text(
        painter,
        inner.min,
        Align2::LEFT_TOP,
        words.protection,
        HEADING,
    );
    let mut y = inner.top() + 40.0;
    let how = SMALL.lines(18.0);
    for (what, where_to) in [
        (words.protection_files, words.protection_files_how),
        (words.protection_folders, words.protection_folders_how),
        (words.protection_net, words.protection_net_how),
    ] {
        painter.hline(inner.x_range(), y + 0.5, theme::line());
        let from = pos2(inner.left(), y + 10.0);
        let title = draw::cut(painter, from, inner.width(), what, draw::LABEL);
        let under = pos2(inner.left(), title.bottom() + 4.0);
        y = draw::wrapped(painter, under, inner.width(), 2, where_to, how).bottom() + 10.0;
    }
    painter.hline(inner.x_range(), y + 0.5, theme::line());
    let from = pos2(inner.left(), y + 10.0);
    draw::wrapped(painter, from, inner.width(), 2, words.protection_never, how);

    let row = inner.with_min_y(inner.bottom() - HIGH);
    let width = draw::width(ui, words.done, draw::LABEL) + 32.0;
    let done = row.with_min_x(row.right() - width);
    if draw::button(ui, id("done"), done, Button::Main(ACCENT), words.done) {
        scene.say(Msg::Close);
    }
    // every Linux has its own
    if scene.model.own.system != System::Linux {
        let width = draw::width(ui, words.open_security, draw::LABEL) + 28.0;
        let right = done.left() - 8.0;
        let open = Rect::from_x_y_ranges(right - width..=right, row.y_range());
        if draw::button(ui, id("security"), open, Button::Plain, words.open_security) {
            scene.say(Msg::Show(Place::Security));
        }
    }
    // it may be something else after all
    let hand = SMALL.coloured(ACCENT.fill);
    let (place, tell) = (row.left_center(), capital(words.tell));
    if draw::link(
        ui,
        id("tell"),
        place,
        Align2::LEFT_CENTER,
        &tell,
        hand,
        ACCENT.hot,
    ) {
        scene.say(Msg::Open(Over::Report));
    }
}

fn settings(ui: &Ui, inner: Rect, scene: &mut Scene<'_>) {
    const ROW: f32 = 58.0;
    let words = scene.words;
    let model = scene.model;
    draw::text(
        ui.painter(),
        inner.min,
        Align2::LEFT_TOP,
        words.settings,
        HEADING,
    );
    let mut y = inner.top() + 40.0;
    let mut row = |at: usize, name: &str, value: &str, hand: Hand, button: Option<(&str, Msg)>| {
        ui.painter().hline(inner.x_range(), y + 0.5, theme::line());
        let mut width = inner.width();
        if let Some((text, msg)) = button {
            let wide = draw::width(ui, text, draw::LABEL) + 28.0;
            let right = inner.right();
            let rect = Rect::from_x_y_ranges(right - wide..=right, y + 11.0..=y + 11.0 + HIGH);
            if draw::button(ui, id(("row", at)), rect, Button::Plain, text) {
                scene.said.push(msg);
            }
            width -= wide + 16.0;
        }
        let from = pos2(inner.left(), y + 10.0);
        draw::cut(ui.painter(), from, width, name, draw::LABEL);
        let under = from + vec2(0.0, 20.0);
        let line = draw::cut(ui.painter(), under, width, value, hand);
        ui.interact(line, id(("value", at)), Sense::hover())
            .on_hover_text(value);
        y += ROW;
    };
    for (at, game) in model.games.iter().enumerate() {
        let (folder, hand) = match (&game.trouble, game.found()) {
            (Some(Trouble::WrongFolder(file)), _) => {
                (words.wrong_folder(file), SMALL.coloured(theme::ERROR))
            }
            (_, Some(found)) => (found.folder.display().to_string(), SMALL),
            (_, None) => (words.not_chosen.to_owned(), SMALL),
        };
        let change = (!game.running).then_some((words.change, Msg::Do(at, Deed::ChooseFolder)));
        row(at, words.original_folder, &folder, hand, change);
    }
    let home = model.own.home.display().to_string();
    let open = Some((words.open, Msg::Show(Place::Home)));
    let last = model.games.len();
    row(last, words.launcher_folder, &home, SMALL, open);
    if model.own.removes_itself {
        let about = words.remove_own_about;
        let remove = Some((words.remove, Msg::RemoveOwn));
        row(last + 1, words.remove_own, about, SMALL, remove);
    }

    let bottom = inner.with_min_y(inner.bottom() - HIGH);
    let left = bottom.left_center();
    let version = format!("{} {}", words.launcher_version, model.own.version);
    let version = draw::text(ui.painter(), left, Align2::LEFT_CENTER, &version, SMALL);
    let thanks = pos2(version.right() + 16.0, left.y);
    let hand = SMALL.coloured(ACCENT.fill);
    if draw::link(
        ui,
        id("thanks"),
        thanks,
        Align2::LEFT_CENTER,
        words.thanks,
        hand,
        ACCENT.hot,
    ) {
        scene.say(Msg::Go(Page::Thanks));
    }
    let width = draw::width(ui, words.done, draw::LABEL) + 32.0;
    let done = bottom.with_min_x(bottom.right() - width);
    if draw::button(ui, id("done"), done, Button::Main(ACCENT), words.done) {
        scene.say(Msg::Close);
    }
}

/// The line that says what came of a deed: at the bottom of the window, or on top while a form is open, whose buttons it would lie
/// over.
pub fn note(ui: &Ui, window: Rect, scene: &mut Scene<'_>) {
    let words = scene.words;
    let Some(note) = &scene.model.note else {
        return;
    };
    let failed = |what: &str, why: &Why| format!("{what}: {}", words.why(*why));
    let (text, colour, folder) = match note {
        Note::Saved(folder) => {
            let folder = Place::Folder(folder.clone());
            (words.saved.to_owned(), theme::GOOD, Some(folder))
        }
        Note::Sending => (words.sending.to_owned(), theme::WARN, None),
        Note::Sent(number) => (words.sent(*number), theme::GOOD, None),
        Note::NotSent(folder, why) => {
            let text = match why {
                NotSent::NoConnection => words.not_sent_no_connection.to_owned(),
                NotSent::Full => words.not_sent_full.to_owned(),
                NotSent::Refused => words.not_sent_refused.to_owned(),
                NotSent::System(why) => failed(words.not_sent, why),
            };
            (text, theme::WARN, Some(Place::Folder(folder.clone())))
        }
        Note::Back(version, at) => {
            let copies = Place::Backups(*at);
            (words.is_back(*version), theme::WARN, Some(copies))
        }
        Note::NotSaved(why) => (failed(words.not_saved, why), theme::ERROR, None),
        Note::NotShown(why) => (failed(words.not_shown, why), theme::ERROR, None),
        Note::OwnWaits(busy) => {
            let text = match busy {
                Busy::Game => words.own_after_game,
                Busy::Installing => words.own_after_install,
                Busy::Report => words.own_after_report,
            };
            (text.to_owned(), theme::WARN, None)
        }
        Note::NotRemoved(busy) => {
            let text = match busy {
                Busy::Game => words.remove_after_game,
                Busy::Installing => words.remove_after_install,
                Busy::Report => words.remove_after_report,
            };
            (text.to_owned(), theme::WARN, None)
        }
        Note::OwnNotLoaded(NotLoaded::Damaged) => {
            (words.own_damaged.to_owned(), theme::ERROR, None)
        }
        Note::OwnNotLoaded(NotLoaded::NoConnection) => {
            (words.own_no_connection.to_owned(), theme::ERROR, None)
        }
        Note::OwnNotLoaded(NotLoaded::Withdrawn) => {
            (words.own_withdrawn.to_owned(), theme::ERROR, None)
        }
        Note::OwnNotLoaded(NotLoaded::Missing) => {
            (failed(words.own_not_loaded, &Why::Gone), theme::ERROR, None)
        }
        Note::OwnNotLoaded(NotLoaded::NoRoom(_)) => (
            failed(words.own_not_loaded, &Why::DiskFull),
            theme::ERROR,
            None,
        ),
        Note::OwnNotLoaded(NotLoaded::System(why)) => {
            (failed(words.own_not_loaded, why), theme::ERROR, None)
        }
        Note::Updated(version) => (words.own_updated(*version), theme::GOOD, None),
        Note::NoLog => (words.no_log.to_owned(), theme::WARN, None),
        Note::NothingNew => (words.nothing_new.to_owned(), theme::GOOD, None),
        Note::Out(version) => (words.is_out(*version), theme::GOOD, None),
        Note::NotAsked(NotAsked::NotKept(why)) => {
            (failed(words.list_not_kept, why), theme::ERROR, None)
        }
        Note::NotAsked(why) => (
            crate::card::not_asked(*why, words).to_owned(),
            theme::WARN,
            None,
        ),
        Note::NoCopies => (words.no_copies.to_owned(), theme::WARN, None),
        Note::NotKept(why) => (failed(words.not_kept, why), theme::ERROR, None),
    };
    let blocked = match note {
        Note::NotSaved(why) | Note::NotKept(why) => why.is_of_protection(),
        Note::NotAsked(NotAsked::NotKept(why)) => why.is_of_protection(),
        Note::NotAsked(why) => *why == NotAsked::NoConnection,
        Note::OwnNotLoaded(NotLoaded::System(why)) => why.is_of_protection(),
        Note::OwnNotLoaded(why) => *why == NotLoaded::NoConnection,
        _ => false,
    };
    let more = match folder {
        Some(folder) => Some((words.open_folder.to_owned(), Msg::Show(folder))),
        None => blocked.then(|| {
            let name = capital(words.what_to_do);
            (name, Msg::Open(Over::Protection))
        }),
    };
    let button = (more.as_ref()).map_or(0.0, |(name, _)| draw::width(ui, name, draw::LABEL) + 32.0);
    let most = window.width() - 2.0 * theme::SIDE - button - 96.0;
    let wide = draw::width(ui, &text, BODY).min(most);
    let size = vec2(20.0 + 18.0 + wide + 12.0 + button + 44.0, 52.0);
    let middle = match scene.model.over {
        Some(_) => window.top() + theme::TOP + 8.0 + size.y / 2.0,
        None => window.bottom() - 16.0 - size.y / 2.0,
    };
    let centre = pos2(window.center().x, middle);
    let rect = Rect::from_center_size(centre, size);
    ui.painter()
        .add(theme::menu_shadow().as_shape(rect, theme::ROUND_CARD));
    let stroke = Stroke::new(1.0, theme::LINE_LIT);
    (ui.painter()).rect(
        rect,
        theme::ROUND_CARD,
        theme::HOVER,
        stroke,
        StrokeKind::Inside,
    );
    ui.interact(rect, id("note"), PRESSED);
    let dot = rect.left_center() + vec2(22.0, 0.0);
    ui.painter().circle_filled(dot, 4.0, colour);
    let at = rect.left_top() + vec2(38.0, 16.0);
    let line = draw::cut(ui.painter(), at, wide + 1.0, &text, BODY);
    ui.interact(line, id("note text"), Sense::hover())
        .on_hover_text(&text);
    let close = Rect::from_center_size(rect.right_center() - vec2(26.0, 0.0), Vec2::splat(32.0));
    if draw::quiet_icon(ui, id("forget"), close, draw::Icon::Close, words.close) {
        scene.said.push(Msg::Forget);
    }
    if let Some((name, msg)) = more {
        let right = close.left() - 6.0;
        let middle = rect.center().y;
        let rect = Rect::from_min_max(
            pos2(right - button + 4.0, middle - 17.0),
            pos2(right, middle + 17.0),
        );
        if draw::button(ui, id("open saved"), rect, Button::Plain, &name) {
            scene.said.push(msg);
        }
    }
}
