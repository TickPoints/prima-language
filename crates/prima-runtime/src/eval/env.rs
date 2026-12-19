//! Evaluation environment and function values (spec §11/§12.2/§15.2/§19.2).
//!
//! This module owns the value/function/module namespaces of one environment scope, the shared
//! parent-chain handle `EnvRef`, the runtime `Function` values, and the per-MFn hot-path JIT state.
//! It is a leaf of the evaluator: `Evaluator` (in `super::super`) is referenced only through the
//! `NativeCall` type alias, so this module carries no interpreter state.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rustc_hash::FxHashMap;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Arc, OnceLock};

use prima_core::Value;
use prima_syntax::ast::{Block, Param, Type};

use crate::builtins::Builtin;
use crate::error::RuntimeError;

/// A Rust-hosted standard-library function registered by `prima-stdlib` (spec §18): called with the
/// evaluator (for access to pool/symbols/output) and the already-evaluated arguments.
pub type NativeCall = fn(&mut super::Evaluator, &[Value]) -> Result<Value, RuntimeError>;

/// Default call count before an MFn body is JIT-compiled (spec §19.2); `@jit` functions skip the countdown.
pub const JIT_CALL_THRESHOLD: u64 = 100;

/// Per-`fn` compiled bytecode cache (spec §19.5): the body is compiled at most once per function
/// definition; a compile failure (body outside the compiled subset) is cached as `None` so it is
/// never retried. Shared by every clone of the function (mirrors the JIT `HotState`). `Rc` because
/// evaluation (and therefore compilation) is single-threaded per environment. The cache holds the
/// whole single-entry [`crate::vm::op::Program`] (chunk + dispatch table), so a recursive call
/// re-enters the VM without rebuilding either.
pub type VmChunkCache = Rc<OnceLock<Option<Rc<crate::vm::op::Program>>>>;

/// Per-`fn` whole-function JIT cache (spec §19.2): the body is lowered and compiled at most once
/// per function definition; a failure (outside the numeric subset, or cranelift unavailable) is
/// cached as `None` so it is never retried. `Rc` because compilation is single-threaded per
/// environment and shared across every clone of the function.
pub type JitFnCache = Rc<OnceLock<Option<Arc<prima_jit::CompiledFunction>>>>;

/// Per-MFn hot-path state (spec §19.2): a monotonic call counter and the compiled artifact, guarded by a
/// `OnceLock` so the body is compiled at most once per `Function::User` instance. Compilation failure is
/// cached as `None` so a non-numeric body is never retried.
pub struct HotState {
    /// `@jit` annotation: compile on the first numeric call regardless of count.
    pub force: bool,
    pub(crate) calls: AtomicU64,
    pub(crate) compiled: OnceLock<Option<Arc<prima_jit::CompiledScalar>>>,
}

impl HotState {
    pub fn new(force: bool) -> HotState {
        HotState {
            force,
            calls: AtomicU64::new(0),
            compiled: OnceLock::new(),
        }
    }
}

/// Function value (spec §11): builtins, pure math functions (MFn/closures), host functions (`fn`),
/// and a small set of native host functions (`get`, plus the Rust-hosted stdlib `Native`). Closures
/// carry their defining environment. `parallel` (v2.1, spec §17.1) marks `@parallel` MFn: their bodies
/// must be self-contained (parameters + builtin symbols only), so a broadcast call can be split across rayon threads.
#[derive(Clone)]
pub enum Function {
    Builtin(Builtin),
    User {
        params: Vec<Param>,
        body: Expr,
        /// Defining module path, restored as the active module while the body executes.
        module: String,
        env: EnvRef,
        parallel: bool,
        /// Hot-path JIT state (spec §19.2): `@jit` forces compilation; otherwise it compiles after
        /// `JIT_CALL_THRESHOLD` numeric calls. Shared by every cloned copy of the function.
        hot: Arc<HotState>,
    },
    Host {
        params: Vec<Param>,
        ret: Option<Type>,
        body: Block,
        /// Defining module path, restored as the active module while the body executes.
        module: String,
        env: EnvRef,
        /// Bytecode VM chunk cache (spec §19.5), shared by every clone of the function.
        vm: VmChunkCache,
        /// Whole-function JIT cache (spec §19.2), shared by every clone of the function.
        jit: JitFnCache,
    },
    /// `get(array, index) -> Option<Number>`: safe array access returning `None` out of range (spec §11.3).
    NativeGet,
    /// A Rust-hosted stdlib function (spec §18); see [`NativeCall`].
    Native {
        name: &'static str,
        call: NativeCall,
    },
    /// A `@builtin(ON)` layered function (spec §18.4): carries a `.pra` fallback body plus an
    /// optional Rust implementation. The native path is used when `opt_level >= level` and the Rust
    /// implementation is registered; otherwise the `.pra` body is evaluated. The `.pra` body is the
    /// sole observable-semantics source (spec §18.4).
    Layered {
        params: Vec<Param>,
        ret: Option<Type>,
        body: Block,
        /// Defining module path, restored as the active module while the body executes.
        module: String,
        env: EnvRef,
        native: Option<NativeCall>,
        level: u8,
    },
}

// `Function::User`/`Host`/`Layered` carry `EnvRef` (an `Rc`), so `Function` is not `Send`/`Sync`.
// The stdlib registry wraps items in `SyncItem`; `NativeCall` is a plain `fn` pointer, which is `Send`.

impl Function {
    pub fn is_pure(&self) -> bool {
        match self {
            Function::Builtin(b) => b.is_pure(),
            // MFn/closures are pure math; `fn` may have side effects (spec §11.2) and does not participate in implicit broadcast.
            Function::User { .. } => true,
            Function::Host { .. } => false,
            // `get` returns an `Option`, which broadcast would misinterpret; keep it out of the elementwise path.
            Function::NativeGet => false,
            // Native stdlib functions (matrix/vector ops, sys/time/num) never participate in implicit broadcast.
            Function::Native { .. } => false,
            // A layered function may be a host body with side effects; keep it out of the elementwise path.
            Function::Layered { .. } => false,
        }
    }
}

use prima_syntax::ast::Expr;

/// Module namespace item (spec §15.2): a public function, value, or class exported by a module.
#[derive(Clone)]
pub enum NamespaceItem {
    Func(Function),
    Val(Value),
    Class(crate::class::ClassDef),
}

/// Shared handle for an evaluation environment: an `Rc<RefCell>` shared chain makes block-scope shadowing (spec §12.2)
/// and cross-scope assignment (updating outer variables inside `while`/`for` bodies) both work.
pub type EnvRef = Rc<RefCell<Env>>;

/// Evaluation environment: dual value/function namespaces plus a module namespace plus a shared parent-environment chain.
#[derive(Clone, Default)]
pub struct Env {
    // The value/function namespaces are the interpreter's hottest lookups (every non-local name
    // read and every call). `FxHashMap` (short-string hash) avoids SipHash's cost for these keys.
    pub(crate) values: FxHashMap<String, Value>,
    pub(crate) funcs: FxHashMap<String, Rc<Function>>,
    pub(crate) modules: HashMap<String, HashMap<String, NamespaceItem>>,
    /// Module namespace alias/path → canonical module key, used to resolve visibility metadata.
    pub(crate) module_paths: HashMap<String, String>,
    /// Classes in scope (locally defined, `from ... import`-bound, or builtin), for bare-name
    /// `resolve_class` with visibility (spec §15.2).
    pub(crate) classes: HashMap<String, crate::class::ClassDef>,
    pub(crate) parent: Option<EnvRef>,
}

/// Process-wide function-definition epoch (spec §12.2): bumped by every [`Env::set_func`], so
/// per-call-site resolved-callee caches in the bytecode VM (spec §19.5) can detect redefinitions
/// and re-resolve (user code may shadow a core builtin at any time).
pub(crate) static FUNC_EPOCH: AtomicU64 = AtomicU64::new(0);

/// The current function-definition epoch (see [`FUNC_EPOCH`]).
pub(crate) fn func_epoch() -> u64 {
    FUNC_EPOCH.load(AtomicOrdering::Relaxed)
}

impl Env {
    /// Root environment: pre-imports the common builtins of `core` (spec §15.5) plus `get` (spec §11.3).
    pub fn new() -> Env {
        let mut env = Env::default();
        for name in crate::eval::CORE_BUILTIN_NAMES {
            if let Some(b) = Builtin::from_name(name) {
                env.set_func(name, Function::Builtin(b));
            }
        }
        env.set_func("get", Function::NativeGet);
        env
    }

    /// Wrap into a shared handle (root environment).
    pub fn into_ref(self) -> EnvRef {
        Rc::new(RefCell::new(self))
    }

    /// Create a child scope: empty local tables plus a shared parent handle.
    pub(crate) fn child(parent: &EnvRef) -> EnvRef {
        Rc::new(RefCell::new(Env {
            values: FxHashMap::default(),
            funcs: FxHashMap::default(),
            modules: HashMap::new(),
            module_paths: HashMap::new(),
            classes: HashMap::new(),
            parent: Some(Rc::clone(parent)),
        }))
    }

    pub fn get_value(&self, name: &str) -> Option<Value> {
        if let Some(v) = self.values.get(name) {
            return Some(v.clone());
        }
        self.parent
            .as_ref()
            .and_then(|p| p.borrow().get_value(name))
    }

    pub(crate) fn set_value(&mut self, name: &str, v: Value) {
        self.values.insert(name.to_string(), v);
    }

    /// Update an existing binding in place (along the shared chain, spec §12.2 shadowing); return `false` if undefined.
    pub(crate) fn set_existing(&mut self, name: &str, v: Value) -> bool {
        if self.values.contains_key(name) {
            self.values.insert(name.to_string(), v);
            return true;
        }
        if let Some(p) = &self.parent {
            return p.borrow_mut().set_existing(name, v);
        }
        false
    }

    /// Apply `f` to an existing binding's value in place, along the shared chain (spec §12.2).
    /// Used by the collection hot paths (`A[i] = v`, mutating `Array` methods): the binding's
    /// buffer is mutated in place (copy-on-write when its handle is aliased, spec §11.3), so no
    /// whole-array clone + write-back is needed. Returns `false` if the binding is undefined.
    pub(crate) fn update_value(&mut self, name: &str, f: impl FnOnce(&mut Value)) -> bool {
        if let Some(v) = self.values.get_mut(name) {
            f(v);
            return true;
        }
        if let Some(p) = &self.parent {
            return p.borrow_mut().update_value(name, f);
        }
        false
    }

    /// Resolve a function by name, returning the shared `Rc` handle (a clone bumps the reference
    /// count; the function body is never deep-copied, spec §12.2).
    pub(crate) fn get_func(&self, name: &str) -> Option<Rc<Function>> {
        if let Some(f) = self.funcs.get(name) {
            return Some(Rc::clone(f));
        }
        self.parent.as_ref().and_then(|p| p.borrow().get_func(name))
    }

    pub(crate) fn set_func(&mut self, name: &str, f: Function) {
        FUNC_EPOCH.fetch_add(1, AtomicOrdering::Relaxed);
        self.funcs.insert(name.to_string(), Rc::new(f));
    }

    /// Register a module namespace (key is the module path or alias, spec §15.1). Returns `true` if it already existed.
    pub(crate) fn set_module(&mut self, name: &str, items: HashMap<String, NamespaceItem>) -> bool {
        self.modules.insert(name.to_string(), items).is_some()
    }

    /// Record the canonical module key behind a namespace name/alias.
    pub(crate) fn set_module_path(&mut self, ns: &str, key: &str) {
        self.module_paths.insert(ns.to_string(), key.to_string());
    }

    /// Canonical module key for a namespace name/alias along the scope chain.
    pub(crate) fn module_path(&self, ns: &str) -> Option<String> {
        if let Some(k) = self.module_paths.get(ns) {
            return Some(k.clone());
        }
        self.parent
            .as_ref()
            .and_then(|p| p.borrow().module_path(ns))
    }

    /// Resolve `module::item` (spec §15.2 qualified access).
    pub(crate) fn lookup_module_item(&self, ns_key: &str, item: &str) -> Option<NamespaceItem> {
        if let Some(m) = self.modules.get(ns_key)
            && let Some(it) = m.get(item)
        {
            return Some(it.clone());
        }
        self.parent
            .as_ref()
            .and_then(|p| p.borrow().lookup_module_item(ns_key, item))
    }

    /// Bind a class visible by bare name in this scope (spec §15.2).
    pub(crate) fn set_class(&mut self, name: &str, def: crate::class::ClassDef) {
        self.classes.insert(name.to_string(), def);
    }

    /// Look up a bare class name along the scope chain.
    pub(crate) fn get_class(&self, name: &str) -> Option<crate::class::ClassDef> {
        if let Some(def) = self.classes.get(name) {
            return Some(def.clone());
        }
        self.parent
            .as_ref()
            .and_then(|p| p.borrow().get_class(name))
    }

    pub(crate) fn bind_item(&mut self, name: &str, item: NamespaceItem) {
        match item {
            NamespaceItem::Func(f) => self.set_func(name, f),
            NamespaceItem::Val(v) => self.set_value(name, v),
            // Classes live in the evaluator's class registry; `bind_imports` registers them there directly.
            NamespaceItem::Class(_) => {}
        }
    }

    /// Every binding name visible from this scope (functions, values, module aliases) along the
    /// parent chain, used for `did you mean` suggestions on unknown-name runtime errors (spec §16.4).
    pub(crate) fn visible_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        self.collect_names(&mut names);
        names
    }

    fn collect_names(&self, out: &mut Vec<String>) {
        out.extend(self.funcs.keys().cloned());
        out.extend(self.values.keys().cloned());
        out.extend(self.modules.keys().cloned());
        if let Some(p) = &self.parent {
            p.borrow().collect_names(out);
        }
    }
}

/// The broadcast backend a builtin-class method dispatches through (spec §18.1): read-only collection
/// and `Char`/`Tuple` backends, receiver write-back via `mutate_*` (spec §11.3/§11.6), or the collapse
/// family (`collapse::call`, spec §9) for `Number`/`Option`/`Result`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum BuiltinBackend {
    Array,
    Dict,
    Set,
    MutateArray,
    MutateDict,
    MutateSet,
    Char,
    Tuple,
    Collapse,
    CollapseNumber,
}
