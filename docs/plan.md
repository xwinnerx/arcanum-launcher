# Plan

The only place where the state of the work is written.

The purpose, in the owner's words (2026-12-27): make it easier to collect feedback and to update the game.

## Done

- The window with the card of the game in all its states, in English and Russian.
- The search for the original in GOG and Steam, choosing a folder, Play, the game's log.
- Feedback is saved to a folder. Settings, news, credits.
- A version of the game is installed and updated from a folder on the disk, and the player can go back to the one before.
- The project was looked through from four sides (2026-12-27) and what was found is fixed, or stands below.
- The licences of the libraries of the launcher and of the game are collected into files beside them.

## To be checked live

Seen only on the screen; the owner checks it:

- Play: the game opens, and after it ends the card is ready again.
- The window is moved, stretched by its edges and maximised without covering the taskbar.
- An update: "Update to …", the bar, Play of the new version, and the way back in the menu of the card.
- Choosing a folder, and opening folders in Explorer.

## Known and not fixed

- A launcher that was closed and opened again does not know that the game is still running, and lets a second one be started.
- Old versions and copies of the saves stay on the disk until the player removes them.

## Next, in this order

1. **Publish versions and send feedback**, once the owner has decided where. The private repository with the sources will not do:
   players do not see it. To be done with it: the list of versions signed (a library and a key the owner keeps), a download that can be
   resumed, the list kept for a start without the internet, and the launcher does not update itself while the game runs.
2. **An installer for Windows.** One file, no administrator rights, shortcuts, removal through "Apps". Removing the launcher does not
   touch the saves. The owner's words (2026-12-27): the launcher is downloaded as an installer, for Windows and Unix, and has the
   permissions it needs to work and to send feedback. So: everything it writes is in the player's own folder, which needs no
   permission; sending goes out over HTTPS, which needs no rule in the firewall; and when Windows stops it (controlled folder access,
   the antivirus), it says what was stopped and where to allow it. The installer never turns a protection off by itself.
3. **Update the launcher itself** by the button "Update launcher": download, check, replace the program, start again. The button is
   there already and is seen only when a newer version is known.
4. **Sign the program and the installer**, so that Windows does not warn about them, and check on a second computer. The build is
   guarded with it: the versions of the libraries are fixed by `Cargo.lock`, the SHA-256 of what is given out is published beside it, and
   the keys for signing are never in the repository.
5. **A package for Linux.** First build and check the game there: it has code for systems other than Windows, but there is no record of
   a Linux build. The launcher needs its own folders, search for the original, font and opening of folders for Linux (`platform`), and
   words without "Windows".
6. **The Russian translation of the game** by a tick on the card. The game has to accept a layer of data over the original; that is work
   in its own project.

Later: mods and enlarged pictures as add-ons, a site, multiplayer.

## Waits for the owner

- The licence of the launcher itself, and of the game.
- Where new versions lie and where feedback goes.
- What to make the Windows installer with (a new tool).
- Whether a package for macOS is needed: it takes a Mac to build and check it.
- The name of the launcher: now it is just "Launcher".
- The names of the translators for the credits: the translation may be given away only if they are named.

## Before anything is public

- The game has to be built so that it needs no Visual C++ package. No item in its own project says so yet.
- Movies: ship `ffmpeg` with its licence, or find another way ([port.md](port.md#what-the-game-must-be-able-to-do)).
- What else the game owes before it is given away (the tables of names, enlarged pictures on the player's computer) is in its own project.
- `cargo xtask pack` has to leave out the folders of this computer: now they are in `game.toml`, with the name of its user.
- The authors of other people's work that is shipped with the game: `[[thanks]]` of the port.
- The cover repeats the menu of the original: whether to keep it.
