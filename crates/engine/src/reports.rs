//! Feedback: a folder for each, `reports/0001`, with the letter and what the player attached. What is to be sent has `to-send.toml` beside
//! them until it is sent.

use std::fs::{self, File};
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::time::SystemTime;

use launcher_core::model::Event;
use launcher_core::port::Lang;
use launcher_core::report::{
    Answer, Draft, Facts, Kind, NotSent, Parcel, SAVE_MOST, anonymous, base64, letter,
};
use launcher_core::signed::hex;
use launcher_core::words::Words;
use launcher_platform::system;
use sha2::{Digest as _, Sha256};

use crate::patience::shortly;
use crate::{ENDED_WELL, Engine, NOTE, version_in};

/// Of a long log its end is taken: there it says what went wrong.
const LOG_MOST: u64 = 1024 * 1024;
/// What waits to be sent, and what it is called when it is there.
const TO_SEND: &str = "to-send.toml";
const SENT: &str = "sent.toml";

impl Engine {
    /// `sends`: it is to be sent, too.
    pub(crate) fn save_report(
        &self,
        at: usize,
        draft: &Draft,
        lang: Lang,
        sends: bool,
    ) -> io::Result<PathBuf> {
        let (home, port) = (&self.0.home, &self.0.ports[at]);
        // what the log is of, though it did not start or is gone since; the newest one before the first start
        let words = Words::of(lang);
        let builds = self.builds(at);
        let ran = version_in(&self.log(at), &port.name);
        let build = match ran {
            Some(ran) => builds.iter().find(|build| build.version == ran),
            None => builds.iter().max_by_key(|build| build.version),
        };
        let version = (build.map(|build| words.version(build)))
            .or_else(|| ran.map(|ran| words.version_only(ran)));
        let facts = Facts {
            game: port.name.clone(),
            version,
            launcher: self.0.launcher,
            system: system::version(),
        };
        let folder = fresh(&home.reports())?;
        // whole or not at all: the form is still filled in, and the player saves it again without what could not be read
        let number = build.map(|build| build.version).or(ran);
        let parcel = Parcel {
            id: new_id(&folder),
            game: port.id.clone(),
            kind: draft.kind,
            text: draft.text.trim().to_owned(),
            contact: draft.contact.trim().to_owned(),
            version: number.map(|it| it.to_string()).unwrap_or_default(),
            built: build.and_then(|it| it.built.clone()).unwrap_or_default(),
            launcher: self.0.launcher,
            system: facts.system.clone(),
            crash: match draft.kind {
                Kind::Bug => crash_in(&self.log(at)),
                _ => String::new(),
            },
            left_out: String::new(),
            files: vec![],
        };
        self.fill(at, draft, &letter(draft, &facts, lang), &folder)
            .and_then(|files| match sends {
                true => put(&folder, Parcel { files, ..parcel }),
                false => Ok(()),
            })
            .inspect_err(|_| drop(fs::remove_dir_all(&folder)))?;
        Ok(folder)
    }

    /// Fills the folder, and says what is in it beside the letter: each file with the name of its field.
    fn fill(
        &self,
        at: usize,
        draft: &Draft,
        letter: &str,
        folder: &Path,
    ) -> io::Result<Vec<(String, String)>> {
        let mut files = vec![];
        write(&folder.join("letter.txt"), &mut letter.as_bytes())?;
        for (field, log) in self.all_logs(at) {
            if draft.log && log.is_file() {
                let text = anonymous(&end_of(&log)?, &system::profile());
                let name = log.file_name().unwrap_or_default();
                write(&folder.join(name), &mut text.as_bytes())?;
                files.push((field.to_owned(), name.to_string_lossy().into_owned()));
            }
        }
        if let Some((save, _)) = draft.save.then(|| self.last_save(at)).flatten() {
            let name = save.file_name().unwrap_or_default();
            write(&folder.join(name), &mut File::open(&save)?)?;
            files.push(("save".to_owned(), name.to_string_lossy().into_owned()));
        }
        Ok(files)
    }

    /// Saves it first: whatever comes of the sending, it is not lost.
    pub(crate) fn send_report(&self, at: usize, draft: &Draft, lang: Lang) {
        let folder = match self.save_report(at, draft, lang, true) {
            Ok(folder) => folder,
            Err(e) => {
                log::error!("feedback: {e}");
                return self.say(Event::Saved(Err(system::why(&e))));
            }
        };
        self.say(Event::Sending);
        let _held = self.0.mail.lock().unwrap_or_else(PoisonError::into_inner);
        let sent = self.send(&folder);
        self.say(Event::Sent(sent.map_err(|not| (folder, not.why))));
    }

    /// What was not sent the last time, the smallest first: a large one that does not get through is not to stand in its way. Of what does not get through now nothing is said: the player was told.
    pub(crate) fn send_waiting(&self) {
        let _held = self.0.mail.lock().unwrap_or_else(PoisonError::into_inner);
        let all = fs::read_dir(self.0.home.reports())
            .into_iter()
            .flatten()
            .flatten();
        let mut waiting: Vec<PathBuf> = all.map(|entry| entry.path()).collect();
        waiting.retain(|folder| folder.join(TO_SEND).is_file());
        waiting.sort_by_cached_key(|folder| (long(folder), folder.clone()));
        let mut last = None;
        for folder in waiting {
            match self.send(&folder) {
                Ok(number) => last = Some(number),
                Err(not) if not.for_all => break,
                Err(_) => {}
            }
        }
        if let Some(number) = last {
            self.say(Event::SentLate(number));
        }
    }

    /// Sends what lies in that folder; its number there.
    fn send(&self, folder: &Path) -> Result<u32, Not> {
        let name = folder.display();
        let failed = |e: io::Error| {
            log::error!("{name}: {e}");
            Not::this(NotSent::System(system::why(&e)))
        };
        let list = folder.join(TO_SEND);
        let text = shortly(|| fs::read_to_string(&list)).map_err(failed)?;
        let mut parcel = Parcel::read(&text).map_err(|e| failed(io::Error::other(e)))?;
        let port = self.0.ports.iter().find(|port| port.id == parcel.game);
        let Some(address) = port.and_then(|port| port.feedback.as_deref()) else {
            log::warn!("{name}: there is no address for it");
            return Err(Not::this(NotSent::Refused));
        };
        let (mut files, mut left_out) = (vec![], vec![]);
        for (field, file) in &parcel.files {
            let path = folder.join(file);
            let long = match path.metadata() {
                Ok(about) => about.len(),
                // the player may have taken it out, or the antivirus: the words go all the same
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    left_out.push(format!("{file}: gone"));
                    continue;
                }
                Err(e) => return Err(failed(e)),
            };
            if field == "save" && long > SAVE_MOST {
                left_out.push(format!("{file}: {} MB", long / (1024 * 1024)));
                continue;
            }
            files.push((
                field.clone(),
                base64(&shortly(|| fs::read(&path)).map_err(failed)?),
            ));
        }
        parcel.left_out = left_out.join(", ");
        let mut fields = parcel.fields();
        fields.append(&mut files);
        let answer = self.0.web.send(address, &fields).map_err(|e| {
            log::warn!("{name}: {e}");
            Not::all(NotSent::NoConnection)
        })?;
        match answer {
            Answer::Taken(number) => {
                log::info!("{name}: sent, number {number}");
                // should it stay, it is sent again and known there by its id
                if let Err(e) = shortly(|| fs::rename(&list, folder.join(SENT))) {
                    log::warn!("{}: {e}", list.display());
                }
                Ok(number)
            }
            Answer::Full => Err(Not::all(NotSent::Full)),
            Answer::Unclear => Err(Not::this(NotSent::Refused)),
            Answer::Strange => Err(Not::all(NotSent::Refused)),
        }
    }
}

/// Why a piece was not sent, and whether the others would fare no better.
struct Not {
    why: NotSent,
    for_all: bool,
}

impl Not {
    fn this(why: NotSent) -> Not {
        let for_all = false;
        Not { why, for_all }
    }

    fn all(why: NotSent) -> Not {
        let for_all = true;
        Not { why, for_all }
    }
}

/// How much lies in a folder.
fn long(folder: &Path) -> u64 {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    files
        .filter_map(|file| Some(file.metadata().ok()?.len()))
        .sum()
}

/// It is on the disk for sure when this ends, for a power cut too.
fn write(file: &Path, what: &mut impl io::Read) -> io::Result<()> {
    let mut new = File::create(file)?;
    io::copy(what, &mut new)?;
    new.sync_all()
}

/// Written last: with it the folder is ready to be sent.
fn put(folder: &Path, parcel: Parcel) -> io::Result<()> {
    let text = parcel.write().map_err(io::Error::other)?;
    crate::put(&folder.join(TO_SEND), &text)?;
    crate::name_for_sure(folder);
    Ok(())
}

/// A list that was written whole and has not come to its name, for the power went. Asked for before anything else is done.
pub(crate) fn finish(reports: &Path) {
    for folder in fs::read_dir(reports).into_iter().flatten().flatten() {
        let list = folder.path().join(TO_SEND);
        let new = list.with_extension("new");
        let is_whole = fs::read_to_string(&new).is_ok_and(|text| Parcel::read(&text).is_ok());
        if is_whole
            && !list.exists()
            && let Err(e) = fs::rename(&new, &list)
        {
            log::warn!("{}: {e}", new.display());
        }
    }
}

/// No other feedback has it, on this computer or on another, and it tells nothing of either.
fn new_id(folder: &Path) -> String {
    let now = SystemTime::UNIX_EPOCH.elapsed().unwrap_or_default();
    let mut sum = Sha256::new();
    sum.update(format!(
        "{} {} {}",
        folder.display(),
        now.as_nanos(),
        std::process::id()
    ));
    hex(&sum.finalize()[..16])
}

/// How the last run ended by the launcher's own word at the end of the log; empty when it ended well or goes on.
fn crash_in(log: &Path) -> String {
    let text = end_of(log).unwrap_or_default();
    let last = text
        .lines()
        .filter_map(|line| line.strip_prefix(NOTE))
        .next_back();
    let ended = |it: &&str| {
        ["ended", "was stopped", crate::NOT_STARTED]
            .iter()
            .any(|word| it.starts_with(word))
    };
    match last.filter(ended) {
        Some(ENDED_WELL) | None => String::new(),
        Some(how) => anonymous(how, &system::profile()),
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
