//! The pages of the launcher: the shelf of games, the news, the thanks.

use egui::{Align2, Pos2, Rect, ScrollArea, Sense, Ui, pos2, vec2};
use launcher_core::model::{Msg, Page};
use launcher_core::port::News;

use crate::cover::Cover;
use crate::draw::{self, BODY, CAPS, Hand, SECTION, TITLE};
use crate::theme::{self, Accent, GAP, SIDE, Weight};
use crate::{Scene, card, id};

/// A card is no narrower than this; a row has as many as fit.
const CARD_MIN: f32 = 340.0;
/// A page that is read is no wider than this.
const READ: f32 = 880.0;

/// A page that is rolled when it is longer than the window. `draw` is told where its top left corner is and how wide it is, and
/// tells how high it came out.
fn rolled(ui: &mut Ui, name: &str, draw: impl FnOnce(&mut Ui, Pos2, f32) -> f32) {
    ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink(false)
        .show(ui, |ui| {
            let from = ui.max_rect().min;
            let width = ui.available_width();
            let high = draw(ui, from, width);
            ui.allocate_exact_size(vec2(width, high), Sense::hover());
        });
}

pub fn games(
    ui: &mut Ui,
    covers: &mut [Cover],
    menu: &mut Option<(usize, Rect)>,
    scene: &mut Scene<'_>,
) {
    rolled(ui, "games", |ui, from, width| {
        let words = scene.words;
        let games = &scene.model.games;
        let left = from.x + SIDE;
        let width = width - 2.0 * SIDE;
        let title = pos2(left, from.y + 16.0);
        draw::text(
            ui.painter(),
            title,
            Align2::LEFT_TOP,
            words.my_games,
            SECTION,
        );

        let columns = (((width + GAP) / (CARD_MIN + GAP)).floor() as usize).max(1);
        let wide = (width - GAP * (columns - 1) as f32) / columns as f32;
        let top = title.y + 35.0;
        let places = games.len().next_multiple_of(columns);
        for at in 0..places {
            let (row, column) = ((at / columns) as f32, (at % columns) as f32);
            let corner = pos2(left + column * (wide + GAP), top + row * (card::HIGH + GAP));
            let rect = Rect::from_min_size(corner, vec2(wide, card::HIGH));
            if at < games.len() {
                card::show(ui, rect, at, covers.get_mut(at), menu, scene);
            } else {
                soon(ui, rect, at == games.len(), scene);
            }
        }
        let rows = places.div_ceil(columns) as f32;
        let mut bottom = top + rows * (card::HIGH + GAP) - 4.0;

        let news: Vec<(&News, Accent)> = (games.iter())
            .flat_map(|g| g.news.iter().map(|n| (n, Accent::from(g.port.colours))))
            .take(2)
            .collect();
        if !news.is_empty() {
            draw::text(
                ui.painter(),
                pos2(left, bottom),
                Align2::LEFT_TOP,
                words.fresh,
                SECTION,
            );
            let rect = Rect::from_min_size(pos2(left, bottom + 35.0), vec2(width, 126.0));
            fresh(ui, rect, &news, scene);
            // the whole page fits a window of 1280 by 720
            bottom = rect.bottom() + 8.0;
        }
        bottom - from.y
    });
}

/// A place that waits for the next game.
fn soon(ui: &Ui, rect: Rect, first: bool, scene: &Scene<'_>) {
    const SOON: Hand = Hand::new(Weight::Regular, 12.0, theme::DIM).spaced(1.7);
    draw::dashed(ui.painter(), rect);
    let centre = rect.center();
    let mut below = centre;
    if first {
        let hand = Hand::new(Weight::Regular, 14.0, theme::MUTED);
        let at = centre - vec2(0.0, 11.0);
        draw::text(
            ui.painter(),
            at,
            Align2::CENTER_CENTER,
            scene.words.next,
            hand,
        );
        below.y += 13.0;
    }
    draw::text(
        ui.painter(),
        below,
        Align2::CENTER_CENTER,
        scene.words.soon,
        SOON,
    );
}

/// The two newest entries side by side, two lines of each.
fn fresh(ui: &Ui, rect: Rect, news: &[(&News, Accent)], scene: &Scene<'_>) {
    draw::panel(ui.painter(), rect);
    let inner = rect.shrink2(vec2(21.0, 17.0));
    let wide = (inner.width() - 32.0) / 2.0;
    for (at, (news, accent)) in news.iter().enumerate() {
        let from = inner.min + vec2(at as f32 * (wide + 32.0), 0.0);
        entry(ui, from, wide, news, *accent, 2, scene);
    }
}

/// One entry of what is new; its height.
fn entry(
    ui: &Ui,
    from: Pos2,
    wide: f32,
    news: &News,
    accent: Accent,
    lines: usize,
    scene: &Scene<'_>,
) -> f32 {
    const LINE: f32 = 39.0;
    let lang = scene.model.lang;
    let title = news.title.of(lang).to_uppercase();
    let hand = CAPS.coloured(accent.fill);
    draw::cut(ui.painter(), from, wide, &title, hand);
    let mut y = from.y + 22.0;
    for line in news.lines.iter().take(lines) {
        let across = egui::Rangef::new(from.x, from.x + wide);
        ui.painter().hline(across, y + 0.5, theme::line());
        draw::cut(
            ui.painter(),
            pos2(from.x, y + 10.0),
            wide,
            line.of(lang),
            BODY,
        );
        y += LINE;
    }
    y - from.y
}

/// The middle of the page, no wider than is good to read.
fn column(from: Pos2, width: f32) -> (f32, f32) {
    let wide = (width - 2.0 * SIDE).min(READ);
    (from.x + (width - wide) / 2.0, wide)
}

pub fn news(ui: &mut Ui, scene: &mut Scene<'_>) {
    rolled(ui, "news", |ui, from, width| {
        let (left, wide) = column(from, width);
        let title = pos2(left, from.y + 24.0);
        draw::text(
            ui.painter(),
            title,
            Align2::LEFT_TOP,
            scene.words.news,
            TITLE,
        );
        let mut y = title.y + 54.0;
        for game in &scene.model.games {
            let accent = Accent::from(game.port.colours);
            for news in &game.news {
                let high = 22.0 + 39.0 * news.lines.len() as f32 + 28.0;
                let rect = Rect::from_min_size(pos2(left, y), vec2(wide, high));
                draw::panel(ui.painter(), rect);
                let inner = rect.min + vec2(21.0, 17.0);
                entry(ui, inner, wide - 42.0, news, accent, usize::MAX, scene);
                y = rect.bottom() + 16.0;
            }
        }
        y + 8.0 - from.y
    });
}

pub fn thanks(ui: &mut Ui, scene: &mut Scene<'_>) {
    const NOTE: Hand = Hand::new(Weight::Regular, 13.0, theme::SOFT).lines(20.0);
    rolled(ui, "thanks", |ui, from, width| {
        let (left, wide) = column(from, width);
        let (words, lang) = (scene.words, scene.model.lang);
        let painter = ui.painter().clone();
        let title = pos2(left, from.y + 24.0);
        let title = draw::text(&painter, title, Align2::LEFT_TOP, words.thanks, TITLE);
        let back = pos2(left + wide, title.center().y);
        let hand = Hand::new(Weight::Regular, 14.0, theme::ACCENT.fill);
        let hot = theme::ACCENT.hot;
        if draw::link(
            ui,
            id("back"),
            back,
            Align2::RIGHT_CENTER,
            words.back,
            hand,
            hot,
        ) {
            scene.say(Msg::Go(Page::Games));
        }
        let mut y = from.y + 78.0;
        for game in &scene.model.games {
            let port = &game.port;
            let caps = CAPS.coloured(Accent::from(port.colours).fill);
            // the words first, to know how high the panel under them is
            let under = painter.add(egui::Shape::Noop);
            let corner = pos2(left, y);
            draw::cut(
                &painter,
                corner + vec2(21.0, 17.0),
                wide - 42.0,
                words.origin,
                caps,
            );
            let at = corner + vec2(21.0, 41.0);
            let note = draw::wrapped(&painter, at, wide - 42.0, 8, port.origin.of(lang), NOTE);
            let rect = Rect::from_min_max(corner, pos2(left + wide, note.bottom() + 17.0));
            painter.set(under, draw::panel_shape(rect));
            y = rect.bottom() + 16.0;
            if !port.thanks.is_empty() {
                let people: Vec<(&str, &str)> = (port.thanks.iter())
                    .map(|t| (t.who.as_str(), t.what.of(lang)))
                    .collect();
                y = people_panel(ui, pos2(left, y), wide, words.helpers, &people);
            }
        }
        let programs = [("egui", words.window_of)];
        y = people_panel(ui, pos2(left, y), wide, words.programs, &programs);
        y + 8.0 - from.y
    });
}

/// A panel with a list of names and what each did; where the next one begins.
fn people_panel(ui: &Ui, from: Pos2, wide: f32, title: &str, people: &[(&str, &str)]) -> f32 {
    const ROW: f32 = 37.0;
    let high = 44.0 + ROW * people.len() as f32 + 13.0;
    let rect = Rect::from_min_size(from, vec2(wide, high));
    draw::panel(ui.painter(), rect);
    let left = rect.left() + 21.0;
    let caps = CAPS.coloured(theme::ACCENT.fill);
    draw::cut(
        ui.painter(),
        pos2(left, rect.top() + 17.0),
        wide - 42.0,
        title,
        caps,
    );
    let mut y = rect.top() + 41.0;
    for (who, what) in people {
        ui.painter()
            .hline(rect.x_range().shrink(21.0), y + 0.5, theme::line());
        let at = pos2(left, y + 19.0);
        let name = draw::text(ui.painter(), at, Align2::LEFT_CENTER, who, draw::LABEL);
        let hand = BODY.coloured(theme::MUTED);
        let what_at = pos2(name.right() + 12.0, y + 9.0);
        draw::cut(
            ui.painter(),
            what_at,
            rect.right() - 21.0 - what_at.x,
            what,
            hand,
        );
        y += ROW;
    }
    rect.bottom() + 16.0
}
