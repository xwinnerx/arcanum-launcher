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
    pub icon: &'a [u8],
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
        self.made(DESKTOP).is_some()
    }

    /// The shortcut that was made, if it is still there and leads to the launcher. The desktop may have been moved since then, to
    /// OneDrive or another disk, and the shortcut with it.
    fn made(&self, what: &str) -> Option<PathBuf> {
        let file = registry::text(Root::User, &self.key, what).filter(|file| !file.is_empty())?;
        let file = PathBuf::from(file);
        let folder = if what == MENU {
            &self.menu
        } else {
            &self.desktop
        };
        let moved = folder.join(file.file_name()?);
        [file, moved].into_iter().find(|file| Self::is_ours(file))
    }

    /// Does this shortcut lead to the launcher? One of the same name may be another program's. The folder is looked for and not the whole
    /// path: Windows leaves that out when it writes a shortcut anew, for another icon.
    fn is_ours(shortcut: &Path) -> bool {
        let id: Vec<u8> = ID.encode_utf16().flat_map(u16::to_le_bytes).collect();
        fs::read(shortcut).is_ok_and(|bytes| bytes.windows(id.len()).any(|part| part == id))
    }

    /// Puts the launcher in its place, over an older one too. What comes back is why a shortcut could not be made: the launcher is
    /// installed all the same.
    pub fn install(&self, files: &Files<'_>, desktop: bool) -> io::Result<Option<io::Error>> {
        self.throw_away();
        let folder = self.folder();
        // with a line in "Apps" it is an installed one that has lost its program
        let told = registry::text(Root::User, &self.key, "DisplayVersion").is_some();
        let first = !told && !self.exe().exists();
        // the name may have been another one
        let old = [self.made(MENU), self.made(DESKTOP)];
        let name = format!("{NAME}.lnk");
        let mut failed = None;
        let new = [
            Some(self.menu.join(&name)),
            desktop.then(|| self.desktop.join(&name)),
        ]
        .map(|file| {
            // another program's shortcut is neither written over nor taken for ours
            let taken = |file: &PathBuf| file.exists() && !Self::is_ours(file);
            if file.as_ref().is_some_and(taken) {
                failed = Some(io::ErrorKind::AlreadyExists.into());
                return None;
            }
            file
        });

        let done = (self.put(files)).and_then(|()| match self.tell_windows(files, &new) {
            // the new program is in its place and opens; only the line in "Apps" is that of the version before
            Err(e) if !first => {
                log::warn!("\"Apps\": {e}");
                Ok(())
            }
            done => done,
        });
        if let Err(e) = done {
            forget(&folder.join(COMING));
            if first {
                // nothing is left of what did not come to its end
                forget(&self.exe());
                forget(&folder.join(LICENCES));
                self.forget_icons(None);
                let _ = registry::remove(&self.key);
                // only when there is nothing else in it
                let _ = fs::remove_dir(&folder);
            }
            return Err(e);
        }
        for file in old.into_iter().flatten() {
            if !new.contains(&Some(file.clone())) {
                forget(&file);
            }
        }
        let icon = self.icon(files.icon);
        let link = shortcut::to(&self.exe(), &icon, NAME);
        for file in new.into_iter().flatten() {
            let made = (fs::create_dir_all(file.parent().unwrap_or(&folder)))
                .and_then(|()| write(&file, &link));
            if let Err(e) = made {
                log::warn!("{}: {e}", file.display());
                failed = Some(e);
            }
        }
        self.forget_icons(Some(&icon));
        Ok(failed)
    }

    /// Windows remembers a picture by the path of its file and does not look whether it has changed: another picture has another name.
    fn icon(&self, picture: &[u8]) -> PathBuf {
        // FNV-1a
        let sum = (picture.iter()).fold(0x811C_9DC5_u32, |sum, byte| {
            (sum ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
        });
        self.folder().join(format!("icon-{sum:08x}.ico"))
    }

    /// Deletes the icons of the launchers before, all but the one that is needed.
    fn forget_icons(&self, but: Option<&Path>) {
        for entry in fs::read_dir(self.folder()).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let sum = (name.strip_prefix("icon-")).and_then(|rest| rest.strip_suffix(".ico"));
            if sum.is_some_and(|sum| u32::from_str_radix(sum, 16).is_ok())
                && but != Some(&entry.path())
            {
                forget(&entry.path());
            }
        }
    }

    /// The files, the program last.
    fn put(&self, files: &Files<'_>) -> io::Result<()> {
        let folder = self.folder();
        let coming = folder.join(COMING);
        fs::create_dir_all(&folder)?;
        write(&coming, files.program)?;
        fs::write(folder.join(LICENCES), files.licences)?;
        write(&self.icon(files.icon), files.icon)?;
        fs::rename(&coming, self.exe())
    }

    fn tell_windows(&self, files: &Files<'_>, shortcuts: &[Option<PathBuf>; 2]) -> io::Result<()> {
        let (exe, folder) = (self.exe(), self.folder());
        let path = |file: &Option<PathBuf>| {
            (file.as_ref()).map_or(String::new(), |file| file.display().to_string())
        };
        let texts = [
            ("DisplayName", NAME.to_owned()),
            ("DisplayVersion", files.version.to_string()),
            ("DisplayIcon", self.icon(files.icon).display().to_string()),
            ("InstallLocation", folder.display().to_string()),
            ("UninstallString", format!("\"{}\" {REMOVE}", exe.display())),
            (MENU, path(&shortcuts[0])),
            (DESKTOP, path(&shortcuts[1])),
        ];
        let kilobytes = (files.program.len() + files.icon.len() + files.licences.len()) / 1024;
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
        self.throw_away();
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
        self.forget_icons(None);
        // not with all that is in it: what else is there is not ours
        if let Err(e) = fs::remove_dir(&folder)
            && e.kind() != io::ErrorKind::NotFound
        {
            log::warn!("{}: {e}", folder.display());
        }
        registry::remove(&self.key)
    }

    /// This program among the temporary files, after it has removed itself. It can be deleted when it does not run any more.
    pub fn rest(&self) -> Option<PathBuf> {
        let all = self.rubbish.iter().map(|folder| folder.join(rest_name()));
        all.into_iter().find(|file| file.is_file())
    }

    fn move_away(&self, exe: &Path) -> io::Result<()> {
        let mut last = io::Error::from(io::ErrorKind::NotFound);
        for folder in &self.rubbish {
            let to = folder.join(rest_name());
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

/// Puts the launcher over the program `exe`, one that is carried about and not installed: Windows is not told of it.
pub fn put_over(exe: &Path, files: &Files<'_>) -> io::Result<()> {
    let coming = exe.with_file_name(COMING);
    let done = write(&coming, files.program)
        .and_then(|()| fs::write(exe.with_file_name(LICENCES), files.licences))
        .and_then(|()| fs::rename(&coming, exe));
    if done.is_err() {
        forget(&coming);
    }
    done
}

fn rest_name() -> String {
    format!("{ID}-{}.old", std::process::id())
}

/// The whole of a file, on the disk before anything is told of it. Written anew and not copied: a copy takes the mark with it that
/// Windows puts on what was downloaded, and the player has answered for that already.
fn write(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut out = File::create(file)?;
    let done = out.write_all(bytes).and_then(|()| out.sync_all());
    drop(out);
    if done.is_err() {
        // half of a file is worse than none
        forget(file);
    }
    done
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
            // whole, and not as `RUNNER~1`: Windows may answer with either
            let temp = fs::canonicalize(std::env::temp_dir()).unwrap();
            let temp = temp
                .to_str()
                .unwrap()
                .trim_start_matches(r"\\?\")
                .to_owned();
            // the letters of many players' names, and of no single language Windows is set to
            let folder = PathBuf::from(temp).join(&name).join("Анна 日本");
            fs::create_dir_all(&folder).unwrap();
            let place = Place::at(&folder, &format!(r"Software\{name}"));
            Stage(folder, place)
        }

        fn install(&self, program: &str, version: &str, desktop: bool) -> Option<io::Error> {
            let files = Files {
                program: program.as_bytes(),
                // another program has another picture
                icon: program.as_bytes(),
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

    /// What Explorer itself does with a shortcut, `$l`. `WScript.Shell` would be shorter, but it knows only the letters of the one language
    /// Windows is set to.
    fn by_windows(link: &Path, deed: &str) -> String {
        let open = "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; \
                    $s=(New-Object -ComObject Shell.Application).NameSpace((Split-Path $env:LINK)); \
                    $l=$s.ParseName((Split-Path $env:LINK -Leaf)).GetLink";
        let done = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(format!("{open}; {deed}"))
            .env("LINK", link)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success() && said.is_empty(), "{said}");
        String::from_utf8_lossy(&done.stdout).into_owned()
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
            format!(
                r"Programs\arcanum-launcher\{}",
                place.icon(b"one").file_name().unwrap().display()
            ),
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
        // its picture is under a name Windows has not seen, and the old one is gone
        assert_ne!(place.icon(b"one"), place.icon(b"two"));
        assert!(place.icon(b"two").is_file() && !place.icon(b"one").exists());

        place.remove().unwrap();
        assert!(stage.all().is_empty(), "{:?}", stage.all());
        assert!(!place.folder().exists());
        assert_eq!(place.version(), None);
        // once more there is nothing to do
        place.remove().unwrap();
    }

    #[test]
    fn a_shortcut_of_another_program_stays() {
        let stage = Stage::new("foreign");
        let link = stage.0.join("Desktop").join(format!("{NAME}.lnk"));
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        fs::write(&link, "another program").unwrap();
        let why = stage.install("one", "0.1.0", true).unwrap();
        assert_eq!(why.kind(), io::ErrorKind::AlreadyExists);
        assert!(!stage.1.has_desktop_shortcut());
        stage.1.remove().unwrap();
        assert_eq!(fs::read_to_string(&link).unwrap(), "another program");
    }

    #[test]
    fn a_shortcut_that_moved_with_the_desktop_is_found() {
        let mut stage = Stage::new("moved");
        stage.install("one", "0.1.0", true);
        let moved = stage.0.join("OneDrive");
        fs::rename(stage.0.join("Desktop"), &moved).unwrap();
        stage.1.desktop = moved.clone();
        assert!(stage.1.has_desktop_shortcut());
        stage.1.remove().unwrap();
        assert_eq!(fs::read_dir(moved).unwrap().count(), 0);
    }

    #[test]
    fn a_first_install_that_fails_leaves_nothing() {
        let stage = Stage::new("half");
        // a folder stands where the licences should be
        let program = stage.1.exe();
        fs::create_dir_all(stage.1.folder().join(LICENCES)).unwrap();
        let files = Files {
            program: b"one",
            icon: b"",
            licences: "MIT",
            version: "0.1.0".parse().unwrap(),
        };
        assert!(stage.1.install(&files, true).is_err());
        assert!(!program.exists() && stage.1.version().is_none());
        assert!(stage.all().is_empty(), "{:?}", stage.all());
    }

    #[test]
    fn an_installed_one_that_lost_its_program_is_not_forgotten() {
        let stage = Stage::new("lost");
        stage.install("one", "0.1.0", true);
        fs::remove_file(stage.1.exe()).unwrap();
        // and it cannot be installed again
        let licences = stage.1.folder().join(LICENCES);
        fs::remove_file(&licences).unwrap();
        fs::create_dir(&licences).unwrap();
        let files = Files {
            program: b"two",
            icon: b"",
            licences: "MIT",
            version: "0.2.0".parse().unwrap(),
        };
        assert!(stage.1.install(&files, true).is_err());
        assert!(stage.1.has_desktop_shortcut());
        fs::remove_dir(licences).unwrap();
        stage.1.remove().unwrap();
        assert!(stage.all().is_empty(), "{:?}", stage.all());
    }

    #[test]
    fn a_new_program_in_its_place_is_no_failure() {
        let mut stage = Stage::new("untold");
        stage.install("one", "0.1.0", true);
        let key = std::mem::replace(&mut stage.1.key, format!(r"Software\{}", "x".repeat(300)));
        stage.install("two", "0.2.0", true);
        assert_eq!(fs::read(stage.1.exe()).unwrap(), b"two");
        stage.1.key = key;
        stage.1.remove().unwrap();
        assert!(stage.all().is_empty(), "{:?}", stage.all());
    }

    /// The player gives the shortcut another icon, and Windows writes it anew in its own way.
    #[test]
    fn a_shortcut_with_another_icon_is_still_ours() {
        let stage = Stage::new("icon");
        stage.install("one", "0.1.0", true);
        let link = stage.0.join("Desktop").join(format!("{NAME}.lnk"));
        let before = fs::read(&link).unwrap();
        by_windows(&link, "$l.SetIconLocation('shell32.dll', 3); $l.Save()");
        assert_ne!(fs::read(&link).unwrap(), before);
        assert!(stage.1.has_desktop_shortcut());
        stage.1.remove().unwrap();
        assert!(!link.exists());
    }

    #[test]
    fn with_another_name_the_old_shortcuts_go() {
        let stage = Stage::new("name");
        stage.install("one", "0.1.0", true);
        for (folder, what) in [("Menu", MENU), ("Desktop", DESKTOP)] {
            let folder = stage.0.join(folder);
            let old = folder.join("Launcher.lnk");
            fs::rename(folder.join(format!("{NAME}.lnk")), &old).unwrap();
            registry::write(&stage.1.key, &[(what, old.display().to_string())], &[]).unwrap();
        }
        stage.install("two", "0.1.0", true);
        for folder in ["Menu", "Desktop"] {
            let folder = stage.0.join(folder);
            assert!(!folder.join("Launcher.lnk").exists());
            assert!(folder.join(format!("{NAME}.lnk")).is_file());
        }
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
            icon: b"",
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
        // and that is deleted when it has come to its end
        crate::run::delete_later(&stage.1.rest().unwrap()).unwrap();
        drop(runs.stdin.take());
        runs.wait().unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !stage.all().is_empty() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(stage.all().is_empty());
    }

    /// And opens by it what it leads to: here a shell that writes a file and is gone.
    #[test]
    fn windows_opens_the_shortcut() {
        let stage = Stage::new("open");
        let shell = fs::read(std::env::var("ComSpec").unwrap()).unwrap();
        let files = Files {
            program: &shell,
            icon: b"",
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
        let ask = "$icon=''; $at=$l.GetIconLocation([ref]$icon); $l.Path; $l.WorkingDirectory; \"$icon,$at\"";
        let said = by_windows(&link, ask);
        let lines: Vec<&str> = said.lines().map(str::trim).collect();
        let exe = stage.1.exe().display().to_string();
        let folder = stage.1.folder().display().to_string();
        let icon = format!("{},0", stage.1.icon(b"one").display());
        assert_eq!(lines, [exe, folder, icon]);
    }
}
