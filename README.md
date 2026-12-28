<p align="center">
  <img src="docs/pictures/icon.png" width="128" height="128" alt="The icon: a red gear with a glowing blue swirl">
</p>

<h1 align="center">Winner Remake</h1>

<p align="center">
  <b>The launcher for the remake of <i>Arcanum: Of Steamworks and Magick Obscura</i>.</b><br>
  It installs the remake, keeps it up to date and collects feedback about it.<br>
  The remake takes its data from your own copy of the original game.
</p>

<p align="center">
  <img alt="Made with Rust" src="https://img.shields.io/badge/made_with-Rust-b7410e?style=flat-square&logo=rust">
  <img alt="For Windows" src="https://img.shields.io/badge/for-Windows-26282e?style=flat-square">
  <img alt="In English and Russian" src="https://img.shields.io/badge/languages-English_%C2%B7_Russian-26282e?style=flat-square">
  <a href="LICENSE"><img alt="Licence: MIT" src="https://img.shields.io/badge/licence-MIT-3a3a3a?style=flat-square"></a>
  <img alt="Status: the remake itself is not out yet" src="https://img.shields.io/badge/status-the_remake_is_not_out_yet-d69e2e?style=flat-square">
  <a href="https://github.com/xwinnerx/arcanum-launcher/actions/workflows/check.yml"><img alt="The check of the last change" src="https://github.com/xwinnerx/arcanum-launcher/actions/workflows/check.yml/badge.svg"></a>
</p>

<p align="center">
  <a href="https://github.com/xwinnerx/arcanum-launcher/releases"><b>Releases</b></a> ·
  <a href="#install">Install</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#build-it">Build it</a> ·
  <a href="docs/plan.md">Plan</a> ·
  <a href="CONTRIBUTING.md">Send a change</a>
</p>

<p align="center">
  <img src="docs/pictures/main.png" width="900" alt="The main window: the card of the game with the button Play, and beside it what is new">
</p>

> [!NOTE]
> The remake itself is not out yet: until it is, the launcher has nothing to install, and there is no need to buy the original for it.
> Not there yet either: a signature of the program for Windows. The order of work is in the [plan](docs/plan.md).

## Install

1. Download `winner-remake-<version>-setup.exe` from [Releases](https://github.com/xwinnerx/arcanum-launcher/releases). The other file
   there, `versions.toml`, is for the launcher itself.
2. Open it and press "Install". It needs no administrator rights. The program is not signed yet, so Windows may warn that its publisher is
   unknown, and with Smart App Control on it may not start at all. The page of the release has the SHA-256 of the file: compare it before
   you go on (`Get-FileHash <file>` in PowerShell). Do not turn a protection off for it.
3. To remove it, open "Apps" in the settings of Windows. Saves, settings and feedback stay unless you tick the box.

## What it does

- **Play**: finds the original (GOG, Steam or a folder the player chooses), starts the game, keeps its log, tells when it crashed.
- **Install and update**: the launcher asks GitHub what is new when it opens, and downloads when the player presses the button: the game,
  its enlarged pictures and movies, Russian, all but the original. The first time that is about 3.5 GB; it takes 8 GB of room while it is
  installed and 4.5 GB after; an update brings only what has changed. The saves are copied, and the version before can be played again.
- **Feedback**: sent to the author by a button, with the logs and the last save if the player wants. No account is needed; without a
  connection it is kept and sent another time.
- **Installs itself**: one file, no administrator rights; shortcuts, and removal through "Apps".
- **Updates itself**: by a button.
- News, settings, credits, the menu of the card.

A list of versions is believed only when it is signed with the owner's key. Nothing of the player or the computer
is sent but feedback, by its button.

## Build it

It takes Windows and [Rust](https://rustup.rs) 1.100 or newer. The window is drawn with [egui](https://github.com/emilk/egui).

```powershell
cargo xtask verify
cargo xtask shots
```

The first checks the rules, the formatting and the tests; the second draws the window in all its states into `shots/`. Neither needs the
game or the original.

### With the game

The remake is a project of its own and is not public yet, so Play works only where it is built beside this one
(`../arcanum/arc-dat`, `cargo build --release`). There:

```powershell
cargo xtask dist
.\dist\launcher.exe
```

`dist` puts the launcher and the game together. Saves, settings and feedback live in `dist/home`: **do not delete the `dist` folder**.
Running `dist` again does not touch them.

`cargo xtask pack 0.2.0` packs the game as a newer version, for the launcher in `dist` to offer it; `cargo xtask update 0.2.0` does the
same with the launcher itself. All commands are in [docs/testing.md](docs/testing.md).

## Licences

The launcher is under the [MIT licence](LICENSE). Its libraries and their licences are in
[licences/launcher.txt](licences/launcher.txt).

The licence is for the code. *Arcanum* and its sign belong to their owners: the cover in `ports/arcanum` and the icon are made after
the original, and the licence gives no rights to it. This is a non-commercial work of a player, not connected with the makers or the
owners of the original. None of the files of the original are here.

## Read on

- [ARCHITECTURE.md](ARCHITECTURE.md): how the code is built and the rules it keeps.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to send a change and how to work on the project.
- [docs/](docs/README.md): the contract with the game, the look, testing, decisions and their reasons.

---

<p align="center">
  Made by xwinnerx with the help of Claude, an AI model by Anthropic.
</p>
