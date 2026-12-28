# 0002. Rust and egui, threads without async

**Date:** 2026-12-27.

The window is `eframe`/`egui` (OpenGL). The rest: `rfd` (choosing a folder), `image` (png), `serde` and `toml`, `winreg`, `log`;
with the decisions they were added for: `sha2` and `zip` ([0005](0005-a-version-is-an-archive-in-a-list.md)), `ureq` and `ed25519-dalek`
([0008](0008-versions-come-from-github-signed.md)). `fs4` (2026-12-28) asks the system how much room is left on a disk: the standard library
cannot, and the call itself needs `unsafe`.
Work in the background goes on plain threads and a channel.

**Why.** The same language as the game; one program of about 11 MB that needs no browser engine. ArtCraft's launcher, which was the model,
is made with egui too. There are only a few things to do in the background, not enough to need async.

**What follows.** The frame of the window, the menus and the fields are our own, drawn in `ui`. Frames for checking are drawn by the
processor. A new library is added only after asking the owner.
