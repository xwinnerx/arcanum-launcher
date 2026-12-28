# 0001. The launcher is a project of its own beside the game

**Date:** 2026-12-27.

The launcher lives in `workspace/launcher`, not inside `workspace/arcanum`, and has its own git history and repository.

**Why.** It has its own versions, checks and releases, and work on it does not get in the way of work on the game. The folder of the game
also holds the original and heavy pictures, which the launcher does not need.

**What follows.** The game and the launcher are tied only by [the contract](../port.md). They share no code, and the game's documents are
not copied here. The folder can be moved; the paths to the game and to what lies beside it are in `xtask/src/dist.rs` and
`xtask/src/language.rs`.
