# Testing

| Command | What it does |
| --- | --- |
| `cargo xtask verify` | the rules of the architecture, formatting, clippy, all tests |
| `cargo xtask canon` | only the rules of the architecture |
| `cargo xtask shots` | frames of the pages and of all states of the card in `shots/`, without a window or the video card |
| `cargo xtask live <file.png> [seconds]` | opens the real window of the release build for a second, or for so many, takes a picture of it and closes it. Tell the owner first: a window that goes away by itself looks like a failure |
| `cargo xtask licences` | `licences/launcher.txt`: the licences of the libraries; an error when one has no text |
| `cargo xtask pack <version>` | the game as that version in `dist/home/releases`: the launcher in `dist/` offers it as an update when it is newer than what is installed there |
| `cargo xtask dist` | the folder `dist/` with the game, ready to be started |

## What checks what

- **Transitions and words**: tests of `core`.
- **The search for the original, the start, feedback**: tests of `platform` and `engine` in a temporary folder, with a command of Windows
  in place of the game.
- **Installing**: tests of `engine` make archives of their own: a right one, a damaged one, one that leads out of its folder.
- **Presses**: tests of `ui` give it events of the mouse and letters, without a window.
- **The look**: the frames in `shots/`. What stands in them is made up in `crates/app/src/shots.rs`; a new page is a new line there.
- **The start of the real game**: a test draws a frame of its menu and opens no window. It needs `dist` and the original on the computer.
- **A packed version**: a test installs the newest one from `dist/home/releases` into a temporary folder. Both are run by:

```sh
cargo test -p launcher-engine -- --ignored
```

## Pitfalls

- egui does not take a press longer than 0.8 seconds for a click: in the tests 0.1 passes between frames.
- In the first frame of an egui `Area` nothing in it can take the focus: ask again in the next one.
- egui's `TexturesDelta` cannot just be dropped: a debug build panics, `clear()` it first.
- The variable `NoDefaultCurrentDirectoryInExePath` forbids `cmd` to look for a program in the current folder: the tests write `.\game.cmd`.
- Other programs do not see a folder that a sandboxed program made in `%LOCALAPPDATA%`. That is why `dist` keeps everything beside
  itself, in `home`.
- `dist` cannot write over a launcher or a game that is open: close it first.
