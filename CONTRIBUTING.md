# Working on the launcher

Code, documents and commit messages are in English. The words the player sees are in English and Russian.

## Before you start

1. [docs/plan.md](docs/plan.md): what is done, what is next, what waits for the owner.
2. [ARCHITECTURE.md](ARCHITECTURE.md): the rules. A rule is changed only by changing that document.
3. [docs/README.md](docs/README.md): where everything else is written.

## Checks

- After any change of code: `cargo xtask verify` (the rules, formatting, clippy, tests).
- After a change of a screen: `cargo xtask shots`, then look at the frames in `shots/`: both languages, windows of 960×600 and 1280×720.
- After a change of the libraries: `cargo xtask licences`.
- More in [docs/testing.md](docs/testing.md).

## Never

- Write into the folder of the original, or give away its files or anything made from them.
- Press Play or open the window of the game without the owner, who checks it live. The launcher's own window is opened by
  `cargo xtask live` only.
- Delete `dist/home`: the player's saves are there.
- Load the video card: the frames are drawn by the processor.
- Change files of the neighbouring project `../arcanum`: other work goes on there.
- Add co-authors or signatures of programs to commits: there is one author, `xwinnerx`.

## Ask the owner before

- adding a library or a tool;
- changing a rule in `ARCHITECTURE.md` or a decision in [docs/adr](docs/adr/README.md);
- anything seen from outside: the repository, publishing versions, receiving feedback.

No need to ask: a commit for every green step (`feat:`, `fix:`, `docs:`, `refactor:`), documents, work by the plan.
Only the owner pushes to GitHub, unless they ask you to. The author's name and mail are in the git settings of this folder.

## Documents

- A fact is written once; other places link to it. What is out of date is deleted: `git log` keeps the history.
- The state of the work is only in `docs/plan.md`, the reason for a decision only in `docs/adr/`.
- The game is described in its own project (`../arcanum/arc-dat/docs`); here there is only [the contract with it](docs/port.md).
