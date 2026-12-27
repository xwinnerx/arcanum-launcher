# The look

The frame is dark and neutral; the game brings the cover and the colour of the button. The layout is a shelf of cards, chosen by the
owner.

## Values

The code takes them from `crates/ui/src/theme.rs` and `port.toml`; here they are for reading without the code.

| What | Value |
| --- | --- |
| background, panel, panel under the mouse, line | `#0F1014`, `#17191F`, `#1F222A`, `#2B2F39` |
| text, muted text | `#EAE7E1`, `#9A9CA4` |
| error, success, attention | `#E5604D`, `#5DBB7B`, `#E0A843` |
| the button of Arcanum: at rest, under the mouse, pressed, its letters | `#D08A62`, `#FFDC82`, `#AD7350`, `#1C0C04` |
| font | Segoe UI, read from Windows and not shipped with the launcher |
| rounding | buttons 6, cards 10 |
| window | 1280×800, at least 960×600; the bar on top 56 |
| card | 424 high, at least 340 wide; as many in a row as fit, the rest by scrolling |

## Rules

- One main button on a card and in a window.
- "Update" and "Update launcher" are seen only when there is a newer version.
- When something cannot be done yet, its button is off and the reason stands beside it.
- An error says what happened, in plain words.
- Everything can be reached by the keyboard: Tab, Enter, Esc.
- A window of 1280×720 shows the main page without scrolling.
- The cover is the game's menu with its labels; no new pictures are drawn unasked.
