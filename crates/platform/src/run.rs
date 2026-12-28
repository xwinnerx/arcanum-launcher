//! Programs: the game, and what the system shows a folder with.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};

use launcher_core::build::Start;

/// Where programs are looked for. One that is opened from Finder is not told of the folders of Homebrew, from where the player has `ffmpeg`.
fn with_homebrew(path: &str) -> String {
    let mut all: Vec<&str> = path.split(':').filter(|it| !it.is_empty()).collect();
    for folder in ["/opt/homebrew/bin", "/usr/local/bin"] {
        if !all.contains(&folder) {
            all.push(folder);
        }
    }
    all.join(":")
}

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
    if cfg!(target_os = "macos") {
        let path = std::env::var("PATH").unwrap_or_default();
        command.env("PATH", with_homebrew(&path));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.spawn()
}

/// Lets a file be started. Windows asks for nothing of the kind.
#[cfg(windows)]
pub fn may_run(_: &Path) -> io::Result<()> {
    Ok(())
}

/// Lets a copy be started if the file it was made of may be.
pub fn may_run_as(file: &Path, copy: &Path) -> io::Result<()> {
    #[cfg(not(windows))]
    if std::os::unix::fs::PermissionsExt::mode(&file.metadata()?.permissions()) & 0o111 != 0 {
        return may_run(copy);
    }
    let _ = (file, copy);
    Ok(())
}

#[cfg(not(windows))]
pub fn may_run(file: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let mut rights = std::fs::metadata(file)?.permissions();
    // a disk of Windows lets everything be started, and refuses to change that
    if rights.mode() & 0o100 != 0 {
        return Ok(());
    }
    rights.set_mode(rights.mode() | 0o755);
    std::fs::set_permissions(file, rights)
}

/// How a program ended. One that a signal ended has no code of its own: it is 128 and the number of the signal then, as every shell says.
#[cfg(windows)]
pub fn code(status: ExitStatus) -> Option<i32> {
    status.code()
}

#[cfg(not(windows))]
pub fn code(status: ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt as _;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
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
#[cfg(windows)]
pub fn show(path: &Path) -> io::Result<()> {
    explorer(path, "")
}

/// An error while the program runs: its file is not to be changed or taken away then.
#[cfg(windows)]
pub fn is_free(program: &Path) -> io::Result<()> {
    File::options().write(true).open(program).map(drop)
}

#[cfg(not(windows))]
pub fn is_free(program: &Path) -> io::Result<()> {
    program.metadata()?;
    match is_running(program) {
        true => Err(io::ErrorKind::ResourceBusy.into()),
        false => Ok(()),
    }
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

/// Each program that runs has a folder there, with a link to its file.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn is_running(program: &Path) -> bool {
    let Ok(program) = program.canonicalize() else {
        return false;
    };
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    // those of other players cannot be looked at, and are not this one's game
    all.filter_map(|one| std::fs::read_link(one.path().join("exe")).ok())
        .any(|exe| exe == program)
}

#[cfg(target_os = "macos")]
pub fn is_running(program: &Path) -> bool {
    let Ok(real) = program.canonicalize() else {
        return false;
    };
    let mut ps = Command::new("/bin/ps");
    // else letters that are not Latin come out as signs
    ps.env("LC_ALL", "en_US.UTF-8");
    let Ok(all) = ps.args(["-x", "-o", "comm="]).output() else {
        return false;
    };
    // the path it was started by, which may go through links
    let all = String::from_utf8_lossy(&all.stdout);
    let mut all = all.lines().map(|line| Path::new(line.trim_end()));
    all.any(|exe| exe == program || exe == real)
}

/// Opens the window of the system in which its protection is looked after. Nothing is changed there by itself.
pub fn show_security() -> io::Result<()> {
    let (program, what) = if cfg!(windows) {
        ("explorer.exe", "windowsdefender:")
    } else if cfg!(target_os = "macos") {
        (
            "/usr/bin/open",
            "x-apple.systempreferences:com.apple.preference.security",
        )
    } else {
        return Err(io::ErrorKind::Unsupported.into());
    };
    Command::new(program).arg(what).spawn().map(drop)
}

/// Opens the folder of a file with the file chosen in it.
#[cfg(windows)]
pub fn point_at(file: &Path) -> io::Result<()> {
    explorer(file, "/select,")
}

#[cfg(target_os = "macos")]
pub fn show(path: &Path) -> io::Result<()> {
    path.metadata()?;
    opened(Command::new("/usr/bin/open").arg(path))
}

#[cfg(target_os = "macos")]
pub fn point_at(file: &Path) -> io::Result<()> {
    file.metadata()?;
    opened(Command::new("/usr/bin/open").arg("-R").arg(file))
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn show(path: &Path) -> io::Result<()> {
    path.metadata()?;
    opened(Command::new("xdg-open").arg(path))
}

/// Not every program that shows folders there can choose a file in it.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn point_at(file: &Path) -> io::Result<()> {
    file.metadata()?;
    show(file.parent().unwrap_or(file))
}

/// What cannot be opened is said by the code of the program, within a moment as a rule. Some end only when their window is closed: that is
/// not waited for, but someone has to, or the program stays in the list of those that run.
#[cfg(not(windows))]
fn opened(command: &mut Command) -> io::Result<()> {
    command.stdin(Stdio::null()).stdout(Stdio::null());
    // it is the program that is missing, and not what it was to open
    let missing = |e: io::Error| io::Error::other(format!("{e}"));
    let mut child = command.spawn().map_err(missing)?;
    for _ in 0..60 {
        if let Some(status) = child.try_wait()? {
            return match status.success() {
                true => Ok(()),
                false => Err(io::Error::other(format!("{command:?}: {status}"))),
            };
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(windows)]
fn explorer(path: &Path, key: &str) -> io::Result<()> {
    // of a path that is not there Explorer shows another folder and says nothing
    path.metadata()?;
    // and it does not understand the other slashes
    let path: PathBuf = path.components().collect();
    use std::os::windows::process::CommandExt as _;
    let mut command = Command::new("explorer.exe");
    command.raw_arg(format!("{key}\"{}\"", path.display()));
    command.spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `xdg-open` says by its code that there is nothing to open a folder with.
    #[test]
    #[cfg(not(windows))]
    fn a_folder_that_did_not_open_is_told_of() {
        let sh = |script: &str| opened(Command::new("/bin/sh").args(["-c", script]));
        assert!(sh("exit 0").is_ok());
        assert!(sh("sleep 0.2; exit 3").is_err());
        let none = opened(&mut Command::new("/no/such/program")).unwrap_err();
        assert_ne!(none.kind(), io::ErrorKind::NotFound);
        // some programs end only with their window
        let begun = std::time::Instant::now();
        assert!(sh("sleep 20; exit 3").is_ok());
        assert!(begun.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn the_programs_of_homebrew_are_found() {
        assert_eq!(
            with_homebrew("/usr/bin:/bin"),
            "/usr/bin:/bin:/opt/homebrew/bin:/usr/local/bin"
        );
        // those the player has put first stay first
        assert_eq!(
            with_homebrew("/usr/local/bin:/usr/bin"),
            "/usr/local/bin:/usr/bin:/opt/homebrew/bin"
        );
        assert_eq!(with_homebrew(""), "/opt/homebrew/bin:/usr/local/bin");
    }

    /// A disk of Windows refuses to change the rights of a file, and lets everything be started. The files of the system refuse it too.
    #[test]
    #[cfg(not(windows))]
    fn what_may_be_started_already_is_left_alone() {
        may_run(Path::new("/bin/sh")).unwrap();
        let folder = std::env::temp_dir().join(format!("launcher-rights-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (plain, copy) = (folder.join("plain"), folder.join("copy"));
        std::fs::write(&plain, "#!/bin/sh\n").unwrap();
        std::fs::write(&copy, "#!/bin/sh\n").unwrap();
        may_run_as(&plain, &copy).unwrap();
        assert!(Command::new(&copy).status().is_err());
        may_run(&plain).unwrap();
        may_run_as(&plain, &copy).unwrap();
        assert!(Command::new(&copy).status().unwrap().success());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[cfg(not(windows))]
    fn a_program_that_dies_of_a_signal_has_a_code() {
        let of = |script: &str| {
            let done = Command::new("/bin/sh").args(["-c", script]).status();
            code(done.unwrap())
        };
        assert_eq!((of("exit 0"), of("exit 101")), (Some(0), Some(101)));
        // 11 is a segmentation fault, 6 a program that ends itself (abort), 9 what the system does when the memory is full
        for signal in [11, 6, 9] {
            assert_eq!(of(&format!("kill -{signal} $$")), Some(128 + signal));
        }
    }

    /// The program of the next test: these tests themselves under another name. A copy of one of the system would not do, for macOS ends it
    /// at once.
    #[test]
    #[cfg(not(windows))]
    fn waits_when_it_is_told_to() {
        if std::env::var_os("LAUNCHER_WAITS").is_some() {
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
    }

    #[test]
    #[cfg(not(windows))]
    fn a_program_that_runs_is_seen() {
        let folder = std::env::temp_dir().join(format!("launcher-runs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("game");
        std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        assert!(!is_running(&program) && !is_running(&folder.join("none")));
        assert!(is_free(&program).is_ok() && is_free(&folder.join("none")).is_err());
        let mut game = Command::new(&program);
        game.args(["--exact", "run::tests::waits_when_it_is_told_to"]);
        game.env("LAUNCHER_WAITS", "").stdout(Stdio::null());
        let mut game = game.spawn().unwrap();
        // it is this program for a moment before it is that one
        let seen = (0..50).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            is_running(&program)
        });
        // what did not work is to be told by the log of GitHub: no one here has a Mac
        assert!(seen, "it ended: {:?}", game.try_wait());
        assert!(is_free(&program).is_err());
        game.kill().unwrap();
        game.wait().unwrap();
        assert!(!is_running(&program));
        std::fs::remove_dir_all(folder).unwrap();
    }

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
