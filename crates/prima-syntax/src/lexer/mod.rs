use crate::error::SyntaxError;
use crate::span::Span;
use crate::token::{Token, TokenKind};

mod comments;
mod numbers;
mod scan;
mod strings;

/// Lexing (spec §3): produces a token stream including `Newline`; errors are returned in collection form.
/// Numeric literals keep their **raw text** (`TokenKind::Integer("0x1F")`); numeric parsing happens in the core layer.
pub fn lex(src: &str) -> Result<Vec<Token>, Vec<SyntaxError>> {
    Lexer {
        src: src.as_bytes(),
        pos: 0,
    }
    .run()
}

// Hand-written lexer (implementation plan §2.1): advances by character class, giving exact token-level errors and spans per literal kind.
struct Lexer<'a> {
    src: &'a [u8],
    pos: usize,
}

enum Class {
    Space,
    Newline,
    Ident,
    Number,
    String,
    RawString,
    FString,
    RawFString,
    Char,
    Symbol,
    /// Backslash used as the binary set-difference operator (spec §11.6), e.g. `s \ {3}`.
    SetMinus,
    /// `///`/`//!` doc comment (spec §4.1), lexed as a `Doc` token so the parser can attach it.
    Doc,
    Comment,
    Punct,
}

enum NumKind {
    Int,
    Float,
    Hex,
    Bin,
}

/// Result of a single-quoted literal (spec §3): one character is a `Char`, otherwise a `Str`.
enum Quoted {
    Char(char),
    Str(String),
}

impl<'a> Lexer<'a> {
    fn run(&mut self) -> Result<Vec<Token>, Vec<SyntaxError>> {
        let mut errors = Vec::new();
        let mut tokens = self.lex_all(&mut errors);
        tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::new(self.pos as u32, self.pos as u32),
        });
        if errors.is_empty() {
            Ok(tokens)
        } else {
            Err(errors)
        }
    }

    /// Tokenize the whole input into `tokens`, pushing any lexical errors into `errors`
    /// (collection-based, spec §16.2). `lex_range` reuses this on a sub-slice for f-string
    /// interpolation bodies while keeping absolute byte offsets.
    fn lex_all(&mut self, errors: &mut Vec<SyntaxError>) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let start = self.pos;
            let Some(class) = self.classify() else { break };
            match class {
                Class::Space => {
                    self.bump();
                }
                Class::Newline => {
                    self.bump();
                    if self.cur() == Some('\n') {
                        self.bump();
                    }
                    tokens.push(Token {
                        kind: TokenKind::Newline,
                        span: Span::new(start as u32, self.pos as u32),
                    });
                }
                Class::Ident => {
                    let ident = self.read_ident();
                    if ident == "_" {
                        tokens.push(Token {
                            kind: TokenKind::Underscore,
                            span: Span::new(start as u32, self.pos as u32),
                        });
                    } else if ident == "tex" && self.cur() == Some('"') {
                        self.bump();
                        match self.read_quoted(b'"', false) {
                            Ok(v) => tokens.push(Token {
                                kind: TokenKind::TexStr(v),
                                span: Span::new(start as u32, self.pos as u32),
                            }),
                            Err(message) => errors.push(SyntaxError::new(
                                "E0001",
                                Span::new(start as u32, self.pos as u32),
                                message,
                            )),
                        }
                    } else {
                        tokens.push(Token {
                            kind: keyword_or_ident(&ident),
                            span: Span::new(start as u32, self.pos as u32),
                        });
                    }
                }
                Class::Number => match self.read_number() {
                    Ok(kind) => {
                        let text = std::str::from_utf8(&self.src[start..self.pos])
                            .unwrap_or_default()
                            .to_string();
                        let kind = match kind {
                            NumKind::Int => TokenKind::Integer(text),
                            NumKind::Float => TokenKind::Float(text),
                            NumKind::Hex => TokenKind::Hex(text),
                            NumKind::Bin => TokenKind::Binary(text),
                        };
                        tokens.push(Token {
                            kind,
                            span: Span::new(start as u32, self.pos as u32),
                        });
                    }
                    Err(message) => errors.push(SyntaxError::new(
                        "E0001",
                        Span::new(start as u32, self.pos as u32),
                        message,
                    )),
                },
                Class::String => {
                    self.bump();
                    match self.read_quoted(b'"', true) {
                        Ok(value) => tokens.push(Token {
                            kind: TokenKind::Str {
                                value,
                                raw: false,
                                single: false,
                            },
                            span: Span::new(start as u32, self.pos as u32),
                        }),
                        Err(message) => errors.push(SyntaxError::new(
                            "E0001",
                            Span::new(start as u32, self.pos as u32),
                            message,
                        )),
                    }
                }
                Class::RawString => {
                    let quote = self.peek(1).expect("raw string quote");
                    self.advance(2);
                    match self.read_quoted(quote, false) {
                        Ok(value) => tokens.push(Token {
                            kind: TokenKind::Str {
                                value,
                                raw: true,
                                single: quote == b'\'',
                            },
                            span: Span::new(start as u32, self.pos as u32),
                        }),
                        Err(message) => errors.push(SyntaxError::new(
                            "E0001",
                            Span::new(start as u32, self.pos as u32),
                            message,
                        )),
                    }
                }
                Class::FString => {
                    let quote = self.peek(1).expect("f-string quote");
                    self.advance(2);
                    match self.read_fstring(quote, false) {
                        Ok(parts) => tokens.push(Token {
                            kind: TokenKind::FStr(parts),
                            span: Span::new(start as u32, self.pos as u32),
                        }),
                        Err(message) => errors.push(SyntaxError::new(
                            "E0001",
                            Span::new(start as u32, self.pos as u32),
                            message,
                        )),
                    }
                }
                Class::RawFString => {
                    let quote = self.peek(2).expect("raw f-string quote");
                    self.advance(3);
                    match self.read_fstring(quote, true) {
                        Ok(parts) => tokens.push(Token {
                            kind: TokenKind::FStr(parts),
                            span: Span::new(start as u32, self.pos as u32),
                        }),
                        Err(message) => errors.push(SyntaxError::new(
                            "E0001",
                            Span::new(start as u32, self.pos as u32),
                            message,
                        )),
                    }
                }
                Class::Char => match self.read_single_quoted() {
                    Ok(Quoted::Char(c)) => tokens.push(Token {
                        kind: TokenKind::Char(c),
                        span: Span::new(start as u32, self.pos as u32),
                    }),
                    Ok(Quoted::Str(value)) => tokens.push(Token {
                        kind: TokenKind::Str {
                            value,
                            raw: false,
                            single: true,
                        },
                        span: Span::new(start as u32, self.pos as u32),
                    }),
                    Err(message) => errors.push(SyntaxError::new(
                        "E0001",
                        Span::new(start as u32, self.pos as u32),
                        message,
                    )),
                },
                Class::Symbol => {
                    self.bump();
                    if let Some(name) = self.read_ident_after_symbol() {
                        tokens.push(Token {
                            kind: TokenKind::Symbol(name),
                            span: Span::new(start as u32, self.pos as u32),
                        });
                    } else {
                        errors.push(SyntaxError::new(
                            "E0001",
                            Span::new(start as u32, self.pos as u32),
                            "expected an identifier after `\\`",
                        ));
                    }
                }
                Class::SetMinus => {
                    self.bump();
                    tokens.push(Token {
                        kind: TokenKind::SetMinus,
                        span: Span::new(start as u32, self.pos as u32),
                    });
                }
                Class::Doc => {
                    let start = self.pos;
                    self.advance(3);
                    let module = self.src[start + 2] == b'!';
                    // Read to end of line; the text is the raw doc line minus the `///`/`//!` marker.
                    let text_start = self.pos;
                    while let Some(c) = self.cur() {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                    let text =
                        std::str::from_utf8(&self.src[text_start..self.pos]).unwrap_or_default();
                    // One optional leading space after the marker is stripped (Rust convention).
                    let text = text.strip_prefix(' ').unwrap_or(text).to_string();
                    tokens.push(Token {
                        kind: TokenKind::Doc { text, module },
                        span: Span::new(start as u32, self.pos as u32),
                    });
                }
                Class::Comment => {
                    if let Some(message) = self.skip_comment() {
                        errors.push(SyntaxError::new(
                            "E0001",
                            Span::new(start as u32, self.pos as u32),
                            message,
                        ));
                    }
                }
                Class::Punct => match self.operator() {
                    Ok(kind) => tokens.push(Token {
                        kind,
                        span: Span::new(start as u32, self.pos as u32),
                    }),
                    Err(message) => {
                        self.bump();
                        errors.push(SyntaxError::new(
                            "E0001",
                            Span::new(start as u32, self.pos as u32),
                            message,
                        ));
                    }
                },
            }
        }
        tokens
    }
}

fn keyword_or_ident(s: &str) -> TokenKind {
    match s {
        "let" => TokenKind::KwLet,
        "mut" => TokenKind::KwMut,
        "const" => TokenKind::KwConst,
        "fn" => TokenKind::KwFn,
        "return" => TokenKind::KwReturn,
        "for" => TokenKind::KwFor,
        "in" => TokenKind::KwIn,
        "while" => TokenKind::KwWhile,
        "if" => TokenKind::KwIf,
        "else" => TokenKind::KwElse,
        "step" => TokenKind::KwStep,
        "class" => TokenKind::KwClass,
        "self" => TokenKind::KwSelf,
        "Self" => TokenKind::KwSelfType,
        "try" => TokenKind::KwTry,
        "catch" => TokenKind::KwCatch,
        "match" => TokenKind::KwMatch,
        "parfor" => TokenKind::KwParFor,
        "config" => TokenKind::KwConfig,
        "with" => TokenKind::KwWith,
        "pub" => TokenKind::KwPub,
        "import" => TokenKind::KwImport,
        "from" => TokenKind::KwFrom,
        "as" => TokenKind::KwAs,
        "true" => TokenKind::KwTrue,
        "false" => TokenKind::KwFalse,
        "async" => TokenKind::KwAsync,
        "yield" => TokenKind::KwYield,
        "macro" => TokenKind::KwMacro,
        "trait" => TokenKind::KwTrait,
        "impl" => TokenKind::KwImpl,
        _ => TokenKind::Ident(s.to_string()),
    }
}

#[cfg(test)]
mod tests;
