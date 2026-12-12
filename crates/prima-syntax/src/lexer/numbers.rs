use super::{Lexer, NumKind};

impl Lexer<'_> {
    // Numeric literals (spec §3): decimal integer/float, hexadecimal, binary; `..` in `1..10` is not confused with a decimal point.
    pub(super) fn read_number(&mut self) -> Result<NumKind, String> {
        let c = self.cur().unwrap();
        if c == '0' {
            match self.peek(1) {
                Some(b'x') | Some(b'X') => {
                    self.advance(2);
                    let digits = self.read_while(|b| b.is_ascii_hexdigit());
                    if digits.is_empty() {
                        return Err("invalid hexadecimal literal".into());
                    }
                    return Ok(NumKind::Hex);
                }
                Some(b'b') | Some(b'B') => {
                    self.advance(2);
                    let digits = self.read_while(|b| b == b'0' || b == b'1');
                    if digits.is_empty() {
                        return Err("invalid binary literal".into());
                    }
                    return Ok(NumKind::Bin);
                }
                _ => {}
            }
        }
        let _int = self.read_while(|b| b.is_ascii_digit());
        let mut is_float = false;
        if self.cur() == Some('.') && self.peek(1).is_some_and(|b| b.is_ascii_digit()) {
            is_float = true;
            self.bump();
            self.read_while(|b| b.is_ascii_digit());
        }
        if self.cur().is_some_and(|c| c == 'e' || c == 'E') && self.has_exp_digits() {
            is_float = true;
            self.bump();
            if matches!(self.cur(), Some('+') | Some('-')) {
                self.bump();
            }
            self.read_while(|b| b.is_ascii_digit());
        }
        if is_float {
            Ok(NumKind::Float)
        } else {
            Ok(NumKind::Int)
        }
    }

    fn has_exp_digits(&self) -> bool {
        let p1 = self.peek(1);
        if p1.is_some_and(|b| b.is_ascii_digit()) {
            return true;
        }
        matches!(p1, Some(b'+') | Some(b'-')) && self.peek(2).is_some_and(|b| b.is_ascii_digit())
    }
}
