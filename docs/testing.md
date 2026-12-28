# Testing

| Command | What it does |
| --- | --- |
| `cargo xtask verify` | the rules of the architecture, formatting, clippy, all tests |
| `cargo xtask canon` | only the rules of the architecture |
| `cargo xtask shots` | frames of the pages and of all states of the card in `shots/`, without a window or the video card. An error when words have no room and are cut off; the frames are there all the same, and `shots/cut.txt` says where. Each system has a font of its own, and a wide one is made smaller: at GitHub that of Linux is DejaVu Sans |
| `cargo xtask live <file.png> [seconds]` | opens the real window of the release build for a second, or for so many, takes a picture of it and closes it; with `setup` or `uninstall` at the end it is the window that installs or removes, and nothing is installed. Tell the owner first: a window that goes away by itself looks like a failure |
| `cargo xtask licences` | `licences/launcher.txt`, `launcher-linux.txt` and `launcher-macos.txt`: the licences of the libraries; an error when one has no text |
| `cargo xtask pack <version>` | the game as that version in `dist/home/releases`, as it can be given out: built from the last commit of its project, with the pictures, the movies and Russian in packs. Russian is made by the tool of that commit, which needs `node`, after the original in `../arcanum/Arcanum` and the typefaces in `../arcanum/ext-tools/fonts`. The first time takes three minutes and 4 GB in `target/packs`, later only what has changed is packed. The launcher in `dist/` offers it as an update when it is newer than what is installed there |
| `cargo xtask pack-for <linux or macos> <program>` | the newest packed version for that system too, into its own list: the program has to be built there from the same commit |
| `cargo xtask setup [version]` | `dist/setup/`: made anew: the file that installs the launcher, and beside it the newest packed version of the game, without which it is not made. Both go together. With a version, the launcher goes along as that one too, for the installed one to update itself to. |
| `cargo xtask update [version]` | the launcher as that version (without one, as that of the sources) in `dist/home/releases/launcher`: the launcher in `dist/` offers to update itself when it is newer |
| `cargo xtask release [tag]` | `target/release-files/`: the launcher and its list as they are given out. A tag that is not that of the version in `Cargo.toml` is an error |
| `cargo xtask key` | the key versions are signed with, made once: the secret half goes to a file in the owner's own folder, the public one to `crates/core/release.pub`. Only the owner runs it |
| `cargo xtask sign <whose> <folder>` | signs `versions.toml` in that folder as the list of `launcher` or of `arcanum` with the key in that file; `"arcanum for Linux"` signs `versions-linux.toml` and `"arcanum for macOS"` `versions-macos.toml`; not when a file it names is not there whole, or names the user of this computer |
| `cargo xtask live-update <file.png>` | the whole update with real windows, in `target/live`: the launcher of the sources brings a version 99.0.0 from an address on this computer, with a key for this trial alone, and that one takes the picture. Three windows open and close by themselves: tell the owner first |
| `cargo xtask icon` | draws `crates/app/launcher.ico` anew, and `shots/icon.png` to look at |
| `cargo xtask dist` | the folder `dist/` with the game, ready to be started |

`dist`, `setup` and `pack` can be done in Windows only.

## Before a tag

At GitHub nothing opens the window in Windows, and nowhere does an installed launcher bring a newer one. So before a version is given out,
by hand in Windows: `cargo xtask live-update shots/live.png`, and an installed launcher that updates itself from
`cargo xtask setup <version>`. The [plan](plan.md) and the other documents are read whole against the code.

## At GitHub

- `.github/workflows/check.yml`: every push to `master` and every pull request goes through `cargo xtask verify`, the tests of
  `.github/sign.mjs` and of the script of the table, the one that sends feedback to that script from the launcher and the one that brings
  a file from GitHub, in Windows, Linux and macOS, and the licences have to be written down (compared in the run in Windows). In the last two the files of a release are made too, and
  the launcher updates itself with real windows; the frames are kept for a week with the run ("Artifacts").
- `.github/workflows/release.yml`: a tag like `v0.1.3` builds that version with `cargo xtask release` in all three and makes a draft of a release. Players see
  it when the owner publishes it. The part that builds has no right to change anything at GitHub and does not see the key; the list is
  signed in the other part, with the secret `RELEASE_KEY` of the repository. That part builds nothing. What is said of the release above
  the SHA-256 is in `.github/release-notes.md`. When a draft of that version is there already the run stops: delete it first.
  Releases of the launcher are published in the order of their versions: every launcher asks the one marked "latest", and that is the one
  published last. A draft that was passed over is deleted.

The steps of others are named by their commit, not by a tag that can be moved.

## What checks what

- **Transitions and words**: tests of `core`.
- **The search for the original, the start, feedback**: tests of `platform` and `engine` in a temporary folder, with the shell of the system
  in place of the game. Where a program has to go on running it is a copy of one of Windows, in Linux and macOS of the tests themselves.
- **Installing**: tests of `engine` make archives of their own: a right one, a damaged one, one that leads out of its folder; packs that
  another version has already, and packs that are not whole.
- **Other systems**: what only one of them has is compiled and tested only there. In Windows the code for macOS can be looked through with
  `cargo clippy --workspace --all-targets --target aarch64-apple-darwin`; that for Linux needs its libraries, so a container.
- **Installing the launcher**: into a temporary folder, gone after the test. In Windows it is written down under a key of its own in the
  registry, gone too, and Windows itself reads the shortcut and opens it, with Russian letters in the path. In Linux and macOS other tests
  install, update and remove it; in macOS `codesign` says whether the seal of the bundle holds.
- **Sending feedback**: tests of `engine` with a server on this computer that takes it, refuses it and hangs up. The script of the table is tried
  by `node --test feedback/test.mjs` with a small Google in memory (`feedback/google.mjs`); one test sends to it from the launcher.
  `the_real_table_takes_feedback` writes two rows into the owner's table, only with their knowledge: it does nothing unless
  `LAUNCHER_REAL_TABLE` is set.
- **Updating the launcher**: tests of `engine` replace an installed launcher and one that still runs; the start of one program by the other
  is seen only by `cargo xtask live-update`.
- **The internet**: tests of `engine` have a server of their own that breaks off, begins anew, lies and goes away. The real GitHub is asked by
  a test that is left out like those below.
- **Presses**: tests of `ui` give it events of the mouse and letters, without a window.
- **The look**: the frames in `shots/`. What stands in them is made up in `crates/app/src/shots.rs`; a new page is a new line there.
- **The start of the real game**: a test draws a frame of its menu and opens no window. It needs `dist` and the original on the computer.
- **A packed version**: a test installs the newest one from `dist/home/releases` into a temporary folder. These two, the one that asks
  GitHub and the one that sends to the script of the table, which needs `node`, are run by:

```sh
cargo test -p launcher-engine -- --ignored
```

## The program that plays the movies

`pack` takes it from `ext/ffmpeg`, which git does not keep. It is the build named in [licences/ffmpeg.txt](../licences/ffmpeg.txt), unpacked there
so that `ext/ffmpeg/bin/ffmpeg.exe` is in its place. It has to be one under the LGPL, whose libraries are files of their own. With another
build these are changed too:

- `licences/ffmpeg.txt`, and the commit of `ffmpeg` in `licences/ffmpeg.mjs`;
- [ffmpeg-libraries.txt](../licences/ffmpeg-libraries.txt): the `SCRIPT_REPO` and `SCRIPT_COMMIT` (those with a number too) of each script in
  `scripts.d` of the build that is on for `win64` and `lgpl` and that something in the build needs, and what a script downloads besides
  (`meson subprojects download`);
- `ffmpeg-licences.txt`: `node licences/ffmpeg.mjs <folder>` brings the texts of those libraries and the licences at the heads of their
  files, and stops at one that has none. What it leaves out of a project (tests, tools, parts that are switched off) is written at its head;
- `ffmpeg-rav1e.txt` and `ffmpeg-librsvg.txt`: `cargo xtask licences <folder> rav1e capi <file>` and
  `cargo xtask licences <folder> librsvg-c capi,avif <file>`, with their sources at the commits of the list in those folders.

Without `ext/ffmpeg` a version is packed without movies.

## Pitfalls

- egui does not take a press longer than 0.8 seconds for a click: in the tests 0.1 passes between frames.
- In the first frame of an egui `Area` nothing in it can take the focus: ask again in the next one.
- egui's `TexturesDelta` cannot just be dropped: a debug build panics, `clear()` it first.
- The variable `NoDefaultCurrentDirectoryInExePath` forbids `cmd` to look for a program in the current folder: the tests write `.\game.cmd`.
- Other programs do not see a folder that a sandboxed program made in `%LOCALAPPDATA%`. That is why `dist` keeps everything beside
  itself, in `home`.
- `dist` cannot write over a launcher or a game that is open: close it first.
