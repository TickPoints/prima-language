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
use prima_syntax::ast::{ImportItem, ImportKind};
use prima_syntax::parse;

use super::TypeError;
use super::imports::ModuleMap;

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
                        Some(super::imports::collect_exports(&program))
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
