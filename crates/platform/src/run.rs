//! Programs: the game, and Explorer to show a folder.

use std::ffi::OsString;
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
pub fn program(exe: &Path, args: &[OsString]) -> io::Result<()> {
    let folder = exe.parent().unwrap_or(Path::new("."));
    (Command::new(exe).args(args).current_dir(folder).spawn()).map(drop)
}

/// Deletes a program that still runs: a program cannot delete itself, so the shell of Windows waits for its end, half a minute at most.
#[cfg(windows)]
pub fn delete_later(program: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let system = std::env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    let system = Path::new(&system).join("System32");
    // the path goes by a variable that is read last (/v:on), for no letter in it to be taken for a command
    let wait = r#"/d /v:on /c "for /l %i in (1,1,30) do @(del /f /q "!LEFT!" 2>nul & if not exist "!LEFT!" (exit) else ping -n 2 127.0.0.1 >nul)""#;
    Command::new(system.join("cmd.exe"))
        .raw_arg(wait)
        .env("LEFT", program)
        .current_dir(&system)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
}

#[cfg(not(windows))]
pub fn delete_later(program: &Path) -> io::Result<()> {
    std::fs::remove_file(program)
}

/// Opens a folder, or a file in the program it belongs to.
pub fn show(path: &Path) -> io::Result<()> {
    explorer(path, "")
}

/// Does this program run? No one may write to one that does, but it may be given another name. Who only reads it, as the antivirus and
/// programs for backups do, lets neither be done.
#[cfg(windows)]
pub fn is_running(program: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt as _;
    const DELETE: u32 = 0x0001_0000;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    let write = File::options().write(true).open(program);
    let held = write.is_err_and(|e| e.raw_os_error() == Some(ERROR_SHARING_VIOLATION));
    held && File::options().access_mode(DELETE).open(program).is_ok()
}

#[cfg(not(windows))]
pub fn is_running(_: &Path) -> bool {
    false
}

/// Opens the window of Windows in which its protection is looked after. Nothing is changed there by itself.
pub fn show_security() -> io::Result<()> {
    Command::new("explorer.exe")
        .arg("windowsdefender:")
        .spawn()
        .map(drop)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn a_program_that_is_only_read_does_not_run() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let folder = std::env::temp_dir().join(format!("launcher-runs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("game.exe");
        let system = std::env::var("SystemRoot").unwrap();
        std::fs::copy(Path::new(&system).join("System32/ping.exe"), &program).unwrap();
        assert!(!is_running(&program) && !is_running(&folder.join("none.exe")));
        const TO_READ: u32 = 1;
        let reader = File::options()
            .read(true)
            .share_mode(TO_READ)
            .open(&program)
            .unwrap();
        assert!(!is_running(&program));
        drop(reader);
        let mut game = Command::new(&program);
        let mut game = game
            .args(["-n", "30", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        assert!(is_running(&program));
        game.kill().unwrap();
        game.wait().unwrap();
        assert!(!is_running(&program));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn a_program_is_deleted_whatever_letters_are_in_its_path() {
        let name = format!(
            "launcher-later-{}-100%igor & (Аня)! ^x.old",
            std::process::id()
        );
        let file = std::env::temp_dir().join(name);
        std::fs::write(&file, "").unwrap();
        delete_later(&file).unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while file.exists() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(!file.exists());
    }
}
