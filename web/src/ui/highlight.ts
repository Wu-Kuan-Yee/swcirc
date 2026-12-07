// A very small, dependency-free syntax highlighter for the swcirc design
// language. It produces per-line token lists; the editor renders them into a
// backdrop layer behind the transparent textarea.

export type TokenKind =
  | "keyword"
  | "function"
  | "number"
  | "operator"
  | "identifier"
  | "comment"
  | "plain";

export interface HighlightToken {
  kind: TokenKind;
  text: string;
}

const KEYWORDS = new Set([
  "port",
  "clock",
  "next",
  "latch",
  "assume",
  "assert",
  "forbidden",
  "rising",
  "falling",
  "high",
  "low",
]);

const FUNCTIONS = new Set([
  "not",
  "and",
  "or",
  "nand",
  "nor",
  "xor",
  "xnor",
  "mux",
  "buf",
  "onehot",
  "onehot0",
]);

const IDENT_START = /[A-Za-z_]/;
const IDENT_CONTINUE = /[A-Za-z0-9_]/;
const OPERATORS = new Set("=<>()[],;:!&|^~*+".split(""));

function tokenizeCode(code: string): HighlightToken[] {
  const tokens: HighlightToken[] = [];
  let index = 0;

  const push = (kind: TokenKind, text: string): void => {
    if (text.length === 0) return;
    const previous = tokens[tokens.length - 1];
    if (previous && previous.kind === kind) {
      previous.text += text;
    } else {
      tokens.push({ kind, text });
    }
  };

  while (index < code.length) {
    const char = code[index] ?? "";
    if (char === " " || char === "\t") {
      let end = index + 1;
      while (end < code.length && (code[end] === " " || code[end] === "\t")) end += 1;
      push("plain", code.slice(index, end));
      index = end;
      continue;
    }
    if (IDENT_START.test(char)) {
      let end = index + 1;
      while (end < code.length && IDENT_CONTINUE.test(code[end] ?? "")) end += 1;
      const word = code.slice(index, end);
      if (KEYWORDS.has(word)) {
        push("keyword", word);
      } else if (FUNCTIONS.has(word)) {
        let lookahead = end;
        while (lookahead < code.length && (code[lookahead] === " " || code[lookahead] === "\t")) {
          lookahead += 1;
        }
        push(code[lookahead] === "(" ? "function" : "identifier", word);
      } else {
        push("identifier", word);
      }
      index = end;
      continue;
    }
    if (char >= "0" && char <= "9") {
      let end = index + 1;
      while (end < code.length) {
        const digit = code[end] ?? "";
        if (digit < "0" || digit > "9") break;
        end += 1;
      }
      push("number", code.slice(index, end));
      index = end;
      continue;
    }
    if (OPERATORS.has(char)) {
      push("operator", char);
      index += 1;
      continue;
    }
    push("plain", char);
    index += 1;
  }
  return tokens;
}

/** Tokenize one source line, including an optional trailing comment. */
export function tokenizeLine(line: string): HighlightToken[] {
  let commentStart = -1;
  for (let index = 0; index < line.length; index += 1) {
    if (line[index] === "#") {
      commentStart = index;
      break;
    }
    if (line[index] === "/" && line[index + 1] === "/") {
      commentStart = index;
      break;
    }
  }
  if (commentStart < 0) return tokenizeCode(line);
  const tokens = tokenizeCode(line.slice(0, commentStart));
  if (commentStart === 0) {
    return [{ kind: "comment", text: line }];
  }
  tokens.push({ kind: "comment", text: line.slice(commentStart) });
  return tokens;
}
