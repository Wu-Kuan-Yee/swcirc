//! Tokeniser for the swcirc design language.

use alloc::string::String;
use alloc::vec::Vec;

use crate::error::{Error, Result};

/// Kind of a lexical token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// Identifier or keyword (`port`, `next`, a port name, ...).
    Ident,
    /// A Boolean literal (`0` or `1`).
    Bool,
    /// `:`
    Colon,
    /// `;`
    Semi,
    /// `,`
    Comma,
    /// `=`
    Eq,
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `<`
    Lt,
    /// `>`
    Gt,
    /// `!`
    Bang,
    /// `&`
    Amp,
    /// `^`
    Caret,
    /// `|`
    Pipe,
    /// End of input.
    Eof,
}

/// A token together with its source position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// Lexical kind.
    pub kind: TokenKind,
    /// Token text (empty for punctuation and EOF).
    pub text: String,
    /// 1-based line.
    pub line: u32,
    /// 1-based column, counted in characters.
    pub column: u32,
}

impl Token {
    fn is_word(&self, word: &str) -> bool {
        self.kind == TokenKind::Ident && self.text == word
    }
}

/// Split a design source into tokens, skipping whitespace and comments.
///
/// Comments start with `#` or `//` and run to the end of the line.
pub fn tokenize(source: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    let mut line = 1u32;
    let mut column = 1u32;

    while index < chars.len() {
        let ch = chars[index];
        match ch {
            ' ' | '\t' | '\r' => {
                index += 1;
                column += 1;
            }
            '\n' => {
                index += 1;
                line += 1;
                column = 1;
            }
            '#' => {
                while index < chars.len() && chars[index] != '\n' {
                    index += 1;
                }
            }
            '/' if chars.get(index + 1) == Some(&'/') => {
                while index < chars.len() && chars[index] != '\n' {
                    index += 1;
                }
            }
            '&' | '|' => {
                // Accept both the single-character boolean operators and the
                // C-style doubled forms (`&&`, `||`); both map to the same
                // canonical token so precedence handling stays in one place.
                let doubled = match ch {
                    '&' => chars.get(index + 1) == Some(&'&'),
                    _ => chars.get(index + 1) == Some(&'|'),
                };
                let kind = if ch == '&' {
                    TokenKind::Amp
                } else {
                    TokenKind::Pipe
                };
                tokens.push(Token {
                    kind,
                    text: String::new(),
                    line,
                    column,
                });
                let width = if doubled { 2 } else { 1 };
                index += width;
                column += width as u32;
            }
            ':' | ';' | ',' | '=' | '(' | ')' | '<' | '>' | '!' | '~' | '*' | '+' | '^' => {
                let kind = match ch {
                    ':' => TokenKind::Colon,
                    ';' => TokenKind::Semi,
                    ',' => TokenKind::Comma,
                    '=' => TokenKind::Eq,
                    '(' => TokenKind::LParen,
                    ')' => TokenKind::RParen,
                    '<' => TokenKind::Lt,
                    '>' => TokenKind::Gt,
                    '!' | '~' => TokenKind::Bang,
                    // `*` is an alias for AND and `+` for OR; the parser only
                    // ever sees the canonical Amp/Pipe tokens.
                    '*' => TokenKind::Amp,
                    '+' => TokenKind::Pipe,
                    _ => TokenKind::Caret,
                };
                tokens.push(Token {
                    kind,
                    text: String::new(),
                    line,
                    column,
                });
                index += 1;
                column += 1;
            }
            '0' | '1' => {
                tokens.push(Token {
                    kind: TokenKind::Bool,
                    text: String::from(if ch == '0' { "0" } else { "1" }),
                    line,
                    column,
                });
                index += 1;
                column += 1;
            }
            _ if is_ident_start(ch) => {
                let start = index;
                let start_column = column;
                while index < chars.len() && is_ident_continue(chars[index]) {
                    index += 1;
                    column += 1;
                }
                let text: String = chars[start..index].iter().collect();
                tokens.push(Token {
                    kind: TokenKind::Ident,
                    text,
                    line,
                    column: start_column,
                });
            }
            _ => {
                return Err(Error::parse(
                    alloc::format!("unexpected character '{ch}'"),
                    line,
                    column,
                    None,
                ));
            }
        }
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        text: String::new(),
        line,
        column,
    });
    Ok(tokens)
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic()
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

/// Helper used by tests and the parser to test keyword-ness of a token.
impl Token {
    /// True when this token is the given identifier text.
    #[must_use]
    pub fn is_ident(&self, word: &str) -> bool {
        self.is_word(word)
    }
}
