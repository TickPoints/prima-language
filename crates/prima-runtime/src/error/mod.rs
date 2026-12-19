//! Runtime error taxonomy (spec §16): the [`RuntimeError`] enum, its diagnostic helpers, and the
//! structured payload families it carries.
//!
//! Payload families live in their own modules: [`Arity`] in `arity`, [`ValueProblem`] in `value`,
//! and the context/problem descriptions in `context`. Module-loading and I/O failures keep their
//! dedicated `module_load`/`io_failure` submodules.

use prima_core::Value;

mod arity;
mod context;
mod io_failure;
pub mod module_load;
mod value;

#[cfg(test)]
mod tests;

pub use arity::Arity;
pub use context::{BooleanContext, HashRole, IndexProblem, InternalProblem, LiteralKind};
pub use io_failure::IoFailure;
pub use module_load::{ModuleImportError, ModuleIoError, ModuleIoTarget};
pub use value::ValueProblem;

/// Runtime error (spec §16): structured categories so diagnostics can be classified by kind
/// (spec §16.3), carrying a human-readable message. The complete fields of the structured `Error`
/// enum (§16.1) are deferred to a later release.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RuntimeError {
    #[error("overflow: {0}")]
    Overflow(String),
    #[error("index out of bounds: {0}")]
    IndexOutOfBounds(String),
    #[error("undefined: {0}")]
    Undefined(String),
    #[error("domain error: {0}")]
    Domain(String),
    #[error("type error: {0}")]
    Type(String),
    #[error("collapse error: {0}")]
    Collapse(String),
    /// A call passed the wrong number of positional arguments.
    #[error("`{callable}` expects {expected}, got {got}")]
    Arity {
        callable: String,
        expected: Arity,
        got: usize,
    },
    /// A call omitted a positional argument.
    #[error("`{callable}` missing argument {position}")]
    MissingArgument { callable: String, position: usize },
    /// A method call omitted its receiver.
    #[error("`{callable}` missing receiver")]
    MissingReceiver { callable: String },
    /// An argument has the wrong type or shape.
    #[error("`{callable}` argument {position} must be {expected}, got {got}")]
    ArgumentType {
        callable: String,
        position: usize,
        expected: &'static str,
        got: Box<String>,
    },
    /// A method receiver has the wrong type.
    #[error("`{callable}` expects {expected} receiver, got {got}")]
    ReceiverType {
        callable: String,
        expected: &'static str,
        got: Box<String>,
    },
    /// A library function rejected a concrete value (spec §18).
    #[error("`{callable}` {problem}")]
    InvalidValue {
        callable: String,
        problem: Box<ValueProblem>,
    },
    /// A builtin must be invoked through its dedicated call form.
    #[error("`{callable}` must be called directly")]
    NotDirectlyCallable { callable: String },
    /// A backend computation failed.
    #[error("`{operation}` failed: {detail}")]
    ComputationFailed { operation: String, detail: String },
    /// An I/O operation outside module loading failed (`R0007`).
    #[error(transparent)]
    Io(#[from] IoFailure),
    #[error("underflow: {0}")]
    Underflow(String),
    #[error("dimension mismatch: {0}")]
    DimensionMismatch(String),
    #[error("import error: {0}")]
    RuntimeImport(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("empty collection: {0}")]
    EmptyCollection(String),
    /// A compile-time diagnostic surfaced through evaluation (spec §16.4).
    #[error("{message}")]
    CompileDiagnostic { code: &'static str, message: String },
    #[error("unknown variable `{name}`")]
    UnknownVariable { name: String },
    #[error("unknown function `{name}`")]
    UnknownFunction { name: String },
    #[error("unknown class `{name}`")]
    UnknownClass { name: String },
    #[error("unknown class instance")]
    UnknownClassInstance,
    #[error("unknown method `{name}` on `{class}`")]
    UnknownMethod { name: String, class: String },
    #[error("unknown `{class}` method `{name}`")]
    UnknownNativeMethod { class: String, name: String },
    #[error("field `{field}` is uninitialized")]
    UninitializedField { field: String },
    #[error("`{subject}` methods are unavailable: the standard library is not initialized")]
    NotInitialized { subject: String },
    #[error("unknown associated function `{class}::{name}`")]
    UnknownAssociatedFunction { class: String, name: String },
    #[error("`{class}` has no field `{name}`")]
    UnknownField { class: String, name: String },
    #[error("unknown JIT function handle `{id}`")]
    UnknownJitFunction { id: u32 },
    #[error("unknown VM entry `{name}`")]
    UnknownVmEntry { name: String },
    #[error("unknown collapse function `{name}`")]
    UnknownCollapseFunction { name: String },
    #[error("unknown numeric method `{name}`")]
    UnknownNumericMethod { name: String },
    #[error("unregistered `@builtin` method `{target}`")]
    UnregisteredBuiltin { target: String },
    #[error("{role} must be a hashable value")]
    Unhashable { role: HashRole },
    #[error("{context}")]
    ExpectedBoolean { context: BooleanContext },
    #[error("unknown config key `{key}`")]
    UnknownConfigKey { key: String },
    #[error("unknown `{key}` value `{value}`")]
    UnknownConfigValue { key: String, value: String },
    #[error("config `{key}` expects a bool")]
    ConfigExpectedBool { key: String },
    #[error("config `{key}` expects an integer 0..={max}")]
    ConfigExpectedInteger { key: String, max: u8 },
    #[error("config `{key}` expects an integer")]
    ConfigExpectedIntegerUnbounded { key: String },
    #[error("config `{key}` expects an enum value")]
    ConfigExpectedEnum { key: String },
    #[error("invalid value for `undefined_handling`")]
    InvalidUndefinedHandling,
    #[error("unknown `opt_level` value `{value}` (expected O0..=O3)")]
    UnknownOptLevel { value: String },
    #[error("interrupted")]
    Interrupted,
    #[error("division by zero")]
    DivisionByZero,
    #[error("modulo by zero")]
    ModuloByZero,
    #[error("cannot compare these numbers")]
    UncomparableNumbers,
    #[error("{problem}")]
    InvalidIndex { problem: IndexProblem },
    #[error("{feature} is not supported yet")]
    UnsupportedFeature { feature: &'static str },
    #[error("implicit broadcast is disabled (`broadcast := false`); use `@.`")]
    BroadcastDisabled,
    #[error("`self` outside of a method")]
    SelfOutsideMethod,
    #[error("private method `{name}` cannot be called")]
    PrivateMethod { name: String },
    #[error("method `{name}` of `{class}` is `pub(mod)` and not accessible from this module")]
    ModuleOnlyMethod { name: String, class: String },
    #[error("`{class}::{member}` is a method; call it on an instance")]
    MethodNeedsInstance { class: String, member: String },
    #[error(
        "`{member}` on `{class}` is an associated function; call it as `{class}::{member}(...)`"
    )]
    AssociatedFunctionCalled { class: String, member: String },
    #[error("method requires a `self` receiver")]
    MissingSelfReceiver,
    #[error("{what} {detail}")]
    LimitExceeded { what: &'static str, detail: String },
    #[error("invalid {kind} literal")]
    InvalidLiteral { kind: LiteralKind },
    #[error("no `{operation}` overload registered for `{operand}`")]
    NoOverload { operation: String, operand: String },
    #[error("{problem}")]
    Internal { problem: InternalProblem },
    #[error("missing dict key")]
    MissingKey,
    #[error("cannot call method `{name}` on {got}")]
    NotMethodReceiver { name: String, got: String },
    /// A user-defined error surfaced through `unwrap`/`expect` (spec §16.1 `Custom`).
    #[error("{message}")]
    CustomError { message: String },
    /// A module-load I/O failure (`R0007`) that retains its cause (spec appendix C.2).
    #[error(transparent)]
    ModuleIo(Box<ModuleIoError>),
    /// A module-resolution or parse failure (`R0008`, spec appendix C.2).
    #[error(transparent)]
    ModuleImport(Box<ModuleImportError>),
    /// Internal `?` propagation (spec §16.3): carries the value the enclosing function must return
    /// (`Err(..)`/`None`). Caught at function-call boundaries and never rendered as a diagnostic.
    #[error("propagated `?` value")]
    Propagate(Box<Value>),
    /// Wraps an error with the source span of the statement/expression being evaluated,
    /// so diagnostics can point at the offending location (spec §16.4).
    #[error("{error}")]
    Located {
        span: prima_syntax::Span,
        error: Box<RuntimeError>,
    },
    /// Wraps an error with diagnostic notes (spec §16.4): failed method calls attach the method
    /// signature/definition/`///` doc as a note plus an optional `did you mean` help. The notes are
    /// collected by `notes()`/`help()`; the CLI renders them under the primary message.
    #[error("{error}")]
    WithNotes {
        notes: Vec<String>,
        help: Option<String>,
        error: Box<RuntimeError>,
    },
}

impl From<ModuleIoError> for RuntimeError {
    fn from(error: ModuleIoError) -> Self {
        Self::ModuleIo(Box::new(error))
    }
}

impl From<ModuleImportError> for RuntimeError {
    fn from(error: ModuleImportError) -> Self {
        Self::ModuleImport(Box::new(error))
    }
}

impl RuntimeError {
    /// Build an [`RuntimeError::ArgumentType`] with a boxed type name (keeps the error compact).
    pub fn argument_type(
        callable: String,
        position: usize,
        expected: &'static str,
        got: String,
    ) -> RuntimeError {
        RuntimeError::ArgumentType {
            callable,
            position,
            expected,
            got: Box::new(got),
        }
    }

    /// Build a [`RuntimeError::ReceiverType`] with a boxed type name (keeps the error compact).
    pub fn receiver_type(callable: String, expected: &'static str, got: String) -> RuntimeError {
        RuntimeError::ReceiverType {
            callable,
            expected,
            got: Box::new(got),
        }
    }

    /// Build an [`RuntimeError::InvalidValue`] with a boxed problem (keeps the error compact).
    pub fn invalid(callable: String, problem: ValueProblem) -> RuntimeError {
        RuntimeError::InvalidValue {
            callable,
            problem: Box::new(problem),
        }
    }

    /// Error category name, used to classify diagnostics (spec §16.3).
    pub fn kind(&self) -> &'static str {
        match self {
            RuntimeError::Overflow(_) => "Overflow",
            RuntimeError::IndexOutOfBounds(_) => "IndexOutOfBounds",
            RuntimeError::Undefined(_) => "Undefined",
            RuntimeError::Domain(_) => "Domain",
            RuntimeError::Type(_) => "Type",
            RuntimeError::Collapse(_) => "Collapse",
            RuntimeError::Arity { .. } => "Arity",
            RuntimeError::MissingArgument { .. } => "MissingArgument",
            RuntimeError::MissingReceiver { .. } => "MissingReceiver",
            RuntimeError::ArgumentType { .. } => "ArgumentType",
            RuntimeError::ReceiverType { .. } => "ReceiverType",
            RuntimeError::InvalidValue { .. } => "InvalidValue",
            RuntimeError::NotDirectlyCallable { .. } => "NotDirectlyCallable",
            RuntimeError::ComputationFailed { .. } => "ComputationFailed",
            RuntimeError::Io(_) => "Io",
            RuntimeError::Underflow(_) => "Underflow",
            RuntimeError::DimensionMismatch(_) => "DimensionMismatch",
            RuntimeError::RuntimeImport(_) => "RuntimeImport",
            RuntimeError::NotFound(_) => "NotFound",
            RuntimeError::EmptyCollection(_) => "EmptyCollection",
            RuntimeError::CompileDiagnostic { .. } => "CompileDiagnostic",
            RuntimeError::UnknownVariable { .. } => "UnknownVariable",
            RuntimeError::UnknownFunction { .. } => "UnknownFunction",
            RuntimeError::UnknownClass { .. } => "UnknownClass",
            RuntimeError::UnknownClassInstance => "UnknownClassInstance",
            RuntimeError::UnknownMethod { .. } => "UnknownMethod",
            RuntimeError::UnknownNativeMethod { .. } => "UnknownNativeMethod",
            RuntimeError::UninitializedField { .. } => "UninitializedField",
            RuntimeError::NotInitialized { .. } => "NotInitialized",
            RuntimeError::UnknownAssociatedFunction { .. } => "UnknownAssociatedFunction",
            RuntimeError::UnknownField { .. } => "UnknownField",
            RuntimeError::UnknownJitFunction { .. } => "UnknownJitFunction",
            RuntimeError::UnknownVmEntry { .. } => "UnknownVmEntry",
            RuntimeError::UnknownCollapseFunction { .. } => "UnknownCollapseFunction",
            RuntimeError::UnknownNumericMethod { .. } => "UnknownNumericMethod",
            RuntimeError::UnregisteredBuiltin { .. } => "UnregisteredBuiltin",
            RuntimeError::Unhashable { .. } => "Unhashable",
            RuntimeError::ExpectedBoolean { .. } => "ExpectedBoolean",
            RuntimeError::UnknownConfigKey { .. } => "UnknownConfigKey",
            RuntimeError::UnknownConfigValue { .. } => "UnknownConfigValue",
            RuntimeError::UnknownOptLevel { .. } => "UnknownOptLevel",
            RuntimeError::ConfigExpectedBool { .. } => "ConfigExpectedBool",
            RuntimeError::ConfigExpectedInteger { .. } => "ConfigExpectedInteger",
            RuntimeError::ConfigExpectedIntegerUnbounded { .. } => "ConfigExpectedIntegerUnbounded",
            RuntimeError::ConfigExpectedEnum { .. } => "ConfigExpectedEnum",
            RuntimeError::InvalidUndefinedHandling => "InvalidUndefinedHandling",
            RuntimeError::Interrupted => "Interrupted",
            RuntimeError::DivisionByZero => "DivisionByZero",
            RuntimeError::ModuloByZero => "ModuloByZero",
            RuntimeError::UncomparableNumbers => "UncomparableNumbers",
            RuntimeError::InvalidIndex { .. } => "InvalidIndex",
            RuntimeError::UnsupportedFeature { .. } => "UnsupportedFeature",
            RuntimeError::BroadcastDisabled => "BroadcastDisabled",
            RuntimeError::SelfOutsideMethod => "SelfOutsideMethod",
            RuntimeError::PrivateMethod { .. } => "PrivateMethod",
            RuntimeError::ModuleOnlyMethod { .. } => "ModuleOnlyMethod",
            RuntimeError::MethodNeedsInstance { .. } => "MethodNeedsInstance",
            RuntimeError::AssociatedFunctionCalled { .. } => "AssociatedFunctionCalled",
            RuntimeError::MissingSelfReceiver => "MissingSelfReceiver",
            RuntimeError::LimitExceeded { .. } => "LimitExceeded",
            RuntimeError::InvalidLiteral { .. } => "InvalidLiteral",
            RuntimeError::NoOverload { .. } => "NoOverload",
            RuntimeError::Internal { .. } => "Internal",
            RuntimeError::MissingKey => "MissingKey",
            RuntimeError::NotMethodReceiver { .. } => "NotMethodReceiver",
            RuntimeError::CustomError { .. } => "CustomError",
            RuntimeError::ModuleIo(_) => "ModuleIo",
            RuntimeError::ModuleImport(_) => "ModuleImport",
            RuntimeError::Propagate(_) => "Propagate",
            RuntimeError::Located { error, .. } => error.kind(),
            RuntimeError::WithNotes { error, .. } => error.kind(),
        }
    }

    /// The spec appendix C.2 runtime error code (spec §16.4). Concrete categories map to their
    /// `R####` code; compile diagnostics carry their `E####` code; wrappers delegate to the error
    /// they enclose.
    pub fn code(&self) -> &'static str {
        match self {
            RuntimeError::Overflow(_) => "R0001",
            RuntimeError::IndexOutOfBounds(_) => "R0003",
            RuntimeError::Undefined(_) => "R0006",
            RuntimeError::Domain(_) => "R0005",
            RuntimeError::Type(_) => "R0009",
            RuntimeError::Collapse(_) => "R0010",
            RuntimeError::Arity { .. }
            | RuntimeError::MissingArgument { .. }
            | RuntimeError::MissingReceiver { .. } => "R0011",
            RuntimeError::ArgumentType { .. } | RuntimeError::ReceiverType { .. } => "R0009",
            RuntimeError::InvalidValue { problem, .. } => match problem.as_ref() {
                ValueProblem::Empty { .. } => "R0014",
                ValueProblem::UnequalLengths { .. } | ValueProblem::NotRectangular { .. } => {
                    "R0004"
                }
                ValueProblem::InvalidRange { .. } => "R0003",
                ValueProblem::ExceedsLimit { .. } => "R0011",
                _ => "R0005",
            },
            RuntimeError::NotDirectlyCallable { .. } | RuntimeError::ComputationFailed { .. } => {
                "R0011"
            }
            RuntimeError::Io(_) => "R0007",
            RuntimeError::Underflow(_) => "R0002",
            RuntimeError::DimensionMismatch(_) => "R0004",
            RuntimeError::RuntimeImport(_) => "R0008",
            RuntimeError::NotFound(_) => "R0013",
            RuntimeError::EmptyCollection(_) => "R0014",
            RuntimeError::CompileDiagnostic { code, .. } => code,
            RuntimeError::UnknownVariable { .. }
            | RuntimeError::UnknownFunction { .. }
            | RuntimeError::UnknownClass { .. }
            | RuntimeError::UnknownClassInstance
            | RuntimeError::UnknownMethod { .. }
            | RuntimeError::UnknownNativeMethod { .. }
            | RuntimeError::UnknownAssociatedFunction { .. }
            | RuntimeError::UnknownField { .. }
            | RuntimeError::UnknownJitFunction { .. }
            | RuntimeError::UnknownVmEntry { .. }
            | RuntimeError::UnknownCollapseFunction { .. }
            | RuntimeError::UnknownNumericMethod { .. }
            | RuntimeError::UnregisteredBuiltin { .. }
            | RuntimeError::UnknownConfigKey { .. }
            | RuntimeError::UnknownConfigValue { .. }
            | RuntimeError::ConfigExpectedBool { .. }
            | RuntimeError::ConfigExpectedInteger { .. }
            | RuntimeError::ConfigExpectedIntegerUnbounded { .. }
            | RuntimeError::ConfigExpectedEnum { .. }
            | RuntimeError::InvalidUndefinedHandling
            | RuntimeError::Interrupted
            | RuntimeError::UnsupportedFeature { .. }
            | RuntimeError::BroadcastDisabled
            | RuntimeError::MethodNeedsInstance { .. }
            | RuntimeError::AssociatedFunctionCalled { .. }
            | RuntimeError::MissingSelfReceiver
            | RuntimeError::LimitExceeded { .. }
            | RuntimeError::InvalidLiteral { .. }
            | RuntimeError::UninitializedField { .. }
            | RuntimeError::NotInitialized { .. }
            | RuntimeError::UnknownOptLevel { .. }
            | RuntimeError::Internal { .. } => "R0011",
            RuntimeError::SelfOutsideMethod => "E0062",
            RuntimeError::PrivateMethod { .. } | RuntimeError::ModuleOnlyMethod { .. } => "E0032",
            RuntimeError::MissingKey => "R0012",
            RuntimeError::CustomError { .. } => "R0011",
            RuntimeError::NotMethodReceiver { .. } => "R0009",
            RuntimeError::Unhashable { .. }
            | RuntimeError::ExpectedBoolean { .. }
            | RuntimeError::UncomparableNumbers
            | RuntimeError::NoOverload { .. } => "R0009",
            RuntimeError::DivisionByZero | RuntimeError::ModuloByZero => "R0005",
            RuntimeError::InvalidIndex { problem } => match problem {
                IndexProblem::OutOfRange { .. } => "R0003",
                _ => "R0009",
            },
            RuntimeError::ModuleIo(_) => "R0007",
            RuntimeError::ModuleImport(_) => "R0008",
            RuntimeError::Propagate(_) => "R0011",
            RuntimeError::Located { error, .. } => error.code(),
            RuntimeError::WithNotes { error, .. } => error.code(),
        }
    }

    /// Wrap this error with a `= help:` suggestion (spec §16.4), keeping any notes already attached.
    pub fn with_help(self, help: impl Into<String>) -> RuntimeError {
        RuntimeError::WithNotes {
            notes: Vec::new(),
            help: Some(help.into()),
            error: Box::new(self),
        }
    }

    /// Wrap this error with a `= note:` line (spec §16.4).
    pub fn with_note(self, note: impl Into<String>) -> RuntimeError {
        RuntimeError::WithNotes {
            notes: vec![note.into()],
            help: None,
            error: Box::new(self),
        }
    }

    /// The source span attached to this error, if any (spec §16.4). Delegates through wrapper
    /// variants so the deepest/most precise span wins.
    pub fn location(&self) -> Option<prima_syntax::Span> {
        match self {
            RuntimeError::Located { span, .. } => Some(*span),
            RuntimeError::WithNotes { error, .. } => error.location(),
            _ => None,
        }
    }

    /// All diagnostic notes attached along the wrapper chain (spec §16.4), outermost first.
    /// The primary error message is *not* part of the notes; the CLI renders it separately.
    pub fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_notes(&mut out);
        out
    }

    /// The `did you mean` help attached along the wrapper chain (spec §16.4); the outermost
    /// suggestion wins when several errors are nested.
    pub fn help(&self) -> Option<String> {
        let mut out = None;
        self.collect_help(&mut out);
        out
    }

    fn collect_notes(&self, out: &mut Vec<String>) {
        match self {
            RuntimeError::Located { error, .. } => error.collect_notes(out),
            RuntimeError::WithNotes { notes, error, .. } => {
                out.extend(notes.iter().cloned());
                error.collect_notes(out);
            }
            _ => {}
        }
    }

    fn collect_help(&self, out: &mut Option<String>) {
        match self {
            RuntimeError::Located { error, .. } => error.collect_help(out),
            RuntimeError::WithNotes { help, error, .. } => {
                if out.is_none() {
                    *out = help.clone();
                }
                error.collect_help(out);
            }
            _ => {}
        }
    }
}

/// Attach a source span to an error unless it already carries one (keep the deepest/most precise).
pub(crate) fn attach_span(e: RuntimeError, span: prima_syntax::Span) -> RuntimeError {
    match e {
        // `?` propagation is non-local control flow, not a diagnostic: keep it unwrapped so the
        // call boundary can recognise it after passing through nested expressions.
        RuntimeError::Located { .. } | RuntimeError::Propagate(_) => e,
        other => RuntimeError::Located {
            span,
            error: Box::new(other),
        },
    }
}

/// Catch an internal `?` propagation at a function boundary (spec §16.3): the carried value is the
/// result of the enclosing `Result`/`Option`-returning function.
pub(crate) fn catch_propagate(result: Result<Value, RuntimeError>) -> Result<Value, RuntimeError> {
    match result {
        Err(RuntimeError::Propagate(value)) => Ok(*value),
        other => other,
    }
}

/// Build a typed runtime type error (`R0009`) for shape/type checks without a more specific
/// structured variant.
pub(crate) fn type_err<T>(message: impl Into<String>) -> Result<T, RuntimeError> {
    Err(RuntimeError::Type(message.into()))
}
