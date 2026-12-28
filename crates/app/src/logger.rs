//! The log of the launcher: `launcher.log` in its folder, anew at each start; that of the start before is `launcher-before.log`.

use std::fs::{self, File};
use std::io::Write as _;
use std::sync::Mutex;
use std::time::SystemTime;

use launcher_platform::Home;

struct Logger(Mutex<File>);

impl log::Log for Logger {
    fn enabled(&self, about: &log::Metadata<'_>) -> bool {
        // the libraries tell of themselves only what went wrong
        about.level() <= log::Level::Warn || about.target().starts_with("launcher")
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata())
            && let Ok(mut file) = self.0.lock()
        {
            let (level, from) = (record.level(), record.target());
            // of the day the time alone, that of Greenwich: it is to see how long something took
            let now = SystemTime::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default()
                .as_secs();
            let (h, m, s) = (now / 3600 % 24, now / 60 % 60, now % 60);
            let _ = writeln!(
                file,
                "{h:02}:{m:02}:{s:02} {level} {from}: {}",
                record.args()
            );
        }
    }

    fn flush(&self) {}
}

/// Without a file to write to the launcher works as well, only silently.
pub fn start(home: &Home) {
    let _ = fs::rename(home.log(), home.log_before());
    let file = fs::create_dir_all(home.path()).and_then(|()| File::create(home.log()));
    if let Ok(file) = file
        && log::set_boxed_logger(Box::new(Logger(Mutex::new(file)))).is_ok()
    {
        log::set_max_level(log::LevelFilter::Info);
        log::info!("launcher {}", env!("LAUNCHER_VERSION"));
        // a program without a console has nowhere else to say it
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |about| {
            log::error!("{about}");
            usual(about);
        }));
    }
}
