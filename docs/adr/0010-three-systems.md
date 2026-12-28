# 0010. Windows, Linux and macOS

**Date:** 2026-12-28. The owner's words: the launcher for Linux and macOS too, if it can be done, and GitHub to check that it fits them.

There is one launcher, built for each system from the same sources. All that a system wants otherwise is in the crate `platform`, and the
words that name a system in one table of `core/src/words.rs`.

| | Windows | Linux | macOS |
| --- | --- | --- | --- |
| the player downloads | the program | an archive with the program | an archive with `Winner Remake.app` |
| an update brings | the same file | the program alone | the program alone, for both kinds of processors |
| the list of versions | `versions.toml` | `versions-linux.toml` | `versions-macos.toml` |

**Why.** A list of its own for each system: the launchers that are given out read `versions.toml` and would take a program for Linux for
theirs. The signature names the system ("launcher for Linux"), so that a list cannot be put in the place of another one. The large packs of
the game are the same files for all systems, and lie at GitHub once.

It installs itself there as it does in Windows ([0006](0006-the-launcher-installs-itself.md)), and not as a package of a store or a
distribution: a package would have to be made for each of them, and could not be updated by a button. A file from the internet may not be
started in Linux until the player allows it; an archive keeps that it may.

**What follows.**

- Only Windows is at the owner's hand. What was tried and where is in the [plan](../plan.md). GitHub builds and tests every change in all
  three; in Linux and macOS it also updates the launcher with real windows and keeps the frames for a week. How it feels to a player there
  only a player can tell.
- The program for Linux is built in Ubuntu 22.04 and starts there and in newer systems. It takes `libssl.so.3` and OpenGL from the system.
- macOS stops a program without a signature Apple knows; the player has to allow it in the settings. A signature costs 99 USD a year. The
  launcher seals its bundle by itself (`codesign -s -`): without that macOS calls a downloaded program damaged.
- There is no Arcanum for macOS: the player copies the folder of the Windows one.
- The connection is protected by what the system has, as in Windows: OpenSSL in Linux, Security in macOS. A proxy set in macOS is used; in
  Linux only one named in the environment (`HTTPS_PROXY`).
- In Linux a folder is chosen in the window of the desktop (`xdg-desktop-portal`); where there is none, `zenity` is needed.
- Movies need `ffmpeg`. In Windows it comes with the game; there the game takes that of the system, and passes the movies by without it.
