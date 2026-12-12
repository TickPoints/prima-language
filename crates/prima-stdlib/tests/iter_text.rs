//! `iter` / `text` module behavior (spec §18.6 extension): pure-Prima helpers for array processing
//! and text manipulation. Edge cases pin empty input, invalid sizes, Unicode scalar handling, and
//! `Result` failure values.

use prima_core::{Number, Value};
use prima_runtime::{Evaluator, RuntimeError};

fn eval(src: &str) -> Value {
    prima_stdlib::init();
    Evaluator::new()
        .eval_value(src)
        .unwrap_or_else(|e| panic!("eval failed for {src:?}: {e}"))
}

fn eval_err(src: &str) -> RuntimeError {
    prima_stdlib::init();
    Evaluator::new()
        .eval_value(src)
        .expect_err("expected a runtime error")
}

fn n(i: i64) -> Value {
    Value::Number(Number::from(i))
}

fn arr(items: Vec<Value>) -> Value {
    Value::Array(items.into())
}

fn string(s: &str) -> Value {
    Value::String(s.into())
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

fn as_str(v: Value) -> String {
    match v {
        Value::String(s) => s.to_string(),
        other => panic!("expected String, got {other:?}"),
    }
}

fn as_bool(v: Value) -> bool {
    match v {
        Value::Bool(b) => b,
        other => panic!("expected Bool, got {other:?}"),
    }
}

fn as_int(v: Value) -> i64 {
    match v {
        Value::Number(n) => n.as_i64().expect("integer"),
        other => panic!("expected Integer, got {other:?}"),
    }
}

#[test]
fn iter_and_text_modules_import() {
    assert!(matches!(eval("import iter;\n1"), Value::Number(_)));
    assert!(matches!(eval("import text;\n1"), Value::Number(_)));
}

#[test]
fn chunks_and_windows_cover_empty_and_short_inputs() {
    assert_eq!(
        ok(eval("import iter;\niter::chunks([1, 2, 3, 4, 5], 2)")),
        arr(vec![
            arr(vec![n(1), n(2)]),
            arr(vec![n(3), n(4)]),
            arr(vec![n(5)])
        ])
    );
    assert_eq!(ok(eval("import iter;\niter::chunks([], 2)")), arr(vec![]));
    assert_eq!(
        ok(eval("import iter;\niter::windows([1, 2, 3], 2)")),
        arr(vec![arr(vec![n(1), n(2)]), arr(vec![n(2), n(3)])])
    );
    assert_eq!(ok(eval("import iter;\niter::windows([1], 2)")), arr(vec![]));
    assert_eq!(
        err(eval("import iter;\niter::chunks([1], 0)")),
        "chunks: size must be >= 1"
    );
    assert_eq!(
        err(eval("import iter;\niter::windows([1], 0)")),
        "windows: size must be >= 1"
    );
}

#[test]
fn flatten_and_flatten_deep_handle_nesting() {
    assert_eq!(
        eval("import iter;\niter::flatten([1, [2, 3], 4])"),
        arr(vec![n(1), n(2), n(3), n(4)])
    );
    assert_eq!(
        eval("import iter;\niter::flatten_deep([1, [2, [3, 4]]])"),
        arr(vec![n(1), n(2), n(3), n(4)])
    );
    assert_eq!(eval("import iter;\niter::flatten([])"), arr(vec![]));
    assert_eq!(eval("import iter;\niter::flatten_deep([])"), arr(vec![]));
}

#[test]
fn unique_preserves_first_occurrence_and_rejects_unhashable_values() {
    assert_eq!(
        eval("import iter;\niter::unique([3, 1, 3, 2, 1])"),
        arr(vec![n(3), n(1), n(2)])
    );
    assert_eq!(eval("import iter;\niter::unique([])"), arr(vec![]));
    assert!(
        eval_err("import iter;\niter::unique([[1], [1]])")
            .code()
            .starts_with('R')
    );
}

#[test]
fn dedup_removes_only_adjacent_duplicates() {
    assert_eq!(
        eval("import iter;\niter::dedup([1, 1, 2, 2, 1])"),
        arr(vec![n(1), n(2), n(1)])
    );
    assert_eq!(eval("import iter;\niter::dedup([])"), arr(vec![]));
}

#[test]
fn rotations_normalize_negative_and_large_counts() {
    assert_eq!(
        eval("import iter;\niter::rotate_left([1, 2, 3, 4], 1)"),
        arr(vec![n(2), n(3), n(4), n(1)])
    );
    assert_eq!(
        eval("import iter;\niter::rotate_left([1, 2, 3, 4], -1)"),
        arr(vec![n(4), n(1), n(2), n(3)])
    );
    assert_eq!(
        eval("import iter;\niter::rotate_right([1, 2, 3, 4], 1)"),
        arr(vec![n(4), n(1), n(2), n(3)])
    );
    assert_eq!(
        eval("import iter;\niter::rotate_left([1, 2, 3, 4], 9)"),
        arr(vec![n(2), n(3), n(4), n(1)])
    );
    assert_eq!(eval("import iter;\niter::rotate_left([], 3)"), arr(vec![]));
}

#[test]
fn take_and_drop_clamp_bounds() {
    assert_eq!(
        eval("import iter;\niter::take([1, 2, 3, 4], 2)"),
        arr(vec![n(1), n(2)])
    );
    assert_eq!(eval("import iter;\niter::take([1, 2], 0)"), arr(vec![]));
    assert_eq!(
        eval("import iter;\niter::take([1, 2], 9)"),
        arr(vec![n(1), n(2)])
    );
    assert_eq!(
        eval("import iter;\niter::drop([1, 2, 3, 4], 2)"),
        arr(vec![n(3), n(4)])
    );
    assert_eq!(
        eval("import iter;\niter::drop([1, 2], -1)"),
        arr(vec![n(1), n(2)])
    );
    assert_eq!(eval("import iter;\niter::drop([1, 2], 9)"), arr(vec![]));
}

#[test]
fn binary_search_reports_found_missing_and_unsorted() {
    assert_eq!(
        as_int(ok(eval(
            "import iter;\niter::binary_search([1, 3, 5, 7], 5)"
        ))),
        2
    );
    assert_eq!(
        err(eval("import iter;\niter::binary_search([1, 3, 5, 7], 4)")),
        "binary_search: not found"
    );
    assert_eq!(
        err(eval("import iter;\niter::binary_search([3, 1, 2], 2)")),
        "binary_search: input is not sorted"
    );
}

#[test]
fn permutations_and_combinations_cover_empty_and_bounds() {
    assert_eq!(
        ok(eval("import iter;\niter::permutations([1, 2], 2)")),
        arr(vec![arr(vec![n(1), n(2)]), arr(vec![n(2), n(1)])])
    );
    assert_eq!(
        ok(eval("import iter;\niter::permutations([1, 2], 0)")),
        arr(vec![arr(vec![])])
    );
    assert_eq!(
        ok(eval("import iter;\niter::permutations([1, 2], 3)")),
        arr(vec![])
    );
    assert_eq!(
        err(eval("import iter;\niter::permutations([1], -1)")),
        "permutations: k must be >= 0"
    );
    assert_eq!(
        ok(eval("import iter;\niter::combinations([1, 2, 3], 2)")),
        arr(vec![
            arr(vec![n(1), n(2)]),
            arr(vec![n(1), n(3)]),
            arr(vec![n(2), n(3)])
        ])
    );
    assert_eq!(
        ok(eval("import iter;\niter::combinations([1, 2], 0)")),
        arr(vec![arr(vec![])])
    );
}

#[test]
fn wrap_keeps_long_words_whole_and_rejects_zero_width() {
    assert_eq!(
        ok(eval(
            "import text;\ntext::wrap(\"the quick brown fox\", 10)"
        )),
        arr(vec![string("the quick"), string("brown fox")])
    );
    assert_eq!(
        ok(eval("import text;\ntext::wrap(\"abcdef gh\", 3)")),
        arr(vec![string("abcdef"), string("gh")])
    );
    assert_eq!(ok(eval("import text;\ntext::wrap(\"\", 3)")), arr(vec![]));
    assert_eq!(
        err(eval("import text;\ntext::wrap(\"a\", 0)")),
        "wrap: width must be >= 1"
    );
}

#[test]
fn truncate_counts_unicode_scalars() {
    assert_eq!(
        as_str(ok(eval(
            "import text;\ntext::truncate(\"hello world\", 8, \"...\")"
        ))),
        "hello..."
    );
    assert_eq!(
        as_str(ok(eval(
            "import text;\ntext::truncate(\"héllo\", 3, \"…\")"
        ))),
        "hé…"
    );
    assert_eq!(
        as_str(ok(eval(
            "import text;\ntext::truncate(\"abcdef\", 0, \"…\")"
        ))),
        ""
    );
    assert_eq!(
        as_str(ok(eval(
            "import text;\ntext::truncate(\"abcdef\", 1, \"...\")"
        ))),
        "."
    );
    assert_eq!(
        err(eval("import text;\ntext::truncate(\"a\", -1, \"…\")")),
        "truncate: max must be >= 0"
    );
}

#[test]
fn indent_and_dedent_preserve_line_structure() {
    assert_eq!(
        as_str(eval("import text;\ntext::indent(\"a\\nb\", \"> \")")),
        "> a\n> b"
    );
    assert_eq!(
        as_str(eval("import text;\ntext::indent(\"a\\n\\nb\", \"> \")")),
        "> a\n\n> b"
    );
    assert_eq!(
        as_str(eval("import text;\ntext::dedent(\"    a\\n  b\\n    c\")")),
        "  a\nb\n  c"
    );
    assert_eq!(as_str(eval("import text;\ntext::dedent(\"\")")), "");
}

#[test]
fn slugify_and_palindrome_handle_punctuation() {
    assert_eq!(
        as_str(eval("import text;\ntext::slugify(\"Hello, World!\")")),
        "hello-world"
    );
    assert_eq!(
        as_str(eval("import text;\ntext::slugify(\"  -- A  b -- \")")),
        "a-b"
    );
    assert_eq!(
        as_str(eval("import text;\ntext::slugify(\"Héllo, World!\")")),
        "h-llo-world"
    );
    assert!(as_bool(eval(
        "import text;\ntext::is_palindrome(\"A man, a plan, a canal: Panama\")"
    )));
    assert!(!as_bool(eval("import text;\ntext::is_palindrome(\"abc\")")));
}

#[test]
fn levenshtein_normalize_and_word_count_are_stable() {
    assert_eq!(
        as_int(eval(
            "import text;\ntext::levenshtein(\"kitten\", \"sitting\")"
        )),
        3
    );
    assert_eq!(
        as_int(eval("import text;\ntext::levenshtein(\"\", \"\")")),
        0
    );
    assert_eq!(
        as_int(eval("import text;\ntext::levenshtein(\"a\", \"\")")),
        1
    );
    assert_eq!(
        as_str(eval(
            "import text;\ntext::normalize_whitespace(\"  a   b\\tc \")"
        )),
        "a b c"
    );
    assert_eq!(
        as_int(eval("import text;\ntext::word_count(\"one two  three\")")),
        3
    );
    assert_eq!(as_int(eval("import text;\ntext::word_count(\"\")")), 0);
}
