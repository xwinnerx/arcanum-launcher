//! The key of the owner, and lists of versions signed with it (`launcher_core::signed`). The secret half is never in the project: on this
//! computer it is a file in the owner's own folder, at GitHub a secret of the repository, where `.github/sign.mjs` signs with it.

use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use launcher_core::release::Releases;
use launcher_core::signed;

use crate::Done;

/// What the secret of the repository is called.
const SECRET: &str = "RELEASE_KEY";
const PUBLIC: &str = "crates/core/release.pub";

fn file() -> Result<PathBuf, String> {
    let user = std::env::var("USERPROFILE").map_err(|e| format!("USERPROFILE: {e}"))?;
    Ok(Path::new(&user).join("winner-remake.key"))
}

/// Makes the key, once, and writes its public half where the launcher is built with it.
pub fn key(root: &Path) -> Done {
    let file = file()?;
    let say = |e: std::io::Error| format!("{}: {e}", file.display());
    if !file.exists() {
        let mut secret = [0; 32];
        getrandom::fill(&mut secret).map_err(|e| e.to_string())?;
        let mut new = File::create_new(&file).map_err(say)?;
        writeln!(new, "{}", signed::hex(&secret)).map_err(say)?;
        new.sync_all().map_err(say)?;
        println!("the secret key: {}", file.display());
    }
    let public = signed::public(&read(&fs::read_to_string(&file).map_err(say)?)?);
    let place = root.join(PUBLIC);
    let mut text = fs::read_to_string(&place).map_err(|e| format!("{PUBLIC}: {e}"))?;
    if !signed::keys_in(&text).contains(&public) {
        text = format!("{}\n{}\n", text.trim_end(), signed::hex(&public));
        fs::write(&place, text).map_err(|e| format!("{PUBLIC}: {e}"))?;
    }
    println!(
        "\
its public half is in {PUBLIC}: commit that file

1. Put a copy of the secret key where it will not be lost. Without it the launchers that are given out cannot be updated.
2. At GitHub: Settings, Secrets and variables, Actions, New repository secret. Name: {SECRET}. Value: the line in the file.
3. Show the secret key to no one, and do not send it anywhere else."
    );
    Ok(())
}

/// Signs the list `versions.toml` in that folder as that of the versions `of`.
pub fn sign(of: &str, folder: &Path) -> Done {
    let file = file()?;
    let secret = fs::read_to_string(&file)
        .map_err(|e| format!("{}: {e}\nThere is no key: cargo xtask key", file.display()))?;
    let list = folder.join("versions.toml");
    let say = |e: std::io::Error| format!("{}: {e}", list.display());
    let text = signed_by(
        &fs::read_to_string(&list).map_err(say)?,
        of,
        &read(&secret)?,
    )?;
    // the launcher would refuse it, and no one would learn why
    signed::read(&text, of, &signed::keys())
        .map_err(|e| format!("{e}: the key is not the one in {PUBLIC}"))?;
    fs::write(&list, text).map_err(say)?;
    println!("{}: signed", list.display());
    Ok(())
}

/// What cannot be read is not signed.
pub fn signed_by(list: &str, of: &str, secret: &[u8; 32]) -> Result<String, String> {
    Releases::read(list)?;
    Ok(signed::sign(list, of, secret))
}

fn read(text: &str) -> Result<[u8; 32], String> {
    // what it is instead is not told: it may be a secret all the same
    signed::bytes(text.trim()).ok_or_else(|| "the secret key is not 64 digits".to_owned())
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    /// At GitHub the list is signed by a script: the libraries this program is built with are kept away from the key there.
    #[test]
    #[ignore = "runs node"]
    fn the_script_signs_as_this_program_does() {
        let folder = std::env::temp_dir().join(format!("launcher-sign-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (list, keys) = (folder.join("versions.toml"), folder.join("release.pub"));
        let secret = [5; 32];
        let public = signed::hex(&signed::public(&secret));
        fs::write(&keys, format!("# the owner's\n{public}\n")).unwrap();
        let text = Releases { all: vec![] }.write().unwrap() + "# Аркан\n";
        let ours = signed_by(&text, "launcher", &secret).unwrap();
        let script = |secret: &str| {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
            let mut node = Command::new("node");
            node.arg(root.join(".github/sign.mjs")).arg("launcher");
            node.arg(&list).arg(&keys).env(SECRET, secret);
            node.output().unwrap()
        };
        // the second time there is a signature on it already
        for text in [&text, &ours] {
            fs::write(&list, text).unwrap();
            let done = script(&signed::hex(&secret));
            let said = String::from_utf8_lossy(&done.stderr);
            assert!(done.status.success(), "{said}");
            assert_eq!(fs::read_to_string(&list).unwrap(), ours);
        }
        // the key of someone else, and none; what it is instead is not told
        for wrong in [signed::hex(&[6; 32]), String::new(), "abc123".to_owned()] {
            let done = script(&wrong);
            let said = String::from_utf8_lossy(&done.stderr);
            assert!(!done.status.success());
            assert!(wrong.is_empty() || !said.contains(&wrong), "{said}");
            assert_eq!(fs::read_to_string(&list).unwrap(), ours);
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
