# Working on the launcher

Code, documents and commit messages are in English. The words the player sees are in English and Russian.

## Send a change

- Found a fault or miss something? Open an issue: what you did, what you saw, what you expected. The launcher takes your user name out
  of the logs it attaches; look through them all the same before you make them public.
- For anything larger than a fix, open an issue first: the [plan](docs/plan.md) may have it already, or a reason against it.
- Make a fork and a branch, run `cargo xtask verify`, and open a pull request. One change, one pull request.
- A new library, another rule in [ARCHITECTURE.md](ARCHITECTURE.md) or another decision in [docs/adr](docs/adr/README.md) is agreed on
  first, in an issue.
- What you send is under the [MIT licence](LICENSE), as the rest is. Send only what is yours to give: no files of the original game and
  nothing made from them.
- A fork may do whatever the licence allows. Please give it a name and an icon of its own, so that players know whose it is.

## Before you start

1. [docs/plan.md](docs/plan.md): what is done, what is next, what waits for the owner.
2. [ARCHITECTURE.md](ARCHITECTURE.md): the rules. A rule is changed only by changing that document.
3. [docs/README.md](docs/README.md): where everything else is written.

## Checks

- After any change of code: `cargo xtask verify` (the rules, formatting, clippy, tests).
- After a change of a screen: `cargo xtask shots`, then look at the frames in `shots/`: both languages, windows of 960×600 and 1280×720.
- After a change of the libraries: `cargo xtask licences`.
- What belongs to one system is compiled only there. GitHub checks every change in Windows, Linux and macOS.
- More in [docs/testing.md](docs/testing.md).

## Never

- Write into the folder of the original, or give away its files. The enlarged pictures, the movies and the translation go out with a version of
  the game only ([why](docs/adr/0004-own-copy-of-the-original.md)), and never into this repository.
- Name a program as the author of a commit: the author is the person who answers for it. One that helped may stand under it as a
  co-author.
- Commit keys, passwords, or paths with the name of a user.

## Where the game is built beside the launcher

- Do not press Play or open the window of the game without the owner, who checks it live. The launcher's own window is opened by
  `cargo xtask live` and `live-update` only.
- Do not delete `dist/home`: the player's saves are there.
- Do not load the video card: the frames are drawn by the processor.
- Do not change files of the neighbouring project `../arcanum`: other work goes on there.
- The owner's commits have the author `xwinnerx`; the name and the mail are in the git settings of the folder.

Ask the owner before adding a library or a tool, changing a rule or a decision, and before anything seen from outside: the repository,
publishing versions, receiving feedback. No need to ask for a commit of every green step (`feat:`, `fix:`, `docs:`, `refactor:`), for
documents and for work by the plan. Only the owner pushes to GitHub, unless they ask you to.

## Documents

- A fact is written once; other places link to it. What is out of date is deleted: `git log` keeps the history.
- The state of the work is only in `docs/plan.md`, the reason for a decision only in `docs/adr/`.
- The game is described in its own project; here there is only [the contract with it](docs/port.md).
