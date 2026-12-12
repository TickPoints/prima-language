use std::fmt;

/// Inexact real (spec §6.1). `NaN`/`Inf` are allowed to exist only in this layer (spec §6.2),
/// and only arise from explicit collapse; they never enter the symbolic layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Real {
    F32(f32),
    F64(f64),
}

impl std::hash::Hash for Real {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Real::F32(f) => f.to_bits().hash(state),
            Real::F64(f) => f.to_bits().hash(state),
        }
    }
}

impl fmt::Display for Real {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Real::F32(v) => write!(f, "{v}"),
            Real::F64(v) => write!(f, "{v}"),
        }
    }
}
