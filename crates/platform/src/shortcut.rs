//! A shortcut of Windows, written byte by byte as "[MS-SHLLINK]: Shell Link (.LNK) Binary File Format" tells: the system's own way to
//! make one asks for `unsafe`.

use std::path::Path;

/// The shortcut to a program, with the icon from the file `icon`; the folder it starts in is its own.
pub fn to(program: &Path, icon: &Path, about: &str) -> Vec<u8> {
    const HAS_LINK_INFO: u32 = 1 << 1;
    const HAS_NAME: u32 = 1 << 2;
    const HAS_FOLDER: u32 = 1 << 4;
    const HAS_ICON: u32 = 1 << 6;
    const IS_UNICODE: u32 = 1 << 7;
    const HAS_ITEMS: u32 = 1;
    let flags = HAS_ITEMS | HAS_LINK_INFO | HAS_NAME | HAS_FOLDER | HAS_ICON | IS_UNICODE;
    const CLASS: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
    const ARCHIVE: u32 = 0x20;
    const SHOW_NORMAL: u32 = 1;

    let path = program.display().to_string();
    let folder = program.parent().unwrap_or(program).display().to_string();
    let mut out = vec![];
    let long = |out: &mut Vec<u8>, number: u32| out.extend(number.to_le_bytes());
    long(&mut out, 0x4C);
    out.extend(CLASS);
    long(&mut out, flags);
    long(&mut out, ARCHIVE);
    // three times and the size of the file: only to find it again when it was moved
    out.extend([0; 28]);
    long(&mut out, 0); // the first icon
    long(&mut out, SHOW_NORMAL);
    out.extend([0; 12]);
    out.extend(items(&path));
    out.extend(place(&path));
    let icon = icon.display().to_string();
    for text in [about, &folder, &icon] {
        let letters: Vec<u16> = text.encode_utf16().collect();
        out.extend((letters.len() as u16).to_le_bytes());
        out.extend(letters.iter().flat_map(|letter| letter.to_le_bytes()));
    }
    // no more blocks
    out.extend([0; 4]);
    out
}

/// "LinkTargetIDList": the way Explorer goes to the program, from "This PC" through the disk and each folder. Without it Windows shows
/// no target.
fn items(path: &str) -> Vec<u8> {
    // "This PC", {20D04FE0-3AEA-1069-A2D8-08002B30309D}
    const COMPUTER: [u8; 18] = [
        0x1F, 0x50, 0xE0, 0x4F, 0xD0, 0x20, 0xEA, 0x3A, 0x69, 0x10, 0xA2, 0xD8, 0x08, 0, 0x2B,
        0x30, 0x30, 0x9D,
    ];
    const DISK: u8 = 0x2F;
    // with their names in letters of two bytes
    const FOLDER: u8 = 0x35;
    const FILE: u8 = 0x36;
    let mut parts = path.split('\\');
    let mut disk = vec![DISK];
    disk.extend(parts.next().unwrap_or_default().bytes());
    disk.push(b'\\');
    disk.resize(23, 0);
    let mut all = vec![COMPUTER.to_vec(), disk];
    let mut parts = parts.peekable();
    while let Some(name) = parts.next() {
        let (kind, about) = match parts.peek() {
            Some(_) => (FOLDER, 0x10),
            None => (FILE, 0x20),
        };
        // the size and the time are not told
        let mut item = vec![kind, 0, 0, 0, 0, 0, 0, 0, 0, 0, about, 0];
        item.extend((name.encode_utf16().chain([0])).flat_map(u16::to_le_bytes));
        all.push(item);
    }
    let mut list = vec![];
    for item in all {
        list.extend((item.len() as u16 + 2).to_le_bytes());
        list.extend(item);
    }
    list.extend([0; 2]);
    let mut out = (list.len() as u16).to_le_bytes().to_vec();
    out.extend(list);
    out
}

/// "LinkInfo": where the program is, for old readers in plain letters and for the others in all.
fn place(path: &str) -> Vec<u8> {
    const HEAD: u32 = 0x24;
    const ON_A_DISK: u32 = 1;
    // a disk of this computer, without a number or a name
    const DISK: [u8; 17] = [17, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 16, 0, 0, 0, 0];
    let plain: Vec<u8> = (path.chars())
        .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
        .chain([0])
        .collect();
    let all: Vec<u8> = (path.encode_utf16().chain([0]))
        .flat_map(u16::to_le_bytes)
        .collect();
    let plain_at = HEAD + DISK.len() as u32;
    let rest_at = plain_at + plain.len() as u32;
    let all_at = rest_at + 1;
    let all_rest_at = all_at + all.len() as u32;
    let size = all_rest_at + 2;
    let head = [
        size,
        HEAD,
        ON_A_DISK,
        HEAD,
        plain_at,
        0,
        rest_at,
        all_at,
        all_rest_at,
    ];
    let mut out: Vec<u8> = head.into_iter().flat_map(u32::to_le_bytes).collect();
    out.extend(DISK);
    out.extend(plain);
    out.push(0);
    out.extend(all);
    out.extend([0; 2]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_as_long_as_it_says() {
        let program = Path::new(r"C:\Users\Анна\launcher.exe");
        let link = to(program, Path::new(r"C:\Users\Анна\icon.ico"), "Лаунчер");
        let number = |at: usize| u32::from_le_bytes(link[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(number(0), 0x4C);
        let items = usize::from(u16::from_le_bytes([link[0x4C], link[0x4D]]));
        let info = 0x4C + 2 + items;
        let after = info + number(info);
        // the letters of the last path in it, up to its end
        let all_at = info + number(info + 28);
        let path: Vec<u16> = (link[all_at..after - 4].chunks(2))
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        assert_eq!(
            String::from_utf16(&path).unwrap(),
            r"C:\Users\Анна\launcher.exe"
        );
        // three texts and the end
        let mut at = after;
        for _ in 0..3 {
            at += 2 + 2 * usize::from(u16::from_le_bytes([link[at], link[at + 1]]));
        }
        assert_eq!(at + 4, link.len());
    }
}
