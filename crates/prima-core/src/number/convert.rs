use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

use super::promote::{normalize, normalized};
use super::{Number, Real};

impl Number {
    /// Numeric conversion (spec §9.2 `to_f64`): both the exact layer and `Real` convert; complex returns `NaN` (callers must check `is_complex` first).
    pub fn to_f64_lossy(&self) -> f64 {
        match self {
            Number::Small(v) => *v as f64,
            Number::Integer(i) => i.to_f64().unwrap_or(f64::NAN),
            Number::Rational(r) => r.to_f64().unwrap_or(f64::NAN),
            Number::Real(Real::F32(f)) => *f as f64,
            Number::Real(Real::F64(f)) => *f,
            Number::Complex(_) => f64::NAN,
            Number::I8(v) => *v as f64,
            Number::I16(v) => *v as f64,
            Number::I32(v) => *v as f64,
            Number::I64(v) => *v as f64,
            Number::I128(v) => **v as f64,
            Number::U8(v) => *v as f64,
            Number::U16(v) => *v as f64,
            Number::U32(v) => *v as f64,
            Number::U64(v) => *v as f64,
            Number::U128(v) => **v as f64,
            Number::Isize(v) => *v as f64,
            Number::Usize(v) => *v as f64,
            Number::BigFloat(f) => *f,
        }
    }

    /// Exact conversion to `i64` (only integral values that do not overflow), otherwise `None`.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Number::Small(v) => Some(*v),
            Number::Integer(i) => i.to_i64(),
            Number::Rational(r) if *r.denom() == BigInt::one() => r.numer().to_i64(),
            Number::Real(Real::F64(f)) if f.fract() == 0.0 && (*f as i64) as f64 == *f => {
                Some(*f as i64)
            }
            Number::Real(Real::F32(f)) if f.fract() == 0.0 && (*f as i64) as f64 == *f as f64 => {
                Some(*f as i64)
            }
            Number::I8(v) => Some(*v as i64),
            Number::I16(v) => Some(*v as i64),
            Number::I32(v) => Some(*v as i64),
            Number::I64(v) => Some(*v),
            Number::I128(v) => i64::try_from(**v).ok(),
            Number::U8(v) => Some(*v as i64),
            Number::U16(v) => Some(*v as i64),
            Number::U32(v) => Some(*v as i64),
            Number::U64(v) => i64::try_from(*v).ok(),
            Number::U128(v) => i64::try_from(**v).ok(),
            Number::Isize(v) => Some(*v as i64),
            Number::Usize(v) => i64::try_from(*v).ok(),
            Number::BigFloat(f) if f.fract() == 0.0 && (*f as i64) as f64 == *f => Some(*f as i64),
            _ => None,
        }
    }

    /// Exact conversion to `i32` (only integral values that do not overflow), otherwise `None`.
    pub fn as_i32(&self) -> Option<i32> {
        self.as_i64().and_then(|v| i32::try_from(v).ok())
    }

    /// Exact conversion to `u64` (only non-negative integral values that do not overflow), otherwise `None`.
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Number::Small(v) => u64::try_from(*v).ok(),
            Number::Integer(i) => i.to_u64(),
            Number::Rational(r) if *r.denom() == BigInt::one() => r.numer().to_u64(),
            Number::Real(Real::F64(f))
                if f.fract() == 0.0 && f.is_sign_positive() && (*f as u64) as f64 == *f =>
            {
                Some(*f as u64)
            }
            Number::Real(Real::F32(f))
                if f.fract() == 0.0 && f.is_sign_positive() && (*f as u64) as f64 == *f as f64 =>
            {
                Some(*f as u64)
            }
            Number::I8(v) if *v >= 0 => Some(*v as u64),
            Number::I16(v) if *v >= 0 => Some(*v as u64),
            Number::I32(v) if *v >= 0 => Some(*v as u64),
            Number::I64(v) if *v >= 0 => Some(*v as u64),
            Number::I128(v) => u64::try_from(**v).ok(),
            Number::U8(v) => Some(*v as u64),
            Number::U16(v) => Some(*v as u64),
            Number::U32(v) => Some(*v as u64),
            Number::U64(v) => Some(*v),
            Number::U128(v) => u64::try_from(**v).ok(),
            Number::Isize(v) if *v >= 0 => Some(*v as u64),
            Number::Usize(v) => u64::try_from(*v).ok(),
            Number::BigFloat(f)
                if f.fract() == 0.0 && f.is_sign_positive() && (*f as u64) as f64 == *f =>
            {
                Some(*f as u64)
            }
            _ => None,
        }
    }

    /// Conversion to `BigInt` (only integral values, spec §9.2 `to_bigint`).
    /// Floats are guarded by an `i64` round-trip check (like `as_i64`): a float too large for
    /// `i64` saturates on the cast, so it must return `None` instead of a silently wrong value.
    pub fn as_bigint(&self) -> Option<BigInt> {
        match self {
            Number::Small(v) => Some(BigInt::from(*v)),
            Number::Integer(i) => Some((**i).clone()),
            Number::Rational(r) if *r.denom() == BigInt::one() => Some(r.numer().clone()),
            Number::Real(Real::F64(f)) if f.fract() == 0.0 && (*f as i64) as f64 == *f => {
                Some(BigInt::from(*f as i64))
            }
            Number::Real(Real::F32(f)) if f.fract() == 0.0 && (*f as i64) as f64 == *f as f64 => {
                Some(BigInt::from(*f as i64))
            }
            Number::I8(v) => Some(BigInt::from(*v)),
            Number::I16(v) => Some(BigInt::from(*v)),
            Number::I32(v) => Some(BigInt::from(*v)),
            Number::I64(v) => Some(BigInt::from(*v)),
            Number::I128(v) => Some(BigInt::from(**v)),
            Number::U8(v) => Some(BigInt::from(*v)),
            Number::U16(v) => Some(BigInt::from(*v)),
            Number::U32(v) => Some(BigInt::from(*v)),
            Number::U64(v) => Some(BigInt::from(*v)),
            Number::U128(v) => Some(BigInt::from(**v)),
            Number::Isize(v) => Some(BigInt::from(*v)),
            Number::Usize(v) => Some(BigInt::from(*v)),
            Number::BigFloat(f) if f.fract() == 0.0 && (*f as i64) as f64 == *f => {
                Some(BigInt::from(*f as i64))
            }
            _ => None,
        }
    }

    /// Conversion to `BigRational` (exact layer, spec §9.2 `to_rational`).
    /// Floats are guarded by an `i64` round-trip check (see `as_bigint`).
    pub fn as_rational(&self) -> Option<BigRational> {
        match self {
            Number::Small(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::Integer(i) => Some(BigRational::from_integer((**i).clone())),
            Number::Rational(r) => Some((**r).clone()),
            Number::Real(Real::F64(f)) if f.fract() == 0.0 && (*f as i64) as f64 == *f => {
                Some(BigRational::from_integer(BigInt::from(*f as i64)))
            }
            Number::Real(Real::F32(f)) if f.fract() == 0.0 && (*f as i64) as f64 == *f as f64 => {
                Some(BigRational::from_integer(BigInt::from(*f as i64)))
            }
            Number::I8(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::I16(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::I32(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::I64(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::I128(v) => Some(BigRational::from_integer(BigInt::from(**v))),
            Number::U8(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::U16(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::U32(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::U64(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::U128(v) => Some(BigRational::from_integer(BigInt::from(**v))),
            Number::Isize(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::Usize(v) => Some(BigRational::from_integer(BigInt::from(*v))),
            Number::BigFloat(f) if f.fract() == 0.0 && (*f as i64) as f64 == *f => {
                Some(BigRational::from_integer(BigInt::from(*f as i64)))
            }
            _ => None,
        }
    }

    /// Whether this is an integral value (no fractional part, prerequisite for integer collapse in spec §9.2).
    pub fn is_integer_value(&self) -> bool {
        self.as_bigint().is_some()
    }

    /// Range-checked conversion to `i8` (spec §6.1 collapse layer): exact/fixed-width integral values
    /// convert if representable; `Real`/`BigFloat` convert only when integral and in range; complex never converts.
    pub fn as_i8(&self) -> Option<i8> {
        exact_integer(self).and_then(|b| b.to_i8())
    }

    /// Range-checked conversion to `i16` (spec §6.1 collapse layer); see `as_i8`.
    pub fn as_i16(&self) -> Option<i16> {
        exact_integer(self).and_then(|b| b.to_i16())
    }

    /// Range-checked conversion to `i128` (spec §6.1 collapse layer); see `as_i8`.
    pub fn as_i128(&self) -> Option<i128> {
        exact_integer(self).and_then(|b| b.to_i128())
    }

    /// Range-checked conversion to `u8` (spec §6.1 collapse layer); see `as_i8`.
    pub fn as_u8(&self) -> Option<u8> {
        exact_integer(self).and_then(|b| b.to_u8())
    }

    /// Range-checked conversion to `u16` (spec §6.1 collapse layer); see `as_i8`.
    pub fn as_u16(&self) -> Option<u16> {
        exact_integer(self).and_then(|b| b.to_u16())
    }

    /// Range-checked conversion to `u32` (spec §6.1 collapse layer); see `as_i8`.
    pub fn as_u32(&self) -> Option<u32> {
        exact_integer(self).and_then(|b| b.to_u32())
    }

    /// Range-checked conversion to `u128` (spec §6.1 collapse layer); see `as_i8`.
    pub fn as_u128(&self) -> Option<u128> {
        exact_integer(self).and_then(|b| b.to_u128())
    }

    /// Range-checked conversion to `isize` (spec §6.1 collapse layer); see `as_i8`.
    pub fn as_isize(&self) -> Option<isize> {
        exact_integer(self).and_then(|b| b.to_isize())
    }

    /// Range-checked conversion to `usize` (spec §6.1 collapse layer); see `as_i8`.
    pub fn as_usize(&self) -> Option<usize> {
        exact_integer(self).and_then(|b| b.to_usize())
    }

    /// Lossy conversion to `f32` (like `to_f64_lossy`); complex values never convert (`None`).
    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Number::Complex(_) => None,
            Number::Real(Real::F32(f)) => Some(*f),
            _ => Some(self.to_f64_lossy() as f32),
        }
    }

    /// Truncate toward zero to an integer (spec §9.6 `truncated_i32`).
    pub fn truncate(&self) -> Number {
        match self {
            Number::Small(_) | Number::Integer(_) => self.clone(),
            Number::Rational(r) => {
                let t = r.to_integer();
                normalized(t, BigInt::one())
            }
            Number::Real(Real::F64(f)) => Number::Real(Real::F64(f.trunc())),
            Number::Real(Real::F32(f)) => Number::Real(Real::F32(f.trunc())),
            Number::Complex(_) => self.clone(),
            other => normalize(other.clone()).truncate(),
        }
    }

    /// Round to the nearest integer (spec §9.6 `rounded_i32`).
    pub fn round(&self) -> Number {
        match self {
            Number::Small(_) | Number::Integer(_) => self.clone(),
            Number::Rational(r) => normalized(r.round().numer().clone(), BigInt::one()),
            Number::Real(Real::F64(f)) => Number::Real(Real::F64(f.round())),
            Number::Real(Real::F32(f)) => Number::Real(Real::F32(f.round())),
            Number::Complex(_) => self.clone(),
            other => normalize(other.clone()).round(),
        }
    }
}

// Integer square root via Newton iteration: returns `None` for non-perfect squares so exact `sqrt` stays symbolic.
pub(super) fn isqrt(n: &BigInt) -> Option<BigInt> {
    if n < &BigInt::zero() {
        return None;
    }
    if n.is_zero() {
        return Some(BigInt::zero());
    }
    let bits = n.bits();
    let mut x = BigInt::one() << bits.div_ceil(2);
    loop {
        let y = (&x + n / &x) >> 1;
        if y >= x {
            break;
        }
        x = y;
    }
    if &x * &x == *n { Some(x) } else { None }
}

impl From<i32> for Number {
    fn from(v: i32) -> Number {
        Number::Small(v as i64)
    }
}

impl From<i64> for Number {
    fn from(v: i64) -> Number {
        Number::Small(v)
    }
}

impl From<f64> for Number {
    fn from(v: f64) -> Number {
        Number::Real(Real::F64(v))
    }
}

/// Exact integral value as `BigInt`, guarded like `as_i64`/`as_u64` (only integral values that do not
/// overflow i64), else `None`. Backs the range-checked collapse conversions (spec §6.1/§9.2).
fn exact_integer(n: &Number) -> Option<BigInt> {
    match n {
        Number::Small(v) => Some(BigInt::from(*v)),
        Number::Integer(i) => Some((**i).clone()),
        Number::Rational(r) if *r.denom() == BigInt::one() => Some(r.numer().clone()),
        Number::Real(Real::F64(f)) if f.fract() == 0.0 && (*f as i64) as f64 == *f => {
            Some(BigInt::from(*f as i64))
        }
        Number::Real(Real::F32(f)) if f.fract() == 0.0 && (*f as i64) as f64 == *f as f64 => {
            Some(BigInt::from(*f as i64))
        }
        Number::I8(v) => Some(BigInt::from(*v)),
        Number::I16(v) => Some(BigInt::from(*v)),
        Number::I32(v) => Some(BigInt::from(*v)),
        Number::I64(v) => Some(BigInt::from(*v)),
        Number::I128(v) => Some(BigInt::from(**v)),
        Number::U8(v) => Some(BigInt::from(*v)),
        Number::U16(v) => Some(BigInt::from(*v)),
        Number::U32(v) => Some(BigInt::from(*v)),
        Number::U64(v) => Some(BigInt::from(*v)),
        Number::U128(v) => Some(BigInt::from(**v)),
        Number::Isize(v) => Some(BigInt::from(*v)),
        Number::Usize(v) => Some(BigInt::from(*v)),
        Number::BigFloat(f) if f.fract() == 0.0 && (*f as i64) as f64 == *f => {
            Some(BigInt::from(*f as i64))
        }
        _ => None,
    }
}
