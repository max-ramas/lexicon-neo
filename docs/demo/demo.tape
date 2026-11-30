# README recording. Rendered in CI by .github/workflows/demo.yml (https://github.com/charmbracelet/vhs).
Output docs/media/lexn-demo.gif

Set Shell bash
Set FontSize 16
Set Width 1200
Set Height 720
Set Padding 12
Set TypingSpeed 60ms
# Classic VGA palette, so that "lexicon-blue" is blue.
Set Theme { "name": "vga", "black": "#000000", "red": "#aa0000", "green": "#00aa00", "yellow": "#aa5500", "blue": "#0000aa", "magenta": "#aa00aa", "cyan": "#00aaaa", "white": "#aaaaaa", "brightBlack": "#555555", "brightRed": "#ff5555", "brightGreen": "#55ff55", "brightYellow": "#ffff55", "brightBlue": "#5555ff", "brightMagenta": "#ff55ff", "brightCyan": "#55ffff", "brightWhite": "#ffffff", "background": "#101010", "foreground": "#d0d0d0", "selection": "#444444", "cursor": "#ffffff" }

Hide
Type "source docs/demo/setup.sh"
Enter
Sleep 2s
Show

Type "lexn src/main.rs"
Enter
# The first start on a cold runner can be slow.
Sleep 5s
Screenshot docs/media/editor.png

Ctrl+Q
Sleep 800ms
Type "lexn README.md"
Enter
Sleep 1500ms
Ctrl+K
Type "m"
Sleep 2500ms
Screenshot docs/media/markdown.png

Ctrl+T
Sleep 1200ms
Down
Sleep 500ms
Down
Sleep 800ms
Screenshot docs/media/themes.png
Enter
Sleep 1500ms

Escape
Sleep 1000ms
Right
Sleep 600ms
Right
Sleep 1200ms
Screenshot docs/media/menu.png
Escape
Sleep 600ms

# Quit (the buffer is unchanged), then show the file manager over a source file:
# in Markdown buffers Ctrl+E formats code instead. The file is opened by a relative
# path on purpose: the panel must still show the whole project.
Ctrl+Q
Sleep 800ms
Type "lexn src/main.rs"
Enter
Sleep 1500ms
Ctrl+E
Sleep 1500ms
Down
Sleep 400ms
Down
Sleep 400ms
Space
Sleep 2500ms
Screenshot docs/media/files.png
Sleep 1500ms
