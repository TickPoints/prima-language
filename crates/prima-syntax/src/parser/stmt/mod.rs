//! Statement, top-level item, and type parsing (spec §4/§18.4/§18.5).
//!
//! This module owns statement/definition parsers (`let`/`const`/`fn`/`class`/`impl`/control flow), annotations, visibility, and type grammar; expressions are delegated to the sibling `expr` module.

use super::Parser;
use crate::ast::*;
use crate::error::SyntaxError;
use crate::span::Span;
use crate::token::TokenKind;

mod control;
mod expr_stmt;
mod items;
mod types;

impl Parser {
    pub(crate) fn parse_stmt(&mut self, docs: Option<DocComment>) -> Result<Stmt, SyntaxError> {
        self.skip_newlines();
        // Statement-level annotations (spec §18.4): `@builtin`/`@c_api::extern` before a `pub`/`fn`/`class` item.
        let annotations = self.parse_annotations()?;
        let stmt = match self.peek().clone() {
            TokenKind::KwLet => self.parse_let_stmt()?,
            TokenKind::KwConst => self.parse_const_stmt()?,
            TokenKind::KwFn => self.parse_fn_stmt(&annotations)?,
            TokenKind::KwClass => self.parse_class_def()?,
            TokenKind::KwImpl => self.parse_impl_stmt()?,
            TokenKind::KwFor => self.parse_for_stmt(false)?,
            TokenKind::KwParFor => self.parse_for_stmt(true)?,
            TokenKind::KwWhile => self.parse_while_stmt()?,
            TokenKind::KwIf => self.parse_if_stmt()?,
            TokenKind::KwMatch => self.parse_match_stmt()?,
            TokenKind::KwReturn => self.parse_return_stmt()?,
            TokenKind::KwTry => {
                let span = self.span();
                self.skip_to_statement_boundary();
                return Err(SyntaxError::syntax(
                    span,
                    "`try`/`catch` was removed in v2.0 (spec §16.3)",
                )
                .with_help("use `Result`/`match`/`?` instead (spec §16.3)"));
            }
            TokenKind::KwWith => self.parse_with_stmt()?,
            TokenKind::KwPub => self.parse_pub_stmt(&annotations, &docs)?,
            _ => self.parse_expr_or_assign_stmt()?,
        };
        // `@builtin fn` / `@builtin pub fn` fold the statement-level annotations into the `FnDef`
        // during parsing (they drive path names and the signature-only body, spec §18.4); classes
        // and other annotated items still attach them here. A `pub` wraps the item, which has
        // already handled the annotations itself.
        let stmt = match &stmt {
            Stmt::FnDef { .. } | Stmt::Pub { .. } => stmt,
            _ if !annotations.is_empty() => self.apply_annotations(stmt, &annotations)?,
            _ => stmt,
        };
        // Attach the doc comment to definition statements; anything else warns `W0007` (spec §4.1).
        // `pub`-wrapped items already consumed their docs inside `parse_pub_stmt`.
        let stmt = match &stmt {
            Stmt::Pub { .. } => stmt,
            _ => self.attach_docs(stmt, docs)?,
        };
        // Statement terminator (spec §4.2): block-level statements may omit `;`; the rest require `;`.
        // A `pub`-wrapped item already enforced its own terminator via the recursive `parse_stmt`
        // (or `parse_fn_stmt`) inside `parse_pub_stmt`; only block-level kinds take the optional `;`.
        match &stmt {
            Stmt::FnDef { .. }
            | Stmt::ClassDef { .. }
            | Stmt::Impl { .. }
            | Stmt::For { .. }
            | Stmt::ParFor { .. }
            | Stmt::While { .. }
            | Stmt::If { .. }
            | Stmt::IfLet { .. }
            | Stmt::WhileLet { .. }
            | Stmt::Match { .. }
            | Stmt::WithConfig { .. } => self.finish_block_statement(),
            Stmt::Pub { inner, .. } => match &**inner {
                Stmt::FnDef { .. }
                | Stmt::ClassDef { .. }
                | Stmt::Impl { .. }
                | Stmt::For { .. }
                | Stmt::ParFor { .. }
                | Stmt::While { .. }
                | Stmt::If { .. }
                | Stmt::IfLet { .. }
                | Stmt::WhileLet { .. }
                | Stmt::Match { .. }
                | Stmt::WithConfig { .. } => self.finish_block_statement(),
                _ => {}
            },
            _ => self.end_statement()?,
        }
        Ok(stmt)
    }

    /// Skip tokens up to the next statement boundary, so a removed-construct error still recovers cleanly (spec §2.2 sync tokens).
    pub(crate) fn skip_to_statement_boundary(&mut self) {
        while !matches!(
            self.peek(),
            TokenKind::Semicolon | TokenKind::RBrace | TokenKind::Eof | TokenKind::Newline
        ) {
            self.bump();
        }
        if matches!(self.peek(), TokenKind::Newline) {
            self.skip_newlines();
        }
    }

    /// Block parsing (spec §4.2): statements between `{` and `}`. Recursion guard (spec §16.4):
    /// nested blocks (`if`/`while`/`fn` bodies) recurse through this function, so the nesting
    /// budget bounds the parser stack and the statement AST depth.
    pub(crate) fn parse_block(&mut self) -> Result<Block, SyntaxError> {
        self.enter_nest(self.span())?;
        let r = self.parse_block_inner();
        self.nest -= 1;
        r
    }

    fn parse_block_inner(&mut self) -> Result<Block, SyntaxError> {
        self.skip_newlines();
        let start = self.expect(&TokenKind::LBrace, "`{`")?.span;
        let mut stmts = Vec::new();
        loop {
            self.skip_newlines();
            if self.at(&TokenKind::RBrace) {
                let end = self.bump().span;
                return Ok(Block {
                    stmts,
                    span: Span::merge(start, end),
                });
            }
            match self.peek().clone() {
                TokenKind::Doc { module, .. } => {
                    let docs = self.take_docs(module);
                    if module {
                        // `//!` is only valid at the top of a file (spec §4.1).
                        if let Some(d) = docs {
                            self.push_warning(
                                "W0007",
                                d.span,
                                "module doc comment `//!` is only allowed at the top of a file (W0007); spec §4.1".into(),
                            );
                        }
                    } else if matches!(self.peek_non_newline(), TokenKind::RBrace | TokenKind::Eof)
                    {
                        // A trailing doc comment before the block closes has no item to document.
                        if let Some(d) = docs {
                            self.push_warning(
                                "W0007",
                                d.span,
                                "doc comment has no following definition (W0007); `///` must precede an item (spec §4.1)".into(),
                            );
                        }
                    } else {
                        stmts.push(self.parse_stmt(docs)?);
                    }
                }
                _ => stmts.push(self.parse_stmt(None)?),
            }
        }
    }
}
