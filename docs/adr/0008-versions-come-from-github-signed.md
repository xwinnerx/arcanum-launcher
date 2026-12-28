# 0008. Versions come from GitHub, in a signed list

**Date:** 2026-12-27. The owner's words: versions through releases at GitHub, built there, so that updates are easy to get. The libraries
`ureq` and `ed25519-dalek` were approved by the owner.

When it opens, the launcher asks for the list `versions.toml` of the launcher and of each game, and takes the files from beside it. The
list is that of [0005](0005-a-version-is-an-archive-in-a-list.md); only the place is new:

| Whose | Where |
| --- | --- |
| the launcher | the release published last: `releases/latest/download/` |
| Arcanum | the release with the tag `arcanum`, whose files are added to: `releases/download/arcanum/` (`releases` in `port.toml`) |

The list of another system has another name and signature, and its connection another protection ([0010](0010-three-systems.md)).

The release of the game has to be marked as a pre-release. GitHub calls the one published last "latest", and otherwise that would be the
game's: no launcher would learn of its own updates any more.

The first line of the list is a signature (Ed25519) of whose list it is and of all that follows. The public keys are built into the
launcher (`crates/core/release.pub`); the secret one is with the owner and in the secrets of the repository. A list that none of the keys
has signed is not used, and what is in it is not looked at.

**Why.**

- GitHub costs nothing, needs no server, and shows from which sources a version was built.
- The SHA-256 in the list guards against damage; the signature guards against who gets hold of the place the files lie in, or of the way
  to them. It stands for the files too, because their sums are in the list.
- The signature is in the list and not beside it: the files of a release are replaced one by one, and two of different days would not fit.
- The protection of the connection is that of Windows (`native-tls`): no second set of certificates to keep up to date, no code in C.

**What follows.**

- The list that came last is kept, with its signature, in `home/lists`: without the internet the launcher knows what it knew. It is
  compared again each time it is read.
- A file is brought to `home/loading/parts` under its SHA-256. When the connection is lost it goes on from there, at once or another day; what
  no one asked for in two weeks is deleted.
- Nothing of the player or the computer is sent: only the address of the file and the version of the launcher. The proxy named in the
  environment (`HTTPS_PROXY` and the like) is used, else the one set in Windows, as it is at that moment. A SOCKS one, and one that is
  chosen by a script, are passed by.
- Without a key the launcher asks no one. `cargo xtask key` makes one; `cargo xtask release` with a tag refuses to go on without.
- At GitHub the list is signed by a script of this project (`.github/sign.mjs`) in a job that builds nothing: the libraries the launcher
  is built with never run where the key is.
- A lost key means that the launchers that are given out cannot be updated any more. To change it, a launcher with both keys in
  `release.pub` has to be given out first.
- A version is withdrawn by taking it out of the list. The signature does not tell an old list from a new one: who holds the place could
  hide a new version, but not give out another one or an older one as newer.
- The folder `home/releases` on the disk is looked at as before, and what is there is not downloaded, unless it is damaged or cannot be
  read. It is not signed: who can write there can change the launcher too.
