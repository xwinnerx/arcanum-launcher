//! The bar on top: it is the title of the window too, which has no frame of the system's.

use egui::viewport::ResizeDirection;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    ViewportCommand, pos2, vec2,
};
use launcher_core::NAME;
use launcher_core::model::{Msg, Over, Page, Update};
use launcher_core::port::Lang;

use crate::draw::{self, Button, Hand, Icon, LABEL};
use crate::theme::{self, Weight};
use crate::{Scene, id};

const BRAND: Hand = Hand::new(Weight::Bold, 14.0, theme::TEXT).spaced(3.36);
const LANG: Hand = Hand::new(Weight::Bold, 12.0, theme::TEXT);
/// The height of what stands in the bar.
const HIGH: f32 = 36.0;
const WINDOW_BUTTON: f32 = 46.0;

pub fn show(ui: &Ui, window: Rect, scene: &mut Scene<'_>) {
    let bar = window.with_max_y(window.top() + theme::TOP);
    let maximised = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let ground = ui.interact(bar, id("bar"), Sense::CLICK | Sense::DRAG);
    if ground.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximised));
    } else if ground.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    (ui.painter()).hline(bar.x_range(), bar.bottom() - 0.5, theme::line());

    let words = scene.words;
    let middle = bar.center().y;
    let mut left = brand(ui, pos2(bar.left() + 24.0, middle)).right() + 43.0;
    for (page, name) in [(Page::Games, words.game), (Page::News, words.news)] {
        left = tab(ui, bar, left, page, name, scene);
    }

    let mut right = bar.right() - 3.0 * WINDOW_BUTTON - 12.0;
    let mut place = |width: f32| {
        let rect = Rect::from_center_size(pos2(right - width / 2.0, middle), vec2(width, HIGH));
        right -= width + 12.0;
        rect
    };
    if draw::icon_button(
        ui,
        id("settings"),
        place(HIGH),
        Icon::Sliders,
        words.settings,
    ) {
        scene.say(Msg::Open(Over::Settings));
    }
    languages(ui, place(74.0), scene);
    let width = draw::width(ui, words.feedback, LABEL) + 54.0;
    if feedback(ui, place(width), words.feedback) {
        scene.say(Msg::Open(Over::Report));
    }
    if scene.model.own.newer.is_some() {
        let rect = place(draw::width(ui, words.update_own, LABEL) + 28.0);
        let kind = Button::Offered(theme::ACCENT);
        match scene.model.own.update {
            Update::Loading(percent) => draw::button_off(ui, rect, &words.own_loading(percent)),
            Update::Starting => draw::button_off(ui, rect, &words.own_loading(100)),
            Update::No => {
                if draw::button(ui, id("update own"), rect, kind, words.update_own) {
                    scene.say(Msg::UpdateOwn);
                }
            }
        }
    }
}

fn tab(ui: &Ui, bar: Rect, left: f32, page: Page, name: &str, scene: &mut Scene<'_>) -> f32 {
    let width = draw::width(ui, name, LABEL) + 36.0;
    let rect = Rect::from_min_size(pos2(left, bar.top()), vec2(width, bar.height()));
    let response = draw::pressable(ui, id(name), rect, name);
    let on = scene.model.page == page;
    let ink = if on || response.hovered() {
        theme::TEXT
    } else {
        theme::MUTED
    };
    let centre = rect.center();
    draw::text(
        ui.painter(),
        centre,
        Align2::CENTER_CENTER,
        name,
        LABEL.coloured(ink),
    );
    if on {
        let line = rect.with_min_y(rect.bottom() - 2.0);
        ui.painter().rect_filled(line, 0, theme::ACCENT.fill);
    }
    draw::focus_ring(ui, &response, rect.shrink2(vec2(6.0, 10.0)));
    if response.clicked() {
        scene.say(Msg::Go(page));
    }
    rect.right()
}

fn feedback(ui: &Ui, rect: Rect, text: &str) -> bool {
    let pressed = draw::button(ui, id("feedback"), rect, Button::Plain, "");
    let left = rect.left_center();
    Icon::Bubble.draw(
        ui.painter(),
        left + vec2(22.0, 0.0),
        theme::TEXT,
        theme::PANEL,
    );
    draw::text(
        ui.painter(),
        left + vec2(38.0, 0.0),
        Align2::LEFT_CENTER,
        text,
        LABEL,
    );
    pressed
}

fn languages(ui: &Ui, rect: Rect, scene: &mut Scene<'_>) {
    let half = vec2(rect.width() / 2.0, rect.height());
    for (at, lang, name) in [(0.0, Lang::Ru, "RU"), (1.0, Lang::En, "EN")] {
        let side = Rect::from_min_size(rect.min + vec2(at * half.x, 0.0), half);
        let response = draw::pressable(ui, id(name), side, name);
        let on = scene.model.lang == lang;
        let round = theme::ROUND_BUTTON;
        let round = match lang {
            Lang::Ru => CornerRadius {
                nw: round,
                sw: round,
                ne: 0,
                se: 0,
            },
            Lang::En => CornerRadius {
                ne: round,
                se: round,
                nw: 0,
                sw: 0,
            },
        };
        let fill = if on {
            theme::HOVER
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(side, round, fill);
        let ink = if on || response.hovered() {
            theme::TEXT
        } else {
            theme::MUTED
        };
        draw::text(
            ui.painter(),
            side.center(),
            Align2::CENTER_CENTER,
            name,
            LANG.coloured(ink),
        );
        draw::focus_ring(ui, &response, side);
        if response.clicked() && !on {
            scene.say(Msg::Speak(lang));
        }
    }
    (ui.painter()).rect_stroke(rect, theme::ROUND_BUTTON, theme::line(), StrokeKind::Inside);
}

fn brand(ui: &Ui, at: Pos2) -> Rect {
    let name = NAME.to_uppercase();
    draw::text(ui.painter(), at, Align2::LEFT_CENTER, &name, BRAND)
}

/// The bar of the window that installs: it has one size, and nothing to choose but the language.
pub fn bare(ui: &Ui, window: Rect, scene: &mut Scene<'_>) {
    let bar = window.with_max_y(window.top() + theme::TOP);
    if ui.interact(bar, id("bar"), Sense::DRAG).drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    (ui.painter()).hline(bar.x_range(), bar.bottom() - 0.5, theme::line());
    let middle = bar.center().y;
    brand(ui, pos2(bar.left() + 28.0, middle));
    let right = bar.right() - 2.0 * WINDOW_BUTTON - 12.0;
    let place = Rect::from_center_size(pos2(right - 37.0, middle), vec2(74.0, HIGH));
    languages(ui, place, scene);
}

/// The buttons of the window: three, or two where it has one size. They come after all the rest, for Tab to reach them last: Enter on
/// one closes the launcher.
pub fn window_buttons(ui: &Ui, window: Rect, scene: &Scene<'_>) {
    let bar = window.with_max_y(window.top() + theme::TOP);
    let maximised = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let words = scene.words;
    let size = if maximised {
        (Icon::Restore, words.restore)
    } else {
        (Icon::Maximise, words.maximise)
    };
    let buttons = [
        (Icon::Minimise, words.minimise),
        size,
        (Icon::Close, words.close),
    ];
    // the window that installs has one size
    let bare = scene.model.setup.is_some();
    let count = if bare { 2.0 } else { 3.0 };
    let mut left = bar.right() - count * WINDOW_BUTTON;
    for (at, (icon, name)) in buttons.into_iter().enumerate() {
        if bare && at == 1 {
            continue;
        }
        let rect = Rect::from_min_max(
            pos2(left, bar.top()),
            pos2(left + WINDOW_BUTTON, bar.bottom() - 1.0),
        );
        left = rect.right();
        let works = (scene.model.setup).is_some_and(|setup| setup.is_working());
        if works && matches!(icon, Icon::Close) {
            icon.draw(ui.painter(), rect.center(), theme::LINE_LIT, theme::BG);
            continue;
        }
        let response = draw::pressable(ui, id(("window", at)), rect, name);
        let response = response.on_hover_cursor(CursorIcon::Default);
        let closes = matches!(icon, Icon::Close);
        let (fill, ink) = match (response.hovered(), closes) {
            (true, true) => (theme::CLOSE, theme::WHITE),
            (true, false) => (theme::HOVER, theme::TEXT),
            _ => (Color32::TRANSPARENT, theme::MUTED),
        };
        ui.painter().rect_filled(rect, 0, fill);
        icon.draw(ui.painter(), rect.center(), ink, fill);
        draw::focus_ring(ui, &response, rect.shrink(8.0));
        if response.clicked() {
            ui.ctx().send_viewport_cmd(match icon {
                Icon::Close => ViewportCommand::Close,
                Icon::Minimise => ViewportCommand::Minimized(true),
                _ => ViewportCommand::Maximized(!maximised),
            });
        }
    }
}

pub fn line_round(ui: &Ui, window: Rect) {
    let stroke = Stroke::new(1.0, theme::LINE);
    ui.painter()
        .rect_stroke(window, 0, stroke, StrokeKind::Inside);
}

/// The edges by which the window is stretched, and the line round it.
pub fn edges(ui: &Ui, window: Rect) {
    const EDGE: f32 = 5.0;
    const CORNER: f32 = 12.0;
    if ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    line_round(ui, window);
    let (l, t, r, b) = (window.left(), window.top(), window.right(), window.bottom());
    let side = |x0, y0, x1, y1| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    use ResizeDirection as D;
    for (at, (rect, direction, cursor)) in [
        (side(l, t, r, t + EDGE), D::North, CursorIcon::ResizeNorth),
        (side(l, b - EDGE, r, b), D::South, CursorIcon::ResizeSouth),
        (side(l, t, l + EDGE, b), D::West, CursorIcon::ResizeWest),
        (side(r - EDGE, t, r, b), D::East, CursorIcon::ResizeEast),
        // a corner is narrow on the bar, not to lie over the button that closes the window
        (
            side(l, t, l + CORNER, t + EDGE),
            D::NorthWest,
            CursorIcon::ResizeNorthWest,
        ),
        (
            side(r - CORNER, t, r, t + EDGE),
            D::NorthEast,
            CursorIcon::ResizeNorthEast,
        ),
        (
            side(l, b - CORNER, l + CORNER, b),
            D::SouthWest,
            CursorIcon::ResizeSouthWest,
        ),
        (
            side(r - CORNER, b - CORNER, r, b),
            D::SouthEast,
            CursorIcon::ResizeSouthEast,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let response = ui.interact(rect, id(("edge", at)), Sense::DRAG);
        let response = response.on_hover_cursor(cursor);
        if response.drag_started() {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}
