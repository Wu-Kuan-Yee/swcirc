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
| Behavior | Vim mode | off | Modal normal/insert/visual editing; also available as a checkbox in the editor toolbar |
| Behavior | Continue comments on Enter | on | A new line after `# ...` / `// ...` starts with the same prefix |
| Behavior | Auto indent | on | Enter keeps the indentation of the current line |
| Behavior | Auto-close parentheses | on | Typing `(` inserts `()` with the caret inside; typing `)` over the inserted one moves past it |
| Appearance | Theme | Automatic | Application theme: automatic (follows the system), light or dark. The same three choices are available from the header theme menu. |

Keyboard behaviour follows common code editors: Tab indents the current line or
a selected block, Shift+Tab outdents, Ctrl+Enter synthesises, and the normal
undo/redo shortcuts continue to work for ordinary typing.

The visual theme is separate from the highlighting scheme on purpose: the
application can be light while the editor uses Monokai, or vice versa.

## Vim mode

The toolbar **Vim** checkbox and the Settings row enable the same option. In
normal mode the editor supports the common subset of Vim:

- motions `h j k l w b e 0 ^ $ gg G` and numeric counts;
- insert commands `i a I A o O`, with `Escape` returning to normal mode;
- edits `x X ~ dd D dw d0 d$ cc C cw s p P r<char> yy yw y$`;
- visual mode with `v` and `V`, the same motions, and `d`, `y`, `c`.

The footer shows `-- NORMAL --`, `-- INSERT --`, `-- VISUAL --` or `-- V-LINE --`.
This is deliberately a lightweight modal layer, not a full Vim implementation:
macros, search, multiple named registers and Vim's own undo tree are not
included; browser shortcuts with Ctrl/Command/Alt are left alone.

## File actions

The editor toolbar has import and export buttons:

- **Import** reads a local text file as UTF-8 (up to 2 MiB) into the editor. Use
  the button or drag a file onto the code area. Imported files are not
  auto-synthesised; press Synthesize when ready.
- **Export** opens the platform's real save flow. The desktop application uses
  the operating system's native save dialog with a directory chooser and an
  editable file name. Chromium-based browsers use the File System Access save
  dialog; other browsers prompt for a file name and download into their normal
  downloads folder (web pages cannot choose a directory there). The suggested
  name is the imported or example file name when known, otherwise
  `design.swcirc`; a missing extension gets `.swcirc`. Export is disabled while
  the editor is empty, and a toast confirms where the file was saved/downloaded.
- The IDE-style Settings dialog has an **About swcirc** section with the version,
  description and license.
