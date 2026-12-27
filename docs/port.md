# The contract with the game

How the game is attached to the launcher and what it must be able to do. The launcher knows nothing else about it.

## Files of the port

The folder `ports/<id>/` is built into the program and named in the list `PORTS` (`crates/app/src/ports.rs`).

| File | What is in it |
| --- | --- |
| `port.toml` | where its versions are on the internet, name, description and credits in both languages, colours of the button, the files the original is known by, its numbers in GOG and Steam |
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
env = { ARC_HD_ART = "{app}/hd", ARC_HD_WORLD = "", ARC_HD_MOVIES = "" }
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
launcher = "0.1.0"            # the oldest launcher that can start it; may be left out

[version.news]                # what is new, as an entry of news.toml; may be left out
title = { ru = "…", en = "Arcanum · 27 December" }
lines = [{ ru = "…", en = "…" }]
```

The archive holds what lies in the folder of the version: `game.toml`, the program, the licences. A field the launcher does not know is
passed by in this list, so that an old launcher still sees there is something newer.

`cargo xtask pack <version>` makes both from the game built beside this project; `cargo xtask sign arcanum <folder>` signs the list for the
internet.

## What the game must be able to do

| Requirement | Arcanum |
| --- | --- |
| takes the path of the original and only reads it | `--game` |
| writes saves and settings to a given folder | `--saves` |
| starts from any folder | checked by a frame of its menu: [testing.md](testing.md#what-checks-what) |
| writes errors to stderr, exits with 0 only when it ended normally | yes |
| the format of its saves has a number | writes 2, reads 1 and 2 |
| the paths of pictures and movies can be given; it runs without them | `ARC_HD_ART`, `ARC_HD_WORLD`, `ARC_HD_MOVIES`; empty means none |
| starts on a clean Windows | no: it needs `VCRUNTIME140.dll`; it has to be built with the C library inside |
| plays movies | only with `ffmpeg` and `ffprobe` on `PATH` or in `ARC_FFMPEG` and `ARC_FFPROBE`; without them it passes the movies by |
| accepts a layer of data over the original (translation, mods) | no |

`cargo xtask dist` and `cargo xtask pack` put the folders of `../arcanum/hd-assets` into these variables, with the name of the player
of this computer in them: such a build works here only and is not to be given out.
