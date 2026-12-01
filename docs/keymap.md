# Keymap / Action registry

Two chord families share one [`Action`](../crates/lexn-tui/src/action.rs) enum via [`Keymap`](../crates/lexn-tui/src/keymap.rs):

| Family | Examples | Notes |
|--------|----------|--------|
| Modern | Ctrl+S/Z/Y/Q/C/X/V, Ctrl+E explorer, Ctrl+O shell suspend, Ctrl+F find, Ctrl+R grep, Ctrl+J goto, Ctrl+] wikilink | Default profile for newcomers |
| Classic Lexicon | F3/Shift+F3/F4 select; Ctrl+F3 cut; Ctrl+F4 / Shift+F4 paste; Alt+F6…F8 align; F8 center | Muscle memory; same `Action` registry |
| Shared | Alt+F1…F4 markup; Alt+1…9 windows; Alt+F9 maximize; Ctrl+F8 reflow; Ctrl+Shift+L/R/J/E align; Ctrl+` code | Both profiles |
| Markdown chords | Ctrl/Cmd+B/I/U/E (contextual); Tab/Ctrl+I → italic if selection or MD view, else Tab at BOL | App `contextual_markup_chord`; wiki stays on Ctrl+B outside `.md` |
| Prefix | Ctrl+K, then letter | Chord wait; F-bar → `ctrlk` layer (`L` = keymap picker, `N` = `.lex` encoding, `I` = toggle execute bit) |

Profile is stored in `~/.config/lexn/config.json` as `keymap: "modern" | "classic"` (plus `wrap_width`, default 80). Switch via **View → Keymap…** or **Ctrl+K L**.

Modal priority: help → dialog → wiki → grep → diff → Lotus menu → explorer → editor.

## F1–F10 strip

Bottom row labels follow [`ModifierLayer`](../crates/lexn-tui/src/keymap.rs) and the active profile:

- **base** — default F actions (F10 = Lotus menu); classic uses `fkey.classic.*`
- **alt** — hold Alt (modern: gutter/syntax/theme; classic: bold/italic/underline/code)
- **shift** — hold Shift (Shift+F8 = center line in modern)
- **ctrlk** — after Ctrl+K, awaiting second key

UI never branches on raw key codes for commands; it calls `keymap.resolve` → `app.dispatch(Action)`.

## Closing a document

`Ctrl+W`, **File / Window → Close document** or the `[×]` at the right end of the menu bar close the active document. With unsaved changes lexn asks first: save and close (an untitled buffer goes through Save as), close without saving, or cancel. The next open document takes its place (after the last one, the first). Closing the only document leaves an empty buffer under the file manager; quitting stays on `Ctrl+Q`.

## Tables

Soft wrap never breaks a table row: Markdown pipe tables (in `.md` files) and rows drawn with box characters stay on one screen line and pan sideways together as the cursor moves. Markdown view (`Ctrl+K M`) and Quick Look draw Markdown tables as a grid fitted to the pane, wrapping long text inside its cell. Neither changes the file.

## Editing Markdown tables

In a `.md` file, with the cursor in a pipe table (outside code blocks):

| Keys | Text menu | Does |
|------|-----------|------|
| Tab / Shift+Tab | — | Next / previous cell; past the last cell a row is added |
| Ctrl+K Tab | Table: align | Pad the columns to equal width |
| Ctrl+K ↓ | Table: insert row | New row below |
| Ctrl+K → | Table: insert column | New column to the right |
| Ctrl+K Backspace | Table: delete row | Remove the row (not the header) |
| Ctrl+K Delete | Table: delete column | Remove the column |

Every command realigns the table by screen width, keeps the `:--:` alignment marks, adds the delimiter row if it is missing, and is one undo step.

## Box drawing

`Ctrl+K O` or **Block → Box drawing** turns the mode on; the status bar shows `box` and the pen.

| Keys | Does |
|------|------|
| Alt+arrows | Draw a single line that way |
| Alt+Shift+arrows | Draw a double line |
| Tab | Pick the pen: move → single → double → eraser; with the pen down the plain arrows draw |
| `-` `\|` `+` | Place a single stroke and step right |

Lines join into corners, tees and crosses, including single with double (`╒ ╫ ╪`); all of them can be saved in CP866 `.lex` files. Drawing overwrites what is in the cell and pads short lines; each step is one undo step. Many terminals (macOS Terminal, iTerm2 by default) do not send `Alt+←/→` as arrows: use the pen (`Tab`) or enable Option as Meta / `Esc+`.

## Symbols and emoji

`Ctrl+K ;` or **Text → Symbols and emoji…** opens a searchable list. Type a short name (`:check`, `:warn`, `:rocket`, `:table`; the colon is optional) or a word in English or Russian, move with the arrows or the wheel, press Enter or click to insert at the cursor. Not every symbol fits a CP866 / Windows-1251 `.lex` file; lexn asks for another encoding when saving.

## Lotus menu

F10 or Esc toggles the top Lotus menu. Arrows navigate; Enter activates; Esc/F10 closes.
Window menu lists open buffers (Alt+digit jumps the same list).
