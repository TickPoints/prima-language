//! Item definitions: `let`/`const`/`fn`/`class`/`impl`/`pub`, their parameters, annotations, and visibility (spec §4.3/§4.5/§18.4/§18.5).

use super::Parser;
use crate::ast::*;
use crate::error::SyntaxError;
use crate::parser::stmt_span_of;
use crate::span::Span;
use crate::token::TokenKind;
use prima_core::suggest::did_you_mean_help;

impl Parser {
    /// Attach statement-level annotations to the definition they precede (spec §18.4).
    pub(crate) fn apply_annotations(
        &mut self,
        stmt: Stmt,
        anns: &[Annotation],
    ) -> Result<Stmt, SyntaxError> {
        match stmt {
            Stmt::FnDef {
                name,
                params,
                ret,
                mut annotations,
                body,
                span,
                docs,
            } => {
                annotations.extend_from_slice(anns);
                Ok(Stmt::FnDef {
                    name,
                    params,
                    ret,
                    annotations,
                    body,
                    span,
                    docs,
                })
            }
            Stmt::MathDef {
                name,
                params,
                ret,
                mut annotations,
                body,
                span,
                docs,
            } => {
                annotations.extend_from_slice(anns);
                Ok(Stmt::MathDef {
                    name,
                    params,
                    ret,
                    annotations,
                    body,
                    span,
                    docs,
                })
            }
            Stmt::ClassDef {
                name,
                mut annotations,
                mut members,
                span,
                docs,
            } => {
                annotations.extend_from_slice(anns);
                // A `@builtin` class carries the annotation on every method (signature-only bodies are the builtin form, spec §18.4).
                if let Some(Annotation::Builtin { opt_level }) =
                    anns.iter().find(|a| a.is_builtin())
                {
                    let level = *opt_level;
                    for m in &mut members {
                        if let ClassMemberKind::Method { annotations, .. } = &mut m.kind {
                            annotations.push(Annotation::Builtin { opt_level: level });
                        }
                    }
                }
                Ok(Stmt::ClassDef {
                    name,
                    annotations,
                    members,
                    span,
                    docs,
                })
            }
            Stmt::Pub { vis, inner } => {
                self.apply_annotations(*inner, anns).map(|inner| Stmt::Pub {
                    vis,
                    inner: Box::new(inner),
                })
            }
            other => {
                let span = stmt_span_of(&other);
                Err(self.err(
                    span,
                    "annotations are only allowed on `fn`/`let` definitions and classes".into(),
                ))
            }
        }
    }

    pub(crate) fn parse_let_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.bump().span;
        self.skip_newlines();
        let mut_ = self.eat(&TokenKind::KwMut).is_some();
        // Math definition `let f(x) = expr` (spec §4.3): an identifier followed by `(`.
        let is_mathdef = matches!(self.peek(), TokenKind::Ident(_))
            && matches!(self.peek_at(1), TokenKind::LParen);
        if is_mathdef {
            let name = self.parse_ident("function name")?;
            let params = self.parse_params()?;
            self.skip_newlines();
            let ret = if self.eat(&TokenKind::Colon).is_some() {
                Some(self.parse_type()?)
            } else {
                None
            };
            let annotations = self.parse_annotations()?;
            self.expect(&TokenKind::Eq, "`=`")?;
            self.skip_newlines();
            let body = self.parse_expr()?;
            let span = Span::merge(start, body.span);
            return Ok(Stmt::MathDef {
                name,
                params,
                ret,
                annotations,
                body,
                span,
                docs: None,
            });
        }
        // Destructuring `let (a, b) = t`, `let Point { x, .. } = p`, or plain `let x = v` (spec §4.4).
        let pat = self.parse_pattern()?;
        self.skip_newlines();
        let type_ann = if self.eat(&TokenKind::Colon).is_some() {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect(&TokenKind::Eq, "`=`")?;
        self.skip_newlines();
        let value = self.parse_expr()?;
        let span = Span::merge(start, value.span);
        Ok(Stmt::Let {
            pat,
            mut_,
            type_ann,
            value,
            span,
            docs: None,
        })
    }

    pub(crate) fn parse_const_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.bump().span;
        self.skip_newlines();
        let name = self.parse_ident("constant name")?;
        self.skip_newlines();
        self.expect(&TokenKind::Colon, "`:`")?;
        let type_ann = self.parse_type()?;
        self.skip_newlines();
        self.expect(&TokenKind::Eq, "`=`")?;
        self.skip_newlines();
        let value = self.parse_expr()?;
        let span = Span::merge(start, value.span);
        Ok(Stmt::Const {
            name,
            type_ann,
            value,
            span,
            docs: None,
        })
    }

    pub(crate) fn parse_fn_stmt(
        &mut self,
        stmt_annotations: &[Annotation],
    ) -> Result<Stmt, SyntaxError> {
        let start = self.bump().span;
        self.skip_newlines();
        let name = self.parse_ident("function name")?;
        // A `@builtin` fn carries an optional `::`-joined path name (`Matrix::zeros`, spec §18.4),
        // which is exported under that joined key for module-qualified calls. Only `@builtin` fns
        // accept the path form; a plain `fn a::b() {}` stays an error (`expected `(``).
        let name =
            if stmt_annotations.iter().any(|a| a.is_builtin()) && self.at(&TokenKind::ColonColon) {
                let mut joined = name.value;
                while self.eat(&TokenKind::ColonColon).is_some() {
                    self.skip_newlines();
                    let seg = self.parse_ident("`@builtin` function name segment")?;
                    joined.push_str("::");
                    joined.push_str(&seg.value);
                }
                Spanned {
                    value: joined,
                    span: name.span,
                }
            } else {
                name
            };
        let params = self.parse_params()?;
        self.skip_newlines();
        let ret = if self.at(&TokenKind::Arrow) {
            self.bump();
            Some(self.parse_type()?)
        } else if self.eat(&TokenKind::Colon).is_some() {
            Some(self.parse_type()?)
        } else {
            None
        };
        let mut annotations = self.parse_annotations()?;
        // Fold in the statement-level annotations (`@builtin fn` / `@builtin pub fn`), so the
        // signature-only body decision and the binding step see one merged set (spec §18.4).
        for a in stmt_annotations {
            if !annotations.contains(a) {
                annotations.push(*a);
            }
        }
        // Signature-only `@builtin fn` (spec §18.4): no body — the implementation is the Rust host
        // builtin of the same name. A `@builtin` before the signature (statement level) or after it
        // both mark the signature-only form. The rule that tier `O0` must be signature-only and tier
        // `O1..O3` must have a `.pra` body is enforced by `check`/the evaluator (E0056); the parser only
        // decides whether the `{ ... }` body is present.
        let is_builtin = annotations.iter().any(|a| a.is_builtin());
        let body = if is_builtin && !self.at(&TokenKind::LBrace) {
            self.end_statement()?;
            Block {
                stmts: Vec::new(),
                span: start,
            }
        } else {
            self.parse_block()?
        };
        let span = Span::merge(start, body.span);
        Ok(Stmt::FnDef {
            name,
            params,
            ret,
            annotations,
            body,
            span,
            docs: None,
        })
    }

    pub(crate) fn parse_params(&mut self) -> Result<Vec<Param>, SyntaxError> {
        self.expect(&TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        self.skip_newlines();
        if !self.at(&TokenKind::RParen) {
            loop {
                self.skip_newlines();
                // `self` receiver of a method (spec §4.5).
                if self.at(&TokenKind::KwSelf) {
                    let t = self.bump();
                    params.push(Param {
                        name: Spanned {
                            value: "self".into(),
                            span: t.span,
                        },
                        type_ann: None,
                        is_self: true,
                    });
                } else {
                    let name = self.parse_ident("parameter name")?;
                    self.skip_newlines();
                    let type_ann = if self.eat(&TokenKind::Colon).is_some() {
                        Some(self.parse_type()?)
                    } else {
                        None
                    };
                    params.push(Param {
                        name,
                        type_ann,
                        is_self: false,
                    });
                }
                self.skip_newlines();
                if self.eat(&TokenKind::Comma).is_some() {
                    self.skip_newlines();
                    continue;
                }
                break;
            }
        }
        self.skip_newlines();
        self.expect(&TokenKind::RParen, "`)`")?;
        Ok(params)
    }

    pub(crate) fn parse_annotations(&mut self) -> Result<Vec<Annotation>, SyntaxError> {
        let mut anns = Vec::new();
        loop {
            self.skip_newlines();
            if !self.at(&TokenKind::At) {
                break;
            }
            self.bump();
            self.skip_newlines();
            let t = self.bump();
            let ann = match t.kind {
                TokenKind::Ident(s) => {
                    match s.as_str() {
                        "parallel" => Annotation::Parallel,
                        "jit" => Annotation::Jit,
                        "gpu" => Annotation::Gpu,
                        "builtin" => {
                            // `@builtin(O0)`..`@builtin(O3)` (spec §18.4): an optional tier argument;
                            // bare `@builtin` is tier `O0`. An invalid tier is a compile error (E0057).
                            let mut opt_level = 0u8;
                            if self.eat(&TokenKind::LParen).is_some() {
                                self.skip_newlines();
                                let seg = self.parse_ident("optimization level")?;
                                let level_pat: [&str; 4] = ["O0", "O1", "O2", "O3"];
                                match level_pat.iter().position(|&l| l == seg.value) {
                                    Some(idx) => opt_level = idx as u8,
                                    None => {
                                        let help = did_you_mean_help(&seg.value, level_pat)
                                            .unwrap_or_else(|| {
                                                "valid tiers are `O0`, `O1`, `O2`, `O3`".into()
                                            });
                                        return Err(SyntaxError::new(
                                            "E0057",
                                            seg.span,
                                            format!(
                                                "invalid `@builtin` optimization level `{}`",
                                                seg.value
                                            ),
                                        )
                                        .with_help(help));
                                    }
                                }
                                self.skip_newlines();
                                self.expect(&TokenKind::RParen, "`)`")?;
                            }
                            Annotation::Builtin { opt_level }
                        }
                        // `@c_api::extern` (spec §18.4).
                        "c_api" if self.eat(&TokenKind::ColonColon).is_some() => {
                            let seg = self.parse_ident("annotation segment")?;
                            if seg.value == "extern" {
                                Annotation::CApiExtern
                            } else {
                                return Err(SyntaxError::new(
                                    "E0070",
                                    seg.span,
                                    format!("unknown annotation `@c_api::{}`", seg.value),
                                ));
                            }
                        }
                        _ => {
                            return Err(SyntaxError::new(
                                "E0070",
                                t.span,
                                format!("unknown annotation `@{s}`"),
                            ));
                        }
                    }
                }
                _ => return Err(self.err(t.span, "expected annotation name after `@`".into())),
            };
            anns.push(ann);
        }
        Ok(anns)
    }

    pub(crate) fn parse_class_def(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.expect(&TokenKind::KwClass, "`class`")?.span;
        self.skip_newlines();
        let name = self.parse_ident("class name")?;
        self.skip_newlines();
        self.expect(&TokenKind::LBrace, "`{`")?;
        let mut members = Vec::new();
        loop {
            self.skip_newlines();
            if self.at(&TokenKind::RBrace) {
                self.bump();
                break;
            }
            let member_docs = self.take_docs(false);
            if self.at(&TokenKind::RBrace) {
                // A trailing doc comment before `}` has no member to document.
                if let Some(d) = member_docs {
                    self.push_warning(
                        "W0007",
                        d.span,
                        "doc comment has no following definition (W0007); `///` must precede a field or method (spec §4.1)".into(),
                    );
                }
                self.bump();
                break;
            }
            let member_start = self.span();
            let vis = self.parse_vis()?;
            self.skip_newlines();
            if self.at(&TokenKind::KwFn) {
                self.bump();
                self.skip_newlines();
                let mname = self.parse_ident("method name")?;
                let params = self.parse_params()?;
                self.skip_newlines();
                let ret = if self.at(&TokenKind::Arrow) {
                    self.bump();
                    Some(self.parse_type()?)
                } else if self.eat(&TokenKind::Colon).is_some() {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                let annotations = self.parse_annotations()?;
                // Signature-only method for `@builtin` classes (spec §18.4); otherwise a body is required.
                let body = if self.at(&TokenKind::LBrace) {
                    Some(self.parse_block()?)
                } else {
                    None
                };
                let end = self.tokens[self.pos.saturating_sub(1)].span;
                let span = Span::merge(member_start, end);
                members.push(ClassMember {
                    vis,
                    kind: ClassMemberKind::Method {
                        name: mname,
                        params,
                        ret,
                        annotations,
                        body,
                    },
                    span,
                    docs: member_docs,
                });
            } else {
                let fname = self.parse_ident("field name")?;
                self.skip_newlines();
                self.expect(&TokenKind::Colon, "`:`")?;
                let ty = self.parse_type()?;
                let end = self.tokens[self.pos.saturating_sub(1)].span;
                let span = Span::merge(member_start, end);
                members.push(ClassMember {
                    vis,
                    kind: ClassMemberKind::Field { name: fname, ty },
                    span,
                    docs: member_docs,
                });
            }
            self.skip_newlines();
            self.eat(&TokenKind::Comma); // members are comma-separated (spec §4.5)
        }
        let end = self.tokens[self.pos.saturating_sub(1)].span;
        Ok(Stmt::ClassDef {
            name,
            annotations: Vec::new(),
            members,
            span: Span::merge(start, end),
            docs: None,
        })
    }

    /// Visibility modifier (spec §15.2): none / `pub` / `pub(mod)`.
    pub(crate) fn parse_vis(&mut self) -> Result<Visibility, SyntaxError> {
        self.skip_newlines();
        if !self.at(&TokenKind::KwPub) {
            return Ok(Visibility::Private);
        }
        self.bump();
        self.skip_newlines();
        if self.eat(&TokenKind::LParen).is_some() {
            self.skip_newlines();
            let m = self.parse_ident("`mod`")?;
            if m.value != "mod" {
                return Err(self.err(m.span, "expected `mod` inside `pub(...)`".into()));
            }
            self.skip_newlines();
            self.expect(&TokenKind::RParen, "`)`")?;
            Ok(Visibility::Module)
        } else {
            Ok(Visibility::Public)
        }
    }

    pub(crate) fn parse_impl_stmt(&mut self) -> Result<Stmt, SyntaxError> {
        let start = self.expect(&TokenKind::KwImpl, "`impl`")?.span;
        self.skip_newlines();
        // `impl ops::Add for Vec2 { ... }` (spec §18.5).
        let ns = self.parse_module_segment()?;
        if ns.value != "ops" {
            return Err(self.err(
                ns.span,
                "`impl` must target `ops` (e.g. `impl ops::Add for T`) (spec §18.5)".into(),
            ));
        }
        self.expect(&TokenKind::ColonColon, "`::`")?;
        let op_seg = self.parse_ident("operator name")?;
        let op = match op_seg.value.as_str() {
            "Add" => ImplOp::Add,
            "Sub" => ImplOp::Sub,
            "Mul" => ImplOp::Mul,
            "Div" => ImplOp::Div,
            "Rem" => ImplOp::Rem,
            "Neg" => ImplOp::Neg,
            "Eq" => ImplOp::Eq,
            "Cmp" => ImplOp::Cmp,
            "Index" => ImplOp::Index,
            other => {
                return Err(self.err(
                    op_seg.span,
                    format!("unknown operator overload `ops::{other}`"),
                ));
            }
        };
        self.skip_newlines();
        self.expect(&TokenKind::KwFor, "`for`")?;
        self.skip_newlines();
        let target = self.parse_ident("class name")?;
        self.skip_newlines();
        self.expect(&TokenKind::LBrace, "`{`")?;
        let mut members = Vec::new();
        loop {
            self.skip_newlines();
            if self.at(&TokenKind::RBrace) {
                self.bump();
                break;
            }
            self.expect(&TokenKind::KwFn, "`fn`")?;
            self.skip_newlines();
            let name = self.parse_ident("method name")?;
            let params = self.parse_params()?;
            self.skip_newlines();
            let ret = if self.at(&TokenKind::Arrow) {
                self.bump();
                Some(self.parse_type()?)
            } else if self.eat(&TokenKind::Colon).is_some() {
                Some(self.parse_type()?)
            } else {
                None
            };
            let annotations = self.parse_annotations()?;
            let body = self.parse_block()?;
            let span = Span::merge(name.span, body.span);
            members.push(Box::new(Stmt::FnDef {
                name,
                params,
                ret,
                annotations,
                body,
                span,
                docs: None,
            }));
        }
        let end = self.tokens[self.pos.saturating_sub(1)].span;
        Ok(Stmt::Impl {
            op,
            target,
            members,
            span: Span::merge(start, end),
        })
    }

    pub(crate) fn parse_pub_stmt(
        &mut self,
        outer_annotations: &[Annotation],
        docs: &Option<DocComment>,
    ) -> Result<Stmt, SyntaxError> {
        let start = self.bump().span;
        self.skip_newlines();
        // `pub(mod)` at statement level (spec §15.2) is preserved as `Visibility::Module`: usable
        // inside the defining module but not exported to importers.
        let vis = if self.eat(&TokenKind::LParen).is_some() {
            self.skip_newlines();
            let m = self.parse_ident("`mod`")?;
            if m.value != "mod" {
                return Err(self.err(m.span, "expected `mod` inside `pub(...)`".into()));
            }
            self.skip_newlines();
            self.expect(&TokenKind::RParen, "`)`")?;
            self.skip_newlines();
            Visibility::Module
        } else {
            Visibility::Public
        };
        let inner = match self.peek().clone() {
            // `fn` folds in the outer statement-level annotations (e.g. `@builtin pub fn`) during
            // parsing, since the signature-only body and `::`-joined names depend on them (spec §18.4).
            TokenKind::KwFn => {
                let stmt = self.parse_fn_stmt(outer_annotations)?;
                self.attach_docs(stmt, docs.clone())?
            }
            TokenKind::KwLet | TokenKind::KwConst | TokenKind::KwClass => {
                let stmt = self.parse_stmt(None)?;
                let stmt = if outer_annotations.is_empty() {
                    stmt
                } else {
                    self.apply_annotations(stmt, outer_annotations)?
                };
                self.attach_docs(stmt, docs.clone())?
            }
            _ => {
                return Err(self.err(
                    self.span(),
                    "expected `let`, `const`, `fn`, or `class` after `pub`".into(),
                ));
            }
        };
        let _ = start;
        Ok(Stmt::Pub {
            vis,
            inner: Box::new(inner),
        })
    }
}
