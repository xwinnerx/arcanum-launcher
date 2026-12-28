//! Room on a disk.

use std::io;
use std::path::Path;

/// Is there room for so many bytes on the disk of this folder? What this user may still take counts, where the system sets a limit.
pub fn has_room(folder: &Path, bytes: u64) -> io::Result<bool> {
    Ok(fs4::available_space(folder)? >= bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_is_asked_for_and_nothing_is_taken() {
        let folder = std::env::temp_dir().join(format!("launcher-room-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // a file made in it, though it is gone again, would change the time of the folder
        let changed = || std::fs::metadata(&folder).unwrap().modified().unwrap();
        let before = changed();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(has_room(&folder, 0).unwrap());
        assert!(has_room(&folder, 1024 * 1024).unwrap());
        assert!(!has_room(&folder, u64::MAX).unwrap());
        assert_eq!(changed(), before);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
