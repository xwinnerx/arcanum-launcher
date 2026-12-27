//! Values of the Windows registry. One that is not there is none, not an error: a store may not be installed.

#[cfg(windows)]
mod imp {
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

    pub fn list(root: super::Root, key: &str, name: &str) -> Vec<String> {
        get(root, key, name).unwrap_or_default()
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn text(_: super::Root, _: &str, _: &str) -> Option<String> {
        None
    }

    pub fn list(_: super::Root, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Root {
    User,
    Machine,
}

pub use imp::{list, text};
