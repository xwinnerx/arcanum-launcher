//! The sign of the launcher, from `launcher.ico`: the program has it for Explorer and the shortcuts, the window for the taskbar.
//! `cargo xtask icon` draws it.

pub const FILE: &[u8] = include_bytes!("../launcher.ico");

/// The picture of that size as rows of RGBA; none when the file has no such.
pub fn rgba(size: u8) -> Option<Vec<u8>> {
    let long = |at: usize| Some(u32::from_le_bytes(FILE.get(at..at + 4)?.try_into().ok()?));
    let entries = FILE.get(6..)?.chunks(16).take(usize::from(FILE[4]));
    let entry = entries.enumerate().find(|(_, entry)| entry[0] == size)?.0;
    let (many, from) = (long(6 + 16 * entry + 8)?, long(6 + 16 * entry + 12)?);
    let png = FILE.get(from as usize..)?.get(..many as usize)?;
    Some(image::load_from_memory(png).ok()?.into_rgba8().into_raw())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_file_has_every_size_windows_asks_for() {
        // 0 is 256
        for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 0] {
            let side = if size == 0 { 256 } else { usize::from(size) };
            let picture = super::rgba(size).unwrap_or_default();
            assert_eq!(picture.len(), side * side * 4, "{side}");
            // the corners are empty, the middle is not
            assert_eq!(
                (picture[3], picture[(side / 2 * side + side / 2) * 4 + 3]),
                (0, 255)
            );
        }
    }
}
