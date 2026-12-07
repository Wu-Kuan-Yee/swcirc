# Editor settings

The gear button in the header opens the settings dialog. Every option applies
immediately to the editor and is stored in the browser's local storage, so it
survives restarts. The **Reset to defaults** button restores the values below.

| Category | Option | Default | Description |
| --- | --- | --- | --- |
| Editor | Line numbers | on | Line-number gutter and wrapped-line alignment |
| Editor | Word wrap | off | Soft-wrap long lines instead of horizontal scrolling |
| Editor | Tab size | 2 | Number of spaces inserted by Tab and used for tab stops |
| Editor | Font size | 14 px | Editor font size (mobile uses at least 16 px to avoid zoom) |
| Highlighting | Syntax highlighting | on | Token coloring for the design language |
| Highlighting | Color scheme | Automatic | `Automatic` follows the application theme; `Solarized`, `Monokai` and `High contrast` are fixed palettes |
| Behavior | Continue comments on Enter | on | A new line after `# ...` / `// ...` starts with the same prefix |
| Behavior | Auto indent | on | Enter keeps the indentation of the current line |
| Behavior | Auto-close parentheses | on | Typing `(` inserts `()` with the caret inside; typing `)` over the inserted one moves past it |
| Appearance | Theme | Automatic | Application theme: automatic (follows the system), light or dark. The same three choices are available from the header theme menu. |

Keyboard behaviour follows common code editors: Tab indents the current line or
a selected block, Shift+Tab outdents, Ctrl+Enter synthesises, and the normal
undo/redo shortcuts continue to work for ordinary typing.

The visual theme is separate from the highlighting scheme on purpose: the
application can be light while the editor uses Monokai, or vice versa.
