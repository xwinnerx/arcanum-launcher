//! The games the launcher knows, each from its folder in `ports/`.

use egui::ColorImage;
use launcher_core::card::Game;
use launcher_core::port::{News, Port};

struct Files {
    port: &'static str,
    news: &'static str,
    cover: &'static [u8],
}

macro_rules! port {
    ($id:literal) => {
        Files {
            port: include_str!(concat!("../../../ports/", $id, "/port.toml")),
            news: include_str!(concat!("../../../ports/", $id, "/news.toml")),
            cover: include_bytes!(concat!("../../../ports/", $id, "/cover.png")),
        }
    };
}

const PORTS: &[Files] = &[port!("arcanum")];

/// The games and their covers, in the order they stand on the shelf.
pub fn all() -> Result<(Vec<Game>, Vec<ColorImage>), Box<dyn std::error::Error>> {
    let mut games = Vec::new();
    let mut covers = Vec::new();
    for files in PORTS {
        games.push(Game::new(Port::read(files.port)?, News::read(files.news)?));
        let cover = image::load_from_memory(files.cover)?.into_rgb8();
        let size = [cover.width() as usize, cover.height() as usize];
        covers.push(ColorImage::from_rgb(size, cover.as_raw()));
    }
    Ok((games, covers))
}
