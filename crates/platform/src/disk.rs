//! Room on a disk.

#[cfg(windows)]
use std::fs::File;
use std::io;
use std::path::Path;

/// No file of a FAT32 disk may be larger than 4 GB.
#[cfg(windows)]
const PIECE: u64 = 2 * 1024 * 1024 * 1024;

/// Is there room for so many bytes on the disk of this folder? It is asked for them: files of that length are made, with nothing written into
/// them, and are gone again at once. So quotas are seen too.
#[cfg(windows)]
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

/// Is there room for so many bytes on the disk of this folder? A file without anything in it takes no room there, however long it is, so
/// `df` is asked, which every such system has.
#[cfg(not(windows))]
pub fn has_room(folder: &Path, bytes: u64) -> io::Result<bool> {
    let mut df = std::process::Command::new("df");
    let done = df
        .args(["-P", "-k"])
        .arg(folder)
        .env("LC_ALL", "C")
        .output()?;
    let text = String::from_utf8_lossy(&done.stdout);
    let free = free_in(&text).ok_or_else(|| io::Error::other(format!("df: {text:?}")))?;
    Ok(free >= bytes)
}

/// "Filesystem 1024-blocks Used Available Capacity Mounted on", and a line with that. The name of a disk may have spaces: the numbers are
/// counted from the per cent.
#[cfg(any(not(windows), test))]
fn free_in(text: &str) -> Option<u64> {
    let words: Vec<&str> = text.lines().nth(1)?.split_whitespace().collect();
    let percent = words.iter().position(|word| {
        (word.strip_suffix('%')).is_some_and(|number| number.parse::<u32>().is_ok())
    })?;
    let blocks: u64 = words.get(percent.checked_sub(1)?)?.parse().ok()?;
    blocks.checked_mul(1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_df_says_is_read() {
        let of = |line: &str| {
            free_in(&format!(
                "Filesystem 1024-blocks Used Available Capacity Mounted on\n{line}\n"
            ))
        };
        assert_eq!(of("/dev/sda1 100 60 40 60% /"), Some(40 * 1024));
        assert_eq!(of("map auto home 0 0 0 100% /home/a b"), Some(0));
        assert_eq!(of("/dev/sda1 100 60 - - /"), None);
        assert_eq!(free_in(""), None);
    }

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
