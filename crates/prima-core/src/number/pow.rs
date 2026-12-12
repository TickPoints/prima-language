use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::convert::isqrt;
use super::promote::{normalize, normalized, smallify, to_exact_layer};
use super::{Number, Real, big_to_number};

/// Resource limit for exact-integer exponentiation (OOM guard): the largest bit length an
/// exact `Integer^Integer`/`Rational^Integer` result may have. `2^24` bits ≈ 2 MiB of precision
/// (≈ 5 million decimal digits) is far beyond any working exact-arithmetic workload while
/// capping the single-allocation blowup of expressions like `(10^9)^(10^9)`; the estimate is
/// computed in `u128`, so the multiplication itself cannot overflow. Exceeding the limit makes
/// `Number::pow` return `None` (callers keep their symbolic `Pow` fallback instead of computing).
const MAX_POW_BITS: u128 = 1 << 24;

impl Number {
    pub fn abs(&self) -> Number {
        match self {
            // `i64::MIN` has no `i64` absolute value; widen instead of wrapping (spec §6.1 exact layer).
            Number::Small(v) => v
                .checked_abs()
                .map(Number::Small)
                .unwrap_or_else(|| Number::Integer(Box::new(BigInt::from(*v).abs()))),
            Number::Integer(i) => Number::Integer(Box::new(i.abs())),
            Number::Rational(r) => Number::Rational(Box::new(r.abs())),
            Number::Real(Real::F32(x)) => Number::Real(Real::F32(x.abs())),
            Number::Real(Real::F64(x)) => Number::Real(Real::F64(x.abs())),
            Number::Complex(_) => self.clone(),
            other => normalize(other.clone()).abs(),
        }
    }

    pub fn sqrt(&self) -> Option<Number> {
        match self {
            Number::Small(v) => {
                if *v < 0 {
                    let root = isqrt(&BigInt::from(-*v))?;
                    Some(Number::from_complex(Number::Small(0), big_to_number(root)))
                } else {
                    isqrt(&BigInt::from(*v)).map(big_to_number)
                }
            }
            Number::Integer(n) => {
                if n.is_negative() {
                    let abs = -(**n).clone();
                    let root = isqrt(&abs)?;
                    Some(Number::from_complex(
                        Number::Small(0),
                        Number::Integer(Box::new(root)),
                    ))
                } else {
                    isqrt(n).map(|v| Number::Integer(Box::new(v)))
                }
            }
            Number::Rational(r) => {
                let negative = r.is_negative();
                let numer = if negative {
                    -r.numer().clone()
                } else {
                    r.numer().clone()
                };
                let p = isqrt(&numer)?;
                let q = isqrt(r.denom())?;
                let root = Number::Rational(Box::new(BigRational::new(p, q)));
                if negative {
                    Some(Number::from_complex(Number::Small(0), root))
                } else {
                    Some(root)
                }
            }
            Number::Real(Real::F32(x)) => {
                if *x < 0.0 {
                    Some(Number::from_complex(
                        Number::Real(Real::F32(0.0)),
                        Number::Real(Real::F32((-*x).sqrt())),
                    ))
                } else {
                    Some(Number::Real(Real::F32(x.sqrt())))
                }
            }
            Number::Real(Real::F64(x)) => {
                if *x < 0.0 {
                    Some(Number::from_complex(
                        Number::Real(Real::F64(0.0)),
                        Number::Real(Real::F64((-*x).sqrt())),
                    ))
                } else {
                    Some(Number::Real(Real::F64(x.sqrt())))
                }
            }
            Number::Complex(_) => None,
            other => normalize(other.clone()).sqrt(),
        }
    }

    pub fn pow(&self, exp: &Number) -> Option<Number> {
        // `pow` is not on the hot arithmetic path: widen `Small` to the BigInt layer and let the
        // `Integer` arms handle it; fitting results are narrowed back to `Small` on return.
        let base = to_exact_layer(self.clone());
        let exp = to_exact_layer(exp.clone());
        match (&base, &exp) {
            (Number::Integer(a), Number::Integer(b)) => {
                if b.is_zero() {
                    return Some(Number::Integer(Box::new(BigInt::one())));
                }
                let neg = **b < BigInt::zero();
                let mag = if neg { -(**b).clone() } else { (**b).clone() };
                let e = mag.to_u32()?;
                if neg && a.is_zero() {
                    return None;
                }
                // Resource limit (OOM guard): the exact result of `a^e` needs `a.bits() * e` bits;
                // beyond [`MAX_POW_BITS`] the allocation itself would exhaust memory, so give up
                // here (`None` keeps the caller's symbolic `Pow` fallback without computing).
                if (a.bits() as u128) * (e as u128) > MAX_POW_BITS {
                    return None;
                }
                let p = a.pow(e);
                if neg {
                    Some(normalized(BigInt::one(), p))
                } else {
                    Some(Number::Integer(Box::new(p)))
                }
            }
            (Number::Rational(a), Number::Integer(b)) => {
                if b.is_zero() {
                    return Some(Number::Integer(Box::new(BigInt::one())));
                }
                let neg = **b < BigInt::zero();
                let mag = if neg { -(**b).clone() } else { (**b).clone() };
                let e = mag.to_u32()?;
                if neg && a.is_zero() {
                    return None;
                }
                // Resource limit (OOM guard): see the `Integer^Integer` arm — `p`/`q` each need
                // `numer.bits() * e`/`denom.bits() * e` bits.
                if (a.numer().bits().max(a.denom().bits()) as u128) * (e as u128) > MAX_POW_BITS {
                    return None;
                }
                let p = a.numer().pow(e);
                let q = a.denom().pow(e);
                if neg {
                    Some(normalized(q, p))
                } else {
                    Some(normalized(p, q))
                }
            }
            (Number::Real(x), Number::Integer(b)) => {
                let n = b.to_i32()?;
                match x {
                    Real::F32(f) => Some(Number::Real(Real::F32(f.powi(n)))),
                    Real::F64(f) => Some(Number::Real(Real::F64(f.powi(n)))),
                }
            }
            (Number::Real(x), Number::Rational(r)) => {
                let v = r.to_f64()?;
                match x {
                    Real::F32(f) => Some(Number::Real(Real::F32(f.powf(v as f32)))),
                    Real::F64(f) => Some(Number::Real(Real::F64(f.powf(v)))),
                }
            }
            (Number::Integer(a), Number::Rational(r)) => {
                if *r.denom() == BigInt::one() {
                    return base.pow(&Number::Integer(Box::new(r.numer().clone())));
                }
                // Exact x^(1/2): return an exact square root for perfect (rational) squares, otherwise leave it to the symbolic layer (spec §7.4: `sqrt(-1)→\i` depends on the domain).
                if *r.denom() == BigInt::from(2) && *r.numer() == BigInt::one() {
                    return base.sqrt();
                }
                let _ = a;
                None
            }
            (Number::Rational(a), Number::Rational(r)) => {
                if *r.denom() == BigInt::one() {
                    return base.pow(&Number::Integer(Box::new(r.numer().clone())));
                }
                if *r.denom() == BigInt::from(2) && *r.numer() == BigInt::one() {
                    return base.sqrt();
                }
                let _ = a;
                None
            }
            _ => None,
        }
        .map(smallify)
    }

    /// Round to a fixed number of decimal digits (spec §9.6 `rounded_f64(x, digits)`).
    ///
    /// Returns `None` when the digit count cannot be applied in `f64`: it does not fit `i32`
    /// (the exponent domain of `10f64.powi`, so an unchecked `digits as i32` would wrap to a bogus
    /// exponent), or `10^digits` overflows to infinity / underflows to zero (which would turn the
    /// computation into `NaN`/`Inf`). Callers surface a proper error instead of a silently wrong value.
    pub fn rounded_digits(&self, digits: i64) -> Option<Number> {
        let exp = i32::try_from(digits).ok()?;
        let mult = 10f64.powi(exp);
        if !mult.is_finite() || mult == 0.0 {
            return None;
        }
        let v = (self.to_f64_lossy() * mult).round() / mult;
        Some(Number::Real(Real::F64(v)))
    }

    /// Clamp to `[min, max]` (spec §9.5 `clamped_f64`).
    pub fn clamped_f64(&self, min: f64, max: f64) -> Number {
        let v = self.to_f64_lossy();
        Number::Real(Real::F64(v.clamp(min, max)))
    }
}
