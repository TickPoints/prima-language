use super::Lexer;

impl Lexer<'_> {
    pub(super) fn skip_comment(&mut self) -> Option<String> {
        if self.starts_with("//") {
            while let Some(c) = self.cur() {
                if c == '\n' {
                    break;
                }
                self.bump();
            }
            None
        } else {
            self.advance(2);
            while !self.starts_with("*/") {
                if self.cur().is_none() {
                    return Some("unterminated block comment".into());
                }
                self.bump();
            }
            self.advance(2);
            None
        }
    }
}
