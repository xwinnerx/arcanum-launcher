//! What people download to install the launcher on other systems than Windows. There the program alone would do too, but a file from the
//! internet may not be started until the player allows it, and an archive keeps that it may. Updates bring the program alone.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use launcher_core::NAME;
use launcher_core::build::Version;
use launcher_core::system::System;

use crate::{Done, dist};

/// Puts it beside the program and the list.
pub fn for_people(root: &Path, version: Version, place: &Path) -> Done {
    let folder = root.join("target/given");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let program = place.join(dist::file_name(version));
    let name = NAME.to_lowercase().replace(' ', "-");
    let place = std::path::absolute(place).map_err(|e| e.to_string())?;
    match dist::HERE {
        System::Windows => Ok(()),
        System::Linux => {
            dist::copy(&program, &folder.join(&name))?;
            run("chmod", &["755".into(), folder.join(&name)])?;
            let archive = place.join(format!("{name}-{version}-linux.tar.gz"));
            let mut tar = Command::new("tar");
            // it names no one, and the same program gives the same archive
            tar.args(["--owner=0", "--group=0", "--numeric-owner", "--sort=name"]);
            tar.args(["--mtime=1980-01-01", "-czf"]).arg(archive);
            done(tar.arg("-C").arg(&folder).arg(&name))
        }
        System::Mac => {
            // the launcher itself knows how it looks when it is installed
            run("chmod", &["755".into(), program.clone()])?;
            done(Command::new(&program).arg("--lay-out").arg(&folder))?;
            let app = folder.join("Programs").join(format!("{NAME}.app"));
            let archive = place.join(format!("{name}-{version}-macos.zip"));
            let mut ditto = Command::new("ditto");
            done(
                ditto
                    .args(["-c", "-k", "--keepParent"])
                    .arg(app)
                    .arg(archive),
            )
        }
    }
}

/// One program for both kinds of processors.
pub fn for_every_mac(root: &Path, version: Version) -> Result<PathBuf, String> {
    let mut parts = vec![];
    for target in dist::MACS {
        dist::release_as(Some(version), &["build", "--target", target], &[])?;
        parts.push(root.join("target").join(target).join("release/launcher"));
    }
    let whole = dist::program(root);
    fs::create_dir_all(root.join("target/release")).map_err(|e| e.to_string())?;
    let mut lipo = Command::new("lipo");
    done(lipo.args(["-create", "-output"]).arg(&whole).args(parts))?;
    Ok(whole)
}

fn run(program: &str, args: &[PathBuf]) -> Done {
    done(Command::new(program).args(args))
}

fn done(command: &mut Command) -> Done {
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{command:?}: {status}")),
        Err(e) => Err(format!("{command:?}: {e}")),
    }
}
