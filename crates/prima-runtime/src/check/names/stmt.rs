//! Statement, block, and pattern-binding walks over the AST.

use std::collections::HashSet;

use prima_syntax::ast::{ClassMemberKind, Param, Pattern, Stmt};

use super::super::TypeError;
use super::super::error::push_err_with_help;
use super::expr::check_expr;
use super::scope::{NameCtx, define_name};
use super::types::check_type_ctx;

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
                check_type_ctx(t, known, src, errors, pat_span(pat), ctx.in_method > 0);
            }
            check_expr(src, value, ctx, errors, known);
            // Track the bound class type for member visibility checks.
            if let Pattern::Binding(name) = pat
                && let Some(cls) = type_ann
                    .as_ref()
                    .and_then(type_class_name)
                    .or_else(|| expr_class_name(value))
            {
                ctx.bind_type(&name.value, &cls);
            }
            bind_pattern(pat, ctx);
        }
        Stmt::Const {
            name,
            type_ann,
            value,
            ..
        } => {
            check_type_ctx(type_ann, known, src, errors, name.span, ctx.in_method > 0);
            check_expr(src, value, ctx, errors, known);
            if let Some(cls) = type_class_name(type_ann).or_else(|| expr_class_name(value)) {
                ctx.bind_type(&name.value, &cls);
            }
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
                check_type_ctx(t, known, src, errors, name.span, ctx.in_method > 0);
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
                check_type_ctx(t, known, src, errors, name.span, ctx.in_method > 0);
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
                        check_type_ctx(ty, known, src, errors, fname.span, true);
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
                        ctx.in_method += 1;
                        ctx.in_method_class.push(name.value.clone());
                        if let Some(t) = ret {
                            check_type_ctx(t, known, src, errors, mname.span, true);
                        }
                        ctx.push_scope();
                        ctx.fn_depth += 1;
                        ctx.bind("self", mname.span);
                        ctx.bind_type("self", &name.value);
                        bind_params(params, ctx, src, errors, known);
                        if let Some(b) = body {
                            check_block(src, &b.stmts, ctx, errors, known);
                        }
                        ctx.fn_depth -= 1;
                        ctx.pop_scope();
                        ctx.in_method_class.pop();
                        ctx.in_method -= 1;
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
        Stmt::Pub { inner, .. } => check_stmt(src, inner, ctx, errors, known),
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
            if let Some(t) = &p.type_ann
                && let Some(cls) = type_class_name(t)
            {
                ctx.bind_type(&p.name.value, &cls);
            }
        }
        if let Some(t) = &p.type_ann {
            check_type_ctx(t, known, src, errors, p.name.span, ctx.in_method > 0);
        }
    }
}

fn pat_span(pat: &Pattern) -> prima_syntax::Span {
    match pat {
        Pattern::Binding(n) => n.span,
        Pattern::Wildcard(s) => *s,
        Pattern::Literal(_) => prima_syntax::Span::new(0, 0),
        Pattern::Tuple(_, _)
        | Pattern::Array(_, _)
        | Pattern::Struct { .. }
        | Pattern::Variant { .. }
        | Pattern::Range { .. }
        | Pattern::Or(_)
        | Pattern::Group(_) => {
            // Best-effort: use the first binding span inside nested patterns.
            pattern_first_span(pat).unwrap_or(prima_syntax::Span::new(0, 0))
        }
    }
}

fn pattern_first_span(pat: &Pattern) -> Option<prima_syntax::Span> {
    match pat {
        Pattern::Binding(n) => Some(n.span),
        Pattern::Tuple(ps, _) | Pattern::Array(ps, _) | Pattern::Or(ps) => {
            ps.iter().find_map(pattern_first_span)
        }
        Pattern::Struct { name, .. } => Some(name.span),
        Pattern::Variant { span, .. } => Some(*span),
        Pattern::Group(inner) => pattern_first_span(inner),
        Pattern::Wildcard(s) => Some(*s),
        _ => None,
    }
}

/// The class named by a type annotation (`Type::User("Vec2")` -> `"Vec2"`).
fn type_class_name(t: &prima_syntax::ast::Type) -> Option<String> {
    match t {
        prima_syntax::ast::Type::User(sp) => Some(sp.value.clone()),
        _ => None,
    }
}

/// The class name of an expression whose type is syntactically evident: struct literals and
/// associated calls (`T::new(...)` / `mod::T::new(...)`).
pub(super) fn expr_class_name(e: &prima_syntax::ast::Expr) -> Option<String> {
    use prima_syntax::ast::ExprKind;
    match &e.kind {
        ExprKind::StructLiteral { name, .. } => Some(name.value.clone()),
        ExprKind::Call { callee, .. } => {
            if let ExprKind::Path { segments } = &callee.kind
                && segments.len() >= 2
            {
                let last = &segments[segments.len() - 1].value;
                // `T::new(...)` / `mod::T::new(...)`: the qualifier is the class path. `Self::x`
                // inside a method is handled by the receiver-type lookup for `self`.
                let _ = last;
                let class_segs = &segments[..segments.len() - 1];
                Some(
                    class_segs
                        .iter()
                        .map(|s| s.value.as_str())
                        .collect::<Vec<_>>()
                        .join("::"),
                )
            } else {
                None
            }
        }
        _ => None,
    }
}
