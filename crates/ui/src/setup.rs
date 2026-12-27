//! The window that installs the launcher and takes it away: a small one, with the cover, a few words and at most two buttons.

use egui::{Align2, Rect, Ui, pos2, vec2};
use launcher_core::NAME;
use launcher_core::model::{Msg, Why};
use launcher_core::setup::{Left, Setup, Stage, Step, What};

use crate::cover::Cover;
use crate::draw::{self, Button, Hand, SMALL, TITLE};
use crate::theme::{self, Weight};
use crate::{Scene, id};

const COVER: f32 = 220.0;
const ABOUT: Hand = Hand::new(Weight::Regular, 14.0, theme::SOFT).lines(21.0);

pub fn show(ui: &Ui, below: Rect, setup: Setup, cover: Option<&mut Cover>, scene: &mut Scene<'_>) {
    let (words, own) = (scene.words, scene.model.own.version);
    if let Some(cover) = cover {
        let rect = below
            .with_max_y(below.top() + COVER)
            .shrink2(vec2(1.0, 0.0));
        let (texture, uv) = cover.texture(ui.ctx(), "cover", rect.size());
        ui.painter().image(texture, rect, uv, theme::WHITE);
        ui.painter()
            .hline(rect.x_range(), rect.bottom() + 0.5, theme::line());
    }
    let inner = Rect::from_min_max(
        pos2(below.left() + 28.0, below.top() + COVER + 22.0),
        pos2(below.right() - 28.0, below.bottom() - 28.0),
    );
    let (title, about) = match (setup.what, setup.stage) {
        (What::Remove, Stage::Done(_)) => {
            let about = match setup.left {
                Left::Nothing => words.removed_all_about,
                Left::Saves => words.removed_about,
                Left::Other => words.removed_other_about,
            };
            (words.removed, about.to_owned())
        }
        (What::Remove, _) if setup.ticked => {
            (words.remove_title, words.remove_all_about.to_owned())
        }
        (What::Remove, _) => (words.remove_title, words.remove_about.to_owned()),
        (What::Update, Stage::Failed(_)) => (NAME, words.own_not_updated_about.to_owned()),
        (What::Update, _) => (NAME, words.own_update_about.to_owned()),
        (What::Install(_), Stage::Done(None)) => (NAME, words.setup_done.to_owned()),
        (What::Install(_), Stage::Done(Some(_))) => (NAME, words.setup_done_bare.to_owned()),
        (What::Install(have), _) => {
            let about = match have {
                None => words.setup_about.to_owned(),
                Some(have) if have < own => {
                    format!("{} {}", words.setup_update(have, own), words.setup_over)
                }
                Some(have) if have == own => words.setup_same.to_owned(),
                Some(_) => words.setup_newer.to_owned(),
            };
            (NAME, about)
        }
    };
    let title = draw::text(ui.painter(), inner.min, Align2::LEFT_TOP, title, TITLE);
    if setup.what != What::Remove {
        let at = pos2(inner.right(), title.center().y + 4.0);
        let version = words.version_only(own);
        draw::text(ui.painter(), at, Align2::RIGHT_CENTER, &version, SMALL);
    }
    let from = pos2(inner.left(), title.bottom() + 8.0);
    let about = draw::wrapped(ui.painter(), from, inner.width(), 3, &about, ABOUT);

    let row = inner.with_min_y(inner.bottom() - theme::BUTTON);
    let told = match setup.stage {
        Stage::Failed(Why::Busy) if setup.what == What::Remove => {
            Some((words.files_are_held.to_owned(), theme::ERROR))
        }
        Stage::Failed(why) => {
            let what = match setup.what {
                What::Install(_) => words.not_loaded,
                What::Update => words.own_not_loaded,
                What::Remove => words.not_removed,
            };
            Some((format!("{what}: {}", words.why(why)), theme::ERROR))
        }
        Stage::NotBrought(why) => {
            let text = format!("{}: {}", words.not_brought, words.why(why));
            Some((text, theme::ERROR))
        }
        Stage::Done(Some(why)) if why.is_of_protection() => {
            Some((words.setup_allow_shortcut.to_owned(), theme::WARN))
        }
        Stage::Done(Some(why)) => {
            let text = format!("{}: {}", words.setup_no_shortcut, words.why(why));
            Some((text, theme::WARN))
        }
        _ => None,
    };
    if let Some((text, colour)) = told {
        let from = pos2(inner.left(), about.bottom() + 8.0);
        let hand = SMALL.coloured(colour);
        draw::wrapped(ui.painter(), from, inner.width(), 2, &text, hand);
    }
    if setup.has_box(own) {
        let mut ticked = setup.ticked;
        let at = pos2(inner.left(), row.top() - 36.0);
        let name = match setup.what {
            What::Install(_) | What::Update => words.setup_desktop,
            What::Remove => words.remove_box,
        };
        if draw::check(ui, id("box"), at, &mut ticked, name, theme::ACCENT).1 {
            scene.say(Msg::Tick(ticked));
        }
    }
    buttons(ui, row, setup, scene);
}

fn buttons(ui: &Ui, row: Rect, setup: Setup, scene: &mut Scene<'_>) {
    const GAP: f32 = 10.0;
    let words = scene.words;
    if setup.stage == Stage::Working {
        let name = match setup.what {
            What::Install(_) => words.setup_working,
            What::Update => words.own_updating,
            What::Remove => words.removing,
        };
        draw::button_off(ui, row, name);
        return;
    }
    let (plain, main) = setup.steps(scene.model.own.version);
    let half = (row.width() - GAP) / 2.0;
    let (left, right) = match (plain, main) {
        (Some(_), Some(_)) => (
            row.with_max_x(row.left() + half),
            row.with_min_x(row.right() - half),
        ),
        _ => (row, row),
    };
    for (step, rect, kind) in [
        (plain, left, Button::Plain),
        (main, right, Button::Main(theme::ACCENT)),
    ] {
        let Some(step) = step else { continue };
        let again = plain == Some(Step::Install);
        let asked = !matches!(setup.stage, Stage::Done(_));
        let name = match step {
            Step::Install if setup.what == What::Update => words.try_again,
            Step::Install if again => words.setup_again,
            Step::Install => words.install,
            Step::Remove => words.remove,
            Step::Open => words.setup_open,
            Step::ShowRest => words.open_folder,
            Step::Close if asked => words.cancel,
            Step::Close => words.close,
        };
        if draw::button(ui, id(("step", step)), rect, kind, name) {
            scene.say(Msg::Setup(step));
        }
    }
}
