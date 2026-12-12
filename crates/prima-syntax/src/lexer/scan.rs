use super::{Class, Lexer};
use crate::token::{TokenKind, describe};

impl<'a> Lexer<'a> {
    /// Decode the single character at `pos` (O(1)): the naive `from_utf8` over the whole remaining
    /// slice re-validates up to `n` bytes per call and is quadratic on large inputs.
    fn decode_at(src: &[u8], pos: usize) -> Option<char> {
        let b = *src.get(pos)?;
        let len = match b {
            0x00..=0x7F => 1,
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            // Invalid continuation/lead byte: the input is a `&str`, so this cannot happen mid-char.
            _ => return None,
        };
        let bytes = src.get(pos..pos + len)?;
        std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| s.chars().next())
    }

    pub(super) fn cur(&self) -> Option<char> {
        Self::decode_at(self.src, self.pos)
    }

    pub(super) fn peek(&self, n: usize) -> Option<u8> {
        self.src.get(self.pos + n).copied()
    }

    pub(super) fn advance(&mut self, n: usize) {
        self.pos = (self.pos + n).min(self.src.len());
    }

    pub(super) fn bump(&mut self) -> Option<char> {
        let c = self.cur()?;
        self.advance(c.len_utf8());
        Some(c)
    }

    /// Character `n` bytes ahead of the current position (used for lookahead over multi-byte chars).
    fn peek_char(&self, n: usize) -> Option<char> {
        Self::decode_at(self.src, self.pos + n)
    }

    pub(super) fn starts_with(&self, s: &str) -> bool {
        self.src
            .get(self.pos..)
            .is_some_and(|r| r.starts_with(s.as_bytes()))
    }

    pub(super) fn classify(&self) -> Option<Class> {
        let c = self.cur()?;
        Some(match c {
            ' ' | '\t' => Class::Space,
            '\n' | '\r' => Class::Newline,
            '0'..='9' => Class::Number,
            '"' => Class::String,
            '\'' => Class::Char,
            // String prefixes (spec §3/§18.1): `f"`/`f'` f-string, `r"`/`r'` raw, `rf"`/`rf'` raw f-string.
            // Only an immediate quote makes a prefix; `r`/`f`/`rf` used as identifiers keep `Class::Ident`.
            'r' => {
                let p1 = self.peek(1);
                if p1 == Some(b'f') && matches!(self.peek(2), Some(b'"') | Some(b'\'')) {
                    Class::RawFString
                } else if matches!(p1, Some(b'"') | Some(b'\'')) {
                    Class::RawString
                } else {
                    Class::Ident
                }
            }
            'f' => {
                if matches!(self.peek(1), Some(b'"') | Some(b'\'')) {
                    Class::FString
                } else {
                    Class::Ident
                }
            }
            'a'..='z' | 'A'..='Z' | '_' => Class::Ident,
            // `\` followed by an identifier start is a TeX symbol (`\pi`); otherwise it is the set-difference operator (spec §11.6).
            '\\' => {
                if self.peek_char(1).is_some_and(unicode_ident::is_xid_start) {
                    Class::Symbol
                } else {
                    Class::SetMinus
                }
            }
            '/' if self.peek(1) == Some(b'/')
                && matches!(self.peek(2), Some(b'/') | Some(b'!')) =>
            {
                Class::Doc
            }
            '/' if self.peek(1) == Some(b'/') || self.peek(1) == Some(b'*') => Class::Comment,
            _ if unicode_ident::is_xid_start(c) => Class::Ident,
            _ => Class::Punct,
        })
    }

    pub(super) fn read_ident(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.cur() {
            if unicode_ident::is_xid_continue(c) {
                s.push(c);
                self.bump();
            } else {
                break;
            }
        }
        s
    }

    pub(super) fn read_ident_after_symbol(&mut self) -> Option<String> {
        let mut s = String::new();
        while let Some(c) = self.cur() {
            if unicode_ident::is_xid_continue(c) {
                s.push(c);
                self.bump();
            } else {
                break;
            }
        }
        if s.is_empty() { None } else { Some(s) }
    }

    pub(super) fn read_while(&mut self, f: impl Fn(u8) -> bool) -> String {
        let mut s = String::new();
        while let Some(b) = self.peek(0) {
            if f(b) {
                s.push(b as char);
                self.pos += 1;
            } else {
                break;
            }
        }
        s
    }

    pub(super) fn operator(&mut self) -> Result<TokenKind, String> {
        let c = self.cur().unwrap();
        let (kind, len) = match c {
            '+' => {
                if self.starts_with("+=") {
                    (TokenKind::PlusEq, 2)
                } else {
                    (TokenKind::Plus, 1)
                }
            }
            '-' => {
                if self.starts_with("->") {
                    (TokenKind::Arrow, 2)
                } else if self.starts_with("-=") {
                    (TokenKind::MinusEq, 2)
                } else {
                    (TokenKind::Minus, 1)
                }
            }
            '*' => {
                if self.starts_with("**") {
                    (TokenKind::DoubleStar, 2)
                } else {
                    (TokenKind::Star, 1)
                }
            }
            '/' => (TokenKind::Slash, 1),
            '^' => (TokenKind::Caret, 1),
            '%' => (TokenKind::Percent, 1),
            '@' => {
                if self.starts_with("@.") {
                    (TokenKind::AtDot, 2)
                } else {
                    (TokenKind::At, 1)
                }
            }
            '=' => {
                if self.starts_with("==") {
                    (TokenKind::EqEq, 2)
                } else if self.starts_with("=>") {
                    (TokenKind::FatArrow, 2)
                } else {
                    (TokenKind::Eq, 1)
                }
            }
            '!' => {
                if self.starts_with("!=") {
                    (TokenKind::BangEq, 2)
                } else {
                    (TokenKind::Bang, 1)
                }
            }
            '<' => {
                if self.starts_with("<=") {
                    (TokenKind::LtEq, 2)
                } else {
                    (TokenKind::Lt, 1)
                }
            }
            '>' => {
                if self.starts_with(">=") {
                    (TokenKind::GtEq, 2)
                } else {
                    (TokenKind::Gt, 1)
                }
            }
            '&' => {
                if self.starts_with("&&") {
                    (TokenKind::AmpAmp, 2)
                } else {
                    return Err("unexpected `&`".into());
                }
            }
            '|' => {
                if self.starts_with("||") {
                    (TokenKind::PipePipe, 2)
                } else if self.starts_with("|>") {
                    (TokenKind::PipeArrow, 2)
                } else {
                    (TokenKind::Pipe, 1)
                }
            }
            ':' => {
                if self.starts_with("::") {
                    (TokenKind::ColonColon, 2)
                } else if self.starts_with(":=") {
                    (TokenKind::ColonEq, 2)
                } else {
                    (TokenKind::Colon, 1)
                }
            }
            ',' => (TokenKind::Comma, 1),
            ';' => (TokenKind::Semicolon, 1),
            '?' => (TokenKind::Question, 1),
            '.' => {
                if self.starts_with("..=") {
                    (TokenKind::DotDotEq, 3)
                } else if self.starts_with("..") {
                    (TokenKind::DotDot, 2)
                } else {
                    (TokenKind::Dot, 1)
                }
            }
            '(' => (TokenKind::LParen, 1),
            ')' => (TokenKind::RParen, 1),
            '∪' => (TokenKind::Union, c.len_utf8()),
            '∩' => (TokenKind::Intersect, c.len_utf8()),
            '[' => (TokenKind::LBracket, 1),
            ']' => (TokenKind::RBracket, 1),
            '{' => (TokenKind::LBrace, 1),
            '}' => (TokenKind::RBrace, 1),
            _ => {
                return Err(format!(
                    "unexpected character `{c}` ({})",
                    describe(&TokenKind::Ident(c.to_string()))
                ));
            }
        };
        self.advance(len);
        Ok(kind)
    }
}
