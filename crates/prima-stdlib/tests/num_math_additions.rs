#![cfg(feature = "advanced")]
//! `num` / `math` additions (spec §18.3/§18.6): exact integer helpers, bounded randomness, and
//! simple floating-point utilities.

use prima_core::{Number, Value};
use prima_runtime::Evaluator;

fn eval(src: &str) -> Value {
    prima_stdlib::init();
    Evaluator::new()
        .eval_value(src)
        .unwrap_or_else(|e| panic!("eval failed for {src:?}: {e}"))
}

fn n(i: i64) -> Value {
    Value::Number(Number::from(i))
}

fn ok(v: Value) -> Value {
    match v {
        Value::Result(Ok(inner)) => *inner,
        other => panic!("expected Ok, got {other:?}"),
    }
}

fn err(v: Value) -> String {
    match v {
        Value::Result(Err(message)) => *message,
        other => panic!("expected Err, got {other:?}"),
    }
}

#[test]
fn factorial_and_binomial_are_exact() {
    assert_eq!(ok(eval("import num;\nnum::factorial(5)")), n(120));
    assert_eq!(ok(eval("import num;\nnum::binomial(10, 3)")), n(120));
    assert_eq!(
        err(eval("import num;\nnum::factorial(-1)")),
        "factorial: n must be >= 0"
    );
    assert_eq!(
        err(eval("import num;\nnum::binomial(3, 4)")),
        "binomial: require 0 <= k <= n"
    );
}

#[test]
fn divisors_sqrt_and_bit_count_cover_edges() {
    assert_eq!(
        ok(eval("import num;\nnum::divisors(12)")),
        Value::Array(vec![n(1), n(2), n(3), n(4), n(6), n(12)].into())
    );
    assert_eq!(ok(eval("import num;\nnum::integer_sqrt(17)")), n(4));
    assert_eq!(eval("import num;\nnum::is_square(49)"), Value::Bool(true));
    assert_eq!(eval("import num;\nnum::is_square(50)"), Value::Bool(false));
    assert_eq!(eval("import num;\nnum::is_square(-1)"), Value::Bool(false));
    assert_eq!(ok(eval("import num;\nnum::bit_count(255)")), n(8));
    assert_eq!(ok(eval("import num;\nnum::bit_count(0)")), n(0));
    assert_eq!(
        err(eval("import num;\nnum::integer_sqrt(-1)")),
        "integer_sqrt: n must be >= 0"
    );
}

#[test]
fn random_float_stays_in_range_and_choice_rejects_empty() {
    let src = "\
import num;
let mut ok = true;
for i in 0..100 {
    let x = num::random_float(0.0, 1.0);
    if !(x >= 0.0 && x < 1.0) {
        ok = false;
    }
}
ok";
    assert_eq!(eval(src), Value::Bool(true));
    assert!(matches!(
        eval("import num;\nnum::random_choice([1, 2, 3])"),
        Value::Number(_)
    ));
    assert_eq!(
        err(eval("import num;\nnum::random_choice([])")),
        "random_choice values must not be empty"
    );
}

#[test]
fn math_clamp_lerp_and_smoothstep_are_stable() {
    assert_eq!(
        ok(eval("import math;\nmath::clamp(5.0, 0.0, 3.0)")),
        Value::Number(Number::from(3.0))
    );
    assert_eq!(
        ok(eval("import math;\nmath::clamp(-1.0, 0.0, 3.0)")),
        Value::Number(Number::from(0.0))
    );
    assert_eq!(
        eval("import math;\nmath::lerp(0.0, 10.0, 0.5)"),
        Value::Number(Number::from(5.0))
    );
    assert_eq!(
        eval("import math;\nmath::smoothstep(0.0, 1.0, -1.0)"),
        Value::Number(Number::from(0.0))
    );
    assert_eq!(
        eval("import math;\nmath::smoothstep(0.0, 1.0, 2.0)"),
        Value::Number(Number::from(1.0))
    );
    assert_eq!(
        eval("import math;\nmath::is_close(1.0, 1.0 + 1e-12, 1e-9, 0.0)"),
        Value::Bool(true)
    );
    assert_eq!(
        eval("import math;\nmath::is_close(1.0, 2.0, 1e-9, 0.0)"),
        Value::Bool(false)
    );
}
