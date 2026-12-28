# How the launcher is built

The rules of the code and how its parts fit together. The reasons are in [docs/adr](docs/adr/README.md), the look in
[docs/design.md](docs/design.md), the order of work in [docs/plan.md](docs/plan.md).

## Goals and limits

- The purpose: make it easy to update the game and to collect feedback about it.
- The game is the remake of Arcanum. The code knows it only by its [port](docs/port.md), so another game could be added, but none is planned.
- Updates are the player's choice: the old version can always be played, and an update does not touch the saves.
- The game starts without the internet.
- The player needs their own copy of the original. Nothing is written into its folder.
- The launcher speaks English and Russian.
- The launcher is for Windows, Linux and macOS, and the player downloads one file for each. Everything that belongs to the system is in one
  crate ([why so](docs/adr/0010-three-systems.md)).

Outside the first version: accounts, cloud saves, statistics, multiplayer, a catalogue of mods.

## Crates

Dependencies go only downwards.

| Crate | What it does | May use |
| --- | --- | --- |
| `core` | the port, versions, the states of the card, transitions, all words in both languages, the feedback letter | — |
| `platform` | which system this is, its folders, language and fonts, the registry, GOG, Steam and Heroic, the proxy, the room left on the disk, starting programs, the installed launcher | `core` |
| `engine` | does the work on background threads: the search, downloading, installing, the start, feedback; settings are written at once, in their order | `core`, `platform` |
| `ui` | draws the window and tells what the player did | `core` |
| `app` | the program `launcher`: joins the parts, draws frames without a window | all |
| `xtask` | checks, frames, the folder ready to be started, the packed game, the files of a release and their signature, the trial of an update, the licences, the icon | `core` |

## Data goes one way

```text
player ─► ui ──Msg──► core::Model::update ──Task──► engine ──Event──► core ─► ui
```

- `ui` shows the `Model` and gives out `Msg`. It decides nothing.
- `Model::update` changes the state and returns the work to do (`Task`).
- `engine` does it and says what came of it (`Event`). The window does not wait for the search, the game or the writing of feedback.
- The dialog that asks for a folder is opened by `app`: it needs the launcher's window as its owner.

## States of the card

`Game::card` turns what is known of the game into a state, `Card::deeds` turns the state into buttons. Both are pure functions.

| State | Buttons | The line under the description |
| --- | --- | --- |
| `Looking` | "Searching…", off | looking for the original |
| `NoOriginal` | "Choose folder" | the original is not found; when no version of the game is out yet, that is said instead |
| `Asking` | "Searching…", off | nothing is installed, and the internet is being asked what versions there are |
| `Unasked` | "Check again" | the same, and there was no answer: no connection, no list signed by the owner, or it could not be written to the disk |
| `NotInstalled` | "Install", off | why: no version is out, the list on the disk could not be read, or it needs a newer launcher |
| `Installable` | "Install" | the version, how much is still to be brought, and where the original is from |
| `Loading` | "Cancel" | a bar and per cent |
| `Updating` | "Cancel" and "Play" | the same, while the version there is can be played |
| `Ready` | "Play" | the version |
| `Newer` | "Play" and "Update to …" | which version is out, and how much is still to be brought |
| `Unchecked` | "Play" | updates not checked: no answer from the internet, or the list could not be read |
| `Running` | "Running", off | the version that runs, also one that was started before the launcher was opened; one installed meanwhile takes its turn when the game ends |

A trouble (`Trouble`: the game crashed or did not start, a wrong folder, a version that was not installed) is a line, not a state: it
takes no button away and is shown under the bar too. Of two the one about the game is told first, the other after it. After a crash or a
start that failed the line leads to feedback, with the logs attached; when access was denied, the antivirus or a rule of Windows has stopped
the program or taken it away, or the connection is lost, to the window that tells what to allow, and from there to feedback.

A version made for a newer launcher is told of in the line and not offered. The menu of the card has the way back to the version before, and "Check for updates": who asks there is told the answer, whatever it is.

## The launcher that installs itself

`which` in `crates/app/src/main.rs` looks where the program lies:

| Where | What it opens |
| --- | --- |
| beside a folder `home` | the launcher; it is carried about whole |
| where it is installed | the launcher; with `--uninstall` the window that removes it |
| anywhere else | the window that installs it |
| started with `--update <launcher>` | the window that takes the place of that launcher and opens it again ([why so](docs/adr/0007-the-new-launcher-replaces-the-old.md)) |

`core::setup::Setup` is the state of that window, `platform::installed::Place` knows the folder, the shortcuts and where it is written down
what is installed ([why so](docs/adr/0006-the-launcher-installs-itself.md)); how that looks to each system is in `platform::shape`.

| | Windows | Linux | macOS |
| --- | --- | --- | --- |
| the program | `%LOCALAPPDATA%\Programs\arcanum-launcher` | `~/.local/lib/arcanum-launcher` | `~/Applications/Winner Remake.app` |
| what leads to it | shortcuts in Start and on the desktop | entries in the menu and on the desktop | the desktop; Finder finds it |
| what is written down | a key in the registry | `installed.txt` beside it | `Contents/Resources/installed.txt` |
| removed from | "Apps" | its settings, the menu | its settings |

 The name of the launcher is `launcher_core::NAME`; `.github/workflows/release.yml` has it too, in the title of the release and in the names
 of its files; the folder and the key do not change with it. The versions in the folder `releases` beside the file that installs are added
 to those in the launcher's folder, by "Open" too: a newer game may come with the same launcher.

## The launcher's folder

`home` beside the program if it is there, otherwise `%LOCALAPPDATA%\Launcher`, in Linux `~/.local/share/arcanum-launcher`, in macOS
`~/Library/Application Support/arcanum-launcher`.

```text
home/
├─ settings.toml                 the language, the chosen folder of the original, the version gone back to; if unreadable, copied to settings.bad
├─ launcher.log                  the launcher's log, new at every start; launcher-before.log is that of the start before
├─ launcher.lock                 held by the open launcher: a second one says so and closes
├─ games/arcanum/0.1.0/          a version of the game: the program, game.toml, the pictures and movies; in packs/ what came out of each pack
├─ releases/arcanum/             versions that came with the launcher: versions.toml, the archives and the packs
├─ lists/arcanum.toml            the list the internet gave last, with its signature; launcher.toml is that of the launcher
├─ games/arcanum/0.1.0.before/   its folder from before, only while a new one is put into its place
├─ loading/arcanum/              a version being installed; gone when it is done
├─ loading/launcher/             a new launcher that was brought: it waits until the player is ready, and is gone when it took its place
├─ loading/old/                  what a launcher closed halfway has left, being deleted
├─ loading/parts/                files on their way from the internet, each under its SHA-256
├─ data/arcanum/saves/           saves and settings of the game
├─ data/arcanum/backups/         copies of the saves, 0001-0.1.0: those of version 0.1.0
├─ data/arcanum/version.txt      the version that wrote the saves; "copied" after it when they are copied since
├─ data/arcanum/logs/            game.log, and game-before.log of the run before; the launcher writes the version and the exit code there
└─ reports/0001/                 feedback: letter.txt, the logs, the save; to-send.toml until it is sent, sent.toml after
```

Of several versions the newest is started, unless the player went back to an older one. A folder whose name is not the version in its `game.toml` is passed by.

## Rules

| Rule | Checked by |
| --- | --- |
| `core` has no disk, network, programs, threads, clock or log | `cargo xtask canon` |
| `ui` has no disk, network or programs | `cargo xtask canon` |
| what belongs to the system is only in `platform` | `cargo xtask canon` |
| a crate uses only the crates below it | `cargo xtask canon` |
| colours only in `ui/src/theme.rs` and the port, words only in `core/src/words.rs` and the port | `cargo xtask canon`; of the words it finds only Russian ones in `ui` and `app`, the others are caught by eye |
| every word is in both languages | the build and a test |
| documents are in English | `cargo xtask canon` |
| nothing prints: `log::*` only | `cargo xtask canon` |
| no `unsafe` | the build |
| the name of the player's own folder is taken out of the paths in the attached logs | a test |
| the player is told of an error in the launcher's language, the words of the system go to `launcher.log` | the types: `Why` |
| the text of feedback is not written to the launcher's log | by eye |
| an update never takes "Play" away | a test |
| of a list from the internet nothing is used before its signature is right ([why so](docs/adr/0008-versions-come-from-github-signed.md)) | tests |
| nothing of a version is unpacked before its SHA-256 is right, and it comes into its place whole | tests |
| nothing of the player or the computer goes to the internet but the request for a file and the feedback the player has told the launcher to send ([why so](docs/adr/0009-feedback-goes-to-a-table.md)) | by eye: only `engine/src/web.rs` asks and sends |
| feedback is on the disk before it is sent, and what was not sent is sent another time | tests |
| another version is not started before the saves are copied | a test |
| a game that runs is not started a second time: they would write into the same saves | tests |
| a download begins only when there is room for all of it | a test |
| the launcher does not close itself for an update while a game runs or there is feedback that is not saved | tests |
| a new launcher is started only when its SHA-256 and its version are right, and writes over no other program | tests |
| removing the launcher leaves the saves unless the player ticks the box, and does nothing while the game runs | tests |

