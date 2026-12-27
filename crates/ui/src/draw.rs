//! What the pages are drawn with: letters, buttons, boxes to tick, icons. Everything is placed by its rectangle, as on the approved
//! pictures.

use egui::epaint::RectShape;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Id, Painter, Pos2, Rect, Response, Role,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::theme::{self, Accent, Weight};

/// How a text is written.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub weight: Weight,
    pub size: f32,
    pub colour: Color32,
    /// The room added after each letter.
    pub spacing: f32,
    pub line: Option<f32>,
}

impl Hand {
    pub const fn new(weight: Weight, size: f32, colour: Color32) -> Hand {
        Hand {
            weight,
            size,
            colour,
            spacing: 0.0,
            line: None,
        }
    }

    pub const fn spaced(self, spacing: f32) -> Hand {
        Hand { spacing, ..self }
    }

    pub const fn lines(self, line: f32) -> Hand {
        Hand {
            line: Some(line),
            ..self
        }
    }

    pub const fn coloured(self, colour: Color32) -> Hand {
        Hand { colour, ..self }
    }

    fn format(self) -> TextFormat {
        TextFormat {
            font_id: self.weight.font(self.size),
            extra_letter_spacing: self.spacing,
            line_height: self.line,
            color: self.colour,
            valign: Align::Center,
            ..TextFormat::default()
        }
    }
}

pub const TITLE: Hand = Hand::new(Weight::Semibold, 28.0, theme::TEXT);
pub const HEADING: Hand = Hand::new(Weight::Semibold, 20.0, theme::TEXT);
pub const SECTION: Hand = Hand::new(Weight::Semibold, 16.0, theme::TEXT);
pub const LABEL: Hand = Hand::new(Weight::Semibold, 14.0, theme::TEXT);
pub const BODY: Hand = Hand::new(Weight::Regular, 13.0, theme::TEXT).lines(20.0);
pub const SMALL: Hand = Hand::new(Weight::Regular, 12.0, theme::MUTED).lines(18.0);
/// The small capitals over a list, in the colour of the game.
pub const CAPS: Hand = Hand::new(Weight::Bold, 12.0, theme::MUTED).spaced(1.2);

/// Texts one after another in a line, each in its own hand.
pub fn pieces(texts: &[(&str, Hand)], width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (text, hand) in texts {
        job.append(text, 0.0, hand.format());
    }
    job.wrap.max_width = width;
    job
}

/// A text in one line, `at` being the point of it that `anchor` names.
pub fn text(painter: &Painter, at: Pos2, anchor: Align2, text: &str, hand: Hand) -> Rect {
    let galley = painter.layout_job(pieces(&[(text, hand)], f32::INFINITY));
    let rect = anchor.anchor_size(at, galley.size());
    painter.galley(rect.min, galley, hand.colour);
    rect
}

/// A text in one line no longer than `width`; the end of a longer one is cut off with an ellipsis.
pub fn cut(painter: &Painter, at: Pos2, width: f32, text: &str, hand: Hand) -> Rect {
    line(painter, at, width, &[(text, hand)])
}

pub fn line(painter: &Painter, at: Pos2, width: f32, texts: &[(&str, Hand)]) -> Rect {
    let mut job = pieces(texts, width);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = painter.layout_job(job);
    let rect = Rect::from_min_size(at, galley.size());
    painter.galley(at, galley, theme::TEXT);
    rect
}

/// A text in as many lines as it takes, `rows` at most.
pub fn wrapped(
    painter: &Painter,
    at: Pos2,
    width: f32,
    rows: usize,
    text: &str,
    hand: Hand,
) -> Rect {
    let mut job = pieces(&[(text, hand)], width);
    job.wrap.max_rows = rows;
    let galley = painter.layout_job(job);
    let rect = Rect::from_min_size(at, galley.size());
    painter.galley(at, galley, hand.colour);
    rect
}

/// How wide a text in one line is.
pub fn width(ui: &Ui, text: &str, hand: Hand) -> f32 {
    (ui.painter())
        .layout_job(pieces(&[(text, hand)], f32::INFINITY))
        .size()
        .x
}

pub fn panel(painter: &Painter, rect: Rect) {
    painter.add(panel_shape(rect));
}

pub fn panel_shape(rect: Rect) -> Shape {
    let (fill, line) = (theme::PANEL, theme::line());
    RectShape::new(rect, theme::ROUND_CARD, fill, line, StrokeKind::Inside).into()
}

#[derive(Clone, Copy, Debug)]
pub enum Button {
    /// One on a card or in a window: what the player most likely wants.
    Main(Accent),
    Plain,
    /// Lined in the accent: a thing that is offered, not urged.
    Offered(Accent),
}

/// A button; true when it is pressed, by the mouse or the keyboard.
pub fn button(ui: &Ui, id: Id, rect: Rect, kind: Button, text: &str) -> bool {
    let response = pressable(ui, id, rect, text);
    let (hovered, down) = (response.hovered(), response.is_pointer_button_down_on());
    let (fill, border, ink, weight) = match kind {
        Button::Main(accent) => {
            let fill = match (down, hovered) {
                (true, _) => accent.pressed,
                (_, true) => accent.hot,
                _ => accent.fill,
            };
            (fill, fill, accent.ink, Weight::Bold)
        }
        Button::Plain => {
            let (fill, border) = match (down, hovered) {
                (true, _) => (theme::BG, theme::LINE_LIT),
                (_, true) => (theme::HOVER, theme::LINE_LIT),
                _ => (theme::PANEL, theme::LINE),
            };
            (fill, border, theme::TEXT, Weight::Semibold)
        }
        Button::Offered(accent) => {
            let ink = if hovered { accent.hot } else { accent.fill };
            let fill = if down { theme::HOVER } else { theme::BG };
            (fill, ink, ink, Weight::Semibold)
        }
    };
    let painter = ui.painter();
    let stroke = Stroke::new(1.0, border);
    painter.rect(rect, theme::ROUND_BUTTON, fill, stroke, StrokeKind::Inside);
    let hand = Hand::new(weight, 14.0, ink);
    self::text(painter, rect.center(), Align2::CENTER_CENTER, text, hand);
    focus_ring(ui, &response, rect);
    response.clicked()
}

/// A button that cannot be pressed now.
pub fn button_off(ui: &Ui, rect: Rect, text: &str) {
    let stroke = Stroke::new(1.0, theme::OFF_LINE);
    let painter = ui.painter();
    painter.rect(
        rect,
        theme::ROUND_BUTTON,
        theme::OFF_FILL,
        stroke,
        StrokeKind::Inside,
    );
    let hand = LABEL.coloured(theme::OFF_TEXT);
    self::text(painter, rect.center(), Align2::CENTER_CENTER, text, hand);
}

/// A small square button with an icon in it; `text` is what it is called.
pub fn icon_button(ui: &Ui, id: Id, rect: Rect, icon: Icon, text: &str) -> bool {
    let response = pressable(ui, id, rect, text);
    let (fill, border) = if response.hovered() {
        (theme::HOVER, theme::LINE_LIT)
    } else {
        (Color32::TRANSPARENT, theme::LINE)
    };
    let stroke = Stroke::new(1.0, border);
    (ui.painter()).rect(rect, theme::ROUND_BUTTON, fill, stroke, StrokeKind::Inside);
    icon.draw(ui.painter(), rect.center(), theme::TEXT, fill);
    focus_ring(ui, &response, rect);
    response.clicked()
}

/// An icon that is pressed, without a box round it.
pub fn quiet_icon(ui: &Ui, id: Id, rect: Rect, icon: Icon, text: &str) -> bool {
    let response = pressable(ui, id, rect, text);
    let ink = if response.hovered() {
        theme::TEXT
    } else {
        theme::MUTED
    };
    icon.draw(ui.painter(), rect.center(), ink, Color32::TRANSPARENT);
    focus_ring(ui, &response, rect);
    response.clicked()
}

/// A word that is pressed, in the colour of the game. The rectangle is that of its letters.
pub fn link(
    ui: &Ui,
    id: Id,
    at: Pos2,
    anchor: Align2,
    text: &str,
    hand: Hand,
    hot: Color32,
) -> bool {
    let size = (ui.painter())
        .layout_job(pieces(&[(text, hand)], f32::INFINITY))
        .size();
    let rect = anchor.anchor_size(at, size);
    let response = pressable(ui, id, rect.expand2(vec2(4.0, 3.0)), text);
    let hand = if response.hovered() {
        hand.coloured(hot)
    } else {
        hand
    };
    self::text(ui.painter(), rect.min, Align2::LEFT_TOP, text, hand);
    focus_ring(ui, &response, rect.expand2(vec2(4.0, 2.0)));
    response.clicked()
}

/// A box to tick with its words; true when the player changed it.
pub fn check(
    ui: &Ui,
    id: Id,
    at: Pos2,
    on: &mut bool,
    words: &str,
    accent: Accent,
) -> (Rect, bool) {
    const BOX: f32 = 18.0;
    let galley = (ui.painter()).layout_job(pieces(&[(words, BODY)], f32::INFINITY));
    let whole = Rect::from_min_size(at, vec2(BOX + 10.0 + galley.size().x, 20.0));
    let response = ui.interact(whole.expand(3.0), id, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if response.clicked() {
        *on = !*on;
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *on, words));
    let square = Rect::from_min_size(at + vec2(0.0, 1.0), Vec2::splat(BOX));
    let (fill, border) = match (*on, response.hovered()) {
        (true, true) => (accent.hot, accent.hot),
        (true, false) => (accent.fill, accent.fill),
        (false, true) => (theme::HOVER, theme::MUTED),
        (false, false) => (Color32::TRANSPARENT, theme::LINE_LIT),
    };
    let painter = ui.painter();
    painter.rect(
        square,
        4,
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    if *on {
        Icon::Tick.draw(painter, square.center(), accent.ink, fill);
    }
    painter.galley(pos2(square.right() + 10.0, at.y), galley, theme::TEXT);
    focus_ring(ui, &response, square);
    (whole, response.clicked())
}

/// What is pressed: the hand of the mouse over it, its name for those who do not see it.
pub fn pressable(ui: &Ui, id: Id, rect: Rect, name: &str) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// The ring round what the keyboard is on.
pub fn focus_ring(ui: &Ui, response: &Response, rect: Rect) {
    if response.has_focus() {
        let stroke = Stroke::new(2.0, theme::ACCENT.hot);
        let round = CornerRadius::same(theme::ROUND_BUTTON + 2);
        (ui.painter()).rect_stroke(rect.expand(2.0), round, stroke, StrokeKind::Outside);
    }
}

/// The dashed outline of a place that waits for a game.
pub fn dashed(painter: &Painter, rect: Rect) {
    let r = f32::from(theme::ROUND_CARD);
    let rect = rect.shrink(0.5);
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -90.0),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    let mut path: Vec<Pos2> = (corners.into_iter())
        .flat_map(|(centre, from)| {
            (0..=8).map(move |i| {
                let angle = (from + 90.0 * i as f32 / 8.0_f32).to_radians();
                centre + r * Vec2::angled(angle)
            })
        })
        .collect();
    path.push(path[0]);
    painter.extend(Shape::dashed_line(
        &path,
        Stroke::new(1.0, theme::LINE_DASHED),
        3.0,
        3.0,
    ));
}

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Bubble,
    Sliders,
    Dots,
    Tick,
    Minimise,
    Maximise,
    Restore,
    Close,
}

impl Icon {
    /// The icon round its centre; `ground` is the colour it stands on.
    pub fn draw(self, painter: &Painter, centre: Pos2, colour: Color32, ground: Color32) {
        let thin = Stroke::new(1.4, colour);
        // the icons are drawn on a square of 16
        let at = |x: f32, y: f32| centre + vec2(x - 8.0, y - 8.0);
        let path = |points: &[(f32, f32)], stroke: Stroke| {
            painter.line(points.iter().map(|(x, y)| at(*x, *y)).collect(), stroke);
        };
        match self {
            Icon::Bubble => {
                let outline = [
                    (2.0, 3.0),
                    (14.0, 3.0),
                    (14.0, 11.0),
                    (7.0, 11.0),
                    (4.0, 14.0),
                    (4.0, 11.0),
                    (2.0, 11.0),
                ];
                let points = outline.map(|(x, y)| at(x, y)).to_vec();
                painter.add(Shape::closed_line(points, thin));
            }
            Icon::Sliders => {
                let ground = if ground == Color32::TRANSPARENT {
                    theme::BG
                } else {
                    ground
                };
                for (y, knob) in [(3.5, 5.0), (8.0, 11.5), (12.5, 6.0)] {
                    path(&[(0.0, y), (16.0, y)], thin);
                    painter.circle(at(knob, y), 2.2, ground, thin);
                }
            }
            Icon::Dots => {
                for x in [2.0, 8.0, 14.0] {
                    painter.circle_filled(at(x, 8.0), 1.5, colour);
                }
            }
            Icon::Tick => path(
                &[(3.6, 8.4), (6.6, 11.2), (12.4, 4.9)],
                Stroke::new(2.0, colour),
            ),
            Icon::Minimise => path(&[(3.0, 8.0), (13.0, 8.0)], thin),
            Icon::Maximise => {
                let square = Rect::from_min_max(at(3.5, 3.5), at(12.5, 12.5));
                painter.rect_stroke(square, 0, thin, StrokeKind::Middle);
            }
            Icon::Restore => {
                let front = Rect::from_min_max(at(3.0, 5.5), at(10.5, 13.0));
                painter.rect_stroke(front, 0, thin, StrokeKind::Middle);
                path(
                    &[
                        (5.5, 5.5),
                        (5.5, 3.0),
                        (13.0, 3.0),
                        (13.0, 10.5),
                        (10.5, 10.5),
                    ],
                    thin,
                );
            }
            Icon::Close => {
                path(&[(3.5, 3.5), (12.5, 12.5)], thin);
                path(&[(12.5, 3.5), (3.5, 12.5)], thin);
            }
        }
    }
}
