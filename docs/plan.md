# Plan

The only place where the state of the work is written.

The purpose, in the owner's words (2026-12-27): make it easier to collect feedback and to update the game.

## Done

- The window with the card of the game in all its states, in English and Russian.
- The search for the original in GOG and Steam, choosing a folder, Play, the game's log.
- Feedback is saved to a folder and sent to the owner's table ([feedback.md](feedback.md)). Tried with the real table on 2026-12-27; since 0.1.6. Settings, news, credits.
- A version of the game is installed and updated from a folder on the disk, and the player can go back to the one before.
- The launcher brings all the remake needs but the original: the enlarged pictures, the movies and what plays them, in archives that are
  not brought again with every version. The game for it is built without the names of this computer and needs no Visual C++.
- The launcher installs itself on Windows from one file and is removed through "Apps"; the saves stay.
- The launcher updates itself by a button.
- Versions are taken from GitHub, in a list signed by the owner; a download goes on where it stopped.
- The launcher is under the MIT licence (the owner's choice, 2026-12-27).
- The project was looked through from four sides (2026-12-27) and what was found is fixed, or stands below.
- The licences of the libraries of the launcher and of the game are collected into files beside them.

## To be checked live

Seen only on the screen; the owner checks it. Tried by the owner on 2026-12-27, launcher 0.1.4 from `dist/setup` with version 0.2.0 of the
game: it installs, the game starts, the pictures and movies are there, and after it ends the card is ready again. Left:

- The world of version 0.2.0 with its pictures: the log of that start ends in the menu.
- The window is moved, stretched by its edges and maximised without covering the taskbar.
- An update: "Update to …", the bar, Play of the new version, and the way back in the menu of the card.
- The line in "Apps" with its icon, and removing the launcher there.
- The shortcuts after "Update launcher". The update itself was tried by the owner on 2026-12-27, from 0.1.4 to 0.1.5 with the files at GitHub.
- Choosing a folder, and opening folders in Explorer.
- The launcher closed while the game runs, and opened again: the card says that it runs, and is ready when the game is closed.
- "what to do" in a line about access or the connection, and its button that opens Windows Security.

## Permissions

The owner's wish (2026-12-27): the launcher has the permissions it needs to work and to send feedback. Everything it writes is in the
player's own folder, which needs none; sending goes out over HTTPS, which needs no rule in the firewall. When Windows stops it
(controlled folder access, the antivirus, the firewall), the line that says so leads to a window that tells what to allow and where. It never turns a protection off by itself.

## Known and not fixed

- Old versions and copies of the saves stay on the disk until the player removes them.
- The launchers of `dist/setup` the owner has tried, 0.1.1 and 0.1.2, were built before the internet and the key: they never learn of a
  release at GitHub. Over them a later one is installed by hand, once.
- Launcher 0.1.3 does not know packs: for such a version of the game it says that a newer launcher is needed.
- How much a version takes unpacked is guessed before a download: the list does not tell it. When the archives are there it is asked for again.
- When the file that installs the launcher lies on another disk than the player's folder, the packs beside it are copied for a minute or two
  and the window only says "Installing…". On the same disk it takes no time.
- When a picture of an installed version was deleted by hand, the size on the card is told without the pack it was in.

## Next, in this order

1. **The game at GitHub.** Its versions are put there by hand (`pack`, `sign`), on the owner's word
   ([below](#before-anything-is-public)); later its own project does it by a tag. Then the words "not out yet" go from README.md and
   `.github/release-notes.md`.
2. **Sign the program**, so that Windows does not warn about it, and check on a second computer. The build is guarded with it: the
   versions of the libraries are fixed by `Cargo.lock`, the SHA-256 of what is given out is published beside it, and the keys for signing
   are never in the repository.
3. **A package for Linux.** The owner wants one file for Unix too. First build and check the game there: it has code for systems other
   than Windows, but there is no record of a Linux build. The launcher needs its own folders, search for the original, font and opening of
   folders for Linux (`platform`), and words without "Windows".
4. **The Russian translation of the game** by a tick on the card. The game has to accept a layer of data over the original; that is work
   in its own project.

Later: mods as add-ons, a site, multiplayer.

## Waits for the owner

- The certificate the program is signed with. The owner wants to be the publisher themselves (2026-12-27), so the free services for open source
  (SignPath, OSSign) do not fit: they put their own name there. Looked up that day: a certificate for a person shows their legal name, never a
  nickname; Certum Open Source, 49 EUR a year, "Open Source Developer" before the name; Certum Standard from 209 EUR and SSL.com 309 USD a year,
  the name alone; that of Microsoft is for persons in the USA and Canada only. None of them takes the warning of SmartScreen away at once.
- The licence of the game.
- Whether a package for macOS is needed: it takes a Mac to build and check it.
- The names of the translators for the credits: the translation may be given away only if they are named.

## Before anything is public

- The enlarged movies of the story: which of them go out with the game is for the owner to say.
- The libraries built into `ffmpeg` ask for their notices to go with it: the build brings only the licence of `ffmpeg` itself. What is
  inside and from where is [listed](../licences/ffmpeg-libraries.txt); the texts of those licences are still to be collected, or a build with
  fewer libraries taken.
- The game packed by `pack` is to be tried on a second computer, without Visual C++ and `ffmpeg`.
- Version 0.1.1 in `dist/home/releases` names the user of this computer. `sign` refuses it: it is taken out of the list before that.
- What else the game owes before it is given away (the tables of names) is in its own project.
- The icon is our own drawing, but of the sign of the original (a red gear with a blue swirl), as the owner wished: to be thought of
  before it is given out.
- The authors of other people's work that is shipped with the game: `[[thanks]]` of the port.
- The cover is our own picture, but after the menu of the original and with its name: the owner keeps it (2026-12-27).
