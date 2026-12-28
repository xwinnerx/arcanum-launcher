//! Programs that look through new files (the antivirus, the search of Windows) hold them for a moment after they are written.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use launcher_core::model::Why;
use launcher_platform::system;

/// For what the window itself waits for.
pub(crate) const BLINK: Duration = Duration::from_millis(500);

/// For what the player waits for with a button pressed.
pub(crate) const SHORT: Duration = Duration::from_secs(3);

/// For what is done meanwhile, or cannot be done without.
pub(crate) const LONG: Duration = Duration::from_secs(20);

/// Tries again while another program may be in the way, for so long or until it is stopped.
pub(crate) fn patiently<T>(
    long: Duration,
    stop: &AtomicBool,
    deed: impl Fn() -> io::Result<T>,
) -> io::Result<T> {
    const TURN: Duration = Duration::from_millis(100);
    let until = Instant::now() + long;
    loop {
        match deed() {
            // a folder with a held file in it is "access denied", not "in use"
            Err(e)
                if matches!(system::why(&e), Why::Busy | Why::Denied)
                    && Instant::now() < until
                    && !stop.load(Ordering::Relaxed) =>
            {
                std::thread::sleep(TURN);
            }
            done => return done,
        }
    }
}

/// The same where no one can stop it.
pub(crate) fn shortly<T>(deed: impl Fn() -> io::Result<T>) -> io::Result<T> {
    patiently(SHORT, &AtomicBool::new(false), deed)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn held(times: u32) -> (Cell<u32>, impl Fn(&Cell<u32>) -> io::Result<()>) {
        let deed = move |tried: &Cell<u32>| {
            tried.set(tried.get() + 1);
            match tried.get() > times {
                true => Ok(()),
                false => Err(io::ErrorKind::PermissionDenied.into()),
            }
        };
        (Cell::new(0), deed)
    }

    #[test]
    fn a_file_that_is_held_for_a_moment_is_waited_for() {
        let (tried, deed) = held(3);
        assert!(shortly(|| deed(&tried)).is_ok());
        assert_eq!(tried.get(), 4);
    }

    #[test]
    fn the_waiting_ends_and_can_be_stopped() {
        let (tried, deed) = held(u32::MAX);
        let never = AtomicBool::new(false);
        assert!(patiently(Duration::from_millis(250), &never, || deed(&tried)).is_err());
        assert!((2..=4).contains(&tried.get()), "{}", tried.get());
        let (tried, deed) = held(u32::MAX);
        assert!(patiently(SHORT, &AtomicBool::new(true), || deed(&tried)).is_err());
        assert_eq!(tried.get(), 1);
    }

    #[test]
    fn what_no_waiting_helps_is_told_at_once() {
        let tried = Cell::new(0);
        let gone = shortly(|| {
            tried.set(tried.get() + 1);
            Err::<(), _>(io::ErrorKind::NotFound.into())
        });
        assert!(gone.is_err() && tried.get() == 1);
    }
}
