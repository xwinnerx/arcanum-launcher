//! The systems the launcher is made for. Which of them it runs on is told by `platform`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    Linux,
    Mac,
}

impl System {
    pub const ALL: [System; 3] = [System::Windows, System::Linux, System::Mac];

    /// The list of versions for this system. That of Windows has the name every launcher given out before knows.
    pub const fn list(self) -> &'static str {
        match self {
            System::Windows => "versions.toml",
            System::Linux => "versions-linux.toml",
            System::Mac => "versions-macos.toml",
        }
    }

    /// Whose list it is, as it is signed: that of one system is not taken for that of another.
    pub fn list_of(self, whose: &str) -> String {
        match self {
            System::Windows => whose.to_owned(),
            System::Linux => format!("{whose} for Linux"),
            System::Mac => format!("{whose} for macOS"),
        }
    }

    /// How a program for this system begins.
    pub fn is_program(self, bytes: &[u8]) -> bool {
        let begins: &[&[u8]] = match self {
            System::Windows => &[b"MZ"],
            System::Linux => &[b"\x7fELF"],
            // for two kinds of processors at once, and for one
            System::Mac => &[&[0xCA, 0xFE, 0xBA, 0xBE], &[0xCF, 0xFA, 0xED, 0xFE]],
        };
        begins.iter().any(|begin| bytes.starts_with(begin))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_systems_share_a_list() {
        let [windows, linux, mac] = System::ALL.map(|it| (it.list(), it.list_of("launcher")));
        assert_eq!(windows, ("versions.toml", "launcher".to_owned()));
        assert!(windows.0 != linux.0 && linux.0 != mac.0 && mac.0 != windows.0);
        assert!(windows.1 != linux.1 && linux.1 != mac.1 && mac.1 != windows.1);
    }
}
