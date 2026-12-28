# The contract with the game

How the game is attached to the launcher and what it must be able to do. The launcher knows nothing else about it.

## Files of the port

The folder `ports/<id>/` is built into the program and named in the list `PORTS` (`crates/app/src/ports.rs`).

| File | What is in it |
| --- | --- |
| `port.toml` | where its versions are on the internet (`releases`), where feedback goes (`feedback`, [feedback.md](feedback.md)), name, description and credits in both languages, colours of the button, the files the original is known by, its numbers in GOG and Steam |
| `news.toml` | what is new, the newest first; the main page shows as many as it has room for |
| `cover.png` | the cover: the picture of the game's menu, 1920×1200, with nothing in it from the files of the original |

An extra field, a missing language or a wrong colour is an error of reading, and a test catches it.

## A version of the game

`home/games/<id>/<version>/game.toml` lies beside the program and says how to start it:

```toml
version = "0.1.0"
built = "2026-12-27"

[run]
exe = "arc-dat.exe"
args = ["game", "--game", "{original}", "--saves", "{saves}"]
env = { ARC_HD_ART = "{app}/hd/art", ARC_HD_WORLD = "{app}/hd/world", ARC_HD_MOVIES = "" }
```

A field or a `{mark}` the launcher does not know makes it pass the version by: a game made for a newer launcher is not started half
understood. **Every published build raises the version**: only the version says that something is newer, and it names the folder. `cargo xtask pack`
refuses a version that is not higher than all in the list.

`{app}` is the folder of this version, `{original}` the player's copy of the original, `{saves}` the folder of the saves.

## Versions to be had

`versions.toml`, with the archives beside it ([why](adr/0005-a-version-is-an-archive-in-a-list.md)): in `home/releases/<id>` on the disk, and at
the address `releases` of `port.toml`. There its first line is a signature ([why](adr/0008-versions-come-from-github-signed.md)):

```toml
# signed: …128 digits…
[[version]]
version = "0.1.1"
built = "2026-12-27"
archive = "arcanum-0.1.1.zip"
size = 12345678
sha256 = "…64 digits…"
unpacked = 23456789           # the room its files take on a disk; may be left out, and is guessed then
launcher = "0.1.0"            # the oldest launcher that can start it; may be left out

[[version.packs]]             # an archive that goes with it, as many as there are; may be left out
archive = "arcanum-people-0abcc5da.zip"
size = 1082017500
sha256 = "…64 digits…"
unpacked = 1374321000

[version.news]                # what is new, as an entry of news.toml; may be left out
title = { ru = "…", en = "Arcanum · 27 December" }
lines = [{ ru = "…", en = "…" }]
```

For Linux and macOS the list is `versions-linux.toml` and `versions-macos.toml` ([why](adr/0010-three-systems.md)): the same packs, another
archive. A program in an archive has the right to be started written with it, or it is the one `game.toml` names.

The archive holds what lies in the folder of the version and is small: `game.toml`, the program, the licences, and the lists of what the
pictures were made of (`hd/art/made-of.txt`, `hd/art/menu.txt`, `hd/world/made-of.txt`), without which the game shows none of them. A
pack is unpacked into the same folder and may not write over anything there. The folder `packs` in it is the launcher's own: what came out
of each pack. `packs = 7` in `game.toml` says how many go with the version: when the list names fewer, it is not installed. A version with
packs needs launcher 0.1.4: one that does not know them would install the game without its pictures. A field the launcher does not know is
passed by in this list, so that an old launcher still sees there is something newer.

`cargo xtask pack <version>` makes all of it: it builds the game from the last commit of its project, makes Russian with the tool of that
same commit (`tools/language.js`, which needs `node`), and packs both with `../arcanum/hd-assets` and `ext/ffmpeg`
([testing.md](testing.md#the-program-that-plays-the-movies)); `cargo xtask sign arcanum <folder>` signs the list for the
internet, when every file it names lies there whole and no version in it names the user of this computer. `cargo xtask pack-for linux
<program>` makes the newest packed version for another system, with a program built there from the same commit.
Its list is signed by itself: `cargo xtask sign "arcanum for Linux" <folder>`. A list without a signature no launcher believes.

## What the game must be able to do

| Requirement | Arcanum |
| --- | --- |
| takes the path of the original and only reads it | `--game` |
| writes saves and settings to a given folder | `--saves`. A save is `<name>.json` in it, or in a folder of the module's name below it: the newest of them can go with feedback |
| starts from any folder | checked by a frame of its menu: [testing.md](testing.md#what-checks-what) |
| writes errors to stderr, exits with 0 only when it ended normally | yes |
| the format of its saves has a number | writes 2, reads 1 and 2 |
| the paths of pictures and movies can be given; it runs without them | `ARC_HD_ART`, `ARC_HD_WORLD`, `ARC_HD_MOVIES`; empty means none |
| is there for Linux and macOS | builds and runs in Linux as it is, checked in Debian 12 without a real screen: its window is not made as large as the monitor there. macOS is not tried; it draws with the processor there, for `wgpu` is built without Metal |
| starts on a clean Windows | as `pack` builds it, with the C library inside; not yet tried on another computer |
| plays movies | with `ffmpeg` and `ffprobe`: in Windows brought in a pack and named in `ARC_FFMPEG` and `ARC_FFPROBE`, in Linux and macOS those of the system; without them it passes the movies by |
| speaks other languages, each a folder laid over the original | `ARC_LANGUAGES`: the folder they are in; the player chooses in the options of the game. Russian is brought in a pack, with the licences of the typefaces its letters are made after |
| accepts mods over the original | no |

`cargo xtask dist` puts the folders of this computer into these variables: such a build works here only and is not to be given out. What
`pack` makes is: it stops when the program or a text beside it names the user of this computer.
