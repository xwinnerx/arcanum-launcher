//! The look of the launcher: its colours, sizes and letters (docs/design.md). A colour is written nowhere else.

use std::sync::Arc;

use egui::epaint::text::TextOptions;
use egui::text::{FontData, FontDefinitions};
use egui::{Color32, FontFamily, FontId, Shadow, Stroke};
use launcher_core::port::{Colours, Rgb};
use launcher_core::words;

const fn rgb(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

pub const BG: Color32 = rgb(0x0F1014);
pub const PANEL: Color32 = rgb(0x17191F);
pub const HOVER: Color32 = rgb(0x1F222A);
pub const LINE: Color32 = rgb(0x2B2F39);
/// The line of a thing under the mouse, of an empty box and of a note.
pub const LINE_LIT: Color32 = rgb(0x4A4F5C);
pub const LINE_DASHED: Color32 = rgb(0x333845);
pub const TEXT: Color32 = rgb(0xEAE7E1);
pub const SOFT: Color32 = rgb(0xC9C6C0);
pub const MUTED: Color32 = rgb(0x9A9CA4);
pub const DIM: Color32 = rgb(0x6E717A);
pub const OFF_TEXT: Color32 = rgb(0x5C5F68);
pub const OFF_FILL: Color32 = rgb(0x14151A);
pub const OFF_LINE: Color32 = rgb(0x22252D);
pub const ERROR: Color32 = rgb(0xE5604D);
pub const GOOD: Color32 = rgb(0x5DBB7B);
pub const WARN: Color32 = rgb(0xE0A843);
/// Windows' own red of the button that closes a window.
pub const CLOSE: Color32 = rgb(0xC42B1C);
pub const WHITE: Color32 = Color32::WHITE;
/// What lies over the page while a window is open above it.
pub const VEIL: Color32 = Color32::from_rgba_premultiplied(8, 9, 11, 204);

/// The launcher's own accent, that of its first game.
pub const ACCENT: Accent = Accent {
    fill: rgb(0xD08A62),
    hot: rgb(0xFFDC82),
    pressed: rgb(0xAD7350),
    ink: rgb(0x1C0C04),
};

/// The colours of a main button.
#[derive(Clone, Copy, Debug)]
pub struct Accent {
    pub fill: Color32,
    pub hot: Color32,
    pub pressed: Color32,
    pub ink: Color32,
}

impl From<Colours> for Accent {
    fn from(of: Colours) -> Accent {
        let colour = |Rgb([r, g, b])| Color32::from_rgb(r, g, b);
        Accent {
            fill: colour(of.accent),
            hot: colour(of.hot),
            pressed: colour(of.pressed),
            ink: colour(of.ink),
        }
    }
}

pub const TOP: f32 = 56.0;
/// The room between the edge of the window and what stands in it.
pub const SIDE: f32 = 40.0;
pub const GAP: f32 = 24.0;
pub const ROUND_BUTTON: u8 = 6;
pub const ROUND_CARD: u8 = 10;
pub const BUTTON: f32 = 40.0;

pub const WINDOW: [f32; 2] = [1280.0, 800.0];
pub const WINDOW_MIN: [f32; 2] = [960.0, 600.0];
/// The window that installs the launcher.
pub const SETUP: [f32; 2] = [480.0, 540.0];

pub fn line() -> Stroke {
    Stroke::new(1.0, LINE)
}

pub fn shadow() -> Shadow {
    Shadow {
        offset: [0, 24],
        blur: 64,
        spread: 0,
        color: Color32::from_black_alpha(153),
    }
}

pub fn menu_shadow() -> Shadow {
    Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(140),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Semibold,
    Bold,
}

impl Weight {
    fn family(self) -> FontFamily {
        match self {
            Weight::Regular => FontFamily::Proportional,
            Weight::Semibold => FontFamily::Name("semibold".into()),
            Weight::Bold => FontFamily::Name("bold".into()),
        }
    }

    pub fn font(self, size: f32) -> FontId {
        FontId::new(size, self.family())
    }

    /// Every system has a font of its own, and there is room for words no wider than those of Segoe UI, Arial and Noto Sans. The letters of
    /// a wider one, as DejaVu Sans is, are made smaller by as much: else the ends of the words would be cut off.
    fn fitting(self, width: f32) -> f32 {
        // the widest of the three, as [`width`] measures it
        let most = match self {
            Weight::Regular => 46.4,
            Weight::Semibold | Weight::Bold => 49.7,
        };
        (most / width).min(1.0)
    }
}

/// The font files of the system the launcher is written with. One that is not there is stood in for by the library's own.
#[derive(Clone, Debug, Default)]
pub struct Fonts {
    pub regular: Option<Vec<u8>>,
    pub semibold: Option<Vec<u8>>,
    pub bold: Option<Vec<u8>>,
}

impl Fonts {
    pub fn install(self, ctx: &egui::Context) {
        let mut all = FontDefinitions::default();
        let own = all.families[&FontFamily::Proportional].clone();
        let files = [
            (Weight::Regular, "regular", self.regular),
            (Weight::Semibold, "semibold", self.semibold),
            (Weight::Bold, "bold", self.bold),
        ];
        for (weight, name, file) in files {
            let mut names = own.clone();
            if let Some(file) = file {
                let mut font = FontData::from_owned(file);
                font.tweak.scale = weight.fitting(width(&font));
                all.font_data.insert(name.to_owned(), Arc::new(font));
                names.insert(0, name.to_owned());
            }
            all.families.insert(weight.family(), names);
        }
        ctx.set_fonts(all);
    }
}

/// How wide a font is: that of [`words::SAMPLE`], in parts of its size.
fn width(font: &FontData) -> f32 {
    const SIZE: f32 = 100.0;
    let family = FontFamily::Proportional;
    let mut only = FontDefinitions::empty();
    let name = "measured".to_owned();
    only.font_data.insert(name.clone(), Arc::new(font.clone()));
    only.families
        .insert(FontFamily::Monospace, vec![name.clone()]);
    only.families.insert(family.clone(), vec![name]);
    let mut fonts = egui::epaint::text::Fonts::new(TextOptions::default(), only);
    let mut fonts = fonts.with_pixels_per_point(1.0);
    let line = fonts.layout_no_wrap(words::SAMPLE.to_owned(), FontId::new(SIZE, family), TEXT);
    line.size().x / SIZE
}

/// The look of what the library draws itself: the fields for text, the bar that scrolls.
pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = BG;
        visuals.window_fill = PANEL;
        visuals.extreme_bg_color = BG;
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = Color32::from_rgb(0x5A, 0x3E, 0x2E);
        visuals.selection.stroke = Stroke::new(1.0, TEXT);
        visuals.text_cursor.stroke = Stroke::new(1.5, TEXT);
        // the page under a window is veiled, not faded
        visuals.disabled_alpha = 1.0;
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
        ] {
            widget.bg_fill = LINE;
            widget.fg_stroke.color = LINE_LIT;
        }
        style.spacing.scroll.bar_width = 6.0;
        style.spacing.scroll.floating = true;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_font_is_made_smaller_and_no_other() {
        assert_eq!(Weight::Regular.fitting(43.2), 1.0);
        assert_eq!(Weight::Bold.fitting(47.6), 1.0);
        // DejaVu Sans
        assert!((Weight::Regular.fitting(50.9) * 50.9 - 46.4).abs() < 0.01);
        // the font of the library itself is measured: a sum of real letters, and more than nothing
        let all = FontDefinitions::default();
        let own = &all.font_data["Ubuntu-Light"];
        let once = width(own);
        assert!((35.0..60.0).contains(&once), "{once}");
        let mut half = FontData::clone(own);
        half.tweak.scale = 0.5;
        assert!((width(&half) * 2.0 - once).abs() < 0.5);
    }
}
