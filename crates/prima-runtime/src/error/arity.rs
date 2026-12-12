/// How many positional arguments a callable accepts, used by [`RuntimeError::Arity`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arity {
    Exact(usize),
    AtLeast(usize),
    /// A small closed set of accepted counts, e.g. `1` or `2`.
    OneOf(&'static [usize]),
}

impl std::fmt::Display for Arity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Exact(n) => write!(f, "{n} argument(s)"),
            Self::AtLeast(n) => write!(f, "at least {n} argument(s)"),
            Self::OneOf(options) => {
                let parts: Vec<String> = options.iter().map(usize::to_string).collect();
                write!(f, "{} argument(s)", parts.join(" or "))
            }
        }
    }
}
