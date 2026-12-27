//! Values of the Windows registry. One that is not there is none, not an error: a store may not be installed.

#[cfg(windows)]
mod imp {
    use std::io;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::types::FromRegValue;

    fn get<T: FromRegValue>(root: super::Root, key: &str, name: &str) -> Option<T> {
        let root = match root {
            super::Root::User => HKEY_CURRENT_USER,
            super::Root::Machine => HKEY_LOCAL_MACHINE,
        };
        let key = RegKey::predef(root).open_subkey(key).ok()?;
        key.get_value(name).ok()
    }

    pub fn text(root: super::Root, key: &str, name: &str) -> Option<String> {
        get(root, key, name)
    }

    pub fn number(root: super::Root, key: &str, name: &str) -> Option<u32> {
        get(root, key, name)
    }

    pub fn list(root: super::Root, key: &str, name: &str) -> Vec<String> {
        get(root, key, name).unwrap_or_default()
    }

    pub fn write(key: &str, texts: &[(&str, String)], numbers: &[(&str, u32)]) -> io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(key)?;
        for (name, text) in texts {
            key.set_value(name, text)?;
        }
        for (name, number) in numbers {
            key.set_value(name, number)?;
        }
        Ok(())
    }

    pub fn remove(key: &str) -> io::Result<()> {
        match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(key) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn text(_: super::Root, _: &str, _: &str) -> Option<String> {
        None
    }

    pub fn number(_: super::Root, _: &str, _: &str) -> Option<u32> {
        None
    }

    pub fn list(_: super::Root, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }

    pub fn write(_: &str, _: &[(&str, String)], _: &[(&str, u32)]) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    pub fn remove(_: &str) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Root {
    User,
    Machine,
}

/// `write` and `remove` are for the player's own part of the registry.
pub use imp::{list, number, remove, text, write};
