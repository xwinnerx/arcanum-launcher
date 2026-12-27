//! The launcher as a program of the player's Windows: its folder, its shortcuts and its line in "Apps". All of it is the player's own,
//! so no rights of an administrator are asked for.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use launcher_core::NAME;
use launcher_core::build::Version;

use crate::registry::{self, Root};
use crate::shortcut;

/// The name of the folder and of the key in the registry. It stays when the launcher is given another name.
const ID: &str = "arcanum-launcher";
const EXE: &str = "launcher.exe";
const LICENCES: &str = "licences.txt";
/// How the program is called while the one before it is still in its place.
const COMING: &str = "launcher.new";
/// What Windows gives the program from "Apps".
pub const REMOVE: &str = "--uninstall";
/// The values of the key that say which shortcuts were made.
const MENU: &str = "MenuShortcut";
const DESKTOP: &str = "DesktopShortcut";

/// Where everything goes.
#[derive(Clone, Debug)]
pub struct Place {
    programs: PathBuf,
    menu: PathBuf,
    desktop: PathBuf,
    /// Folders for what is thrown away; one may be on another disk than the programs.
    rubbish: Vec<PathBuf>,
    key: String,
}

/// What is installed.
pub struct Files<'a> {
    pub program: &'a [u8],
    pub licences: &'a str,
    pub version: Version,
}

impl Place {
    pub fn of_player() -> io::Result<Place> {
        let folders = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";
        let folder = |name: &str| {
            (registry::text(Root::User, folders, name).filter(|path| !path.is_empty()))
                .map(PathBuf::from)
                .ok_or_else(|| io::Error::other(format!("the folder {name:?} is not known")))
        };
        let local = PathBuf::from(
            std::env::var_os("LOCALAPPDATA")
                .ok_or_else(|| io::Error::other("LOCALAPPDATA is not set"))?,
        );
        Ok(Place {
            programs: local.join("Programs"),
            menu: folder("Programs")?,
            desktop: folder("Desktop")?,
            rubbish: vec![std::env::temp_dir(), local.join("Temp")],
            key: format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{ID}"),
        })
    }

    /// All of it in one folder, and the key under another name.
    pub fn at(folder: &Path, key: &str) -> Place {
        Place {
            programs: folder.join("Programs"),
            menu: folder.join("Menu"),
            desktop: folder.join("Desktop"),
            rubbish: vec![folder.join("Temp")],
            key: key.to_owned(),
        }
    }

    pub fn folder(&self) -> PathBuf {
        self.programs.join(ID)
    }

    pub fn exe(&self) -> PathBuf {
        self.folder().join(EXE)
    }

    /// Is this program the installed one?
    pub fn is(&self, exe: &Path) -> bool {
        match (self.exe().canonicalize(), exe.canonicalize()) {
            (Ok(installed), Ok(exe)) => installed == exe,
            _ => false,
        }
    }

    /// The version that is installed.
    pub fn version(&self) -> Option<Version> {
        let version = registry::text(Root::User, &self.key, "DisplayVersion")?;
        self.exe().is_file().then(|| version.parse().ok())?
    }

    pub fn has_desktop_shortcut(&self) -> bool {
        self.made(DESKTOP).is_some_and(|file| file.is_file())
    }

    fn made(&self, what: &str) -> Option<PathBuf> {
        let file = registry::text(Root::User, &self.key, what)?;
        (!file.is_empty()).then(|| file.into())
    }

    /// Puts the launcher in its place, over an older one too. What comes back is why a shortcut could not be made: the launcher is
    /// installed all the same.
    pub fn install(&self, files: &Files<'_>, desktop: bool) -> io::Result<Option<io::Error>> {
        self.throw_away();
        let folder = self.folder();
        fs::create_dir_all(&folder)?;
        let coming = folder.join(COMING);
        let put = write(&coming, files.program).and_then(|()| fs::rename(&coming, self.exe()));
        if let Err(e) = put {
            let _ = fs::remove_file(&coming);
            // only when there is nothing else in it
            let _ = fs::remove_dir(&folder);
            return Err(e);
        }
        fs::write(folder.join(LICENCES), files.licences)?;

        // the name may have been another one
        let old = [self.made(MENU), self.made(DESKTOP)];
        let name = format!("{NAME}.lnk");
        let new = [
            Some(self.menu.join(&name)),
            desktop.then(|| self.desktop.join(&name)),
        ];
        // "Apps" first: from now on there is something to be removed
        self.tell_windows(files, &new)?;
        for file in old.into_iter().flatten() {
            if !new.contains(&Some(file.clone())) {
                forget(&file);
            }
        }
        let link = shortcut::to(&self.exe(), NAME);
        let mut failed = None;
        for file in new.into_iter().flatten() {
            let made = (fs::create_dir_all(file.parent().unwrap_or(&folder)))
                .and_then(|()| write(&file, &link));
            if let Err(e) = made {
                log::warn!("{}: {e}", file.display());
                failed = Some(e);
            }
        }
        Ok(failed)
    }

    fn tell_windows(&self, files: &Files<'_>, shortcuts: &[Option<PathBuf>; 2]) -> io::Result<()> {
        let (exe, folder) = (self.exe(), self.folder());
        let path = |file: &Option<PathBuf>| {
            (file.as_ref()).map_or(String::new(), |file| file.display().to_string())
        };
        let texts = [
            ("DisplayName", NAME.to_owned()),
            ("DisplayVersion", files.version.to_string()),
            ("DisplayIcon", exe.display().to_string()),
            ("InstallLocation", folder.display().to_string()),
            ("UninstallString", format!("\"{}\" {REMOVE}", exe.display())),
            (MENU, path(&shortcuts[0])),
            (DESKTOP, path(&shortcuts[1])),
        ];
        let kilobytes = (files.program.len() + files.licences.len()) / 1024;
        let numbers = [
            ("EstimatedSize", kilobytes as u32),
            ("NoModify", 1),
            ("NoRepair", 1),
        ];
        registry::write(&self.key, &texts, &numbers)
    }

    /// Takes the launcher away. The program may be the one that runs: it cannot be deleted then, but it can be moved, and what is left of
    /// it lies among the temporary files. Once it is moved the rest goes as far as it can.
    pub fn remove(&self) -> io::Result<()> {
        let (exe, folder) = (self.exe(), self.folder());
        // a folder a program stands in cannot be removed
        let _ = std::env::set_current_dir(std::env::temp_dir());
        if exe.exists() {
            self.move_away(&exe)?;
        }
        for file in [self.made(MENU), self.made(DESKTOP)].into_iter().flatten() {
            forget(&file);
        }
        forget(&folder.join(LICENCES));
        forget(&folder.join(COMING));
        // not with all that is in it: what else is there is not ours
        if let Err(e) = fs::remove_dir(&folder)
            && e.kind() != io::ErrorKind::NotFound
        {
            log::warn!("{}: {e}", folder.display());
        }
        registry::remove(&self.key)
    }

    fn move_away(&self, exe: &Path) -> io::Result<()> {
        let name = format!("{ID}-{}.old", std::process::id());
        let mut last = io::Error::from(io::ErrorKind::NotFound);
        for folder in &self.rubbish {
            let to = folder.join(&name);
            match fs::create_dir_all(folder).and_then(|()| fs::rename(exe, &to)) {
                Ok(()) => {
                    let _ = fs::remove_file(to);
                    return Ok(());
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// Deletes what removing has left, when it does not run any more.
    fn throw_away(&self) {
        for folder in &self.rubbish {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let number = (name.strip_prefix(ID))
                    .and_then(|rest| rest.strip_prefix('-')?.strip_suffix(".old"));
                if number.is_some_and(|n| n.parse::<u32>().is_ok()) {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
}

/// The whole of a file, on the disk before anything is told of it. Written anew and not copied: a copy takes the mark with it that
/// Windows puts on what was downloaded, and the player has answered for that already.
fn write(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut out = File::create(file)?;
    out.write_all(bytes)?;
    out.sync_all()
}

fn forget(file: &Path) {
    if let Err(e) = fs::remove_file(file)
        && e.kind() != io::ErrorKind::NotFound
    {
        log::warn!("{}: {e}", file.display());
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    struct Stage(PathBuf, Place);

    impl Stage {
        fn new(name: &str) -> Stage {
            let name = format!("launcher-installed-{}-{name}", std::process::id());
            // letters of a name that is not English are in the paths of many players
            let folder = std::env::temp_dir().join(&name).join("Анна");
            fs::create_dir_all(&folder).unwrap();
            let place = Place::at(&folder, &format!(r"Software\{name}"));
            Stage(folder, place)
        }

        fn install(&self, program: &str, version: &str, desktop: bool) -> Option<io::Error> {
            let files = Files {
                program: program.as_bytes(),
                licences: "MIT",
                version: version.parse().unwrap(),
            };
            self.1.install(&files, desktop).unwrap()
        }

        fn all(&self) -> Vec<String> {
            fn walk(folder: &Path, root: &Path, out: &mut Vec<String>) {
                for entry in fs::read_dir(folder).unwrap().flatten() {
                    match entry.path() {
                        path if path.is_dir() => walk(&path, root, out),
                        path => out.push(path.strip_prefix(root).unwrap().display().to_string()),
                    }
                }
            }
            let mut out = vec![];
            walk(&self.0, &self.0, &mut out);
            out.sort();
            out
        }
    }

    impl Drop for Stage {
        fn drop(&mut self) {
            let _ = registry::remove(&self.1.key);
            let _ = fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    /// Only looked at: nothing is written there.
    #[test]
    fn the_folders_of_the_player_are_known() {
        let place = Place::of_player().unwrap();
        for folder in [&place.menu, &place.desktop, &place.rubbish[1]] {
            assert!(folder.is_dir(), "{}", folder.display());
        }
    }

    #[test]
    fn what_is_installed_is_removed_without_a_rest() {
        let stage = Stage::new("whole");
        let place = &stage.1;
        assert_eq!(place.version(), None);
        assert!(stage.install("one", "0.1.0", true).is_none());
        let link = format!("{NAME}.lnk");
        let mut all = vec![
            format!(r"Desktop\{link}"),
            format!(r"Menu\{link}"),
            r"Programs\arcanum-launcher\launcher.exe".to_owned(),
            r"Programs\arcanum-launcher\licences.txt".to_owned(),
        ];
        all.sort();
        assert_eq!(stage.all(), all);
        assert_eq!(place.version(), Some("0.1.0".parse().unwrap()));
        assert!(place.has_desktop_shortcut() && place.is(&place.exe()));
        let uninstall = registry::text(Root::User, &place.key, "UninstallString").unwrap();
        assert_eq!(
            uninstall,
            format!("\"{}\" --uninstall", place.exe().display())
        );

        // a newer one over it, and the player wants no shortcut on the desktop any more
        assert!(stage.install("two", "0.2.0", false).is_none());
        assert_eq!(fs::read_to_string(place.exe()).unwrap(), "two");
        assert_eq!(place.version(), Some("0.2.0".parse().unwrap()));
        assert!(!place.has_desktop_shortcut());

        place.remove().unwrap();
        assert!(stage.all().is_empty(), "{:?}", stage.all());
        assert!(!place.folder().exists());
        assert_eq!(place.version(), None);
        // once more there is nothing to do
        place.remove().unwrap();
    }

    #[test]
    fn what_the_player_put_there_stays() {
        let stage = Stage::new("own");
        stage.install("one", "0.1.0", false);
        let own = stage.1.folder().join("own.txt");
        fs::write(&own, "").unwrap();
        stage.1.remove().unwrap();
        assert!(own.is_file() && !stage.1.exe().exists());
    }

    #[test]
    fn without_a_shortcut_it_is_installed_all_the_same() {
        let stage = Stage::new("no-desktop");
        // a file stands where the folder should be
        fs::write(stage.0.join("Desktop"), "").unwrap();
        assert!(stage.install("one", "0.1.0", true).is_some());
        assert!(stage.1.version().is_some() && !stage.1.has_desktop_shortcut());
    }

    /// The program that runs removes itself: it is moved, not deleted.
    #[test]
    fn a_program_that_runs_is_removed_too() {
        let stage = Stage::new("runs");
        let shell = fs::read(std::env::var("ComSpec").unwrap()).unwrap();
        let files = Files {
            program: &shell,
            licences: "",
            version: "0.1.0".parse().unwrap(),
        };
        stage.1.install(&files, false).unwrap();
        let mut runs = std::process::Command::new(stage.1.exe())
            .args(["/c", "pause"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        stage.1.remove().unwrap();
        assert!(!stage.1.folder().exists() && stage.1.version().is_none());
        assert_eq!(stage.all().len(), 1, "only what runs is left");
        drop(runs.stdin.take());
        runs.wait().unwrap();
        stage.1.throw_away();
        assert!(stage.all().is_empty());
    }

    /// And opens by it what it leads to: here a shell that writes a file and is gone.
    #[test]
    fn windows_opens_the_shortcut() {
        let stage = Stage::new("open");
        let shell = fs::read(std::env::var("ComSpec").unwrap()).unwrap();
        let files = Files {
            program: &shell,
            licences: "",
            version: "0.1.0".parse().unwrap(),
        };
        stage.1.install(&files, true).unwrap();
        let link = stage.0.join("Desktop").join(format!("{NAME}.lnk"));
        let opened = "Start-Process -FilePath $env:LINK -ArgumentList '/c','echo opened> opened.txt' -WindowStyle Hidden -Wait";
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", opened])
            .env("LINK", &link)
            .output()
            .unwrap();
        // in the folder the shortcut names
        assert!(stage.1.folder().join("opened.txt").is_file());
    }

    /// Windows itself reads the shortcut, with the letters of the player's name in it.
    #[test]
    fn windows_understands_the_shortcut() {
        let stage = Stage::new("read");
        stage.install("one", "0.1.0", true);
        let link = stage.0.join("Desktop").join(format!("{NAME}.lnk"));
        let ask = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; $l=(New-Object -ComObject WScript.Shell).CreateShortcut($env:LINK); \
                   $l.TargetPath; $l.WorkingDirectory; $l.IconLocation";
        let said = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", ask])
            .env("LINK", &link)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&said.stdout).into_owned();
        let lines: Vec<&str> = said.lines().map(str::trim).collect();
        let exe = stage.1.exe().display().to_string();
        let folder = stage.1.folder().display().to_string();
        assert_eq!(lines, [exe.clone(), folder, format!("{exe},0")]);
    }
}
