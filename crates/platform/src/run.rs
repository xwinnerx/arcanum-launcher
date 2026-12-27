//! Programs: the game, and Explorer to show a folder.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use launcher_core::build::Start;

/// Starts a game without a console; what it says goes to `log`, or nowhere without one. It lives on when the launcher is closed.
pub fn game(start: &Start, folder: &Path, log: Option<File>) -> io::Result<Child> {
    let (out, errors) = match log {
        Some(log) => (log.try_clone()?.into(), log.into()),
        None => (Stdio::null(), Stdio::null()),
    };
    let mut command = Command::new(&start.exe);
    command
        .args(&start.args)
        .envs(start.env.iter().map(|(name, value)| (name, value)))
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(errors);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.spawn()
}

/// Starts a program that goes on by itself, in its own folder: the folder a program stands in can be neither deleted nor taken out with its
/// disk.
pub fn program(exe: &Path) -> io::Result<()> {
    let folder = exe.parent().unwrap_or(Path::new("."));
    (Command::new(exe).current_dir(folder).spawn()).map(drop)
}

/// Opens a folder, or a file in the program it belongs to.
pub fn show(path: &Path) -> io::Result<()> {
    explorer(path, "")
}

/// Opens the folder of a file with the file chosen in it.
pub fn point_at(file: &Path) -> io::Result<()> {
    explorer(file, "/select,")
}

fn explorer(path: &Path, key: &str) -> io::Result<()> {
    // of a path that is not there Explorer shows another folder and says nothing
    path.metadata()?;
    // and it does not understand the other slashes
    let path: PathBuf = path.components().collect();
    let mut command = Command::new("explorer.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.raw_arg(format!("{key}\"{}\"", path.display()));
    }
    #[cfg(not(windows))]
    command.arg(format!("{key}{}", path.display()));
    command.spawn().map(drop)
}
