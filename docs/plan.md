# Plan

The only place where the state of the work is written.

The purpose, in the owner's words (2026-12-27): make it easier to collect feedback and to update the game.

## Done

- The window with the card of the game in all its states, in English and Russian.
- The search for the original in GOG and Steam, choosing a folder, Play, the game's log.
- Feedback is saved to a folder. Settings, news, credits.
- The project was looked through from four sides (2026-12-27) and what was found is fixed, or stands below.
- The licences of the libraries of the launcher and of the game are collected into files beside them.

## To be checked live

Seen only on the screen; the owner checks it:

- Play: the game opens, and after it ends the card is ready again.
- The window is moved, stretched by its edges and maximised without covering the taskbar.
- Choosing a folder, and opening folders in Explorer.

## Known and not fixed

- A launcher that was closed and opened again does not know that the game is still running, and lets a second one be started.

## Next, in this order

1. **Install and update the game.** The archive of a version, its signature, a check of every file, a download that can be resumed, a
   copy of the saves before an update, the way back to the version before. First from a folder on the disk, without the internet.
   To be settled with it: unpack outside `games/` and move the folder in when it is whole; events for progress, end and cancel, and one
   press starting one download; the news of a version come with the version, not with the launcher; a version that needs a newer
   launcher says so on the card; the launcher does not update itself while the game runs.
2. **Publish versions and send feedback**, once the owner has decided where. The private repository with the sources will not do:
   players do not see it.
3. **An installer for Windows.** One file, no administrator rights, shortcuts, removal through "Apps". Removing the launcher does not
   touch the saves. The owner's words (2026-12-27): the launcher is downloaded as an installer, for Windows and Unix.
4. **Update the launcher itself** by the button "Update launcher": download, check, replace the program, start again. The button is
   there already and is seen only when a newer version is known.
5. **Sign the program and the installer**, so that Windows does not warn about them, and check on a second computer.
6. **A package for Linux.** First build and check the game there: it has code for systems other than Windows, but there is no record of
   a Linux build. The launcher needs its own folders, search for the original, font and opening of folders for Linux (`platform`), and
   words without "Windows".
7. **The Russian translation of the game** by a tick on the card. The game has to accept a layer of data over the original; that is work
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
- The authors of other people's work that is shipped with the game: `[[thanks]]` of the port.
- The cover repeats the menu of the original: whether to keep it.
