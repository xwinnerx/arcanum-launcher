# Winner Remake

The launcher for the remake of *Arcanum: Of Steamworks and Magick Obscura*. It is there for two things: to keep the remake up to date and
to collect feedback about it. The remake takes its data from the player's own copy of the original game.

![The main window](docs/pictures/main.png)

The program is for Windows, in English and Russian, made with Rust and [egui](https://github.com/emilk/egui).

## Status

There is nothing to download yet: the launcher is being made ready for its first release. The order of work is in the
[plan](docs/plan.md).

Works:

- **Play**: finds the original (GOG, Steam or a folder the player chooses), starts the game, keeps its log, tells when it crashed.
- **Install and update**: the launcher asks GitHub what is new when it opens, and downloads when the player presses the button. The saves
  are copied, and the version before can be played again.
- **Feedback**: saved to a folder, with the logs and the last save if the player wants.
- **Installs itself**: one file, no administrator rights; shortcuts, and removal through "Apps".
- **Updates itself**: by a button.
- News, settings, credits, the menu of the card.

A list of versions is believed only when it is signed with the owner's key. Nothing of the player or the computer is sent.

Not there yet: a published version, sending feedback, a signature of the program for Windows.

## Build it

It takes Windows and [Rust](https://rustup.rs) 1.100 or newer.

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

`cargo xtask pack 0.1.1` packs the game as a newer version, for the launcher in `dist` to offer it; `cargo xtask update 0.1.2` does the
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
