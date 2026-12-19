//! The lexical scope stack and program-item duplicate detection (`E0041`).

use std::collections::HashSet;

use prima_syntax::Span;
use prima_syntax::ast::Spanned;

use super::super::TypeError;
use super::super::error::push_err_with_help;
use super::super::imports::{ClassSummary, ModuleMap};
use super::root::{ROOT_NAMES, TYPE_NAMES};

/// One lexical scope: `name → binding span` plus a manual "used" set; the used set is reset by the
/// check walk until a binding is referenced.
struct Scope {
    binds: Vec<(String, Span)>,
    /// Statically known class types of local bindings (`let v = T { ... }`, annotations, `self`).
    types: std::collections::HashMap<String, String>,
    /// Program declarations (`fn`/`class`/`const`/math def) recorded in this scope, for same-scope
    /// duplicate detection (spec §16.2 `E0041`). Seeded builtins and `let` bindings are excluded.
    defs: HashSet<String>,
    used: HashSet<String>,
}

impl Scope {
    fn new() -> Scope {
        Scope {
            binds: Vec::new(),
            types: std::collections::HashMap::new(),
            defs: HashSet::new(),
            used: HashSet::new(),
        }
    }

    fn bind(&mut self, name: &str, span: Span) {
        // Recorded as a vector so the *most recent* binding of the same name wins for `mark_used`;
        // shadowing keeps the old binding visible for the unused-report at scope exit.
        if !self.binds.iter().any(|(n, _)| n == name) {
            self.binds.push((name.to_string(), span));
        }
    }

    /// Record a program definition in this scope, returning `false` when the name was already
    /// defined here (a same-scope duplicate, spec §16.2 `E0041`). Shadowing an outer scope is fine.
    fn bind_definition(&mut self, name: &str, span: Span) -> bool {
        if !self.defs.insert(name.to_string()) {
            return false;
        }
        self.bind(name, span);
        true
    }
}

/// Name-resolution context: a stack of scopes plus the function-depth counter (for `return`/`self`).
pub(super) struct NameCtx {
    scopes: Vec<Scope>,
    pub(super) fn_depth: usize,
    /// Inside a class body/method (structurally): `Self` type and `self` are allowed (spec §15.2).
    pub(super) in_method: usize,
    /// Name of the class whose member body is being checked (private member access allowed).
    pub(super) in_method_class: Vec<String>,
    /// Current module path of the file being checked (entry/root module is `""`).
    pub(super) current_module: String,
    /// Visible classes by bare or qualified name, for static member visibility checks (`E0032`).
    pub(super) classes: std::collections::HashMap<String, ClassSummary>,
    /// Imported module prefix → declared/public item names, for qualified-access checks (`E0032`).
    pub(super) modules: ModuleMap,
}

impl NameCtx {
    pub(super) fn new() -> NameCtx {
        let mut root = Scope::new();
        for &n in ROOT_NAMES.iter().chain(TYPE_NAMES.iter()) {
            root.bind(n, Span::new(0, 0));
        }
        NameCtx {
            scopes: vec![root],
            fn_depth: 0,
            in_method: 0,
            in_method_class: Vec::new(),
            current_module: String::new(),
            classes: std::collections::HashMap::new(),
            modules: ModuleMap::new(),
        }
    }

    pub(super) fn push_scope(&mut self) {
        self.scopes.push(Scope::new());
    }

    pub(super) fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub(super) fn bind(&mut self, name: &str, span: Span) {
        if let Some(s) = self.scopes.last_mut() {
            s.bind(name, span);
        }
    }

    /// Record the statically known class type of a local binding.
    pub(super) fn bind_type(&mut self, name: &str, ty: &str) {
        if let Some(s) = self.scopes.last_mut() {
            s.types.insert(name.to_string(), ty.to_string());
        }
    }

    /// Look up the statically known class type of a local binding along the scope chain.
    pub(super) fn lookup_type(&self, name: &str) -> Option<String> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.types.get(name).cloned())
    }

    /// Define a program item in the current scope; `false` means a same-scope duplicate.
    fn define(&mut self, name: &str, span: Span) -> bool {
        match self.scopes.last_mut() {
            Some(s) => s.bind_definition(name, span),
            None => true,
        }
    }

    pub(super) fn is_bound(&self, name: &str) -> bool {
        self.scopes
            .iter()
            .rev()
            .any(|s| s.binds.iter().any(|(n, _)| n == name))
    }

    pub(super) fn mark_used(&mut self, name: &str) {
        for s in self.scopes.iter_mut().rev() {
            if s.binds.iter().any(|(n, _)| n == name) {
                s.used.insert(name.to_string());
                return;
            }
        }
    }

    /// Every name visible from the current scope stack, used for `did you mean` suggestions on
    /// `E0040 undefined_name` (spec §16.4).
    pub(super) fn candidate_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.scopes {
            for (name, _) in &s.binds {
                if !out.contains(name) {
                    out.push(name.clone());
                }
            }
        }
        out
    }
}

/// Collect unused bindings surviving in every scope at the end of a walk, as `(name, span)` pairs.
pub(super) fn collect_unused(ctx: &NameCtx) -> Vec<(String, Span)> {
    let mut out = Vec::new();
    for s in &ctx.scopes {
        for (name, span) in &s.binds {
            // Seeded builtins/type names never participate in the unused check.
            if ROOT_NAMES.contains(&name.as_str()) || TYPE_NAMES.contains(&name.as_str()) {
                continue;
            }
            if !s.used.contains(name) {
                out.push((name.clone(), *span));
            }
        }
    }
    out
}

/// Report a same-scope duplicate definition (`E0041`) at the later definition's name span (spec §16.2).
pub(super) fn define_name(
    ctx: &mut NameCtx,
    src: &str,
    name: &Spanned<String>,
    errors: &mut Vec<TypeError>,
) {
    if !ctx.define(&name.value, name.span) {
        push_err_with_help(
            src,
            errors,
            name.span,
            "E0041",
            format!("duplicate definition of `{}`", name.value),
            None,
            Some("rename one of the definitions".into()),
        );
    }
}
