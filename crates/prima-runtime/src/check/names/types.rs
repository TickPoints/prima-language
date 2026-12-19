//! Collection of visible type names and validation of type annotations (`E0052`).

use std::collections::HashSet;

use prima_syntax::ast::{ClassMemberKind, ImportKind, Program, Spanned, Stmt, Type};
use prima_syntax::parse;

use prima_core::suggest::did_you_mean_help;

use super::super::TypeError;
use super::super::error::push_err_with_help;
use super::root::TYPE_NAMES;

/// Collect the type names visible to `check_type` (spec §16.2 `E0052`): the primitive `TYPE_NAMES`,
/// every `class` declared in the program, and — for each embedded stdlib module the program imports
/// — its class names plus any `Type::User` names appearing in its signatures. This mirrors
/// `check/signature.rs::build_signature_table`.
pub(super) fn collect_known_types(program: &Program) -> HashSet<String> {
    let mut known: HashSet<String> = TYPE_NAMES.iter().map(|s| (*s).to_string()).collect();
    for stmt in &program.stmts {
        collect_program_classes(stmt, &mut known);
    }
    for imp in &program.imports {
        let segments: Vec<String> = match &imp.kind {
            ImportKind::Namespace { path, .. } | ImportKind::From { path, .. } => {
                path.iter().map(|s| s.value.clone()).collect()
            }
        };
        let module_key = segments.join("::");
        let Some(src) = crate::stdlib::get_module_source(&module_key) else {
            continue;
        };
        // Embedded sources are ours and known-good; a parse failure just yields no type names.
        let Ok(parsed) = parse(src) else { continue };
        for stmt in &parsed.stmts {
            collect_module_type_names(stmt, &mut known);
        }
    }
    known
}

/// Collect the `class` names declared by the program (nested under `pub`), spec §16.2.
fn collect_program_classes(stmt: &Stmt, known: &mut HashSet<String>) {
    match stmt {
        Stmt::ClassDef { name, .. } => {
            known.insert(name.value.clone());
        }
        Stmt::Pub { inner, .. } => collect_program_classes(inner, known),
        _ => {}
    }
}

/// Collect the `class` names and every `Type::User` name appearing in an embedded module's
/// signatures/members (spec §18.4), so imported stdlib types are not reported as unknown.
fn collect_module_type_names(stmt: &Stmt, known: &mut HashSet<String>) {
    match stmt {
        Stmt::Pub { inner, .. } => collect_module_type_names(inner, known),
        Stmt::FnDef {
            name, params, ret, ..
        }
        | Stmt::MathDef {
            name, params, ret, ..
        } => {
            add_qualified_type_names(name, known);
            for p in params {
                if let Some(t) = &p.type_ann {
                    add_user_type_names(t, known);
                }
            }
            if let Some(t) = ret {
                add_user_type_names(t, known);
            }
        }
        Stmt::ClassDef { name, members, .. } => {
            known.insert(name.value.clone());
            for m in members {
                match &m.kind {
                    ClassMemberKind::Field { ty, .. } => add_user_type_names(ty, known),
                    ClassMemberKind::Method { params, ret, .. } => {
                        for p in params {
                            if let Some(t) = &p.type_ann {
                                add_user_type_names(t, known);
                            }
                        }
                        if let Some(t) = ret {
                            add_user_type_names(t, known);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// Add the qualifier of a `::`-joined declaration name (`Matrix::zeros` → `Matrix`,
/// `Duration::from_secs` → `Duration`) as a known type, so stdlib associated types are not `E0052`.
fn add_qualified_type_names(name: &Spanned<String>, known: &mut HashSet<String>) {
    if let Some((qualifier, _)) = name.value.split_once("::") {
        known.insert(qualifier.to_string());
    }
}

/// Insert every `Type::User` name reachable in a type into the known set.
fn add_user_type_names(t: &Type, known: &mut HashSet<String>) {
    match t {
        Type::User(sp) => {
            known.insert(sp.value.clone());
        }
        Type::Array(inner) | Type::Matrix(inner) | Type::Option(inner) => {
            add_user_type_names(inner, known);
        }
        Type::Tuple(ts) => {
            for x in ts {
                add_user_type_names(x, known);
            }
        }
        Type::Result(a, b) => {
            add_user_type_names(a, known);
            add_user_type_names(b, known);
        }
        Type::Fn { params, ret } | Type::MFn { params, ret } => {
            for p in params {
                add_user_type_names(p, known);
            }
            add_user_type_names(ret, known);
        }
        _ => {}
    }
}

/// Validate a type annotation (spec §16.2 `E0052`): recursively descend collection/function type
/// forms and report any `Type::User` name that is not in the known set. Module-qualified names
/// (`c_api::int`, appendix B.6) cannot be resolved here and are treated as known — a false positive
/// is worse than a missed check.
pub(super) fn check_type(
    t: &Type,
    known: &HashSet<String>,
    src: &str,
    errors: &mut Vec<TypeError>,
) {
    match t {
        Type::User(sp) => {
            if sp.value.contains("::") || known.contains(&sp.value) {
                return;
            }
            let help = did_you_mean_help(&sp.value, known.iter());
            push_err_with_help(
                src,
                errors,
                sp.span,
                "E0052",
                format!("unknown type `{}`", sp.value),
                None,
                help,
            );
        }
        Type::Array(inner) | Type::Matrix(inner) | Type::Option(inner) => {
            check_type(inner, known, src, errors);
        }
        Type::Tuple(ts) => {
            for x in ts {
                check_type(x, known, src, errors);
            }
        }
        Type::Result(a, b) => {
            check_type(a, known, src, errors);
            check_type(b, known, src, errors);
        }
        Type::Fn { params, ret } | Type::MFn { params, ret } => {
            for p in params {
                check_type(p, known, src, errors);
            }
            check_type(ret, known, src, errors);
        }
        _ => {}
    }
}

/// Check a type annotation, reporting `E0062` when `Self` is used outside a class body/method
/// (spec §4.5/§15.2, appendix C `E0062 self_outside_method`).
pub(super) fn check_type_ctx(
    t: &Type,
    known: &HashSet<String>,
    src: &str,
    errors: &mut Vec<TypeError>,
    span: prima_syntax::Span,
    self_allowed: bool,
) {
    if !self_allowed && type_has_self(t) {
        push_err_with_help(
            src,
            errors,
            span,
            "E0062",
            "`Self` outside a class method".into(),
            None,
            Some("`Self` names the enclosing class and is only available inside a `class`".into()),
        );
        return;
    }
    check_type(t, known, src, errors);
}

fn type_has_self(t: &Type) -> bool {
    match t {
        Type::SelfType => true,
        Type::Array(inner) | Type::Matrix(inner) | Type::Option(inner) => type_has_self(inner),
        Type::Tuple(ts) => ts.iter().any(type_has_self),
        Type::Result(a, b) => type_has_self(a) || type_has_self(b),
        Type::Fn { params, ret } | Type::MFn { params, ret } => {
            params.iter().any(type_has_self) || type_has_self(ret)
        }
        _ => false,
    }
}
