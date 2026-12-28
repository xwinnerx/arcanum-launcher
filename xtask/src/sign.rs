//! The key of the owner, and lists of versions signed with it (`launcher_core::signed`). The secret half is never in the project: on this
//! computer it is a file in the owner's own folder, at GitHub a secret of the repository, where `.github/sign.mjs` signs with it.

use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use launcher_core::release::Releases;
use launcher_core::signed;
use launcher_core::system::System;

use crate::{Done, dist, packs};

/// What the secret of the repository is called.
const SECRET: &str = "RELEASE_KEY";
const PUBLIC: &str = "crates/core/release.pub";

fn file() -> Result<PathBuf, String> {
    Ok(Path::new(&dist::user()?).join("winner-remake.key"))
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

/// Signs the list of versions in that folder as that `of` the launcher or a game; for another system than Windows as `launcher for Linux`.
pub fn sign(of: &str, folder: &Path) -> Done {
    let file = file()?;
    let secret = fs::read_to_string(&file)
        .map_err(|e| format!("{}: {e}\nThere is no key: cargo xtask key", file.display()))?;
    let list = list_in(of, folder);
    let say = |e: std::io::Error| format!("{}: {e}", list.display());
    let text = fs::read_to_string(&list).map_err(say)?;
    look_through(&Releases::read(&text)?, folder)?;
    let text = signed_by(&text, of, &read(&secret)?)?;
    // the launcher would refuse it, and no one would learn why
    signed::read(&text, of, &signed::keys())
        .map_err(|e| format!("{e}: the key is not the one in {PUBLIC}"))?;
    fs::write(&list, text).map_err(say)?;
    println!("{}: signed", list.display());
    Ok(())
}

/// The list of the system that is named in whose it is.
fn list_in(of: &str, folder: &Path) -> PathBuf {
    let own = System::ALL.into_iter().find(|system| {
        // that of Windows has nothing added to it
        *system != System::Windows && of.ends_with(&system.list_of(""))
    });
    folder.join(own.unwrap_or(System::Windows).list())
}

/// What is signed is given out next: each file has to lie beside the list and be as it says, and no version may name this computer.
fn look_through(list: &Releases, folder: &Path) -> Done {
    for release in &list.all {
        for piece in [release.own()].iter().chain(&release.packs) {
            let file = folder.join(&piece.archive);
            if !packs::is_whole(&file, piece) {
                let file = file.display();
                return Err(format!("{file}: it is not there as the list says"));
            }
            packs::say_nothing(&file)
                .map_err(|e| format!("{e}\n{} is not to be given out", release.version))?;
        }
    }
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

    #[test]
    fn what_names_this_computer_is_not_signed() {
        let folder = std::env::temp_dir().join(format!("launcher-look-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let of = |text: &str| {
            fs::write(folder.join("game.toml"), text).unwrap();
            let files = vec![(folder.join("game.toml"), "game.toml".to_owned())];
            // as it was packed before anyone looked at this
            let mut zip = zip::ZipWriter::new(File::create(folder.join("a.zip")).unwrap());
            for (file, name) in files {
                let how = zip::write::SimpleFileOptions::DEFAULT;
                zip.start_file(name, how).unwrap();
                zip.write_all(&fs::read(file).unwrap()).unwrap();
            }
            zip.finish().unwrap();
            let (size, sha256) = packs::sum(&folder.join("a.zip")).unwrap();
            let list = format!(
                "[[version]]\nversion = \"0.2.0\"\narchive = \"a.zip\"\nsize = {size}\nsha256 = \"{sha256}\"\n"
            );
            Releases::read(&list).unwrap()
        };
        let named = of(&crate::dist::user().unwrap());
        assert!(look_through(&named, &folder).is_err());
        let right = of("nothing of it");
        assert_eq!(look_through(&right, &folder), Ok(()));
        // a pack is given out too
        let mut with_pack = right.clone();
        let pack = named.all[0].own();
        of(&crate::dist::user().unwrap());
        fs::rename(folder.join("a.zip"), folder.join("b.zip")).unwrap();
        of("nothing of it");
        with_pack.all[0].packs = vec![launcher_core::release::Piece {
            archive: "b.zip".to_owned(),
            ..pack
        }];
        assert!(look_through(&with_pack, &folder).is_err());
        // it is another file by now
        of("something else");
        assert!(look_through(&right, &folder).is_err());
        fs::remove_file(folder.join("a.zip")).unwrap();
        assert!(look_through(&right, &folder).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[ignore = "runs node"]
    fn the_script_of_the_table_does_what_it_should() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut node = Command::new("node");
        let done = node
            .arg("--test")
            .arg(root.join("feedback/test.mjs"))
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stdout)
        );
    }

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
