# 0005. A version is an archive, named in a list with its SHA-256

**Date:** 2026-12-27. The libraries `sha2` and `zip` were approved by the owner.

A version of the game is a zip archive with the program. What is large and seldom changes, the enlarged pictures and the movies, lies in
archives of its own, the packs, which a version names; so does Russian, which is small but may have to be taken back
([0004](0004-own-copy-of-the-original.md)). Beside the archives lies `versions.toml`: the number of each version, the name of
its archive, its length and SHA-256, its packs, the oldest launcher that can start it and what is new in it ([the
format](../port.md#versions-to-be-had)). Both lie in `home/releases/<id>` on the disk, or on the internet
([0008](0008-versions-come-from-github-signed.md)).

Each archive is compared with its sum in the launcher's own folder, and all of them are unpacked aside into one folder, which is moved
into its place whole. One that lies on the disk already is not copied for it: the same file gets a second name there. What came out of a
pack is written down there, and a version that needs the same pack takes the files from the folder of another one: they are the same files
under two names, and take no room twice. The version before stays, and the player can go back to it. The saves are copied when another
version is about to be started than the last time.

**Why.** One sum covers all the files of an archive. The program is 9 MB and changes with every version, the pictures are more than 3 GB:
without packs every update would bring them again. GitHub takes no file of 2 GB or more, so they are several. The same list and archive
will do for the internet: only the place they come from changes. The launcher needs nothing from the archive before it is compared.
Copying the saves at the start, not at the update, catches what was saved while the new version was being installed, and works for the way
back too.

**What follows.** The sum guards against damage, not against a stranger: whoever can change the archive can change the list. That is
why a list from the internet is signed. Old versions and copies of the saves are not removed by the launcher.
Each version has the names of all its files in its own folder, so any other may be thrown away. While the first one is installed the
archives and what comes out of them are on the disk together, about 8 GB; installed it takes 4.5 GB. Packs that came with the file that
installs the launcher are deleted once they are in a version; a launcher carried about with its `home` keeps them. When that version is
thrown away and is not on the internet, the launcher says that the setup file has to be opened again. On a disk that cannot give a file
two names (exFAT) everything is copied, and it takes that much more.
