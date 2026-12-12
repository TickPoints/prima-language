use super::promote::promote;
use super::{Number, Real};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::Signed;
use std::ops::Neg;

fn big(v: i64) -> Number {
    Number::Integer(Box::new(BigInt::from(v)))
}

fn rational(n: i64, d: i64) -> Number {
    Number::Rational(Box::new(BigRational::new(BigInt::from(n), BigInt::from(d))))
}

#[test]
fn small_arithmetic_stays_small() {
    assert_eq!(Number::from(2) + Number::from(3), Number::from(5));
    assert_eq!(Number::from(2) - Number::from(5), Number::from(-3));
    assert_eq!(Number::from(6) * Number::from(7), Number::from(42));
    assert!(matches!(
        Number::from(2) + Number::from(3),
        Number::Small(5)
    ));
    // Equality across the two integer representations (spec §6.1 exact layer).
    assert_eq!(Number::from(5), big(5));
    assert_eq!(big(5), Number::from(5));
    assert_ne!(Number::from(5), big(6));
    assert_ne!(Number::from(5), Number::from(6));
}

#[test]
fn small_overflow_falls_back_to_bigint() {
    let max = Number::from(i64::MAX);
    let min = Number::from(i64::MIN);
    // i64::MAX + 1 and i64::MIN - 1 leave the `Small` range but stay exact (spec §6.1).
    assert_eq!(
        max.clone() + Number::from(1),
        Number::Integer(Box::new(BigInt::from(i64::MAX) + BigInt::from(1)))
    );
    assert_eq!(
        min.clone() - Number::from(1),
        Number::Integer(Box::new(BigInt::from(i64::MIN) - BigInt::from(1)))
    );
    // Multiplication and negation overflow: widen instead of wrapping.
    assert_eq!(
        max * Number::from(2),
        Number::Integer(Box::new(BigInt::from(i64::MAX) * BigInt::from(2)))
    );
    assert_eq!(
        min.clone().neg(),
        Number::Integer(Box::new(BigInt::from(i64::MIN).neg()))
    );
    assert_eq!(
        min.abs(),
        Number::Integer(Box::new(BigInt::from(i64::MIN).abs()))
    );
}

#[test]
fn small_matches_bigint_reference() {
    // Spot-check against direct BigInt arithmetic so the fast path cannot drift from the
    // exact layer (spec §6.1).
    for (a, b) in [
        (1234567890123i64, 987654321i64),
        (-1234567890123i64, 987654321i64),
        (i64::MAX, 1),
        (i64::MIN, 1),
    ] {
        let (x, y) = (Number::from(a), Number::from(b));
        let (ba, bb) = (BigInt::from(a), BigInt::from(b));
        assert_eq!(
            x.clone() + y.clone(),
            Number::Integer(Box::new(ba.clone() + bb.clone()))
        );
        assert_eq!(
            x.clone() - y.clone(),
            Number::Integer(Box::new(ba.clone() - bb.clone()))
        );
        assert_eq!(
            x.clone() * y.clone(),
            Number::Integer(Box::new(ba.clone() * bb.clone()))
        );
    }
    // Mixed `Small`/`Integer` operands promote to the same result (spec §6.4).
    assert_eq!(
        Number::from(1234567890123i64) + big(987654321),
        Number::from(1234567890123i64) + Number::from(987654321)
    );
}

#[test]
fn small_mixed_layer_promotion() {
    // Division keeps the exact rational layer (spec §6.1): `1/3` stays `1/3`.
    assert_eq!(Number::from(1) / Number::from(3), rational(1, 3));
    assert_eq!(Number::from(6) / Number::from(3), Number::from(2));
    assert_eq!(Number::from(7) / Number::from(-2), rational(-7, 2));
    // `i64::MIN / -1` has no `i64` quotient; the exact result is 2^63.
    assert_eq!(
        Number::from(i64::MIN) / Number::from(-1),
        Number::Integer(Box::new(BigInt::from(2).pow(63)))
    );
    // Integer + Rational promotes to Rational; Integer + Real promotes to Real (spec §6.4).
    assert_eq!(Number::from(1) + rational(1, 2), rational(3, 2));
    assert_eq!(
        Number::from(1) + Number::Real(Real::F64(0.5)),
        Number::Real(Real::F64(1.5))
    );
    // Promoting against an `Integer` beyond `i64` stays exact (spec §6.4).
    let huge = Number::Integer(Box::new(BigInt::from(2).pow(100)));
    assert_eq!(
        huge.clone() + Number::from(1),
        Number::Integer(Box::new(BigInt::from(2).pow(100) + BigInt::from(1)))
    );
}

/// Mirrors the runtime comparison contract (promote then compare, spec §6.4).
fn cmp(a: &Number, b: &Number) -> Option<std::cmp::Ordering> {
    let (x, y) = promote(a, b);
    match (x, y) {
        (Number::Small(x), Number::Small(y)) => Some(x.cmp(&y)),
        (Number::Integer(x), Number::Integer(y)) => Some(x.cmp(&y)),
        (Number::Rational(x), Number::Rational(y)) => Some(x.cmp(&y)),
        (Number::Real(Real::F32(x)), Number::Real(Real::F32(y))) => x.partial_cmp(&y),
        (Number::Real(Real::F64(x)), Number::Real(Real::F64(y))) => x.partial_cmp(&y),
        _ => None,
    }
}

#[test]
fn small_comparisons_and_ordering() {
    assert_eq!(
        cmp(&Number::from(2), &Number::from(3)),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        cmp(&Number::from(-3), &Number::from(2)),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        cmp(&Number::from(i64::MAX), &Number::from(i64::MIN)),
        Some(std::cmp::Ordering::Greater)
    );
    assert_eq!(
        cmp(&Number::from(5), &big(5)),
        Some(std::cmp::Ordering::Equal)
    );
    assert_eq!(
        cmp(&big(5), &Number::from(5)),
        Some(std::cmp::Ordering::Equal)
    );
    assert_eq!(
        cmp(&Number::from(4), &big(5)),
        Some(std::cmp::Ordering::Less)
    );
    assert_eq!(
        cmp(&big(5), &Number::from(5)),
        Some(std::cmp::Ordering::Equal)
    );
}

#[test]
fn small_conversions_and_display() {
    assert_eq!(Number::from(42i64).as_i64(), Some(42));
    assert_eq!(Number::from(i64::MIN).as_i64(), Some(i64::MIN));
    assert_eq!(Number::from(-1).as_u64(), None);
    assert_eq!(Number::from(7).as_u64(), Some(7));
    assert_eq!(Number::from(42).as_bigint(), Some(BigInt::from(42)));
    assert_eq!(
        Number::from(42).as_rational(),
        Some(BigRational::from_integer(BigInt::from(42)))
    );
    assert_eq!(Number::from(-5).to_string(), "-5");
    assert_eq!(Number::from(0).to_string(), "0");
    assert_eq!(format!("{}", Number::from(144).sqrt().unwrap()), "12");
    assert_eq!(
        Number::from(2).pow(&Number::from(10)),
        Some(Number::from(1024))
    );
    assert_eq!(
        Number::from(2).pow(&Number::from(100)),
        Some(Number::Integer(Box::new(BigInt::from(2).pow(100))))
    );
}

#[test]
fn pow_resource_limit_gives_up_instead_of_oom() {
    // Resource limit (OOM guard): `2^1_000_000` needs ~1M bits — below the limit, computed.
    let ok = Number::from(2).pow(&Number::from(1_000_000i64));
    assert!(matches!(ok, Some(Number::Integer(_))));
    // `2^2^24` needs 2^24 bits plus one — above the limit, give up (`None` → symbolic fallback).
    assert_eq!(Number::from(2).pow(&Number::from((1i64 << 24) + 1)), None);
    // Rational bases are limited the same way (the numerator/denominator blow up equally).
    let half = Number::Rational(Box::new(BigRational::new(BigInt::from(1), BigInt::from(2))));
    assert_eq!(half.pow(&Number::from(i64::from(u32::MAX))), None);
    // Negative exponents share the limit (the reciprocal has the same bit length).
    assert_eq!(Number::from(10).pow(&Number::from(-(1i64 << 25))), None);
}

#[test]
fn float_to_bigint_rejects_i64_overflow() {
    // M6 regression: floats beyond the `i64` range saturated on the cast and silently
    // produced `i64::MAX`; they must now be rejected (spec §9.2 round-trip guard).
    let big_f64 = Number::Real(Real::F64(1e19));
    assert_eq!(big_f64.as_bigint(), None);
    assert_eq!(big_f64.as_rational(), None);
    let big_f32 = Number::Real(Real::F32(1e19f32));
    assert_eq!(big_f32.as_bigint(), None);
    assert_eq!(big_f32.as_rational(), None);
    // 2^70 is integral as f64 but far beyond `i64`.
    let pow70 = Number::Real(Real::F64(2f64.powi(70)));
    assert_eq!(pow70.as_bigint(), None);
    assert_eq!(pow70.as_rational(), None);
    // Values inside the `i64` range keep converting exactly.
    assert_eq!(
        Number::Real(Real::F64(1e15)).as_bigint(),
        Some(BigInt::from(1_000_000_000_000_000i64))
    );
    assert_eq!(
        Number::Real(Real::F64(2f64.powi(62))).as_rational(),
        Some(BigRational::from_integer(BigInt::from(2).pow(62)))
    );
    // Fractional floats are rejected as before (spec §9.2).
    assert_eq!(Number::Real(Real::F64(1.5)).as_bigint(), None);
}

#[test]
fn rounded_digits_large_float_and_out_of_range_count() {
    // F7 regression: the digit count used to be cast unchecked (`digits as i32`), so an
    // out-of-range count wrapped to a bogus exponent, and an extreme count produced `NaN`/`Inf`
    // through `10f64.powi`. Both must now be rejected instead of returning a silently wrong value.
    let x = Number::Real(Real::F64(1.2345));
    assert_eq!(x.rounded_digits(i64::from(i32::MAX) + 1), None);
    assert_eq!(x.rounded_digits(i64::MIN), None);
    assert_eq!(x.rounded_digits(1000), None);
    assert_eq!(x.rounded_digits(-1000), None);

    // A very large float rounded to 0 digits is unchanged — no saturation to `i64::MAX`.
    let huge = Number::Real(Real::F64(1e300));
    assert_eq!(huge.rounded_digits(0), Some(Number::Real(Real::F64(1e300))));

    // In-range counts keep the existing rounding semantics exactly.
    assert_eq!(
        Number::Real(Real::F64(2.5)).rounded_digits(0),
        Some(Number::Real(Real::F64(3.0)))
    );
    let expected = (1.2345f64 * 100.0).round() / 100.0;
    assert_eq!(x.rounded_digits(2), Some(Number::Real(Real::F64(expected))));
}

#[test]
#[should_panic(expected = "division by zero")]
fn small_division_by_zero_panics() {
    let _ = Number::from(5) / Number::from(0);
}
