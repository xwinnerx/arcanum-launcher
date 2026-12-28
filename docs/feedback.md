# Feedback

What the launcher sends, how the table is set up, and what to do when it is changed. Why it is so: [0009](adr/0009-feedback-goes-to-a-table.md).

## The table

One row to a piece of feedback: number, date, state, kind, words, contact, version of the game, launcher, system,
crash, files, note. All of it is written by the script: the state is "new" at first, and the note says what was ticked and did not come
(`left_out`). The owner changes the state (a list to choose from) and the note. The logs and the save lie in the owner's disk, a folder to
each piece of feedback (`0027`). The first cell of a row has a note with the `id` of the feedback: by it one that comes twice is known. The
rows may be sorted, filtered and thrown away.

## Setting it up

By the owner, once. A Google account of its own for it is better: the rights below are to the whole of the account, and a flood would fill the
disk that the mail lies on too.

1. Make an empty table, then Extensions, Apps Script. Put the whole of [feedback/table.js](../feedback/table.js) in place of what is there
   and save.
2. Run `setUp`. Google asks for the rights to all tables, to the whole disk and to send mail in the owner's name: it has no smaller ones for
   this. The script itself touches only its own table and folder and writes only to the owner. It is not looked through by Google, so there
   is a warning: Advanced, then go to the project.
3. Deploy, New deployment, Web app. Execute as: Me. Who has access: Anyone (not "Anyone with a Google account").
4. The address that ends in `/exec` goes into `ports/arcanum/port.toml` as `feedback = "…"`. Opened in a browser it says that feedback is
   taken there.

A changed script works only after Deploy, Manage deployments, the pencil, Version: New version. A new deployment would have another
address, which the launchers that are given out do not know. To switch it off: Archive in the same place.

## What is sent

A form (`application/x-www-form-urlencoded`) to that address. The answer comes after a redirect, as Google does it.

| Field | What is in it |
| --- | --- |
| `form` | `1`: the number of this way to send |
| `id` | 32 digits (hex), another one for each piece of feedback |
| `game` | the port: `arcanum` |
| `kind` | `bug`, `idea` or `translation` |
| `text`, `contact` | as the player wrote them |
| `version`, `built` | of the game that ran last, else of the newest one; may be empty |
| `launcher`, `system` | `0.1.5`, `Windows 11 (26300)` |
| `crash` | how the last run ended, when it was with an error; only for a bug |
| `log`, `log_before` | the logs of the game's last two runs, base64url; only when the player has ticked the logs |
| `launcher_log`, `launcher_log_before` | with them, since 0.1.9: the logs of the launcher itself, of this start and the one before |
| `save` | the last save, base64url; only when the player has ticked it |
| `left_out` | what was ticked and does not come: a save of more than 8 MB, a file that is gone |

| Answer | What the launcher does |
| --- | --- |
| `taken 27` | tells the player the number |
| `full` | keeps it: no more is taken today, or the owner's disk has no room for the files |
| `failed`, `wrong` | keeps it, and goes on with the next one: these are the script's words about this one |
| anything else, or none | keeps it and all the others: what stands there is not the script, or there is no connection |

What is kept is sent when the launcher is opened again.

## Limits

200 pieces of feedback and 500 MB of files a day, also of those that broke off; 50 letters to the owner a day; 2 GB of the disk stay free: all
this stands at the beginning of the script. Google lets a free
account write to 100 people a day and run 30 scripts at once.
