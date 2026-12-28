# 0009. Feedback goes to the owner's table through a script at Google

**Date:** 2026-12-27, chosen by the owner: a table and not a form, one row to a piece of feedback.

The player writes in the launcher and presses "Send". The launcher saves the feedback to its folder as before and then sends it to a small
script (`feedback/table.js`) in the owner's Google account. The script writes a row into the table and puts the logs and the save into a
folder of the owner's disk. The address of the script stands in `port.toml` (`feedback`); without one the launcher only saves
([how it is set up](../feedback.md)).

**Why.** The player needs no account and no browser, and the owner no server. To send straight to GitHub, Discord or Telegram the launcher
would have to carry a key, and its code is open. A form of Google takes files only from who has signed in there. Issues at GitHub are seen by
all, with the contact and the logs.

**What follows.**

- Feedback is sent only by that button. The form says what goes: the words, the contact, the versions of the game, of the launcher and of
  the system, how the game ended last if it was with an error, and what is ticked. The name of the user is taken out of the paths in the
  logs before that.
- What could not be sent stays in its folder with the file `to-send.toml` and is sent when the launcher is opened the next time. Each has a
  number of its own (`id`), so one that came twice is one row.
- The address is known to everyone. The script takes no more than so many a day, looks at the length of everything and writes nothing as a
  formula. When it is flooded all the same, the owner switches it off; the launchers then keep what they have.
- It holds as long as the owner's account and the limits of Google do. Another place needs only another address that answers in the same
  way.
