//! Control flow: `for`/`while`/`if`/`match`/`return`/`with config` (spec §4.2/§4.4/§13.1).

use super::Parser;
use crate::ast::*;
use crate::error::SyntaxError;
use crate::parser::stmt_span_of;
use crate::span::Span;
use crate::token::TokenKind;

impl Parser {
    pub(crate) fn parse_while_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.bump().span;
        self.skip_newlines();
        // `while let pattern = expr { ... }` (spec §4.4).
        if self.eat(&TokenKind::KwLet).is_some() {
            let pat = self.parse_pattern()?;
            self.skip_newlines();
            self.expect(&TokenKind::Eq, "`=`")?;
            self.skip_newlines();
            let value = self.parse_scrutinee()?;
            let body = self.parse_block()?;
            let span = Span::merge(start, body.span);
            return Ok(Stmt::WhileLet {
                pat,
                value,
                body,
                span,
            });
        }
        let cond = self.parse_scrutinee()?;
        let body = self.parse_block()?;
        let span = Span::merge(start, body.span);
        Ok(Stmt::While { cond, body, span })
    }

    pub(crate) fn parse_if_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.bump().span;
        self.skip_newlines();
        // `if let pattern = expr { ... }` (spec §4.4).
        if self.eat(&TokenKind::KwLet).is_some() {
            let pat = self.parse_pattern()?;
            self.skip_newlines();
            self.expect(&TokenKind::Eq, "`=`")?;
            self.skip_newlines();
            let value = self.parse_scrutinee()?;
            let then = self.parse_block()?;
            let mut else_ = None;
            self.skip_newlines();
            if self.eat(&TokenKind::KwElse).is_some() {
                self.skip_newlines();
                if self.eat(&TokenKind::KwIf).is_some() {
                    // `else if let ...` — chain via a nested IfLet in the else branch.
                    let nested = self.parse_if_let_after_else()?;
                    else_ = Some(nested);
                } else {
                    else_ = Some(self.parse_block()?);
                }
            }
            let end = else_.as_ref().map(|b| b.span).unwrap_or(then.span);
            let span = Span::merge(start, end);
            return Ok(Stmt::IfLet {
                pat,
                value,
                then,
                else_,
                span,
            });
        }
        let cond = self.parse_scrutinee()?;
        let then = self.parse_block()?;
        let mut elifs = Vec::new();
        let mut else_ = None;
        loop {
            self.skip_newlines();
            if self.eat(&TokenKind::KwElse).is_none() {
                break;
            }
            self.skip_newlines();
            if self.eat(&TokenKind::KwIf).is_some() {
                let c = self.parse_scrutinee()?;
                let b = self.parse_block()?;
                elifs.push((c, b));
            } else {
                else_ = Some(self.parse_block()?);
                break;
            }
        }
        let end = else_.as_ref().map(|b| b.span).unwrap_or_else(|| then.span);
        let span = Span::merge(start, end);
        Ok(Stmt::If {
            cond,
            then,
            elifs,
            else_,
            span,
        })
    }

    /// Parses the body of `else if let` — returns a nested `Stmt::IfLet` wrapped in a single-statement block.
    pub(crate) fn parse_if_let_after_else(&mut self) -> Result<Block, SyntaxError> {
        let start = self.span();
        let pat = self.parse_pattern()?;
        self.skip_newlines();
        self.expect(&TokenKind::Eq, "`=`")?;
        self.skip_newlines();
        let value = self.parse_scrutinee()?;
        let then = self.parse_block()?;
        let mut else_ = None;
        self.skip_newlines();
        if self.eat(&TokenKind::KwElse).is_some() {
            self.skip_newlines();
            if self.eat(&TokenKind::KwIf).is_some() {
                else_ = Some(self.parse_if_let_after_else()?);
            } else {
                else_ = Some(self.parse_block()?);
            }
        }
        let end = else_.as_ref().map(|b| b.span).unwrap_or(then.span);
        let span = Span::merge(start, end);
        let stmt = Stmt::IfLet {
            pat,
            value,
            then,
            else_,
            span,
        };
        Ok(Block {
            stmts: vec![stmt.clone()],
            span: stmt_span_of(&stmt),
        })
    }

    pub(crate) fn parse_return_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.bump().span;
        let value = if matches!(
            self.peek(),
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::RBrace
        ) || self.at(&TokenKind::Eof)
        {
            None
        } else {
            Some(self.parse_expr()?)
        };
        let span = match &value {
            Some(v) => Span::merge(start, v.span),
            None => start,
        };
        Ok(Stmt::Return { value, span })
    }

    pub(crate) fn parse_for_stmt(&mut self, is_par: bool) -> Result<Stmt, SyntaxError> {
        let start = self.bump().span;
        self.skip_newlines();
        // Loop bindings accept the same irrefutable patterns as `let` (spec §4.4/§11.7),
        // e.g. `for (k, v) in d.items() { ... }`.
        let pat = self.parse_pattern()?;
        self.skip_newlines();
        self.expect(&TokenKind::KwIn, "`in`")?;
        self.skip_newlines();
        // Parse the source with struct literals disabled so `for x in xs {` keeps `{` as the loop
        // body rather than a struct literal (spec §14). A following `..` selects the range form.
        let first = self.parse_scrutinee()?;
        let iter = if self.eat(&TokenKind::DotDot).is_some() {
            self.skip_newlines();
            let end = self.parse_scrutinee()?;
            let step = if self.eat(&TokenKind::KwStep).is_some() {
                self.skip_newlines();
                Some(self.parse_scrutinee()?)
            } else {
                None
            };
            ForIter::Range {
                start: first,
                end,
                step,
            }
        } else {
            ForIter::Iterable(first)
        };
        let body = self.parse_block()?;
        let span = Span::merge(start, body.span);
        if is_par {
            Ok(Stmt::ParFor {
                pat,
                iter,
                body,
                span,
            })
        } else {
            Ok(Stmt::For {
                pat,
                iter,
                body,
                span,
            })
        }
    }

    pub(crate) fn parse_with_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.bump().span;
        self.skip_newlines();
        self.expect(&TokenKind::KwConfig, "`config`")?;
        self.skip_newlines();
        let entries = self.parse_config_entries()?;
        let body = self.parse_block()?;
        let span = Span::merge(start, body.span);
        Ok(Stmt::WithConfig {
            entries,
            body,
            span,
        })
    }

    pub(crate) fn parse_match_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.expect(&TokenKind::KwMatch, "`match`")?.span;
        self.skip_newlines();
        let scrutinee = self.parse_scrutinee()?;
        let arms = self.parse_match_arms()?;
        let end = self.tokens[self.pos.saturating_sub(1)].span;
        Ok(Stmt::Match {
            scrutinee,
            arms,
            span: Span::merge(start, end),
        })
    }
}
