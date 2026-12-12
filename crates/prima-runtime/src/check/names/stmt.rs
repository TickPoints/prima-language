//! Statement, block, and pattern-binding walks over the AST.

use std::collections::HashSet;

use prima_syntax::ast::{ClassMemberKind, Param, Pattern, Stmt};

use super::super::TypeError;
use super::super::error::push_err_with_help;
use super::expr::check_expr;
use super::scope::{NameCtx, define_name};
use super::types::check_type;

pub(super) fn check_block(
    src: &str,
    stmts: &[Stmt],
    ctx: &mut NameCtx,
    errors: &mut Vec<TypeError>,
    known: &HashSet<String>,
) {
    for stmt in stmts {
        check_stmt(src, stmt, ctx, errors, known);
    }
}
fn check_stmt(
    src: &str,
    stmt: &Stmt,
    ctx: &mut NameCtx,
    errors: &mut Vec<TypeError>,
    known: &HashSet<String>,
) {
    match stmt {
        Stmt::Let {
            pat,
            type_ann,
            value,
            ..
        } => {
            if let Some(t) = type_ann {
                check_type(t, known, src, errors);
            }
            check_expr(src, value, ctx, errors, known);
            bind_pattern(pat, ctx);
        }
        Stmt::Const {
            name,
            type_ann,
            value,
            ..
        } => {
            check_type(type_ann, known, src, errors);
            check_expr(src, value, ctx, errors, known);
            define_name(ctx, src, name, errors);
        }
        Stmt::FnDef {
            name,
            params,
            ret,
            body,
            ..
        } => {
            define_name(ctx, src, name, errors);
            if let Some(t) = ret {
                check_type(t, known, src, errors);
            }
            ctx.push_scope();
            ctx.fn_depth += 1;
            bind_params(params, ctx, src, errors, known);
            check_block(src, &body.stmts, ctx, errors, known);
            ctx.fn_depth -= 1;
            ctx.pop_scope();
        }
        Stmt::MathDef {
            name,
            params,
            ret,
            body,
            ..
        } => {
            define_name(ctx, src, name, errors);
            if let Some(t) = ret {
                check_type(t, known, src, errors);
            }
            ctx.push_scope();
            ctx.fn_depth += 1;
            bind_params(params, ctx, src, errors, known);
            check_expr(src, body, ctx, errors, known);
            ctx.fn_depth -= 1;
            ctx.pop_scope();
        }
        Stmt::ClassDef { name, members, .. } => {
            define_name(ctx, src, name, errors);
            // Duplicate field names and duplicate method names within one class are `E0041`
            // (spec §16.2). Fields and methods are *separate* namespaces: a field and an accessor
            // method may share a name (e.g. `total` field + `total(self)` method), so they are
            // tracked independently.
            let mut field_names: HashSet<String> = HashSet::new();
            let mut method_names: HashSet<String> = HashSet::new();
            for member in members {
                match &member.kind {
                    ClassMemberKind::Field {
                        name: fname, ty, ..
                    } => {
                        if !field_names.insert(fname.value.clone()) {
                            push_err_with_help(
                                src,
                                errors,
                                fname.span,
                                "E0041",
                                format!("duplicate definition of `{}`", fname.value),
                                None,
                                Some("rename one of the definitions".into()),
                            );
                        }
                        check_type(ty, known, src, errors);
                    }
                    ClassMemberKind::Method {
                        name: mname,
                        params,
                        ret,
                        body,
                        ..
                    } => {
                        if !method_names.insert(mname.value.clone()) {
                            push_err_with_help(
                                src,
                                errors,
                                mname.span,
                                "E0041",
                                format!("duplicate definition of `{}`", mname.value),
                                None,
                                Some("rename one of the definitions".into()),
                            );
                        }
                        check_self_position(src, params, errors);
                        if let Some(t) = ret {
                            check_type(t, known, src, errors);
                        }
                        ctx.push_scope();
                        ctx.fn_depth += 1;
                        ctx.bind("self", mname.span);
                        bind_params(params, ctx, src, errors, known);
                        if let Some(b) = body {
                            check_block(src, &b.stmts, ctx, errors, known);
                        }
                        ctx.fn_depth -= 1;
                        ctx.pop_scope();
                    }
                }
            }
        }
        Stmt::Impl { members, .. } => {
            for m in members {
                check_stmt(src, m, ctx, errors, known);
            }
        }
        Stmt::Expr(e) => check_expr(src, e, ctx, errors, known),
        Stmt::Assign { target, value, .. } => {
            check_expr(src, target, ctx, errors, known);
            check_expr(src, value, ctx, errors, known);
        }
        Stmt::For {
            var,
            range,
            step,
            body,
            ..
        } => {
            check_expr(src, &range.0, ctx, errors, known);
            check_expr(src, &range.1, ctx, errors, known);
            if let Some(s) = step {
                check_expr(src, s, ctx, errors, known);
            }
            ctx.push_scope();
            ctx.bind(&var.value, var.span);
            check_block(src, &body.stmts, ctx, errors, known);
            ctx.pop_scope();
        }
        Stmt::ParFor {
            var,
            range,
            step,
            body,
            ..
        } => {
            check_expr(src, &range.0, ctx, errors, known);
            check_expr(src, &range.1, ctx, errors, known);
            if let Some(s) = step {
                check_expr(src, s, ctx, errors, known);
            }
            ctx.push_scope();
            ctx.bind(&var.value, var.span);
            check_block(src, &body.stmts, ctx, errors, known);
            ctx.pop_scope();
        }
        Stmt::While { cond, body, .. } => {
            check_expr(src, cond, ctx, errors, known);
            ctx.push_scope();
            check_block(src, &body.stmts, ctx, errors, known);
            ctx.pop_scope();
        }
        Stmt::If {
            cond,
            then,
            elifs,
            else_,
            ..
        } => {
            check_expr(src, cond, ctx, errors, known);
            ctx.push_scope();
            check_block(src, &then.stmts, ctx, errors, known);
            ctx.pop_scope();
            for (c, b) in elifs {
                check_expr(src, c, ctx, errors, known);
                ctx.push_scope();
                check_block(src, &b.stmts, ctx, errors, known);
                ctx.pop_scope();
            }
            if let Some(b) = else_ {
                ctx.push_scope();
                check_block(src, &b.stmts, ctx, errors, known);
                ctx.pop_scope();
            }
        }
        Stmt::IfLet {
            pat,
            value,
            then,
            else_,
            ..
        } => {
            check_expr(src, value, ctx, errors, known);
            ctx.push_scope();
            bind_pattern(pat, ctx);
            check_block(src, &then.stmts, ctx, errors, known);
            ctx.pop_scope();
            if let Some(b) = else_ {
                ctx.push_scope();
                check_block(src, &b.stmts, ctx, errors, known);
                ctx.pop_scope();
            }
        }
        Stmt::WhileLet {
            pat, value, body, ..
        } => {
            check_expr(src, value, ctx, errors, known);
            ctx.push_scope();
            bind_pattern(pat, ctx);
            check_block(src, &body.stmts, ctx, errors, known);
            ctx.pop_scope();
        }
        Stmt::Match {
            scrutinee, arms, ..
        } => {
            check_expr(src, scrutinee, ctx, errors, known);
            for arm in arms {
                if let Some(g) = &arm.guard {
                    check_expr(src, g, ctx, errors, known);
                }
                ctx.push_scope();
                bind_pattern(&arm.pattern, ctx);
                check_expr(src, &arm.body, ctx, errors, known);
                ctx.pop_scope();
            }
        }
        Stmt::Return { value, span } => {
            if ctx.fn_depth == 0 {
                push_err_with_help(
                    src,
                    errors,
                    *span,
                    "E0080",
                    "`return` outside a function".into(),
                    None,
                    Some("`return` is only valid inside a `fn` or method body".into()),
                );
            }
            if let Some(e) = value {
                check_expr(src, e, ctx, errors, known);
            }
        }
        Stmt::WithConfig { body, .. } => {
            ctx.push_scope();
            check_block(src, &body.stmts, ctx, errors, known);
            ctx.pop_scope();
        }
        Stmt::Pub(inner) => check_stmt(src, inner, ctx, errors, known),
    }
}
/// `E0063 self_not_first` (spec §4.5): a method's `self` receiver must be the first parameter.
fn check_self_position(src: &str, params: &[Param], errors: &mut Vec<TypeError>) {
    for (i, p) in params.iter().enumerate() {
        if p.is_self && i != 0 {
            push_err_with_help(
                src,
                errors,
                p.name.span,
                "E0063",
                "`self` must be the first parameter of a method".into(),
                None,
                None,
            );
        }
    }
}
/// Bind every name a pattern introduces (spec §4.4).
pub(super) fn bind_pattern(pat: &Pattern, ctx: &mut NameCtx) {
    match pat {
        Pattern::Binding(n) => ctx.bind(&n.value, n.span),
        Pattern::Wildcard(_) => {}
        Pattern::Tuple(pats, _) | Pattern::Array(pats, _) | Pattern::Or(pats) => {
            for p in pats {
                bind_pattern(p, ctx);
            }
        }
        Pattern::Struct { fields, .. } => {
            for f in fields {
                if let Some(sub) = &f.pat {
                    bind_pattern(sub, ctx);
                }
            }
        }
        Pattern::Variant { args, .. } => {
            for a in args {
                bind_pattern(a, ctx);
            }
        }
        Pattern::Group(inner) => bind_pattern(inner, ctx),
        Pattern::Literal(_) | Pattern::Range { .. } => {}
    }
}
pub(super) fn bind_params(
    params: &[Param],
    ctx: &mut NameCtx,
    src: &str,
    errors: &mut Vec<TypeError>,
    known: &HashSet<String>,
) {
    let mut seen: HashSet<String> = HashSet::new();
    for p in params {
        if !p.is_self {
            if !seen.insert(p.name.value.clone()) {
                push_err_with_help(
                    src,
                    errors,
                    p.name.span,
                    "E0041",
                    format!("duplicate definition of `{}`", p.name.value),
                    None,
                    Some("rename one of the definitions".into()),
                );
            }
            ctx.bind(&p.name.value, p.name.span);
        }
        if let Some(t) = &p.type_ann {
            check_type(t, known, src, errors);
        }
    }
}
