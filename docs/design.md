# The look

The frame is dark and neutral; the game brings the cover and the colour of the button. The card was chosen by the owner; what is
new stands beside it.

## Values

The code has the colours, the rounding, the bar and the windows in `crates/ui/src/theme.rs` and `port.toml`, the size of a card in `card.rs`
and `pages.rs` beside it, the font in `crates/platform/src/system.rs`; here they are for reading without the code.

| What | Value |
| --- | --- |
| background, panel, panel under the mouse, line | `#0F1014`, `#17191F`, `#1F222A`, `#2B2F39` |
| text, muted text | `#EAE7E1`, `#9A9CA4` |
| error, success, attention | `#E5604D`, `#5DBB7B`, `#E0A843` |
| the button of Arcanum: at rest, under the mouse, pressed, its letters | `#D08A62`, `#FFDC82`, `#AD7350`, `#1C0C04` |
| font | that of the system, not shipped with the launcher: Segoe UI in Windows, Arial in macOS, what `fontconfig` gives in Linux |
| rounding | buttons 6, cards 10 |
| window | 1280×800, at least 960×600; the bar on top 56 |
| card | 424 high, at least 340 wide; what is new takes the rest of the row |

## Rules

- One main button on a card and in a window.
- "Update" and "Update launcher" are seen only when there is a newer version.
- The window that installs is small, 480×540: the cover, a few words, one box to tick and at most two buttons.
- Going back to the version before is in the menu of the card, not on it.
- When something cannot be done yet, its button is off and the reason stands beside it.
- An error says what happened, in plain words.
- Everything can be reached by the keyboard: Tab, Enter, Esc, Page Up and Page Down. The buttons of the window come last.
- A window of 960×600 shows the main page without scrolling.
- The cover is the game's menu: our own picture of it, with the labels in Constantia. The letters of the game's menu are the original's and are
  not given out. No new pictures are drawn unasked.
- Only the game there is stands on the main page: no places for others, no "soon".
