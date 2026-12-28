//! The window of the launcher: it shows the state (`launcher_core::model::Model`) and says what the player did. No disk and no
//! network here; what stands on the screen stands there by its rectangle, as on the approved pictures (docs/design.md).

mod bar;
mod card;
mod cover;
mod draw;
mod over;
mod pages;
mod setup;
pub mod theme;

use egui::{ColorImage, Id, Key, Rect, Ui, UiBuilder};
use launcher_core::model::{Model, Msg, Note, Over, Page};
use launcher_core::report::Draft;
use launcher_core::words::Words;

use cover::Cover;
use draw::{Button, Hand};
use theme::Weight;

/// What the window keeps for itself. The launcher asks only whether there is a letter in it: `has_letter`.
pub struct View {
    covers: Vec<Cover>,
    draft: Draft,
    /// The form was handed over when so many were saved: it is emptied when there is one more.
    sent: Option<usize>,
    /// The card whose menu is open, and where its button is.
    menu: Option<(usize, Rect)>,
    /// The form was open in the frame before.
    form: bool,
}

/// What the parts of a page are given.
pub(crate) struct Scene<'a> {
    pub model: &'a Model,
    pub words: &'static Words,
    pub said: Vec<Msg>,
}

impl Scene<'_> {
    pub fn say(&mut self, msg: Msg) {
        self.said.push(msg);
    }
}

impl View {
    /// `covers` are the pictures of the games, in their order.
    pub fn new(covers: Vec<ColorImage>) -> View {
        View {
            covers: covers.into_iter().map(Cover::new).collect(),
            draft: Draft::default(),
            sent: None,
            menu: None,
            form: false,
        }
    }

    /// Draws the window and tells what was done in it.
    pub fn show(&mut self, ui: &mut Ui, model: &Model) -> Vec<Msg> {
        let mut scene = Scene {
            model,
            words: Words::on(model.own.system, model.lang),
            said: Vec::new(),
        };
        self.forget_sent(model);
        let window = ui.ctx().viewport_rect();
        ui.painter().rect_filled(window, 0, theme::BG);
        if let Some(it) = model.setup {
            bar::bare(ui, window, &mut scene);
            let below = window.with_min_y(window.top() + theme::TOP);
            setup::show(ui, below, it, self.covers.first_mut(), &mut scene);
            bar::window_buttons(ui, window, &scene);
            bar::line_round(ui, window);
            return scene.said;
        }
        bar::show(ui, window, &mut scene);

        let below = window.with_min_y(window.top() + theme::TOP);
        let mut page = ui.new_child(UiBuilder::new().max_rect(below).id_salt("page"));
        page.set_clip_rect(below);
        if model.over.is_some() {
            page.disable();
        }
        match model.page {
            Page::Games => pages::games(&mut page, &mut self.covers, &mut self.menu, &mut scene),
            Page::News => pages::news(&mut page, &mut scene),
            Page::Thanks => pages::thanks(&mut page, &mut scene),
        }
        if model.over.is_some() || model.page != Page::Games {
            self.menu = None;
        }
        card::menu(ui, &mut self.menu, &mut scene);
        if let Some(over) = model.over
            && over::show(ui, below, over, &mut self.draft, &mut scene)
        {
            self.sent = Some(model.saved);
        }
        let form = model.over == Some(Over::Report);
        if form && !self.form {
            over::begin(ui);
            ui.ctx().request_repaint();
        }
        self.form = form;
        over::note(ui, window, &mut scene);
        bar::window_buttons(ui, window, &scene);
        bar::edges(ui, window);

        let escape = ui.input(|i| i.key_pressed(Key::Escape));
        if escape {
            // what lies on top goes first
            if let Some((at, _)) = self.menu.take() {
                ui.memory_mut(|m| m.request_focus(id(("more", at))));
            } else if model.over.is_some() {
                let told = model.note.is_some();
                scene.say(if told { Msg::Forget } else { Msg::Close });
            }
        }
        scene.said
    }

    /// Is there a letter that would be lost with the window?
    pub fn has_letter(&self) -> bool {
        self.draft.is_told()
    }

    /// Fills the form in, for a frame of it.
    pub fn draft(&mut self, draft: Draft) {
        self.draft = draft;
    }

    /// Opens the menu of a card, for a frame of it.
    pub fn open_menu(&mut self, game: usize) {
        self.menu = Some((game, Rect::NOTHING));
    }

    /// A form that was saved is empty the next time; one that was not saved is as the player left it.
    fn forget_sent(&mut self, model: &Model) {
        let Some(before) = self.sent else { return };
        if model.saved > before {
            self.draft = Draft::default();
            self.sent = None;
        } else if matches!(model.note, Some(Note::NotSaved(_))) {
            self.sent = None;
        }
    }
}

/// A window with a few words and one button; true when it is pressed.
pub fn message(ui: &Ui, window: Rect, text: &str, close: &str) -> bool {
    let inner = window.shrink(24.0);
    ui.painter().rect_filled(window, 0.0, theme::BG);
    let hand = Hand::new(Weight::Regular, 14.0, theme::TEXT).lines(21.0);
    draw::wrapped(ui.painter(), inner.min, inner.width(), 4, text, hand);
    let row = inner.with_min_y(inner.bottom() - 36.0);
    let row = row.with_min_x(row.right() - 120.0);
    let pressed = draw::button(ui, id("close"), row, Button::Main(theme::ACCENT), close);
    pressed || ui.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter))
}

/// The name of a thing that is pressed: the same in every frame, wherever it stands.
pub(crate) fn id(of: impl std::hash::Hash + std::fmt::Debug) -> Id {
    Id::unique(("launcher", of))
}

#[cfg(test)]
mod tests;
