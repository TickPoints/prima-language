//! Expression descent: variable references, qualified module access, and structural children.

use std::collections::HashSet;

use prima_syntax::ast::{
    ComprehensionClause, Expr, ExprKind, FStringPart, IndexItem, Spanned, Visibility,
};

use prima_core::suggest::did_you_mean_help;

use super::super::TypeError;
use super::super::error::push_err_with_help;
use super::scope::NameCtx;
use super::stmt::{bind_params, bind_pattern};

/// Check an expression tree for name/`self`/`return` issues.
pub(super) fn check_expr(
    src: &str,
    e: &Expr,
    ctx: &mut NameCtx,
    errors: &mut Vec<TypeError>,
    known: &HashSet<String>,
) {
    match &e.kind {
        // A single-segment path is a variable reference. An unbound name in value position is a
        // free symbolic variable (`grad(x^2 + y^2)`), which the evaluator turns into a symbol, so
        // it is not an error; unknown *functions* are still `E0040` in call position.
        prima_syntax::ast::ExprKind::Path { segments } if segments.len() == 1 => {
            let name = segments[0].value.as_str();
            if ctx.is_bound(name) {
                ctx.mark_used(name);
            }
        }
        // A multi-segment path may be a qualified module item (`module::item`): check it against
        // the imported module's public set (`E0032` private / `E0040` missing).
        prima_syntax::ast::ExprKind::Path { segments } if segments.len() > 1 => {
            // The leading segment may be a class or module name (`Point::new`); count it as used so
            // the unused-binding warning does not fire on valid associated calls.
            ctx.mark_used(&segments[0].value);
            check_qualified_access(src, segments, ctx, errors);
        }
        // `\pi`-style symbol literals are symbolic values by construction, never undefined names.
        prima_syntax::ast::ExprKind::Symbol(_) => {}
        prima_syntax::ast::ExprKind::Self_ => {
            if ctx.in_method == 0 {
                push_err_with_help(
                    src,
                    errors,
                    e.span,
                    "E0062",
                    "`self` outside a method".into(),
                    None,
                    Some("`self` is only available inside a class method".into()),
                );
            }
        }
        _ => check_expr_children(src, e, ctx, errors, known),
    }
}
/// Check a qualified path `prefix::item` against the imported module's public items (spec §15.2).
///
/// Only exact one-level access is checked (`import m; m::item`): a deeper path may traverse a
/// nested module that the root file did not import, which this single-file checker cannot resolve.
fn check_qualified_access(
    src: &str,
    segments: &[Spanned<String>],
    ctx: &NameCtx,
    errors: &mut Vec<TypeError>,
) {
    let Some((prefix, exports)) = ctx.modules.iter().find(|(prefix, _)| {
        segments.len() == prefix.len() + 1
            && segments
                .iter()
                .take(prefix.len())
                .map(|s| &s.value)
                .eq(prefix.iter())
    }) else {
        return;
    };
    let item = &segments[prefix.len()];
    if exports.public.contains(&item.value) {
        return;
    }
    let module = prefix.join("::");
    if exports.all.contains(&item.value) {
        push_err_with_help(
            src,
            errors,
            item.span,
            "E0032",
            format!("`{}` is private in module `{module}`", item.value),
            None,
            Some(format!(
                "mark `{}` as `pub` in `{module}` to access it",
                item.value
            )),
        );
    } else {
        let help = did_you_mean_help(&item.value, exports.public.iter().chain(exports.all.iter()));
        push_err_with_help(
            src,
            errors,
            item.span,
            "E0040",
            format!("module `{module}` has no item `{}`", item.value),
            None,
            help,
        );
    }
}
/// Descend the structural children of an expression for further name checks. Multi-segment paths
/// (`a::b`) and callable callees are treated as module/constructor references and not as variables.
fn check_expr_children(
    src: &str,
    e: &Expr,
    ctx: &mut NameCtx,
    errors: &mut Vec<TypeError>,
    known: &HashSet<String>,
) {
    use prima_syntax::ast::ExprKind;
    match &e.kind {
        ExprKind::Path { .. } | ExprKind::Symbol(_) | ExprKind::Literal(_) | ExprKind::Self_ => {}
        ExprKind::FString(parts) => {
            for p in parts {
                if let FStringPart::Interp { expr, .. } = p {
                    check_expr(src, expr, ctx, errors, known);
                }
            }
        }
        ExprKind::Call { callee, args } => {
            // Call position requires a callable: an unbound bare name is `E0040`, unlike a free
            // symbolic variable in value position.
            if let ExprKind::Path { segments } = &callee.kind
                && segments.len() == 1
                && !ctx.is_bound(&segments[0].value)
            {
                let name = &segments[0].value;
                let help = did_you_mean_help(name, ctx.candidate_names());
                push_err_with_help(
                    src,
                    errors,
                    callee.span,
                    "E0040",
                    format!("undefined function `{name}`"),
                    None,
                    help,
                );
            } else {
                check_expr(src, callee, ctx, errors, known);
                if let ExprKind::Path { segments } = &callee.kind
                    && segments.len() >= 2
                {
                    let class_key = segments[..segments.len() - 1]
                        .iter()
                        .map(|s| s.value.as_str())
                        .collect::<Vec<_>>()
                        .join("::");
                    let member = &segments[segments.len() - 1];
                    check_member_visibility(
                        src,
                        errors,
                        ctx,
                        &class_key,
                        &member.value,
                        member.span,
                        MemberKind::Associated,
                    );
                }
            }
            for a in args {
                check_expr(src, a, ctx, errors, known);
            }
        }
        ExprKind::MethodCall {
            receiver,
            name,
            args,
        } => {
            check_expr(src, receiver, ctx, errors, known);
            if let Some(class_key) = expr_class(receiver, ctx) {
                check_member_visibility(
                    src,
                    errors,
                    ctx,
                    &class_key,
                    &name.value,
                    name.span,
                    MemberKind::Method,
                );
            }
            for a in args {
                check_expr(src, a, ctx, errors, known);
            }
        }
        ExprKind::Field { receiver, name } => {
            check_expr(src, receiver, ctx, errors, known);
            if let Some(class_key) = expr_class(receiver, ctx) {
                check_member_visibility(
                    src,
                    errors,
                    ctx,
                    &class_key,
                    &name.value,
                    name.span,
                    MemberKind::Field,
                );
            }
        }
        ExprKind::StructLiteral { name, fields, base } => {
            for f in fields {
                check_member_visibility(
                    src,
                    errors,
                    ctx,
                    &name.value,
                    &f.name.value,
                    f.name.span,
                    MemberKind::Field,
                );
                if let Some(v) = &f.value {
                    check_expr(src, v, ctx, errors, known);
                }
            }
            if let Some(b) = base {
                check_expr(src, b, ctx, errors, known);
            }
        }
        ExprKind::Index { base, index } => {
            check_expr(src, base, ctx, errors, known);
            for it in &index.items {
                match it {
                    IndexItem::Elem(e) => check_expr(src, e, ctx, errors, known),
                    IndexItem::Slice { start, end } => {
                        if let Some(s) = start {
                            check_expr(src, s, ctx, errors, known);
                        }
                        if let Some(s) = end {
                            check_expr(src, s, ctx, errors, known);
                        }
                    }
                }
            }
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            check_expr(src, lhs, ctx, errors, known);
            check_expr(src, rhs, ctx, errors, known);
        }
        ExprKind::Unary { operand, .. } | ExprKind::Try(operand) => {
            check_expr(src, operand, ctx, errors, known)
        }
        ExprKind::Array(items) | ExprKind::Tuple(items) | ExprKind::Set(items) => {
            for i in items {
                check_expr(src, i, ctx, errors, known);
            }
        }
        ExprKind::Dict(entries) => {
            for (k, v) in entries {
                check_expr(src, k, ctx, errors, known);
                check_expr(src, v, ctx, errors, known);
            }
        }
        ExprKind::KeyValue { key, value } => {
            check_expr(src, key, ctx, errors, known);
            check_expr(src, value, ctx, errors, known);
        }
        ExprKind::Comprehension {
            output, clauses, ..
        } => {
            ctx.push_scope();
            check_expr(src, output, ctx, errors, known);
            for c in clauses {
                match c {
                    ComprehensionClause::For { var, iter } => {
                        check_expr(src, iter, ctx, errors, known);
                        ctx.bind(&var.value, var.span);
                    }
                    ComprehensionClause::If { cond } => {
                        check_expr(src, cond, ctx, errors, known);
                    }
                }
            }
            ctx.pop_scope();
        }
        ExprKind::Lambda { params, body } => {
            ctx.push_scope();
            bind_params(params, ctx, src, errors, known);
            check_expr(src, body, ctx, errors, known);
            ctx.pop_scope();
        }
        ExprKind::Match { scrutinee, arms } => {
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
        ExprKind::Custom(items) => {
            for (p, v) in items {
                check_expr(src, p, ctx, errors, known);
                check_expr(src, v, ctx, errors, known);
            }
        }
    }
}

/// Which kind of class member is being accessed, for visibility diagnostics.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MemberKind {
    Field,
    Method,
    Associated,
}

/// Statically evident class of an expression (`v` of bound class type, `self`, struct literal,
/// or an associated call `T::new(...)`).
fn expr_class(e: &Expr, ctx: &NameCtx) -> Option<String> {
    match &e.kind {
        ExprKind::Path { segments } if segments.len() == 1 => ctx.lookup_type(&segments[0].value),
        ExprKind::Self_ => ctx.in_method_class.last().cloned(),
        ExprKind::StructLiteral { name, .. } => Some(name.value.clone()),
        ExprKind::Call { callee, .. } => {
            if let ExprKind::Path { segments } = &callee.kind
                && segments.len() >= 2
            {
                let key = segments[..segments.len() - 1]
                    .iter()
                    .map(|s| s.value.as_str())
                    .collect::<Vec<_>>()
                    .join("::");
                if key == "Self" {
                    return ctx.in_method_class.last().cloned();
                }
                Some(key)
            } else {
                None
            }
        }
        ExprKind::MethodCall { receiver, .. } => {
            // Chained methods on a user class usually return `Self` for fluent APIs; leave unknown
            // to runtime checks rather than guessing.
            let _ = receiver;
            None
        }
        _ => None,
    }
}

fn check_member_visibility(
    src: &str,
    errors: &mut Vec<TypeError>,
    ctx: &NameCtx,
    class_key: &str,
    member: &str,
    span: prima_syntax::Span,
    kind: MemberKind,
) {
    let Some(summary) = ctx.classes.get(class_key) else {
        return;
    };
    let vis = match kind {
        MemberKind::Field => summary.fields.get(member).copied(),
        MemberKind::Method | MemberKind::Associated => summary.methods.get(member).map(|m| m.vis),
    };
    let Some(vis) = vis else { return };
    if vis == Visibility::Public {
        return;
    }
    let class_simple = class_key.rsplit("::").next().unwrap_or(class_key);
    let allowed = match vis {
        Visibility::Public => true,
        Visibility::Module => summary.module == ctx.current_module,
        Visibility::Private => ctx
            .in_method_class
            .last()
            .is_some_and(|c| c == class_simple),
    };
    if allowed {
        return;
    }
    let what = match kind {
        MemberKind::Field => format!("field `{member}` of `{class_simple}`"),
        MemberKind::Method | MemberKind::Associated => {
            format!("`{member}` of `{class_simple}`")
        }
    };
    let detail = if vis == Visibility::Module {
        format!("{what} is `pub(mod)` and not accessible from this module")
    } else {
        format!("{what} is private")
    };
    let help = match kind {
        MemberKind::Field => format!("mark `{member}` as `pub` in `{class_simple}` to access it"),
        _ => format!("mark `{member}` as `pub` in `{class_simple}` to call it"),
    };
    push_err_with_help(src, errors, span, "E0032", detail, None, Some(help));
}
