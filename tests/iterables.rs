// Unified iteration protocol for `for`/`parfor` (spec §11.7/§14/§17.2): any iterable source
// (Array, Tuple, Dict keys, Set, String characters) and destructuring loop bindings.
use prima_core::{Number, Value};
use prima_runtime::Evaluator;

fn eval(src: &str) -> Value {
    prima_stdlib::init();
    Evaluator::new().eval_value(src).expect("eval failed")
}

fn eval_fmt(src: &str) -> String {
    prima_stdlib::init();
    let mut ev = Evaluator::new();
    let v = ev.eval_value(src).expect("eval failed");
    ev.format_value(&v)
}

#[test]
fn for_over_array_tuple_dict_set_and_string() {
    assert_eq!(
        eval("let mut s = 0; for x in [1, 2, 3] { s += x; } s"),
        Value::Number(Number::from(6))
    );
    assert_eq!(
        eval("let mut s = 0; for x in (4, 5) { s += x; } s"),
        Value::Number(Number::from(9))
    );
    assert_eq!(
        eval_fmt("let mut keys = []; for k in {\"b\": 2, \"a\": 1} { keys.push(k); } keys"),
        "[a, b]"
    );
    assert_eq!(
        eval_fmt("let mut out = []; for x in {3, 1, 2} { out.push(x); } out"),
        "[1, 2, 3]"
    );
    assert_eq!(
        eval_fmt("let mut chars = []; for c in \"hi\" { chars.push(c); } chars"),
        "[h, i]"
    );
}

#[test]
fn for_bindings_support_patterns() {
    assert_eq!(
        eval_fmt(
            "let mut out = []; for (i, c) in zip([10, 20], [\"a\", \"b\"]) { out.push(i); } out"
        ),
        "[10, 20]"
    );
    assert_eq!(
        eval("let mut s = 0; for (k, v) in [(\"a\", 1), (\"b\", 2)] { s += v; } s"),
        Value::Number(Number::from(3))
    );
}

#[test]
fn loop_variable_is_block_scoped_and_source_evaluated_once() {
    assert_eq!(
        eval("let i = 99; let mut s = 0; for i in [1, 2] { s += i; } s * 100 + i"),
        Value::Number(Number::from(399))
    );
    assert_eq!(
        eval("let mut xs = [1, 2]; let mut n = 0; for x in xs { n += 1; xs.push(x); } n"),
        Value::Number(Number::from(2))
    );
}

#[test]
fn return_propagates_out_of_iterable_loop() {
    assert_eq!(
        eval(
            "fn first_big(xs: Array<Integer>) -> Integer { for x in xs { if x > 5 { return x; } } 0 } first_big([1, 7, 9])"
        ),
        Value::Number(Number::from(7))
    );
}

#[test]
fn non_iterable_source_is_a_type_error() {
    prima_stdlib::init();
    let err = Evaluator::new()
        .eval_value("for x in 5 { print(x); }")
        .expect_err("numbers are not iterable");
    assert!(err.to_string().contains("not iterable"), "got: {err}");
}

#[test]
fn parfor_accepts_iterables() {
    assert_eq!(
        eval_fmt("let mut out = [0, 0, 0]; parfor x in [1, 2, 3] { out[x - 1] = x * 10; } out"),
        "[10, 20, 30]"
    );
}
