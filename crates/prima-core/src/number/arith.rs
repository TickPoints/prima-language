use num_bigint::BigInt;
use num_traits::Zero;

use super::Number;
use super::promote::{add_real, div_real, mul_real, normalize, normalized, promote};
use super::real::Real;
use crate::error::CoreError;

fn checked_denominator(n: &Number) -> Result<(), CoreError> {
    if n.is_zero() {
        Err(CoreError::DivisionByZero)
    } else {
        Ok(())
    }
}

fn complex_div(a: Number, b: Number, c: Number, d: Number) -> Number {
    let c2 = c.clone() * c.clone();
    let d2 = d.clone() * d.clone();
    let denom = c2 + d2;
    checked_denominator(&denom).expect("division by zero");
    let re = (a.clone() * c.clone() + b.clone() * d.clone()) / denom.clone();
    let im = (b * c - a * d) / denom;
    Number::from_complex(re, im)
}

impl std::ops::Add for Number {
    type Output = Number;
    fn add(self, rhs: Number) -> Number {
        // Small-integer fast path (spec §6.1 exact layer): skip promotion entirely; on overflow
        // fall through to the BigInt path so the result stays exact.
        if let (Number::Small(x), Number::Small(y)) = (&self, &rhs)
            && let Some(z) = x.checked_add(*y)
        {
            return Number::Small(z);
        }
        let (a, b) = promote(&normalize(self), &normalize(rhs));
        use Number::*;
        match (a, b) {
            (Small(x), Small(y)) => x
                .checked_add(y)
                .map(Small)
                .unwrap_or_else(|| Integer(Box::new(BigInt::from(x) + BigInt::from(y)))),
            (Integer(x), Integer(y)) => Integer(Box::new(*x + *y)),
            (Rational(x), Rational(y)) => {
                let r = *x + *y;
                normalized(r.numer().clone(), r.denom().clone())
            }
            (Real(x), Real(y)) => Real(add_real(x, y)),
            (Complex(a_c), Complex(b_c)) => Number::from_complex(a_c.re + b_c.re, a_c.im + b_c.im),
            _ => unreachable!("promote must align operands"),
        }
    }
}

impl std::ops::Sub for Number {
    type Output = Number;
    fn sub(self, rhs: Number) -> Number {
        // Small-integer fast path; on overflow fall through to the BigInt path (spec §6.1).
        if let (Number::Small(x), Number::Small(y)) = (&self, &rhs)
            && let Some(z) = x.checked_sub(*y)
        {
            return Number::Small(z);
        }
        let (a, b) = promote(&normalize(self), &normalize(rhs));
        match (a, b) {
            (Number::Small(x), Number::Small(y)) => x
                .checked_sub(y)
                .map(Number::Small)
                .unwrap_or_else(|| Number::Integer(Box::new(BigInt::from(x) - BigInt::from(y)))),
            (Number::Integer(x), Number::Integer(y)) => Number::Integer(Box::new(*x - *y)),
            (Number::Rational(x), Number::Rational(y)) => {
                let r = *x - *y;
                normalized(r.numer().clone(), r.denom().clone())
            }
            (Number::Real(rx), Number::Real(ry)) => match (rx, ry) {
                (Real::F32(x), Real::F32(y)) => Number::Real(Real::F32(x - y)),
                _ => {
                    let x = match rx {
                        Real::F32(f) => f as f64,
                        Real::F64(f) => f,
                    };
                    let y = match ry {
                        Real::F32(f) => f as f64,
                        Real::F64(f) => f,
                    };
                    Number::Real(Real::F64(x - y))
                }
            },
            (Number::Complex(a_c), Number::Complex(b_c)) => {
                Number::from_complex(a_c.re - b_c.re, a_c.im - b_c.im)
            }
            _ => unreachable!("promote must align operands"),
        }
    }
}

impl std::ops::Mul for Number {
    type Output = Number;
    fn mul(self, rhs: Number) -> Number {
        // Small-integer fast path; on overflow fall through to the BigInt path (spec §6.1).
        if let (Number::Small(x), Number::Small(y)) = (&self, &rhs)
            && let Some(z) = x.checked_mul(*y)
        {
            return Number::Small(z);
        }
        let (a, b) = promote(&normalize(self), &normalize(rhs));
        use Number::*;
        match (a, b) {
            (Small(x), Small(y)) => x
                .checked_mul(y)
                .map(Small)
                .unwrap_or_else(|| Integer(Box::new(BigInt::from(x) * BigInt::from(y)))),
            (Integer(x), Integer(y)) => Integer(Box::new(*x * *y)),
            (Rational(x), Rational(y)) => {
                let r = *x * *y;
                normalized(r.numer().clone(), r.denom().clone())
            }
            (Real(x), Real(y)) => Real(mul_real(x, y)),
            (Complex(a_c), Complex(b_c)) => {
                let re = a_c.re.clone() * b_c.re.clone() - a_c.im.clone() * b_c.im.clone();
                let im = a_c.re * b_c.im + a_c.im * b_c.re;
                Number::from_complex(re, im)
            }
            _ => unreachable!("promote must align operands"),
        }
    }
}

impl std::ops::Div for Number {
    type Output = Number;
    fn div(self, rhs: Number) -> Number {
        let (a, b) = promote(&normalize(self), &normalize(rhs));
        use Number::*;
        match (a, b) {
            // Exact integer division (spec §6.1): divisible → integer quotient (narrowed back to
            // `Small` when it fits), otherwise the exact rational `x/y`. `checked_rem`/`checked_div`
            // guard `i64::MIN % -1` and `/ -1`, which have no `i64` results.
            (Small(x), Small(y)) => {
                if y == 0 {
                    panic!("division by zero");
                }
                match x.checked_rem(y) {
                    Some(0) => match x.checked_div(y) {
                        Some(q) => Small(q),
                        None => Integer(Box::new(BigInt::from(x) / BigInt::from(y))),
                    },
                    Some(_) => normalized(BigInt::from(x), BigInt::from(y)),
                    None => Integer(Box::new(BigInt::from(x) / BigInt::from(y))),
                }
            }
            (Integer(x), Integer(y)) => {
                if y.is_zero() {
                    panic!("division by zero");
                }
                normalized(*x, *y)
            }
            (Rational(x), Rational(y)) => {
                if y.is_zero() {
                    panic!("division by zero");
                }
                let r = *x / *y;
                normalized(r.numer().clone(), r.denom().clone())
            }
            (Real(x), Real(y)) => Real(div_real(x, y)),
            (Complex(a_c), Complex(b_c)) => {
                let crate::number::Complex { re: a, im: b } = *a_c;
                let crate::number::Complex { re: c, im: d } = *b_c;
                complex_div(a, b, c, d)
            }
            _ => unreachable!("promote must align operands"),
        }
    }
}

impl std::ops::Neg for Number {
    type Output = Number;
    fn neg(self) -> Number {
        match normalize(self) {
            // `i64::MIN` has no `i64` negation; widen instead of wrapping (spec §6.1 exact layer).
            Number::Small(v) => v
                .checked_neg()
                .map(Number::Small)
                .unwrap_or_else(|| Number::Integer(Box::new(-BigInt::from(v)))),
            Number::Integer(i) => Number::Integer(Box::new(-*i)),
            Number::Rational(r) => Number::Rational(Box::new(-*r)),
            Number::Real(Real::F32(f)) => Number::Real(Real::F32(-f)),
            Number::Real(Real::F64(f)) => Number::Real(Real::F64(-f)),
            Number::Complex(c) => Number::from_complex(-c.re, -c.im),
            _ => unreachable!("normalize returns only the exact/Real/complex layer"),
        }
    }
}
