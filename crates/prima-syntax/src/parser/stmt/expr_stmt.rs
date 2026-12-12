//! Expression statements and assignments (spec §4.2).

use super::Parser;
use crate::ast::*;
use crate::error::SyntaxError;
use crate::span::Span;
use crate::token::TokenKind;

impl Parser {
    pub(crate) fn parse_expr_or_assign_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.span();
        let lhs = self.parse_expr()?;
        self.skip_newlines();
        let op = match self.peek() {
            TokenKind::Eq => Some(AssignOp::Assign),
            TokenKind::PlusEq => Some(AssignOp::AddAssign),
            TokenKind::MinusEq => Some(AssignOp::SubAssign),
            _ => None,
        };
        if let Some(op) = op {
            self.bump();
            self.skip_newlines();
            let value = self.parse_expr()?;
            let span = Span::merge(start, value.span);
            Ok(Stmt::Assign {
                target: lhs,
                op,
                value,
                span,
            })
        } else {
            Ok(Stmt::Expr(lhs))
        }
    }
}
