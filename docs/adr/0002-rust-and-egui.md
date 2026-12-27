# 0002. Rust and egui, threads without async

**Date:** 2026-12-27.

The window is `eframe`/`egui` (OpenGL). The rest: `rfd` (choosing a folder), `image` (png), `serde` and `toml`, `winreg`, `log`.
Work in the background goes on plain threads and a channel.

**Why.** The same language as the game; one program of about 11 MB that needs no browser engine. ArtCraft's launcher, which was the model,
is made with egui too. There are only a few things to do in the background, not enough to need async.

**What follows.** The frame of the window, the menus and the fields are our own, drawn in `ui`. Frames for checking are drawn by the
processor. A new library is added only after asking the owner.
