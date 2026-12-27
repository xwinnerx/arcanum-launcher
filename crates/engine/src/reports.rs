//! Feedback on the disk: a folder for each, `reports/0001`, with the letter and what the player attached.

use std::fs::{self, File};
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

use launcher_core::port::Lang;
use launcher_core::report::{Draft, Facts, anonymous, letter};
use launcher_core::words::Words;
use launcher_platform::system;

use crate::{Engine, newest};

/// Of a long log its end is taken: there it says what went wrong.
const LOG_MOST: u64 = 1024 * 1024;

impl Engine {
    pub(crate) fn save_report(&self, at: usize, draft: &Draft, lang: Lang) -> io::Result<PathBuf> {
        let (home, port) = (&self.0.home, &self.0.ports[at]);
        let build = newest(&home.versions(&port.id));
        let facts = Facts {
            game: port.name.clone(),
            version: build.map(|(build, _)| Words::of(lang).version(&build)),
            launcher: self.0.launcher,
            system: system::version(),
        };
        let folder = fresh(&home.reports())?;
        // whole or not at all: the form is still filled in, and the player saves it again without what could not be read
        self.fill(at, draft, &letter(draft, &facts, lang), &folder)
            .inspect_err(|_| drop(fs::remove_dir_all(&folder)))?;
        Ok(folder)
    }

    fn fill(&self, at: usize, draft: &Draft, letter: &str, folder: &Path) -> io::Result<()> {
        fs::write(folder.join("letter.txt"), letter)?;
        for log in self.logs(at) {
            if draft.log && log.is_file() {
                let text = anonymous(&end_of(&log)?, &system::profile());
                fs::write(folder.join(log.file_name().unwrap_or_default()), text)?;
            }
        }
        if let Some((save, _)) = draft.save.then(|| self.last_save(at)).flatten() {
            let name = save.file_name().unwrap_or_default();
            fs::copy(&save, folder.join(name))?;
        }
        Ok(())
    }
}

/// A new folder with the next number for its name.
fn fresh(reports: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(reports)?;
    let last = (fs::read_dir(reports)?.flatten())
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .max();
    let folder = reports.join(format!("{:04}", last.unwrap_or(0) + 1));
    fs::create_dir(&folder)?;
    Ok(folder)
}

fn end_of(log: &Path) -> io::Result<String> {
    let mut file = File::open(log)?;
    let from = file.metadata()?.len().saturating_sub(LOG_MOST);
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    // the first line is cut in the middle: of a path in it half would be left, and with it the name of the player
    let whole = match (from, text.split_once('\n')) {
        (1.., Some((_, rest))) => rest,
        _ => &text,
    };
    Ok(whole.to_owned())
}
