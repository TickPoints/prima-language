use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

use super::{Complex, Number, Real, big_to_number};

/// Narrow an exact-layer result to `Small` when it fits (spec §6.1); non-integer results pass through.
pub(super) fn smallify(n: Number) -> Number {
    match n {
        Number::Integer(b) => big_to_number(*b),
        other => other,
    }
}

/// Widen `Small` to the `Integer` layer (used by non-hot paths like `pow`, spec §6.1).
pub(super) fn to_exact_layer(n: Number) -> Number {
    match n {
        Number::Small(v) => Number::Integer(Box::new(BigInt::from(v))),
        other => normalize(other),
    }
}

fn to_rational(n: &Number) -> Number {
    match n {
        Number::Small(v) => Number::Rational(Box::new(BigRational::from_integer(BigInt::from(*v)))),
        Number::Integer(i) => {
            Number::Rational(Box::new(BigRational::new((**i).clone(), BigInt::one())))
        }
        Number::Rational(_) => n.clone(),
        _ => unreachable!("to_rational called on non-rational"),
    }
}

pub(super) fn normalized(numer: BigInt, denom: BigInt) -> Number {
    if denom == BigInt::one() {
        big_to_number(numer)
    } else {
        Number::Rational(Box::new(BigRational::new(numer, denom)))
    }
}

fn to_f64(n: &Number) -> Number {
    match n {
        Number::Small(v) => Number::Real(Real::F64(*v as f64)),
        Number::Integer(i) => Number::Real(Real::F64(i.to_f64().unwrap_or(f64::NAN))),
        Number::Rational(r) => Number::Real(Real::F64(r.to_f64().unwrap_or(f64::NAN))),
        Number::Real(Real::F32(f)) => Number::Real(Real::F64(*f as f64)),
        Number::Real(Real::F64(f)) => Number::Real(Real::F64(*f)),
        _ => unreachable!("to_f64 called on complex"),
    }
}

fn to_real(n: &Number, like: &Real) -> Number {
    let v = match n {
        Number::Small(v) => *v as f64,
        Number::Integer(i) => i.to_f64().unwrap_or(f64::NAN),
        Number::Rational(r) => r.to_f64().unwrap_or(f64::NAN),
        Number::Real(Real::F32(f)) => *f as f64,
        Number::Real(Real::F64(f)) => *f,
        _ => unreachable!("to_real called on complex"),
    };
    match like {
        Real::F32(_) => Number::Real(Real::F32(v as f32)),
        Real::F64(_) => Number::Real(Real::F64(v)),
    }
}

fn convert_to(n: &Number, like: &Number) -> Number {
    match like {
        Number::Rational(_) => to_rational(n),
        Number::Real(Real::F64(_)) => to_f64(n),
        Number::Real(Real::F32(_)) => to_real(n, &Real::F32(0.0)),
        _ => n.clone(),
    }
}

fn zero_like(like: &Number) -> Number {
    match like {
        Number::Small(_) => Number::Small(0),
        Number::Integer(_) => Number::Integer(Box::new(BigInt::zero())),
        Number::Rational(_) => {
            Number::Rational(Box::new(BigRational::new(BigInt::zero(), BigInt::one())))
        }
        Number::Real(Real::F32(_)) => Number::Real(Real::F32(0.0)),
        Number::Real(Real::F64(_)) => Number::Real(Real::F64(0.0)),
        Number::Complex(c) => Number::Complex(Box::new(Complex {
            re: zero_like(&c.re),
            im: zero_like(&c.im),
        })),
        // Fixed-width collapsed variants normalize to the zero of the exact/`Real` layer (spec §6.1).
        other => zero_like(&normalize(other.clone())),
    }
}

/// Normalize a fixed-width collapsed value to the exact/inexact layer (spec §6.1): fixed-width
/// integers become `Integer`, `BigFloat` becomes `Real(F64)`; everything else is identity.
/// Collapsed types exist only after explicit collapse and never meet the promotion code raw.
pub(super) fn normalize(n: Number) -> Number {
    match n {
        Number::I8(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::I16(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::I32(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::I64(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::I128(v) => Number::Integer(Box::new(BigInt::from(*v))),
        Number::U8(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::U16(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::U32(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::U64(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::U128(v) => Number::Integer(Box::new(BigInt::from(*v))),
        Number::Isize(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::Usize(v) => Number::Integer(Box::new(BigInt::from(v))),
        Number::BigFloat(f) => Number::Real(Real::F64(f)),
        other => other,
    }
}

fn promote_real(a: &Number, b: &Number) -> (Number, Number) {
    let a = normalize(a.clone());
    let b = normalize(b.clone());
    match (&a, &b) {
        (Number::Small(_), Number::Small(_)) => (a.clone(), b.clone()),
        // Mixed `Small`/`Integer` are both exact integers: widen `Small` so the aligned pair
        // downstream only sees `Integer` (spec §6.1).
        (Number::Small(_), Number::Integer(_)) | (Number::Integer(_), Number::Small(_)) => {
            (to_exact_layer(a.clone()), to_exact_layer(b.clone()))
        }
        (Number::Integer(_), Number::Integer(_)) => (a.clone(), b.clone()),
        (Number::Rational(_), Number::Rational(_)) => (a.clone(), b.clone()),
        (Number::Small(_), Number::Rational(_)) | (Number::Rational(_), Number::Small(_)) => {
            (to_rational(&a), to_rational(&b))
        }
        (Number::Integer(_), Number::Rational(_)) | (Number::Rational(_), Number::Integer(_)) => {
            (to_rational(&a), to_rational(&b))
        }
        (Number::Real(Real::F32(_)), Number::Real(Real::F32(_))) => (a.clone(), b.clone()),
        (Number::Real(Real::F64(_)), Number::Real(Real::F64(_))) => (a.clone(), b.clone()),
        (Number::Real(Real::F64(_)), Number::Real(Real::F32(_)))
        | (Number::Real(Real::F32(_)), Number::Real(Real::F64(_))) => (to_f64(&a), to_f64(&b)),
        (Number::Real(x), Number::Integer(_) | Number::Small(_) | Number::Rational(_)) => {
            (a.clone(), to_real(&b, x))
        }
        (Number::Integer(_) | Number::Small(_) | Number::Rational(_), Number::Real(x)) => {
            (to_real(&a, x), b.clone())
        }
        (Number::Complex(_), _) | (_, Number::Complex(_)) => {
            unreachable!("complex promoted by caller")
        }
        // Fixed-width variants are normalized before promotion (spec §6.1); never reached.
        _ => unreachable!("fixed-width variants must be normalized before promote_real"),
    }
}

/// Promote two numbers to a common type (spec §6.4).
/// Promotion sequence: `Integer < Rational < Complex<Rational> < F64 < Complex<F64>`;
/// a `Real` infects, promoting the whole `Complex` to `Complex<Real>`.
/// Fixed-width collapsed variants are normalized to the exact/`Real` layer first (spec §6.1).
pub fn promote(a: &Number, b: &Number) -> (Number, Number) {
    let a = normalize(a.clone());
    let b = normalize(b.clone());
    use Number::*;
    let a_complex = matches!(&a, Complex(_));
    let b_complex = matches!(&b, Complex(_));
    match (a_complex, b_complex) {
        (false, false) => promote_real(&a, &b),
        (true, true) => {
            let (a_c, b_c) = match (&a, &b) {
                (Complex(a), Complex(b)) => (a, b),
                _ => unreachable!(),
            };
            let (nrea, nreb) = promote_real(&a_c.re, &b_c.re);
            let (nima, nimb) = promote_real(&a_c.im, &b_c.im);
            (
                Number::from_complex(nrea, nima),
                Number::from_complex(nreb, nimb),
            )
        }
        (true, false) => {
            let Complex(a_c) = &a else { unreachable!() };
            let (nre, nb) = promote_real(&a_c.re, &b);
            let nima = convert_to(&a_c.im, &nre);
            let nimb = zero_like(&nima);
            (
                Number::from_complex(nre, nima),
                Number::from_complex(nb, nimb),
            )
        }
        (false, true) => {
            let Complex(b_c) = &b else { unreachable!() };
            let (na, nre) = promote_real(&a, &b_c.re);
            let nima = convert_to(&b_c.im, &nre);
            (
                Number::from_complex(na, zero_like(&nima)),
                Number::from_complex(nre, nima),
            )
        }
    }
}

pub(super) fn add_real(a: Real, b: Real) -> Real {
    match (a, b) {
        (Real::F32(x), Real::F32(y)) => Real::F32(x + y),
        _ => {
            let x = match a {
                Real::F32(f) => f as f64,
                Real::F64(f) => f,
            };
            let y = match b {
                Real::F32(f) => f as f64,
                Real::F64(f) => f,
            };
            Real::F64(x + y)
        }
    }
}

pub(super) fn mul_real(a: Real, b: Real) -> Real {
    match (a, b) {
        (Real::F32(x), Real::F32(y)) => Real::F32(x * y),
        _ => {
            let x = match a {
                Real::F32(f) => f as f64,
                Real::F64(f) => f,
            };
            let y = match b {
                Real::F32(f) => f as f64,
                Real::F64(f) => f,
            };
            Real::F64(x * y)
        }
    }
}

pub(super) fn div_real(a: Real, b: Real) -> Real {
    match (a, b) {
        (Real::F32(x), Real::F32(y)) => Real::F32(x / y),
        _ => {
            let x = match a {
                Real::F32(f) => f as f64,
                Real::F64(f) => f,
            };
            let y = match b {
                Real::F32(f) => f as f64,
                Real::F64(f) => f,
            };
            Real::F64(x / y)
        }
    }
}
