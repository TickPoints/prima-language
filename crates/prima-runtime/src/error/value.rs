/// A concrete reason a value is not acceptable to a library function (spec §18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueProblem {
    MustBePositive,
    MustBeNonNegative,
    MustBeFinite,
    MustBeNonZero,
    /// A numeric value below an inclusive minimum.
    BelowMinimum {
        what: &'static str,
        minimum: i64,
        got: i64,
    },
    /// A numeric value above an inclusive maximum.
    AboveMaximum {
        what: &'static str,
        maximum: i64,
        got: i64,
    },
    /// An option or format outside the supported set.
    Unsupported {
        got: String,
        supported: &'static str,
    },
    /// A computed size above a technical limit.
    ExceedsLimit {
        value: String,
        limit: String,
    },
    /// An empty collection where at least one element is required.
    Empty {
        what: &'static str,
    },
    /// A numeric series without any finite element.
    NoFinite {
        what: &'static str,
    },
    /// Paired arrays that must have the same length.
    UnequalLengths {
        left: &'static str,
        right: &'static str,
        first: usize,
        second: usize,
    },
    /// A nested grid with rows of differing widths.
    NotRectangular {
        row: usize,
        got: usize,
        expected: usize,
    },
    /// A half-open range whose bounds are inconsistent.
    InvalidRange {
        what: &'static str,
        start: usize,
        end: usize,
        length: usize,
    },
}

impl std::fmt::Display for ValueProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MustBePositive => f.write_str("must be positive"),
            Self::MustBeNonNegative => f.write_str("must be non-negative"),
            Self::MustBeFinite => f.write_str("must be finite"),
            Self::MustBeNonZero => f.write_str("must be non-zero"),
            Self::BelowMinimum { what, minimum, got } => {
                write!(f, "{what} must be at least {minimum} (got {got})")
            }
            Self::AboveMaximum { what, maximum, got } => {
                write!(f, "{what} must be at most {maximum} (got {got})")
            }
            Self::Unsupported { got, supported } => {
                write!(f, "unsupported `{got}`; supported: {supported}")
            }
            Self::ExceedsLimit { value, limit } => {
                write!(f, "{value} exceeds the {limit} limit")
            }
            Self::Empty { what } => write!(f, "{what} must not be empty"),
            Self::NoFinite { what } => {
                write!(f, "{what} must contain at least one finite number")
            }
            Self::UnequalLengths {
                left,
                right,
                first,
                second,
            } => write!(
                f,
                "{left} and {right} must have equal length ({first} vs {second})"
            ),
            Self::NotRectangular { row, got, expected } => write!(
                f,
                "grid must be rectangular: row {row} has {got} columns, expected {expected}"
            ),
            Self::InvalidRange {
                what,
                start,
                end,
                length,
            } => write!(f, "invalid {what} range {start}..{end} (length {length})"),
        }
    }
}
