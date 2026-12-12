use super::{Lexer, Quoted};
use crate::span::Span;
use crate::token::{FStringToken, Token, TokenKind};

impl Lexer<'_> {
    /// Read a delimited string body after the opening quote has been consumed (spec §3/§18.1):
    /// returns the content with escapes processed when `escapes` is true. Works for both `"..."`
    /// and `'...'`, and for nested strings inside f-string interpolations.
    pub(super) fn read_quoted(&mut self, quote: u8, escapes: bool) -> Result<String, String> {
        let mut value = String::new();
        loop {
            let Some(c) = self.bump() else {
                return Err("unterminated string literal".into());
            };
            if c as u8 == quote {
                return Ok(value);
            }
            if !escapes {
                value.push(c);
                continue;
            }
            if c != '\\' {
                value.push(c);
                continue;
            }
            value.push(self.read_escape()?);
        }
    }

    /// `'...'` (spec §3/§18.1): a single escaped character lexes as a `Char`, anything else
    /// (including the empty string) lexes as a single-quoted `Str`. The opening `'` is consumed.
    pub(super) fn read_single_quoted(&mut self) -> Result<Quoted, String> {
        self.bump();
        let content = self.read_quoted(b'\'', true)?;
        let mut chars = content.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Ok(Quoted::Char(c)),
            _ => Ok(Quoted::Str(content)),
        }
    }

    /// One escape sequence after the backslash (spec §18.1): `\n` `\t` `\r` `\\` `\"` `\'`
    /// `\0` `\a` `\b` `\f` `\v` `\u{XXXX}`.
    fn read_escape(&mut self) -> Result<char, String> {
        let Some(ec) = self.bump() else {
            return Err("unterminated escape sequence".into());
        };
        match ec {
            'n' => Ok('\n'),
            't' => Ok('\t'),
            'r' => Ok('\r'),
            '0' => Ok('\0'),
            'a' => Ok('\x07'),
            'b' => Ok('\x08'),
            'f' => Ok('\x0c'),
            'v' => Ok('\x0b'),
            '\\' => Ok('\\'),
            '"' => Ok('"'),
            '\'' => Ok('\''),
            'u' => self.read_unicode_escape(),
            _ => Err(format!("invalid escape sequence `\\{ec}`")),
        }
    }

    /// `\u{XXXX}` Unicode escape (spec §18.1): any valid Unicode scalar value.
    fn read_unicode_escape(&mut self) -> Result<char, String> {
        if self.bump() != Some('{') {
            return Err("invalid unicode escape".into());
        }
        let mut hex = String::new();
        loop {
            let Some(h) = self.bump() else {
                return Err("invalid unicode escape".into());
            };
            if h == '}' {
                break;
            }
            if h.is_ascii_hexdigit() {
                hex.push(h);
            } else {
                return Err("invalid unicode escape".into());
            }
        }
        if hex.is_empty() {
            return Err("invalid unicode escape".into());
        }
        let cp = u32::from_str_radix(&hex, 16).map_err(|_| "invalid unicode escape".to_string())?;
        char::from_u32(cp).ok_or_else(|| "invalid unicode escape".to_string())
    }

    /// Scan an f-string template (spec §18.1) after the `f`/`rf` prefix and the opening quote:
    /// literal segments with `{{`/`}}` escapes (and, unless `raw`, backslash escapes) alternate
    /// with `{expr}` interpolations whose bodies are lexed into a token stream.
    pub(super) fn read_fstring(
        &mut self,
        quote: u8,
        raw: bool,
    ) -> Result<Vec<FStringToken>, String> {
        let mut parts = Vec::new();
        let mut lit = String::new();
        loop {
            let Some(c) = self.bump() else {
                return Err("unterminated f-string literal".into());
            };
            if c as u8 == quote {
                if !lit.is_empty() {
                    parts.push(FStringToken::Lit(lit));
                }
                return Ok(parts);
            }
            match c {
                '{' if self.cur() == Some('{') => {
                    self.bump();
                    lit.push('{');
                }
                '{' => {
                    if !lit.is_empty() {
                        parts.push(FStringToken::Lit(std::mem::take(&mut lit)));
                    }
                    let (expr, spec) = self.read_fstring_interp()?;
                    parts.push(FStringToken::Interp { expr, spec });
                }
                '}' if self.cur() == Some('}') => {
                    self.bump();
                    lit.push('}');
                }
                '}' => return Err("unmatched `}` in f-string literal".into()),
                '\\' if !raw => lit.push(self.read_escape()?),
                other => lit.push(other),
            }
        }
    }

    /// Scan one `{expr}` / `{expr:spec}` interpolation body (positioned just after the `{`):
    /// bracket and string nesting is tracked, a `:` at brace depth 0 (outside `::`) separates the
    /// format spec, and the expression body is lexed into a token stream with absolute spans.
    fn read_fstring_interp(&mut self) -> Result<(Vec<Token>, Option<String>), String> {
        let expr_start = self.pos;
        let mut depth = 0i32;
        let mut spec_colon: Option<usize> = None;
        loop {
            let Some(c) = self.bump() else {
                return Err("unterminated f-string interpolation".into());
            };
            if c == '"' || c == '\'' {
                // A nested string/char literal inside the expression must not confuse `{`/`}`.
                self.read_quoted(c as u8, true)?;
                continue;
            }
            if c == '{' {
                depth += 1;
                continue;
            }
            if c == '}' {
                if depth == 0 {
                    let interp_end = self.pos - 1;
                    let expr_end = spec_colon.unwrap_or(interp_end);
                    let spec = spec_colon.map(|s| self.slice_str(s + 1, interp_end));
                    let tokens = self.lex_range(expr_start, expr_end)?;
                    if tokens.iter().any(|t| matches!(t.kind, TokenKind::FStr(_))) {
                        return Err("nested f-string literals are not allowed (spec §18.1)".into());
                    }
                    return Ok((tokens, spec));
                }
                depth -= 1;
                continue;
            }
            // A format-spec colon is a single `:`; both halves of a `::` path separator stay part
            // of the interpolation expression (spec §18.1).
            if depth == 0
                && c == ':'
                && self.peek(0) != Some(b':')
                && (self.pos < 2 || self.src[self.pos - 2] != b':')
                && spec_colon.is_none()
            {
                spec_colon = Some(self.pos - 1);
                continue;
            }
            // The spec is `[^{}]+` (spec appendix A `tpl_spec`); an opening brace inside it is malformed.
            if spec_colon.is_some() && c == '{' {
                return Err("invalid character `{` in f-string format spec".into());
            }
        }
    }

    /// Slice the source bytes `[start, end)` back into a `String` (for the `:spec` text).
    fn slice_str(&self, start: usize, end: usize) -> String {
        std::str::from_utf8(&self.src[start..end])
            .unwrap_or_default()
            .to_string()
    }

    /// Lex the source bytes in `[start, end)` into a token stream with **absolute** spans
    /// (used for f-string interpolation bodies). Errors propagate as a message.
    fn lex_range(&mut self, start: usize, end: usize) -> Result<Vec<Token>, String> {
        // A sub-slice that ends at `end` makes the sub-lexer see EOF there while keeping
        // absolute byte positions (spans stay aligned with the whole source).
        let mut sub = Lexer {
            src: &self.src[..end],
            pos: start,
        };
        let mut errors = Vec::new();
        let mut tokens = sub.lex_all(&mut errors);
        tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::new(sub.pos as u32, sub.pos as u32),
        });
        if let Some(e) = errors.into_iter().next() {
            Err(e.message)
        } else {
            Ok(tokens)
        }
    }
}
