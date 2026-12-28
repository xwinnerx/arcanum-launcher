//! Puts the icon and the words of "Properties" into the program for Windows. They are written as a file of resources (`.res`), which the
//! linker takes as it is: no compiler of resources is needed.

use std::path::Path;
use std::{env, fs, io};

use launcher_core::NAME;
use launcher_core::build::Version;

fn main() -> io::Result<()> {
    println!("cargo::rerun-if-changed=launcher.ico");
    println!("cargo::rerun-if-changed=build.rs");
    let of = |name: &str| env::var(name).unwrap_or_default();
    // `cargo xtask update` builds a launcher of another version than the sources are of
    println!("cargo::rerun-if-env-changed=LAUNCHER_AS");
    let own = env::var("LAUNCHER_AS").unwrap_or_else(|_| of("CARGO_PKG_VERSION"));
    println!("cargo::rustc-env=LAUNCHER_VERSION={own}");
    let words = own.parse::<Version>().map_err(io::Error::other)?.words();
    fs::write(Path::new(&of("OUT_DIR")).join("version.bin"), words)?;
    if of("CARGO_CFG_TARGET_OS") != "windows" || of("CARGO_CFG_TARGET_ENV") != "msvc" {
        return Ok(());
    }
    let ico = fs::read("launcher.ico")?;
    let mut res = resource(0, 0, &[]);
    let short = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let long = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]);
    // the same list as in the file, but with the numbers of the pictures and not their places
    let mut group = ico[..6].to_vec();
    for n in 0..short(4) {
        let entry = 6 + 16 * usize::from(n);
        let (size, from) = (long(entry + 8) as usize, long(entry + 12) as usize);
        res.extend(resource(ICON, n + 1, &ico[from..from + size]));
        group.extend(&ico[entry..entry + 12]);
        group.extend((n + 1).to_le_bytes());
    }
    res.extend(resource(ICONS, 1, &group));
    res.extend(resource(VERSION, 1, &version(&own)));
    let file = Path::new(&of("OUT_DIR")).join("launcher.res");
    fs::write(&file, res)?;
    println!("cargo::rustc-link-arg-bins={}", file.display());
    Ok(())
}

const ICON: u16 = 3;
const ICONS: u16 = 14;
const VERSION: u16 = 16;

fn resource(kind: u16, number: u16, data: &[u8]) -> Vec<u8> {
    const ENGLISH: u16 = 0x0409;
    const HEAD: u32 = 32;
    let mut out = vec![];
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(HEAD.to_le_bytes());
    for number in [0xFFFF, kind, 0xFFFF, number] {
        out.extend(number.to_le_bytes());
    }
    out.extend([0; 6]);
    out.extend((if kind == 0 { 0 } else { ENGLISH }).to_le_bytes());
    out.extend([0; 8]);
    out.extend(data);
    even(&mut out);
    out
}

/// Everything begins at a multiple of four.
fn even(out: &mut Vec<u8>) {
    out.resize(out.len().next_multiple_of(4), 0);
}

/// "VS_VERSIONINFO".
fn version(version: &str) -> Vec<u8> {
    let mut numbers = version.split('.').map(|n| n.parse::<u32>().unwrap_or(0));
    let mut next = || numbers.next().unwrap_or(0);
    let (high, low) = ((next() << 16) | next(), next() << 16);
    const SIGNATURE: u32 = 0xFEEF_04BD;
    const FOR_WINDOWS: u32 = 0x0004_0004;
    const PROGRAM: u32 = 1;
    let fixed: Vec<u8> = [
        SIGNATURE,
        0x0001_0000,
        high,
        low,
        high,
        low,
        0x3F,
        0,
        FOR_WINDOWS,
        PROGRAM,
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let texts = [
        ("FileDescription", NAME),
        ("FileVersion", version),
        ("InternalName", "launcher"),
        ("OriginalFilename", "launcher.exe"),
        ("ProductName", NAME),
        ("ProductVersion", version),
    ];
    let texts = texts.map(|(name, text)| {
        let letters = letters(text);
        let count = letters.len() / 2;
        node(name, true, count, &letters, &[])
    });
    // English, in Unicode
    let table = node("040904B0", true, 0, &[], &texts);
    let words = node("StringFileInfo", true, 0, &[], &[table]);
    let language = node("Translation", false, 4, &[0x09, 0x04, 0xB0, 0x04], &[]);
    let languages = node("VarFileInfo", true, 0, &[], &[language]);
    node(
        "VS_VERSION_INFO",
        false,
        fixed.len(),
        &fixed,
        &[words, languages],
    )
}

fn letters(text: &str) -> Vec<u8> {
    let all = text.encode_utf16().chain([0]);
    all.flat_map(u16::to_le_bytes).collect()
}

fn node(name: &str, is_text: bool, count: usize, value: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0; 2];
    out.extend((count as u16).to_le_bytes());
    out.extend(u16::from(is_text).to_le_bytes());
    out.extend(letters(name));
    even(&mut out);
    out.extend(value);
    for node in inside {
        even(&mut out);
        out.extend(node);
    }
    let long = out.len() as u16;
    out[..2].copy_from_slice(&long.to_le_bytes());
    out
}
