# 0005. A version is an archive, named in a list with its SHA-256

**Date:** 2026-12-27. The libraries `sha2` and `zip` were approved by the owner.

A version of the game is one zip archive. Beside the archives lies `versions.toml`: the number of each version, the name of its archive,
its length and SHA-256, the oldest launcher that can start it and what is new in it ([the format](../port.md#versions-to-be-had)). Both lie
in `home/releases/<id>` on the disk, or on the internet ([0008](0008-versions-come-from-github-signed.md)).

The archive is copied to the launcher's own folder and compared on the way, unpacked aside and moved into its place whole. The version
before stays, and the player can go back to it. The saves are copied when another version is about to be started than the last time.

**Why.** One sum covers all the files. The same list and archive will do for the internet: only the place they come from changes. The
launcher needs nothing from the archive before it is compared. Copying the saves at the start, not at the update, catches what was
saved while the new version was being installed, and works for the way back too.

**What follows.** The sum guards against damage, not against a stranger: whoever can change the archive can change the list. That is
why a list from the internet is signed. Old versions and copies of the saves are not removed by the launcher.
