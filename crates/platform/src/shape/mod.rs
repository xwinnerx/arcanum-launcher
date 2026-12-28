//! How a program that is installed looks to the system: the names of its files, its icon, and what leads to it.

#[cfg(windows)]
mod link;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod own;
#[cfg(not(any(windows, target_os = "macos")))]
#[path = "linux.rs"]
mod own;
#[cfg(windows)]
#[path = "windows.rs"]
mod own;

pub use own::*;

/// The icon of the launcher is drawn for Windows, as a file with pictures of many sizes. The others take one of them.
#[cfg(any(test, not(windows)))]
mod ico {
    /// The picture of 256 dots: PNG as it is.
    pub fn largest(ico: &[u8]) -> Option<&[u8]> {
        let long = |at: usize| Some(u32::from_le_bytes(ico.get(at..at + 4)?.try_into().ok()?));
        let count = usize::from(*ico.get(4)?);
        // 0 stands for 256
        let entry = (0..count).map(|n| 6 + 16 * n);
        let entry = entry.into_iter().find(|at| ico.get(*at) == Some(&0))?;
        let (size, from) = (long(entry + 8)? as usize, long(entry + 12)? as usize);
        let png = ico.get(from..from.checked_add(size)?)?;
        png.starts_with(b"\x89PNG").then_some(png)
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn the_icon_of_the_launcher_has_a_large_picture() {
            let ico = include_bytes!("../../../app/launcher.ico");
            let png = super::largest(ico).unwrap();
            // its width stands at the same place in every PNG
            assert_eq!(png[16..20], 256_u32.to_be_bytes());
            assert_eq!(super::largest(&ico[..40]), None);
            assert_eq!(super::largest(b""), None);
        }
    }
}
