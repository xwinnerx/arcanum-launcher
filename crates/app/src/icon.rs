//! The sign of the launcher: "play" on a plate of its accent. The window takes it from here, the program from `launcher.ico`, which is
//! written by `cargo xtask icon`.

use std::io::Cursor;

use image::{ImageFormat, RgbaImage};
use launcher_ui::theme;

/// The dots of the sign on a square, `size` on a side.
pub fn rgba(size: u32) -> Vec<u8> {
    let (plate, ink) = (theme::ACCENT.fill, theme::ACCENT.ink);
    // it is thought out on a square of 64
    let scale = 64.0 / size as f32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for i in 0..size * size {
        let (x, y) = (
            ((i % size) as f32 + 0.5) * scale,
            ((i / size) as f32 + 0.5) * scale,
        );
        // how far the dot is outside of a square with round corners
        let away = |v: f32| ((v - 32.0).abs() - 18.0).max(0.0);
        let cover = ((12.5 - away(x).hypot(away(y))) / scale + 0.5).clamp(0.0, 1.0);
        // the triangle points right: narrower the further from its left side
        let half = (47.0 - x) * 0.62;
        let inside = (half - (y - 32.0).abs()).min(x - 23.0);
        let inside = (inside / scale).clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| (f32::from(a) * (1.0 - inside) + f32::from(b) * inside) as u8;
        rgba.extend([
            mix(plate.r(), ink.r()),
            mix(plate.g(), ink.g()),
            mix(plate.b(), ink.b()),
            (cover * 255.0) as u8,
        ]);
    }
    rgba
}

/// The file with the sign in the sizes Windows asks for.
pub fn ico() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    const SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];
    let mut pictures = vec![];
    for size in SIZES {
        let picture = RgbaImage::from_raw(size, size, rgba(size)).ok_or("the icon is short")?;
        let mut png = Cursor::new(vec![]);
        picture.write_to(&mut png, ImageFormat::Png)?;
        pictures.push(png.into_inner());
    }
    let mut out = vec![0, 0, 1, 0];
    out.extend((SIZES.len() as u16).to_le_bytes());
    let mut at = 6 + 16 * SIZES.len();
    for (size, png) in SIZES.iter().zip(&pictures) {
        // 256 is written as 0
        out.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((png.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += png.len();
    }
    out.extend(pictures.concat());
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_program_has_the_sign_of_the_window() {
        let file: &[u8] = include_bytes!("../launcher.ico");
        assert!(file == super::ico().unwrap(), "cargo xtask icon");
    }
}
