# README recording. Rendered in CI by .github/workflows/demo.yml (https://github.com/charmbracelet/vhs).
Output docs/media/lexn-demo.gif

Set Shell bash
Set FontSize 16
Set Width 1200
Set Height 720
Set Padding 12
Set TypingSpeed 60ms

Hide
Type "source docs/demo/setup.sh"
Enter
Sleep 2s
Show

Type "lexn src/main.rs"
Enter
Sleep 2500ms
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

Ctrl+E
Sleep 1200ms
Down
Sleep 400ms
Down
Sleep 400ms
Space
Sleep 2500ms
Screenshot docs/media/files.png
Sleep 1500ms
