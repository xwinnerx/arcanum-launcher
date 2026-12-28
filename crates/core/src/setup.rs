//! The launcher that installs itself, and takes itself away: what its window shows and offers then.

use crate::build::Version;
use crate::model::Why;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// The version that is installed already, if there is one.
    Install(Option<Version>),
    /// Take the place of the version before, which the player has left for this one. It is done without asking.
    Update,
    Remove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Asking,
    Working,
    /// Done; and why a shortcut could not be made.
    Done(Option<Why>),
    Failed(Why),
    /// The game that came with this file was not copied; the launcher that is installed is as it was.
    NotBrought(Why),
}

/// What is still in the folder of the launcher after removing, as it was found there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Nothing,
    Saves,
    /// Settings and feedback, or what the launcher does not know of.
    Other,
}

/// What is opened when the window is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Next {
    #[default]
    Nothing,
    Launcher,
    /// The launcher, which is new and says so.
    Updated,
    /// The window that takes the launcher away.
    Remove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    pub what: What,
    /// The box is ticked: a shortcut on the desktop is wanted; or, when removing, the saves, settings and feedback go too.
    pub ticked: bool,
    /// Told after removing.
    pub left: Left,
    pub stage: Stage,
}

/// What a button of this window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// Install, or install anew.
    Install,
    Remove,
    /// Close this window and open the launcher that is installed.
    Open,
    /// The folder with what stays after the launcher.
    ShowRest,
    Close,
}

impl Setup {
    /// The buttons: the main one, and on its left a plain one. None while it works.
    pub fn steps(&self, own: Version) -> (Option<Step>, Option<Step>) {
        match (self.stage, self.what) {
            (Stage::Working, _) => (None, None),
            (Stage::Done(_), What::Install(_) | What::Update) => (None, Some(Step::Open)),
            // the version before is still in its place
            (_, What::Update) => (Some(Step::Open), Some(Step::Install)),
            // nothing stays to be shown
            (Stage::Done(_), What::Remove) if self.left == Left::Nothing => {
                (None, Some(Step::Close))
            }
            (Stage::Done(_), What::Remove) => (Some(Step::ShowRest), Some(Step::Close)),
            (_, What::Remove) => (Some(Step::Close), Some(Step::Remove)),
            (_, What::Install(Some(have))) if have > own => (None, Some(Step::Open)),
            (_, What::Install(Some(have))) if have == own => {
                (Some(Step::Install), Some(Step::Open))
            }
            (_, What::Install(_)) => (None, Some(Step::Install)),
        }
    }

    /// Is there still something to choose?
    pub fn has_box(&self, own: Version) -> bool {
        self.what != What::Update
            && (self.offers(Step::Install, own) || self.offers(Step::Remove, own))
    }

    /// The window is not closed then: the work would be cut off in the middle.
    pub fn is_working(&self) -> bool {
        self.stage == Stage::Working
    }

    pub fn offers(&self, step: Step, own: Version) -> bool {
        let (plain, main) = self.steps(own);
        plain == Some(step) || main == Some(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_launcher_is_not_replaced_by_an_older_one() {
        let version = |text: &str| -> Version { text.parse().unwrap() };
        let own = version("0.2.0");
        let steps = |have: Option<&str>| {
            let setup = Setup {
                what: What::Install(have.map(version)),
                ticked: true,
                left: Left::Other,
                stage: Stage::Asking,
            };
            (setup.steps(own), setup.has_box(own))
        };
        assert_eq!(steps(None), ((None, Some(Step::Install)), true));
        assert_eq!(steps(Some("0.1.0")), ((None, Some(Step::Install)), true));
        let again = (Some(Step::Install), Some(Step::Open));
        assert_eq!(steps(Some("0.2.0")), (again, true));
        assert_eq!(steps(Some("0.3.0")), ((None, Some(Step::Open)), false));
    }
}
