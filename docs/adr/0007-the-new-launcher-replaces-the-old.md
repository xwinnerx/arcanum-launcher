# 0007. The new launcher takes the place of the old one

**Date:** 2026-12-27. The owner's words: to update and not to install anew each time, by a button; from a folder on the disk for now.

What is given out is one file, the launcher itself: it installs, and it updates. (In Linux and macOS people download an archive with it, an
update brings the program alone, and the lists have other names: [0010](0010-three-systems.md).) A list `versions.toml` like that of the
game names it, with its length and SHA-256 ([0005](0005-a-version-is-an-archive-in-a-list.md)). On "Update launcher":

1. the launcher copies the file aside, compares it with the list, and looks whether the program is of the version the list says;
2. it starts that program with `--update <itself>` and closes;
3. the new program waits for the old one to come to its end, takes its place, and opens the launcher with `--updated`, which says so.

**Why.** A program cannot write over itself while it runs, and the old version cannot know what belongs to the new one: its icon,
licences, name, places. This way installing is always done by the version that is installed.

**What follows.**

- The program comes into its place by one renaming: whatever stops the update halfway, there is a launcher that opens.
- When the new one cannot be started (the antivirus), the old one is still open and says so. When it cannot take the place, its window says
  why and offers to try again or to open the version before.
- The launcher does not update itself while a game runs or is being installed, or while there is feedback that is not saved, in a closed form too: it would lose them.
- `--update` writes over an installed launcher or one with a folder `home` beside it, and over no other program.
- Arguments and files of these steps are a contract between versions: `--update <program>` has to be understood by every later launcher.
- The desktop shortcut is made anew only when it is still there.
- A launcher that is given out must have a higher version than all before it.
