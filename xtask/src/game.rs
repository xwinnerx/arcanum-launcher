//! The game as it can be given out: built from the last commit of its project, in a folder of this one. Its own folder is only read, and
//! what is being worked on there is left alone.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use zip::ZipArchive;

use crate::{Done, dist};

pub struct Game {
    pub exe: PathBuf,
    /// Where it was built from.
    pub sources: PathBuf,
    /// When that was committed.
    pub committed: SystemTime,
}

/// Unlike the build of every day it has the C library inside, to start on a clean Windows, and names no folder of this computer.
pub fn build(root: &Path) -> Result<Game, String> {
    let sources = root.join("target/game-source");
    let project = root.join(dist::PROJECT);
    let commit = take_sources(&project, &sources)?;
    println!("the game of commit {commit}");
    let seconds = git(&project, &["show", "-s", "--format=%ct", &commit])?;
    let seconds = seconds.parse().map_err(|e| format!("{seconds}: {e}"))?;
    let committed = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
    let user = dist::user()?;
    let flags = format!(
        "target.x86_64-pc-windows-msvc.rustflags=['-Ctarget-feature=+crt-static','--remap-path-prefix={user}=~']"
    );
    let folder = root.join("target/game-build");
    let done = Command::new(env!("CARGO"))
        .args(["--config", &flags, "build", "--release", "--locked"])
        .args(["--package", "arc-dat"])
        .env("CARGO_TARGET_DIR", &folder)
        // what the game's project says of a build for the players
        .env("CARGO_INCREMENTAL", "0")
        .current_dir(&sources)
        .status();
    match done {
        Ok(status) if status.success() => {}
        Ok(_) => return Err("the game was not built".to_owned()),
        Err(e) => return Err(format!("cargo: {e}")),
    }
    let exe = folder.join("release/arc-dat.exe");
    dist::says_nothing_of_this_computer(&exe)?;
    starts_on_a_clean_windows(&exe)?;
    Ok(Game {
        exe,
        sources,
        committed,
    })
}

/// The files of the last commit, not those that are changed and not committed yet.
fn take_sources(project: &Path, to: &Path) -> Result<String, String> {
    let commit = git(project, &["rev-parse", "HEAD"])?;
    // written last: without it the sources are not all there
    let mark = to.join("commit.txt");
    if fs::read_to_string(&mark).is_ok_and(|here| here == commit) {
        return Ok(commit);
    }
    let say = |what: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", what.display());
    if to.exists() {
        fs::remove_dir_all(to).map_err(|e| say(to, &e))?;
    }
    let archive = to.with_extension("zip");
    let file = std::path::absolute(&archive).map_err(|e| e.to_string())?;
    let file = file.display().to_string();
    let how = ["archive", "--format=zip", "--output", &file, &commit];
    git(project, &how)?;
    let zip = File::open(&archive).map_err(|e| say(&archive, &e))?;
    ZipArchive::new(zip)
        .and_then(|mut zip| zip.extract(to))
        .map_err(|e| say(&archive, &e))?;
    fs::remove_file(&archive).map_err(|e| say(&archive, &e))?;
    fs::write(&mark, &commit).map_err(|e| say(&mark, &e))?;
    Ok(commit)
}

fn git(project: &Path, args: &[&str]) -> Result<String, String> {
    let mut git = Command::new("git");
    git.arg("-C").arg(project).args(args);
    let done = git.output().map_err(|e| format!("git: {e}"))?;
    match done.status.success() {
        true => Ok(String::from_utf8_lossy(&done.stdout).trim().to_owned()),
        false => Err(String::from_utf8_lossy(&done.stderr).into_owned()),
    }
}

/// Does it do without the package of Visual C++?
fn starts_on_a_clean_windows(exe: &Path) -> Done {
    let bytes = fs::read(exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    let asks = |name: &[u8]| (bytes.windows(name.len())).any(|it| it.eq_ignore_ascii_case(name));
    match asks(b"vcruntime140.dll") || asks(b"msvcp140.dll") {
        true => Err(format!("{}: it needs Visual C++", exe.display())),
        false => Ok(()),
    }
}
