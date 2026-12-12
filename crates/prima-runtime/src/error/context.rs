/// The role a value plays when it must be hashable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashRole {
    DictKey,
    SetElement,
    MembershipKey,
    MembershipElement,
}

impl std::fmt::Display for HashRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::DictKey => "dict key",
            Self::SetElement => "set element",
            Self::MembershipKey => "membership key",
            Self::MembershipElement => "membership element",
        })
    }
}

/// Which boolean-valued position received a non-boolean value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanContext {
    Condition,
    Not,
    LogicalOperands,
}

impl std::fmt::Display for BooleanContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Condition => "condition must be a boolean",
            Self::Not => "`!` requires a boolean",
            Self::LogicalOperands => "`&&`/`||` require boolean operands",
        })
    }
}

/// An index/slice operand or assignment target that cannot be used (spec §11.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexProblem {
    NotInteger { what: &'static str },
    Negative { what: &'static str },
    OutOfRange { start: i64, end: i64, length: usize },
    NotAnArray { got: String },
    SliceRhsNotArray,
    NotIndexable { got: String },
    NotAssignable { got: String },
}

impl std::fmt::Display for IndexProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInteger { what } => write!(f, "{what} must be an integer"),
            Self::Negative { what } => write!(f, "{what} must be non-negative"),
            Self::OutOfRange { start, end, length } => {
                write!(f, "invalid slice range {start}..{end} (length {length})")
            }
            Self::NotAnArray { got } => {
                write!(f, "assignment target must be an array or dict, got {got}")
            }
            Self::SliceRhsNotArray => {
                f.write_str("slice assignment right-hand side must be an array")
            }
            Self::NotIndexable { got } => write!(f, "cannot index {got}"),
            Self::NotAssignable { got } => write!(f, "cannot index-assign {got}"),
        }
    }
}

/// Which literal spelling failed to parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiteralKind {
    Integer,
    Hex,
    Binary,
    Float,
}

impl std::fmt::Display for LiteralKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Integer => "integer",
            Self::Hex => "hex",
            Self::Binary => "binary",
            Self::Float => "float",
        })
    }
}

/// An internal invariant violation (never a user mistake).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InternalProblem {
    EmbeddedModuleParse {
        module: String,
    },
    ArcCountNotInteger,
    ArcMissingField {
        field: String,
    },
    BindingChanged,
    /// A method declaration has no body and no registered implementation.
    UnregisteredBuiltin,
    Panic {
        export: String,
        message: String,
    },
}

impl std::fmt::Display for InternalProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmbeddedModuleParse { module } => {
                write!(
                    f,
                    "internal error: embedded `{module}` module does not parse"
                )
            }
            Self::ArcCountNotInteger => f.write_str("`Arc` count is not an integer"),
            Self::ArcMissingField { field } => {
                write!(f, "`Arc` instance has no `{field}` field")
            }
            Self::BindingChanged => {
                f.write_str("binding changed kind during a mutating method call")
            }
            Self::UnregisteredBuiltin => f.write_str("unregistered `@builtin` method"),
            Self::Panic { export, message } => {
                write!(f, "internal panic in export `{export}`: {message}")
            }
        }
    }
}
