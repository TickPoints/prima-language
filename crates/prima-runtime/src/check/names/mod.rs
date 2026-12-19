//! Lexical scope & name-resolution checks (spec §16.2 / appendix C compile-time errors).
//!
//! A lightweight scope-stack walk over the AST that detects statically-decidable name errors
//! without evaluating: `E0040 undefined_name` (a single-segment variable path used outside its
//! scope), `E0041 duplicate_definition` (a `fn`/`class`/`const`/math def, parameter, field or method
//! repeated in the same scope), `E0052 unknown_type` (a `Type::User` name not in scope),
//! `E0062 self_outside_method` (`self` outside a method), `E0063 self_not_first` (`self` not the
//! first method parameter), `E0080 return_outside_fn` (a `return` outside any function/method body),
//! and `W0003 unused_binding` (`let`-bound names never referenced in a later expression).
//!
//! It is deliberately conservative: only *single-segment* path/symbol references in value position
//! are considered variable uses, and the pre-imported `core` builtins plus the primitive type names
//! are seeded into the root scope, so defined-elsewhere symbols are not misreported as undefined.

mod expr;
mod root;
mod scope;
mod stmt;
mod types;

use prima_syntax::SyntaxWarning;
use prima_syntax::ast::{ImportItem, ImportKind, Stmt};
use prima_syntax::parse;

use super::TypeError;
use super::imports::{ModuleExports, ModuleMap, class_summary, collect_exports_in};

use scope::{NameCtx, collect_unused};
use stmt::check_block;
use types::collect_known_types;

/// Run the name/scope checks over a whole parsed program, appending `TypeError`s and `W0003` warnings.
pub(crate) fn check_program_names(
    src: &str,
    program: &prima_syntax::ast::Program,
    modules: &ModuleMap,
    errors: &mut Vec<TypeError>,
    warnings: &mut Vec<SyntaxWarning>,
) {
    let mut ctx = NameCtx::new();
    ctx.modules = modules.clone();
    populate_classes(program, &mut ctx);
    // `from m import name` / `from m import *` bind names in the current scope (spec §15.3).
    // `prima check` resolves the module separately; here we only need the bound names so the
    // imported identifiers are not reported as `E0040`.
    for import in &program.imports {
        let ImportKind::From { path, items } = &import.kind else {
            continue;
        };
        let key: Vec<String> = path.iter().map(|s| s.value.clone()).collect();
        for item in items {
            match item {
                ImportItem::Name { name, alias } => {
                    let bound = alias.as_ref().unwrap_or(name);
                    ctx.bind(&bound.value, bound.span);
                }
                ImportItem::Star => {
                    let exports = modules.get(&key).cloned().or_else(|| {
                        let source = crate::stdlib::get_module_source(&key.join("::"))?;
                        let program = parse(source).ok()?;
                        Some(collect_exports_in(&program, &key.join("::")))
                    });
                    if let Some(exports) = exports {
                        for name in exports.public {
                            ctx.bind(&name, import.span);
                        }
                    }
                }
            }
        }
    }
    let known = collect_known_types(program);
    check_block(src, &program.stmts, &mut ctx, errors, &known);
    for (name, span) in collect_unused(&ctx) {
        warnings.push(SyntaxWarning {
            span,
            code: "W0003",
            message: format!("unused binding: `{name}`"),
        });
    }
}

/// Populate the visible class summaries: locally declared classes (bare names), classes reachable
/// through namespace imports (`mod::Class`), and `from`/star-imported public classes (bare names).
fn populate_classes(program: &prima_syntax::ast::Program, ctx: &mut NameCtx) {
    for stmt in &program.stmts {
        let inner = match stmt {
            Stmt::Pub { inner, .. } => inner.as_ref(),
            other => other,
        };
        if let Stmt::ClassDef { name, members, .. } = inner {
            ctx.classes.insert(
                name.value.clone(),
                class_summary(&ctx.current_module, members),
            );
        }
    }
    for import in &program.imports {
        let prefix: Vec<String> = match &import.kind {
            ImportKind::Namespace {
                alias: Some(alias), ..
            } => vec![alias.value.clone()],
            ImportKind::Namespace { path, .. } | ImportKind::From { path, .. } => {
                path.iter().map(|s| s.value.clone()).collect()
            }
        };
        let Some(exports) = modules_get(&prefix, ctx) else {
            continue;
        };
        match &import.kind {
            ImportKind::Namespace { .. } => {
                for (cname, summary) in &exports.classes {
                    let key = format!("{}::{cname}", prefix.join("::"));
                    ctx.classes.insert(key, summary.clone());
                }
            }
            ImportKind::From { items, .. } => {
                for item in items {
                    match item {
                        ImportItem::Star => {
                            for cname in &exports.public {
                                if let Some(summary) = exports.classes.get(cname) {
                                    ctx.classes.insert(cname.clone(), summary.clone());
                                }
                            }
                        }
                        ImportItem::Name { name, alias } => {
                            if exports.public.contains(&name.value)
                                && let Some(summary) = exports.classes.get(&name.value)
                            {
                                let bound = alias.as_ref().unwrap_or(name).value.clone();
                                ctx.classes.insert(bound, summary.clone());
                            }
                        }
                    }
                }
            }
        }
    }
}

fn modules_get(prefix: &[String], ctx: &NameCtx) -> Option<ModuleExports> {
    ctx.modules.get(prefix).cloned()
}
