# Winner Remake

The launcher for the remake of *Arcanum: Of Steamworks and Magick Obscura*. It is there for two things: to keep the remake up to date and
to collect feedback about it. The remake takes its data from the player's own copy of the original game.

![The main window](docs/pictures/main.png)

The program is for Windows, in English and Russian, made with Rust and [egui](https://github.com/emilk/egui).

## Status

Works:

- **Play**: finds the original (GOG, Steam or a folder the player chooses), starts the game, keeps its log, tells when it crashed.
- **Install and update**: from a folder on the disk; the saves are copied, and the version before can be played again.
- **Feedback**: saved to a folder, with the logs and the last save if the player wants.
- News, settings, credits, the menu of the card.

- **Installs itself**: no separate installer, one file (and beside it the game, while there is nowhere to download it from), shortcuts, removal through "Apps", no administrator rights.

- **Updates itself**: by a button, from a folder on the disk.

Not there yet: downloading from the internet, sending feedback, a signature. The order of work is in the [plan](docs/plan.md).

## Run it

The game must be built first (`cargo build --release` in `../arcanum/arc-dat`). Then:

```powershell
cargo xtask dist
.\dist\launcher.exe
```

`dist` puts the launcher and the game together. Saves, settings and feedback live in `dist/home`: **do not delete the `dist` folder**.
Running `dist` again does not touch them.

To see an update, pack the game as a newer version and open the launcher again:

```powershell
cargo xtask pack 0.1.1
```

and to see the launcher update itself, `cargo xtask update 0.1.2`: a version higher than that of the launcher in `dist`.

`dist/licences.txt` and the `licences.txt` beside the game name the work of others both are built with.

## Licences

The launcher is under the [MIT licence](LICENSE). Its libraries and their licences are in
[licences/launcher.txt](licences/launcher.txt).

The licence is for the code. *Arcanum* and its sign belong to their owners: the cover in `ports/arcanum` and the icon follow the
original, and the licence gives no rights to it. The remake itself is a project of its own and is not here.

## Read on

- [ARCHITECTURE.md](ARCHITECTURE.md): how the code is built and the rules it keeps.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to work on the project.
- [docs/](docs/README.md): the contract with the game, the look, testing, decisions and their reasons.
