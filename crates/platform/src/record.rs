//! What is known of the launcher that is installed. Windows has a key in the registry for it, its line in "Apps"; elsewhere it is a file
//! beside the program.

#[cfg(windows)]
mod imp {
    use crate::registry::{self, Root};

    pub fn text(record: &str, name: &str) -> Option<String> {
        registry::text(Root::User, record, name)
    }

    pub use registry::{remove, write};
}

#[cfg(not(windows))]
mod imp {
    use std::fs;
    use std::io;
    use std::path::Path;

    /// `DisplayVersion=0.1.0`, a line to each.
    pub fn text(record: &str, name: &str) -> Option<String> {
        let all = fs::read_to_string(record).ok()?;
        let mut lines = all.lines().filter_map(|line| line.split_once('='));
        lines
            .find(|(it, _)| *it == name)
            .map(|(_, value)| value.to_owned())
    }

    pub fn write(record: &str, texts: &[(&str, String)], _: &[(&str, u32)]) -> io::Result<()> {
        let lines = texts
            .iter()
            .filter(|(_, value)| !value.contains(['\n', '\r']));
        let text: String = lines
            .map(|(name, value)| format!("{name}={value}\n"))
            .collect();
        fs::create_dir_all(Path::new(record).parent().unwrap_or(Path::new(".")))?;
        fs::write(record, text)
    }

    pub fn remove(record: &str) -> io::Result<()> {
        match fs::remove_file(record) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }
}

pub use imp::{remove, text, write};
