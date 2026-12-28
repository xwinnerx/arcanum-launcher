# Plan

The only place where the state of the work is written.

The purpose, in the owner's words (2026-12-27): make it easier to collect feedback and to update the game.

## Done

- The window with the card of the game in all its states, in English and Russian.
- The search for the original in GOG and Steam (in Linux and macOS in Heroic too), choosing a folder, Play, the game's log.
- Feedback is saved to a folder and sent to the owner's table ([feedback.md](feedback.md)). Tried with the real table on
  2026-12-27; since 0.1.6. Settings, news, credits.
- A version of the game is installed and updated from a folder on the disk, and the player can go back to the one before.
- The launcher brings all the remake needs but the original: the enlarged pictures, the movies and (in Windows only) what plays them, in
  archives that are not brought again with every version. The game for it is built without the names of this computer and needs no Visual
  C++.
- The launcher installs itself from one file and is removed through "Apps" or its settings; the saves stay. For Windows, and since 0.1.8 for
  Linux and macOS ([adr/0010](adr/0010-three-systems.md)). In Debian 12 the whole way was gone without a real screen on 2026-12-28: installed,
  the original found where Steam puts it, the game installed and played, the launcher updated and removed. In macOS 15 GitHub ran the
  tests the same day, made the bundle, whose seal holds, and the launcher updated itself there with real windows; their frames look right.
- The launcher updates itself by a button.
- Versions are taken from GitHub, in a list signed by the owner; a download goes on where it stopped.
- The launcher is under the MIT licence (the owner's choice, 2026-12-27).
- The project was looked through from four sides (2026-12-27) and what was found is fixed, or stands below.
- The licences of the libraries of the launcher and of the game are collected into files beside them. The authors of what is shipped with
  the game (FFmpeg, the typefaces of the Russian letters) are named in the credits.
- The game is packed with its Russian, 0.4.0; it lies in `dist/setup` for the first player on another computer.
- Every comment of the code was read against it (2026-12-28).
- Not given out yet, for the version after 0.1.8: the system is asked how much room is left on the disk, by `fs4`; settings and
  feedback that waits outlive a power cut; settings that could not be read are not written over before there is a copy, `settings.bad`.

## To be checked live

Seen only on the screen; the owner checks it. Tried by the owner on 2026-12-27, launcher 0.1.4 from `dist/setup` with version 0.2.0 of the
game: it installs, the game starts, the pictures and movies are there, and after it ends the card is ready again. On 2026-12-28,
launcher 0.1.7 with version 0.4.0: brought over 0.3.0, played twice in the world, in Russian. Left:

- The window is moved, stretched by its edges and maximised without covering the taskbar.
- The way back to the version before, in the menu of the card.
- The line in "Apps" with its icon, and removing the launcher there.
- The shortcuts after "Update launcher". The update itself was tried by the owner with the files at
  GitHub: on 2026-12-27 from 0.1.4 to 0.1.5, on 2026-12-28 from 0.1.7 to 0.1.8.
- Choosing a folder, and opening folders in Explorer.
- The launcher closed while the game runs, and opened again: the card says that it runs, and is ready when the game is closed.
- Linux and macOS: the launcher and the game on a real computer. The owner has none.
- "what to do" in a line about access or the connection, and its button that opens Windows Security.

## Permissions

The owner's wish (2026-12-27): the launcher has the permissions it needs to work and to send feedback. Everything it writes is in the
player's own folder, which needs none; sending goes out over HTTPS, which needs no rule in the firewall. When Windows stops it
(controlled folder access, the antivirus, the firewall), the line that says so leads to a window that tells what to allow and where. It
never turns a protection off by itself.

## Known and not fixed

- Old versions and copies of the saves stay on the disk until the player removes them.
- When the file that installs the launcher lies on another disk than the player's folder, the packs beside it are copied for a minute or two
  and the window only says "Installing…". On the same disk it takes no time.
- When a picture of an installed version was deleted by hand, the size on the card is told without the pack it was in.
- In macOS Cmd+Q closes the window that installs or removes even while it works; what it has begun is done again the next time.
- GitHub takes `ubuntu-22.04` away on 17 April 2027, with pauses before. The Linux program has to be built in a container of that system
  by then, or it needs a newer one.
- The library `zbus` has a known hole (RUSTSEC-2026-0724), in Linux only: a program of the same player may cut the launcher off from the
  readers of the screen. It is mended in `zbus` 6.9, which the library of the window does not take yet. Of all the libraries it was the only
  one on 2026-12-28.

## To be mended

Found when the whole code was read on 2026-12-28. Before the game is out:

- An error at the start is shown in the words of a library, in English: of a missing video driver the player learns `egui_glow requires
  opengl 2.0+`. In Linux the window that tells of it needs the same driver, and then nothing is seen at all.
- The log of the launcher itself does not go with feedback: why an installation or an update failed is not to be learned from it. It
  changes what is sent.
- The save that goes with feedback is looked for in the folder of the saves only; the game keeps those of other modules one folder below.
- Feedback that the table does not understand is sent again whole at every start.
- How much an archive takes unpacked is to be written into the list by `pack`.
- In Linux and macOS a folder that could not be opened is counted as opened.
- `cargo xtask shots` is to fail when a word is cut off for want of room: now it is seen by eye only.
- The update with real windows is tried at GitHub in Linux and macOS, and for a launcher with its folder `home` beside it only. Before a tag
  it is tried by hand in Windows: `cargo xtask live-update`, and an installed one with `cargo xtask setup <version>`.
- Wayland, and a Mac with an Intel processor, were tried nowhere yet, by GitHub neither.

Before the game for Linux and macOS: `pack-for` believes that the program is of the same version; it is to be compared by the commit.

Later: in Linux without `zenity` and without the desktop's own window "Choose folder" does nothing and says nothing; on a small screen with
the taskbar at the top the bar of the window lies partly under it.

## Next, in this order

1. **The game at GitHub.** Its versions are put there by hand (`pack`, `sign`), on the owner's word
   ([below](#before-the-game-is-public)); later its own project does it by a tag. Then the words "not out yet" go from README.md, from
   `setup_about` in `crates/core/src/words.rs` ("once it is out", in both languages) and from `.github/release-notes.md`.
2. **The game for Linux and macOS.** It builds in Linux as it is. In its own project: the window as large as the monitor, Metal for macOS,
   and a build of both by GitHub. Here: `ffmpeg` for them. Their versions go into lists of their own (`pack-for`).
3. **Sign the program**, so that Windows does not warn about it. The owner has put it off (2026-12-27). The build is guarded with it: the
   versions of the libraries are fixed by `Cargo.lock`, the SHA-256 of what is given out is published beside it, and the keys for signing
   are never in the repository.

Later: mods as add-ons, a site, multiplayer.

## Waits for the owner

- The certificate the program is signed with. The owner wants to be the publisher themselves (2026-12-27), so the free services for open source
  (SignPath, OSSign) do not fit: they put their own name there. Looked up that day: a certificate for a person shows their legal name, never a
  nickname; Certum Open Source, 49 EUR a year, "Open Source Developer" before the name; Certum Standard from 209 EUR and SSL.com 309 USD a year,
  the name alone; that of Microsoft is for persons in the USA and Canada only. None of them takes the warning of SmartScreen away at once.
- The licence of the game.

## Before the game is public

- The enlarged movies of the story: which of them go out with the game is for the owner to say.
- The game packed by `pack` is to be tried on a second computer, without Visual C++ and `ffmpeg`: the folder for it is ready (`dist/setup`).
- Version 0.1.1 in `dist/home/releases` names the user of this computer. `sign` refuses it: it is taken out of the list before that.
- What else the game owes before it is given away (the tables of names) is in its own project.
- The icon is our own drawing, but of the sign of the original (a red gear with a blue swirl), as the owner wished: to be thought of
  before it is given out.
- The cover is our own picture, but after the menu of the original and with its name: the owner keeps it (2026-12-27).
