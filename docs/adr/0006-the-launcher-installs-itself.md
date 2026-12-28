# 0006. The launcher installs itself

**Date:** 2026-12-27. The owner's words: an installer in Rust, without a separate program such as Inno Setup, Windows first.

The player downloads one file: the launcher. Started from a place where it is not installed, it opens a small window and offers to
install. It then copies itself to `%LOCALAPPDATA%\Programs\arcanum-launcher`, makes the shortcuts and tells Windows of itself, so that
"Apps" can remove it: for that Windows starts the installed program with `--uninstall`. No administrator rights are asked for.

A launcher that lies beside a folder `home` is carried about whole and installs nothing: `dist` is such a one.

**Why.** The window is ours, in both languages; nothing foreign is needed to build it; and most of the code will do for Linux, where only
the places and the shortcut differ. So it came on 2026-12-28 ([0010](0010-three-systems.md)); what is said here of Windows is told of the
others in [ARCHITECTURE.md](../../ARCHITECTURE.md#the-launcher-that-installs-itself).

**What follows.**

- Installing and removing are ours to test. The tests install into a temporary folder and have Windows itself read and open the shortcut.
- The shortcut and the resources of the program (icon, version) are written byte by byte by their published formats: the system's own way
  needs `unsafe`, which the project forbids.
- A program that runs cannot delete itself. It moves itself to the temporary files, and the shell of Windows deletes it there when the
  window is closed; should that fail, installing again does.
- The icon of the shortcuts is a file of its own, named after what is in it: Windows remembers pictures by their path, and showed the old
  icon of a launcher that was installed over another one.
- Versions of the game that lie in `releases` beside the file are taken along: so it can be given to someone without the internet.
- The window that installs cannot be closed while it works: its work would be cut off in the middle.
- A shortcut is known by where it leads, not by its name: that of another program is neither replaced nor removed.
- Removing leaves nothing behind: the launcher, the game with its archives, the logs. Saves, settings and feedback go only when the
  player ticks the box; what the launcher does not know of stays in any case (the owner's wish, 2026-12-27).
  The launcher itself goes last: when a file is held by another program, there is still a line in "Apps" to do it again with.
