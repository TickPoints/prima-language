//! Numeric tower (spec §6.1): the [`Number`] enum, the inexact [`Real`] layer, the boxed
//! [`Complex`] payload, and the promotion/conversion/arithmetic helpers.
//!
//! Submodules: `real` (inexact layer), `complex` (boxed payload), `promote` (implicit promotion,
//! spec §6.4), `convert` (exact/range-checked conversions and rounding), `arith` (the arithmetic
//! operators) and `pow` (exponentiation and the remaining unary operations).

mod arith;
mod complex;
mod convert;
mod pow;
mod promote;
mod real;

#[cfg(test)]
mod tests;

pub use self::complex::Complex;
pub use self::promote::promote;
pub use self::real::Real;

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};

use self::promote::normalize;

/// Numeric tower (spec §6.1): the exact layer `Integer`/`Rational`/`Complex`, the inexact layer `Real`,
/// and the fixed-width collapsed layer (`I8`…`U128`/`Isize`/`Usize`/`BigFloat`) that maps 1:1 to Rust
/// primitives. Collapsed types exist **only after explicit collapse** and do not participate in implicit
/// promotion; they are normalized to the exact/`Real` layer before any arithmetic (spec §6.1).
/// The exact layer stays exact by default; a `Real` infects the result to inexact (spec §6.4 promotion rules).
#[derive(Debug, Clone)]
pub enum Number {
    /// Boxed to keep the enum small on the interpreter/VM hot path (see `Small` below).
    Integer(Box<BigInt>),
    /// Inlined small integer (spec §6.1 exact layer): semantically identical to `Integer`,
    /// kept as an `i64` to avoid heap allocation in hot interpreter loops. Every operation
    /// must treat `Small(v)` and `Integer(BigInt::from(v))` as the same value.
    Small(i64),
    /// Boxed to keep the enum small on the interpreter/VM hot path (see `Small` above).
    Rational(Box<BigRational>),
    Real(Real),
    /// Boxed as a unit to keep `Number` at 16 bytes; see [`Complex`].
    Complex(Box<Complex>),
    // —— fixed-width collapsed layer (spec §6.1, maps 1:1 to Rust primitives) ——
    // `I128`/`U128` are boxed: their 16-byte alignment would otherwise grow this enum to 32
    // bytes; they only exist after explicit collapse, so the allocation is off the hot path.
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    I128(Box<i128>),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    U128(Box<u128>),
    Isize(isize),
    Usize(usize),
    BigFloat(f64),
}

// Size guard (spec §6.1 interpreter/VM hot path): `Number` is copied/pushed on every numeric
// operation, so it must stay 16 bytes. The largest variant is `Real` (16 bytes, whose spare
// discriminants host the `Number` tag); `Complex` is boxed for exactly this reason. If a future
// change grows a variant, this fails the build instead of silently bloating the hot path.
const _: () = assert!(std::mem::size_of::<Number>() == 16);

/// Manual equality: `Small(v)` and `Integer(BigInt::from(v))` compare equal (same semantic
/// value, spec §6.1); all other variants keep the derived cross-variant-rejecting semantics
/// (including `NaN != NaN` for the float layers).
impl PartialEq for Number {
    fn eq(&self, other: &Number) -> bool {
        use Number::*;
        match (self, other) {
            (Small(a), Integer(b)) | (Integer(b), Small(a)) => BigInt::from(*a) == **b,
            _ => match (self, other) {
                (Small(a), Small(b)) => a == b,
                (Integer(a), Integer(b)) => a == b,
                (Rational(a), Rational(b)) => a == b,
                (Real(a), Real(b)) => a == b,
                (Complex(a), Complex(b)) => a == b,
                (I8(a), I8(b)) => a == b,
                (I16(a), I16(b)) => a == b,
                (I32(a), I32(b)) => a == b,
                (I64(a), I64(b)) => a == b,
                (I128(a), I128(b)) => a == b,
                (U8(a), U8(b)) => a == b,
                (U16(a), U16(b)) => a == b,
                (U32(a), U32(b)) => a == b,
                (U64(a), U64(b)) => a == b,
                (U128(a), U128(b)) => a == b,
                (Isize(a), Isize(b)) => a == b,
                (Usize(a), Usize(b)) => a == b,
                (BigFloat(a), BigFloat(b)) => a == b,
                _ => false,
            },
        }
    }
}

impl Number {
    pub fn complex(re: i64, im: i64) -> Number {
        Number::Complex(Box::new(Complex {
            re: Number::from(re),
            im: Number::from(im),
        }))
    }

    pub fn is_complex(&self) -> bool {
        matches!(self, Number::Complex(_))
    }

    /// Build a complex from already-typed real/imaginary parts (spec §6.1); see [`Number::complex`]
    /// for the `i64` convenience form. Centralizes the boxed-`Complex` construction.
    pub fn from_complex(re: Number, im: Number) -> Number {
        Number::Complex(Box::new(Complex { re, im }))
    }

    /// The real/imaginary parts of a complex value, or `None` for every other variant.
    pub fn as_complex_parts(&self) -> Option<(&Number, &Number)> {
        match self {
            Number::Complex(c) => Some((&c.re, &c.im)),
            _ => None,
        }
    }

    pub fn is_zero(&self) -> bool {
        match self {
            Number::Small(v) => *v == 0,
            Number::Integer(i) => i.is_zero(),
            Number::Rational(r) => r.is_zero(),
            Number::Real(Real::F32(f)) => *f == 0.0,
            Number::Real(Real::F64(f)) => *f == 0.0,
            Number::Complex(c) => c.re.is_zero() && c.im.is_zero(),
            other => normalize(other.clone()).is_zero(),
        }
    }

    pub fn is_one(&self) -> bool {
        match self {
            Number::Small(v) => *v == 1,
            Number::Integer(i) => **i == BigInt::from(1),
            Number::Rational(r) => **r == BigRational::new(BigInt::from(1), BigInt::from(1)),
            Number::Real(Real::F32(f)) => *f == 1.0,
            Number::Real(Real::F64(f)) => *f == 1.0,
            Number::Complex(_) => false,
            other => normalize(other.clone()).is_one(),
        }
    }
}

/// Narrow a `BigInt` to `Small` when it fits `i64`; otherwise keep it as `Integer` (spec §6.1).
pub(super) fn big_to_number(b: BigInt) -> Number {
    match b.to_i64() {
        Some(v) => Number::Small(v),
        None => Number::Integer(Box::new(b)),
    }
}

impl Number {
    /// Build a `Number` from a `BigInt`, narrowing to the inlined `Small` representation when the
    /// value fits `i64` (spec §6.1 exact layer). Integer literals and parsed integers must go
    /// through this so hot loops never see a heap-allocated `Integer` for small values.
    pub fn from_bigint(b: BigInt) -> Number {
        big_to_number(b)
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Number::Small(v) => write!(f, "{v}"),
            Number::Integer(i) => write!(f, "{i}"),
            Number::Rational(r) => write!(f, "{}/{}", r.numer(), r.denom()),
            Number::Real(r) => write!(f, "{r}"),
            Number::Complex(c) => write!(f, "{} + {}i", c.re, c.im),
            Number::I8(v) => write!(f, "{v}"),
            Number::I16(v) => write!(f, "{v}"),
            Number::I32(v) => write!(f, "{v}"),
            Number::I64(v) => write!(f, "{v}"),
            Number::I128(v) => write!(f, "{v}"),
            Number::U8(v) => write!(f, "{v}"),
            Number::U16(v) => write!(f, "{v}"),
            Number::U32(v) => write!(f, "{v}"),
            Number::U64(v) => write!(f, "{v}"),
            Number::U128(v) => write!(f, "{v}"),
            Number::Isize(v) => write!(f, "{v}"),
            Number::Usize(v) => write!(f, "{v}"),
            Number::BigFloat(x) => write!(f, "{x}"),
        }
    }
}
