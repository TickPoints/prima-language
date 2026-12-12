//! Read-only helpers added to the builtin classes (spec §18.1 extension): array slicing and
//! repetition, dict merge/invert, set/tuple conversion, and Option/Result bridging.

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

fn s(v: &str) -> Value {
    Value::String(v.into())
}

fn arr(items: Vec<Value>) -> Value {
    Value::Array(items.into())
}

fn eval_err(src: &str) -> prima_runtime::RuntimeError {
    prima_stdlib::init();
    Evaluator::new()
        .eval_value(src)
        .expect_err("expected a runtime error")
}

#[test]
fn array_slice_matches_python_bounds() {
    assert_eq!(
        eval("[10, 20, 30, 40].slice(1, 3)"),
        arr(vec![n(20), n(30)])
    );
    assert_eq!(eval("[10, 20, 30, 40].slice(-2, -1)"), arr(vec![n(30)]));
    assert_eq!(eval("[10, 20, 30, 40].slice(3, 1)"), arr(vec![]));
    assert_eq!(
        eval("[10, 20, 30, 40].slice(-99, 99)"),
        arr(vec![n(10), n(20), n(30), n(40)])
    );
}

#[test]
fn array_concat_and_repeat_are_non_mutating() {
    assert_eq!(
        eval("let a = [1, 2];\nlet b = a.concat([3]);\n(a, b)"),
        Value::Tuple(vec![arr(vec![n(1), n(2)]), arr(vec![n(1), n(2), n(3)])].into())
    );
    assert_eq!(eval("[1, 2].repeat(2)"), arr(vec![n(1), n(2), n(1), n(2)]));
    assert_eq!(eval("[1, 2].repeat(0)"), arr(vec![]));
    assert_eq!(eval("[1, 2].repeat(-1)"), arr(vec![]));
}

#[test]
fn dict_get_or_merge_and_invert() {
    assert_eq!(eval(r#"{"a": 1}.get_or("a", 0)"#), n(1));
    assert_eq!(eval(r#"{"a": 1}.get_or("b", 0)"#), n(0));
    assert_eq!(eval(r#"{"a": 1}.merge({"b": 2}).len()"#), n(2));
    assert_eq!(eval(r#"{"a": 1}.merge({"a": 9})["a"]"#), n(9));
    assert_eq!(eval(r#"{"a": 1, "b": 2}.invert()[2]"#), s("b"));
}

#[test]
fn dict_invert_rejects_unhashable_values() {
    assert!(eval_err(r#"{"a": [1]}.invert()"#).code().starts_with('R'));
}

#[test]
fn set_and_tuple_to_array() {
    assert_eq!(eval("{1, 2, 3}.to_array()"), arr(vec![n(1), n(2), n(3)]));
    assert_eq!(
        eval("(1, \"a\", 2).to_array()"),
        arr(vec![n(1), s("a"), n(2)])
    );
}

#[test]
fn option_and_result_bridge_values() {
    assert_eq!(
        eval("Some(3).ok_or(\"missing\")"),
        Value::Result(Ok(Box::new(n(3))))
    );
    assert_eq!(
        eval("None().ok_or(\"missing\")"),
        Value::Result(Err(Box::new("missing".into())))
    );
    assert_eq!(eval("Ok(3).ok()"), Value::Option(Some(Box::new(n(3)))));
    assert_eq!(eval("Err(\"bad\").ok()"), Value::Option(None));
    assert_eq!(
        eval("Err(\"bad\").err()"),
        Value::Option(Some(Box::new(s("bad"))))
    );
    assert_eq!(eval("Ok(3).err()"), Value::Option(None));
}
