//! Room on a disk.

use std::fs::File;
use std::io;
use std::path::Path;

/// No file of a FAT32 disk may be larger than 4 GB.
const PIECE: u64 = 2 * 1024 * 1024 * 1024;

/// Is there room for so many bytes on the disk of this folder? It is asked for them: files of that length are made, with nothing written into
/// them, and are gone again at once. So quotas are seen too.
pub fn has_room(folder: &Path, bytes: u64) -> io::Result<bool> {
    let (mut held, mut left) = (vec![], bytes);
    while left > 0 {
        let piece = left.min(PIECE);
        let file = passing(&folder.join(format!("room-{}", held.len())))?;
        match file.set_len(piece) {
            Err(e) if e.kind() == io::ErrorKind::StorageFull => return Ok(false),
            done => done?,
        }
        held.push(file);
        left -= piece;
    }
    Ok(true)
}

/// A file that is deleted when it is closed, whatever becomes of this program.
#[cfg(windows)]
fn passing(file: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt as _;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const DELETE: u32 = 0x0001_0000;
    const DELETE_ON_CLOSE: u32 = 0x0400_0000;
    let mut how = File::options();
    how.write(true).create(true).truncate(true);
    how.access_mode(GENERIC_WRITE | DELETE);
    how.custom_flags(DELETE_ON_CLOSE).open(file)
}

#[cfg(not(windows))]
fn passing(file: &Path) -> io::Result<File> {
    let made = File::create(file)?;
    std::fs::remove_file(file)?;
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_is_asked_for_and_given_back() {
        let folder = std::env::temp_dir().join(format!("launcher-room-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(has_room(&folder, 0).unwrap());
        assert!(has_room(&folder, 1024 * 1024).unwrap());
        assert!(!has_room(&folder, 1 << 50).unwrap());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
