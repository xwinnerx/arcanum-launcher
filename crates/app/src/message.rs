//! A word to the player when the launcher does not open. Windows and macOS have a window for it; in Linux it is one of a program that may
//! not be there, so the launcher shows its own.

use std::error::Error;

use egui::{ViewportBuilder, ViewportCommand, vec2};
use launcher_core::NAME;
use launcher_core::system::System;
use launcher_platform::{HERE, ID};

use crate::launcher::{dress, icon};

pub fn show(text: &str, close: &'static str) {
    if HERE == System::Linux {
        if let Err(e) = own(text.to_owned(), close) {
            log::error!("{e}");
        }
        return;
    }
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(NAME)
        .set_description(text)
        .show();
}

struct Message {
    text: String,
    close: &'static str,
}

fn own(text: String, close: &'static str) -> Result<(), Box<dyn Error>> {
    let size = vec2(440.0, 180.0);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(NAME)
            .with_app_id(ID)
            .with_inner_size(size)
            .with_resizable(false)
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        NAME,
        options,
        Box::new(|context| {
            dress(&context.egui_ctx);
            Ok(Box::new(Message { text, close }))
        }),
    )?;
    Ok(())
}

impl eframe::App for Message {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let window = ui.ctx().viewport_rect();
        if launcher_ui::message(ui, window, &self.text, self.close) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }
}
