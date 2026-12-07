// A compact Vim-style modal editing layer for the source textarea.
//
// Supported in normal mode: h j k l w b e 0 ^ $ gg G, i a I A o O, x X, dd D dw
// d0 d$ cc C cw yy Y yw y$ p P s r<char> ~, counts, and v/V visual mode with
// d/y/c. Insert mode returns to normal with Escape. Browser shortcuts with
// Ctrl/Command/Alt are deliberately left untouched.

export type VimMode = "normal" | "insert" | "visual" | "visual-line";

export interface VimHost {
  text(): string;
  caret(): number;
  /** Selection range, end is exclusive. */
  selection(): { start: number; end: number };
  select(start: number, end?: number): void;
  /** Replace the whole text and place the caret. */
  commit(text: string, start: number, end?: number): void;
  setMode(mode: VimMode): void;
}

const WORD_RE = /[A-Za-z0-9_]+|[^\sA-Za-z0-9_]/g;

function lineStartOf(text: string, position: number): number {
  return text.lastIndexOf("\n", Math.max(0, position - 1)) + 1;
}

function lineEndOf(text: string, position: number): number {
  const newline = text.indexOf("\n", position);
  return newline < 0 ? text.length : newline;
}

function firstNonBlank(text: string, start: number, end: number): number {
  let position = start;
  while (position < end && (text[position] === " " || text[position] === "\t")) {
    position += 1;
  }
  return position;
}

export class VimEngine {
  private mode: VimMode = "normal";
  private pending: "d" | "c" | "y" | "g" | "r" | null = null;
  private count = "";
  private operatorCount = 1;
  private yank = "";
  private yankLinewise = false;
  private visualAnchor = 0;
  private visualCaret = 0;
  private visualLineStart = 0;
  private visualLineEnd = 0;
  private desiredColumn: number | null = null;

  constructor(private readonly host: VimHost) {}

  getMode(): VimMode {
    return this.mode;
  }

  enable(): void {
    this.pending = null;
    this.count = "";
    this.desiredColumn = null;
    this.setMode("normal");
    this.host.select(this.host.caret());
  }

  disable(): void {
    this.pending = null;
    this.count = "";
    this.desiredColumn = null;
    this.mode = "insert";
  }

  /** Handle a keydown. Returns true when the event must be prevented. */
  handleKeydown(event: KeyboardEvent): boolean {
    if (event.isComposing) return false;
    if (event.ctrlKey || event.metaKey || event.altKey) return false;

    if (event.key === "Escape") {
      if (this.mode === "insert") {
        this.mode = "normal";
        this.host.setMode("normal");
        const caret = this.host.caret();
        const text = this.host.text();
        if (caret > 0 && text[caret - 1] !== "\n") {
          this.host.select(caret - 1);
        }
      } else if (this.mode === "visual" || this.mode === "visual-line") {
        this.mode = "normal";
        this.host.setMode("normal");
        this.host.select(this.visualAnchor);
      }
      this.pending = null;
      this.count = "";
      return true;
    }

    if (this.mode === "insert") return false;

    // A printable key in normal/visual mode must never reach the textarea.
    const key = event.key;
    if (key.length !== 1) {
      event.preventDefault();
      return true;
    }
    event.preventDefault();

    if (this.pending === "r") {
      this.pending = null;
      this.replaceChar(key);
      return true;
    }

    if (/^[1-9]$/.test(key)) {
      this.count += key;
      return true;
    }
    if (key === "0" && this.count.length > 0) {
      this.count += "0";
      return true;
    }

    if (this.mode === "visual" || this.mode === "visual-line") {
      return this.handleVisual(key);
    }

    if (this.pending === "g") {
      this.pending = null;
      if (key === "g") {
        this.moveTo(this.documentStart());
      } else {
        this.count = "";
      }
      return true;
    }

    if (this.pending === "d" || this.pending === "c" || this.pending === "y") {
      if (this.handleOperatorMotion(key)) return true;
      this.pending = null;
      this.count = "";
      return true;
    }

    if (key === "g") {
      this.pending = "g";
      return true;
    }
    if (key === "d" || key === "c" || key === "y") {
      this.pending = key;
      this.operatorCount = this.takeCount();
      return true;
    }
    if (key === "r") {
      this.pending = "r";
      return true;
    }

    return this.handleNormal(key);
  }

  // ------------------------------------------------------------- normal mode

  private handleNormal(key: string): boolean {
    const count = this.takeCount();
    switch (key) {
      case "h":
        this.moveHorizontal(-1, count);
        return true;
      case "l":
        this.moveHorizontal(1, count);
        return true;
      case "j":
        this.moveVertical(count);
        return true;
      case "k":
        this.moveVertical(-count);
        return true;
      case "w":
        this.moveTo(this.wordForward(this.host.caret(), count));
        return true;
      case "e":
        this.moveTo(this.wordEnd(this.host.caret(), count));
        return true;
      case "b":
        this.moveTo(this.wordBackward(this.host.caret(), count));
        return true;
      case "0":
        this.moveTo(lineStartOf(this.host.text(), this.host.caret()));
        return true;
      case "^":
        this.moveTo(
          firstNonBlank(
            this.host.text(),
            lineStartOf(this.host.text(), this.host.caret()),
            lineEndOf(this.host.text(), this.host.caret()),
          ),
        );
        return true;
      case "$": {
        const text = this.host.text();
        const end = lineEndOf(text, this.host.caret());
        this.moveTo(Math.max(lineStartOf(text, this.host.caret()), end - 1));
        return true;
      }
      case "G":
        this.moveTo(this.documentEnd());
        return true;
      case "i":
        this.enterInsert(this.host.caret());
        return true;
      case "a":
        this.enterInsert(Math.min(this.host.text().length, this.host.caret() + 1));
        return true;
      case "I": {
        const text = this.host.text();
        this.enterInsert(firstNonBlank(text, lineStartOf(text, this.host.caret()), lineEndOf(text, this.host.caret())));
        return true;
      }
      case "A": {
        const text = this.host.text();
        const end = lineEndOf(text, this.host.caret());
        this.enterInsert(end);
        return true;
      }
      case "o":
        this.openLine(true);
        return true;
      case "O":
        this.openLine(false);
        return true;
      case "x":
        this.deleteRange(this.host.caret(), Math.min(this.host.text().length, this.host.caret() + count), false);
        return true;
      case "X": {
        const start = Math.max(0, this.host.caret() - count);
        this.deleteRange(start, this.host.caret(), false);
        return true;
      }
      case "D": {
        const text = this.host.text();
        this.deleteRange(this.host.caret(), lineEndOf(text, this.host.caret()), false);
        return true;
      }
      case "C": {
        const text = this.host.text();
        const end = lineEndOf(text, this.host.caret());
        this.yankRange(this.host.caret(), end, false);
        this.commitChange(this.host.caret(), end, true);
        return true;
      }
      case "s":
        this.yankRange(this.host.caret(), Math.min(this.host.text().length, this.host.caret() + count), false);
        this.commitChange(this.host.caret(), Math.min(this.host.text().length, this.host.caret() + count), true);
        return true;
      case "p":
        this.paste(true);
        return true;
      case "P":
        this.paste(false);
        return true;
      case "v":
        this.enterVisual("visual");
        return true;
      case "V":
        this.enterVisual("visual-line");
        return true;
      case "~":
        this.toggleCase(count);
        return true;
      default:
        this.count = "";
        return true;
    }
  }

  private handleVisual(key: string): boolean {
    const count = this.takeCount();
    const text = this.host.text();
    const caret = this.visualCaret;
    switch (key) {
      case "h":
        this.moveVisual(Math.max(lineStartOf(text, caret), caret - count));
        return true;
      case "l":
        this.moveVisual(Math.min(lineEndOf(text, caret), caret + count));
        return true;
      case "j": {
        this.moveVerticalVisual(count);
        return true;
      }
      case "k": {
        this.moveVerticalVisual(-count);
        return true;
      }
      case "w":
        this.moveVisual(this.wordForward(caret, count));
        return true;
      case "e":
        this.moveVisual(this.wordEnd(caret, count));
        return true;
      case "b":
        this.moveVisual(this.wordBackward(caret, count));
        return true;
      case "0":
        this.moveVisual(lineStartOf(text, caret));
        return true;
      case "$":
        this.moveVisual(Math.max(lineStartOf(text, caret), lineEndOf(text, caret) - 1));
        return true;
      case "G":
        this.moveVisual(this.documentEnd());
        return true;
      case "v":
        this.mode = this.mode === "visual" ? "normal" : "visual";
        this.host.setMode(this.mode);
        if (this.mode === "normal") {
          this.host.select(this.visualCaret);
        } else {
          this.moveVisual(this.visualCaret);
        }
        return true;
      case "V":
        this.mode = this.mode === "visual-line" ? "normal" : "visual-line";
        this.host.setMode(this.mode);
        if (this.mode === "normal") {
          this.host.select(this.visualCaret);
        } else {
          this.moveVisual(this.visualCaret);
        }
        return true;
      case "d":
      case "x": {
        const range = this.visualRange();
        this.yankRange(range.start, range.end, this.mode === "visual-line");
        this.deleteRange(range.start, range.end, false);
        return true;
      }
      case "y": {
        const range = this.visualRange();
        this.yankRange(range.start, range.end, this.mode === "visual-line");
        this.mode = "normal";
        this.host.setMode("normal");
        this.host.select(range.start);
        return true;
      }
      case "c": {
        const range = this.visualRange();
        this.yankRange(range.start, range.end, this.mode === "visual-line");
        this.commitChange(range.start, range.end, true);
        return true;
      }
      case "p":
        this.paste(true);
        return true;
      default:
        return true;
    }
  }

  private handleOperatorMotion(key: string): boolean {
    const operator = this.pending;
    if (!operator) return false;
    const text = this.host.text();
    const caret = this.host.caret();
    const lineStart = lineStartOf(text, caret);
    const lineEnd = lineEndOf(text, caret);
    let start = caret;
    let end = caret;
    let linewise = false;
    const motionCount = this.takeCount();

    if (key === operator) {
      linewise = true;
      start = lineStart;
      end = this.lineRangeEnd(lineStart, this.operatorCount);
    } else if (key === "0") {
      start = lineStart;
      end = caret;
    } else if (key === "$") {
      start = caret;
      end = lineEnd;
    } else if (key === "w") {
      start = caret;
      end = this.wordForward(caret, this.operatorCount * motionCount);
    } else if (key === "b") {
      end = caret;
      start = this.wordBackward(caret, this.operatorCount * motionCount);
    } else if (key === "e") {
      start = caret;
      end = Math.min(
        text.length,
        this.wordEnd(caret, this.operatorCount * motionCount) + 1,
      );
    } else if (key === "h") {
      end = caret;
      start = Math.max(0, caret - this.operatorCount * motionCount);
    } else if (key === "l") {
      start = caret;
      end = Math.min(text.length, caret + this.operatorCount * motionCount);
    } else if (key === "j" || key === "k") {
      linewise = true;
      const currentLine = this.lineNumber(caret);
      const targetLine = Math.max(
        0,
        currentLine + (key === "j" ? 1 : -1) * this.operatorCount * motionCount,
      );
      const fromLine = Math.min(currentLine, targetLine);
      const toLine = Math.max(currentLine, targetLine);
      start = this.lineStartAt(fromLine);
      end = this.lineRangeEnd(start, toLine - fromLine + 1);
    } else {
      this.pending = null;
      this.count = "";
      return true;
    }

    this.pending = null;
    this.count = "";
    this.operatorCount = 1;

    if (operator === "y") {
      this.yankRange(start, end, linewise);
      this.setMode("normal");
      this.host.select(start);
      return true;
    }
    this.yankRange(start, end, linewise);
    this.deleteRange(start, end, linewise, operator === "c");
    return true;
  }

  // ------------------------------------------------------------- operations

  private enterInsert(position: number): void {
    this.setMode("insert");
    this.host.select(position);
  }

  private openLine(below: boolean): void {
    const text = this.host.text();
    const caret = this.host.caret();
    const start = lineStartOf(text, caret);
    const end = lineEndOf(text, caret);
    const insertAt = below ? Math.min(text.length, end + (end < text.length ? 1 : 0)) : start;
    const prefix = below ? (end < text.length ? "" : "\n") : "\n";
    const next = text.slice(0, insertAt) + prefix + text.slice(insertAt);
    this.host.commit(next, insertAt + prefix.length);
    this.setMode("insert");
    this.host.select(insertAt + prefix.length);
  }

  private replaceChar(character: string): void {
    const text = this.host.text();
    const caret = this.host.caret();
    if (caret >= text.length || text[caret] === "\n") return;
    const next = text.slice(0, caret) + character + text.slice(caret + 1);
    this.host.commit(next, caret);
  }

  private toggleCase(count: number): void {
    const text = this.host.text();
    let caret = this.host.caret();
    let changed = text;
    for (let i = 0; i < count; i += 1) {
      if (caret >= changed.length) break;
      const character = changed.charAt(caret);
      if (character === "\n") break;
      const replacement = character === character.toLowerCase() ? character.toUpperCase() : character.toLowerCase();
      changed = changed.slice(0, caret) + replacement + changed.slice(caret + 1);
      caret += 1;
    }
    this.host.commit(changed, Math.min(caret, Math.max(0, changed.length - 1)));
  }

  private yankRange(start: number, end: number, linewise: boolean): void {
    const text = this.host.text();
    if (linewise) {
      const range = this.linewiseRange(start, end);
      this.yank = text.slice(range.start, range.end);
    } else {
      this.yank = text.slice(start, end);
    }
    this.yankLinewise = linewise;
  }

  private paste(after: boolean): void {
    if (!this.yank) return;
    const text = this.host.text();
    if (this.yankLinewise) {
      const caret = this.host.caret();
      const start = lineStartOf(text, caret);
      const end = this.lineRangeEnd(start, 1);
      const insertAt = after ? Math.min(text.length, end) : start;
      let content = this.yank;
      if (!content.endsWith("\n")) content += "\n";
      if (!after && insertAt === text.length && !text.endsWith("\n")) content = `\n${content}`;
      const next = text.slice(0, insertAt) + content + text.slice(insertAt);
      this.host.commit(next, insertAt);
      this.setMode("normal");
      return;
    }
    const caret = this.host.caret();
    if (after && caret < text.length && text[caret] !== "\n") {
      // charwise p places text after the current character
    }
    const insertAt = after ? Math.min(text.length, caret + 1) : caret;
    const next = text.slice(0, insertAt) + this.yank + text.slice(insertAt);
    this.host.commit(next, insertAt + this.yank.length - 1);
    this.setMode("normal");
  }

  private commitChange(start: number, end: number, insert: boolean): void {
    const text = this.host.text();
    const next = text.slice(0, start) + text.slice(end);
    this.host.commit(next, start);
    if (insert) {
      this.setMode("insert");
      this.host.select(start);
    } else {
      this.setMode("normal");
      this.host.select(start);
    }
  }

  private deleteRange(start: number, end: number, linewise: boolean, enterInsert = false): void {
    const text = this.host.text();
    let deleteStart = start;
    let deleteEnd = end;
    if (linewise) {
      const range = this.linewiseRange(start, end);
      deleteStart = range.start;
      deleteEnd = range.end;
    }
    if (deleteEnd <= deleteStart) return;
    const next = text.slice(0, deleteStart) + text.slice(deleteEnd);
    const caret = Math.min(deleteStart, Math.max(0, next.length - 1));
    this.host.commit(next, caret);
    this.setMode(enterInsert ? "insert" : "normal");
    this.host.select(caret);
  }

  // --------------------------------------------------------------- movement

  private moveHorizontal(delta: number, count: number): void {
    const text = this.host.text();
    const caret = this.host.caret();
    if (delta < 0) {
      this.moveTo(Math.max(lineStartOf(text, caret), caret - count));
    } else {
      const end = lineEndOf(text, caret);
      this.moveTo(Math.min(end, caret + count));
    }
  }

  private moveVertical(lines: number): void {
    const text = this.host.text();
    const caret = this.host.caret();
    const line = this.lineNumber(caret);
    const column = this.desiredColumn ?? caret - lineStartOf(text, caret);
    const targetLine = line + lines;
    if (targetLine < 0) return;
    const targetStart = this.lineStartAt(targetLine);
    if (targetStart > text.length) return;
    this.desiredColumn = column;
    this.host.select(Math.min(targetStart + column, this.lineEndOfLine(targetLine)));
  }

  private visualRange(): { start: number; end: number } {
    const selection = this.host.selection();
    if (this.mode === "visual-line") {
      return { start: this.visualLineStart, end: this.visualLineEnd };
    }
    return { start: selection.start, end: selection.end };
  }

  private moveVerticalVisual(lines: number): void {
    const text = this.host.text();
    const caret = this.visualCaret;
    const line = this.lineNumber(caret);
    const column = this.desiredColumn ?? caret - lineStartOf(text, caret);
    const targetLine = line + lines;
    if (targetLine < 0) return;
    const targetStart = this.lineStartAt(targetLine);
    if (targetStart > text.length) return;
    this.desiredColumn = column;
    this.moveVisual(Math.min(targetStart + column, this.lineEndOfLine(targetLine)));
  }

  private moveVisual(position: number): void {
    const text = this.host.text();
    const target = Math.max(0, Math.min(text.length, position));
    this.visualCaret = target;
    this.desiredColumn = null;
    if (this.mode === "visual-line") {
      const anchorLine = this.lineNumber(this.visualAnchor);
      const targetLine = this.lineNumber(target);
      const firstLine = Math.min(anchorLine, targetLine);
      const lastLine = Math.max(anchorLine, targetLine);
      this.visualLineStart = this.lineStartAt(firstLine);
      this.visualLineEnd = this.lineRangeEnd(
        this.visualLineStart,
        lastLine - firstLine + 1,
      );
      this.host.select(this.visualLineStart, Math.min(text.length, this.visualLineEnd));
    } else if (target >= this.visualAnchor) {
      this.host.select(this.visualAnchor, Math.min(text.length, target + 1));
    } else {
      this.host.select(target, Math.min(text.length, this.visualAnchor + 1));
    }
  }

  private enterVisual(mode: VimMode): void {
    this.visualAnchor = this.host.caret();
    this.visualCaret = this.visualAnchor;
    this.mode = mode;
    this.host.setMode(mode);
    this.moveVisual(this.visualCaret);
  }

  private moveTo(position: number): void {
    this.desiredColumn = null;
    this.host.select(position);
  }

  private setMode(mode: VimMode): void {
    this.mode = mode;
    this.host.setMode(mode);
  }

  private wordForward(position: number, count: number): number {
    const text = this.host.text();
    let current = position;
    for (let i = 0; i < count; i += 1) {
      WORD_RE.lastIndex = 0;
      let next = text.length;
      let match = WORD_RE.exec(text);
      while (match) {
        if (match.index > current) {
          next = match.index;
          break;
        }
        if (match.index + match[0].length > current && match.index !== current) {
          next = match.index + match[0].length;
          break;
        }
        match = WORD_RE.exec(text);
      }
      current = next;
    }
    return current;
  }

  private wordBackward(position: number, count: number): number {
    let current = position;
    for (let i = 0; i < count; i += 1) {
      WORD_RE.lastIndex = 0;
      let previous = 0;
      let match = WORD_RE.exec(this.host.text());
      while (match) {
        if (match.index >= current) break;
        previous = match.index;
        match = WORD_RE.exec(this.host.text());
      }
      current = previous;
    }
    return current;
  }

  private wordEnd(position: number, count: number): number {
    let current = position;
    for (let i = 0; i < count; i += 1) {
      WORD_RE.lastIndex = 0;
      let end = this.host.text().length;
      let match = WORD_RE.exec(this.host.text());
      while (match) {
        const matchEnd = match.index + match[0].length;
        if (matchEnd > current) {
          end = Math.max(match.index, matchEnd - 1);
          break;
        }
        match = WORD_RE.exec(this.host.text());
      }
      current = end;
    }
    return current;
  }

  private documentStart(): number {
    const text = this.host.text();
    return firstNonBlank(text, 0, lineEndOf(text, 0));
  }

  private documentEnd(): number {
    const text = this.host.text();
    const lastLineStart = lineStartOf(text, Math.max(0, text.length - 1));
    return firstNonBlank(text, lastLineStart, lineEndOf(text, lastLineStart));
  }

  private lineNumber(position: number): number {
    return this.host.text().slice(0, position).split("\n").length - 1;
  }

  private lineStartAt(line: number): number {
    const text = this.host.text();
    let current = 0;
    let index = 0;
    while (index < line) {
      const newline = text.indexOf("\n", current);
      if (newline < 0) return text.length;
      current = newline + 1;
      index += 1;
    }
    return current;
  }

  private lineEndOfLine(line: number): number {
    return lineEndOf(this.host.text(), this.lineStartAt(line));
  }

  private lineRangeEnd(start: number, lines: number): number {
    const text = this.host.text();
    let end = start;
    for (let i = 0; i < lines; i += 1) {
      const newline = text.indexOf("\n", end);
      if (newline < 0) return text.length;
      end = newline + 1;
    }
    return end;
  }

  private linewiseRange(start: number, end: number): { start: number; end: number } {
    const text = this.host.text();
    const clampedStart = Math.max(0, Math.min(start, text.length));
    const clampedEnd = Math.max(clampedStart, Math.min(end, text.length));
    const firstLine = this.lineNumber(clampedStart);
    const lastLine = this.lineNumber(Math.max(clampedStart, clampedEnd - 1));
    const rangeStart = this.lineStartAt(firstLine);
    return {
      start: rangeStart,
      end: this.lineRangeEnd(rangeStart, lastLine - firstLine + 1),
    };
  }

  private takeCount(): number {
    const count = this.count.length > 0 ? Number(this.count) : 1;
    this.count = "";
    return Math.max(1, count);
  }
}
