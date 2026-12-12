use super::*;

fn located(e: RuntimeError) -> RuntimeError {
    attach_span(e, prima_syntax::Span::new(4, 9))
}

#[test]
fn with_notes_delegates_kind_and_location() {
    let e = located(RuntimeError::WithNotes {
        notes: vec!["note".to_string()],
        help: Some("did you mean `x`?".into()),
        error: Box::new(RuntimeError::Type("bad".into())),
    });
    assert_eq!(e.kind(), "Type");
    assert_eq!(e.location(), Some(prima_syntax::Span::new(4, 9)));
}

#[test]
fn notes_and_help_collect_across_the_wrapper_chain() {
    let inner = RuntimeError::WithNotes {
        notes: vec!["inner note".to_string()],
        help: None,
        error: Box::new(RuntimeError::Type("root failure".into())),
    };
    let outer = RuntimeError::WithNotes {
        notes: vec!["outer note".to_string()],
        help: Some("did you mean `outer`?".into()),
        error: Box::new(inner),
    };
    // Outermost first; the wrapped error's text stays the display string only.
    assert_eq!(
        outer.notes(),
        vec!["outer note".to_string(), "inner note".to_string()]
    );
    assert_eq!(outer.help().as_deref(), Some("did you mean `outer`?"));
    assert_eq!(outer.to_string(), "type error: root failure");

    // `Located` is transparent to the walk.
    let e = located(RuntimeError::WithNotes {
        notes: vec!["n".to_string()],
        help: Some("h".into()),
        error: Box::new(RuntimeError::Collapse("c".into())),
    });
    assert_eq!(e.notes(), vec!["n".to_string()]);
    assert_eq!(e.help().as_deref(), Some("h"));
    assert_eq!(e.to_string(), "collapse error: c");
}

#[test]
fn notes_only_wrapper_has_no_help() {
    let e = RuntimeError::WithNotes {
        notes: vec!["n".to_string()],
        help: None,
        error: Box::new(RuntimeError::Type("m".into())),
    };
    assert_eq!(e.help(), None);
    assert_eq!(e.notes(), vec!["n".to_string()]);
}

#[test]
fn code_maps_categories_and_delegates_through_wrappers() {
    assert_eq!(RuntimeError::Type("m".into()).code(), "R0009");
    assert_eq!(RuntimeError::Overflow("o".into()).code(), "R0001");
    assert_eq!(RuntimeError::IndexOutOfBounds("i".into()).code(), "R0003");
    assert_eq!(RuntimeError::Undefined("u".into()).code(), "R0006");
    assert_eq!(RuntimeError::Domain("d".into()).code(), "R0005");
    assert_eq!(RuntimeError::Type("t".into()).code(), "R0009");
    assert_eq!(RuntimeError::Collapse("c".into()).code(), "R0010");
    let empty = RuntimeError::EmptyCollection("empty".into());
    assert_eq!(empty.code(), "R0014");
    assert_eq!(empty.kind(), "EmptyCollection");
    // `Located`/`WithNotes` delegate to the enclosed error's code.
    assert_eq!(located(empty.clone()).code(), "R0014");
    assert_eq!(empty.clone().with_help("h").code(), "R0014");
    assert_eq!(empty.with_note("n").code(), "R0014");
}

#[test]
fn value_problems_render_concretely() {
    let unequal = RuntimeError::invalid(
        "plot::line".into(),
        ValueProblem::UnequalLengths {
            left: "x",
            right: "y",
            first: 3,
            second: 4,
        },
    );
    assert_eq!(
        unequal.to_string(),
        "`plot::line` x and y must have equal length (3 vs 4)"
    );
    assert_eq!(unequal.code(), "R0011");

    let unsupported = RuntimeError::invalid(
        "plot::savefig".into(),
        ValueProblem::Unsupported {
            got: "png".into(),
            supported: "svg",
        },
    );
    assert_eq!(
        unsupported.to_string(),
        "`plot::savefig` unsupported `png`; supported: svg"
    );

    let grid = RuntimeError::invalid(
        "plot::heatmap".into(),
        ValueProblem::NotRectangular {
            row: 2,
            got: 3,
            expected: 4,
        },
    );
    assert_eq!(
        grid.to_string(),
        "`plot::heatmap` grid must be rectangular: row 2 has 3 columns, expected 4"
    );
}

#[test]
fn runtime_error_stays_compact() {
    // `Result<Value, RuntimeError>` is returned on every evaluation step; keep the error
    // payload from inflating the success path.
    assert!(
        std::mem::size_of::<RuntimeError>() <= 64,
        "RuntimeError grew to {} bytes",
        std::mem::size_of::<RuntimeError>()
    );
}

#[test]
fn call_errors_render_codes_and_kinds() {
    let arity = RuntimeError::Arity {
        callable: "f".into(),
        expected: Arity::Exact(2),
        got: 3,
    };
    assert_eq!(arity.to_string(), "`f` expects 2 argument(s), got 3");
    assert_eq!(arity.code(), "R0011");
    assert_eq!(arity.kind(), "Arity");
    assert_eq!(
        arity.with_note("n").to_string(),
        "`f` expects 2 argument(s), got 3"
    );

    let one_of = RuntimeError::Arity {
        callable: "norm".into(),
        expected: Arity::OneOf(&[1, 2]),
        got: 0,
    };
    assert_eq!(
        one_of.to_string(),
        "`norm` expects 1 or 2 argument(s), got 0"
    );
    assert_eq!(Arity::AtLeast(1).to_string(), "at least 1 argument(s)");

    let missing = RuntimeError::MissingArgument {
        callable: "f".into(),
        position: 1,
    };
    assert_eq!(missing.to_string(), "`f` missing argument 1");
    assert_eq!(missing.code(), "R0011");
    let missing_receiver = RuntimeError::MissingReceiver {
        callable: "String.len".into(),
    };
    assert_eq!(
        missing_receiver.to_string(),
        "`String.len` missing receiver"
    );

    let argument = RuntimeError::argument_type("f".into(), 1, "a number", "array".into());
    assert_eq!(
        argument.to_string(),
        "`f` argument 1 must be a number, got array"
    );
    assert_eq!(argument.code(), "R0009");
    let receiver = RuntimeError::receiver_type("String.len".into(), "a string", "number".into());
    assert_eq!(
        receiver.to_string(),
        "`String.len` expects a string receiver, got number"
    );
    assert_eq!(receiver.code(), "R0009");
}
