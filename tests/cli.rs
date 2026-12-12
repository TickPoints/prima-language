use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn run_parses_example() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("examples/simple.pra")
        .assert()
        .success();
}

#[test]
fn run_reports_syntax_errors() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("examples/broken.pra")
        .assert()
        .failure()
        .stderr(predicate::str::contains("error"))
        .stderr(predicate::str::contains("-->"));
}

#[test]
fn run_broadcast_example() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("examples/broadcast.pra")
        .assert()
        .success()
        .stdout("[1, 4, 9]\n[11, 12, 13]\n[1, 2, 3, 10, 20, 30]\n[1, 4, 9]\n");
}

#[test]
fn run_tex_example() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("examples/tex_literals.pra")
        .assert()
        .success()
        .stdout("\\sqrt{2} + \\pi\n");
}

#[test]
fn run_euler_identity_example() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("examples/euler_identity.pra")
        .assert()
        .success()
        .stdout("0\n");
}

#[test]
fn run_rational_arithmetic_example() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("examples/rational_arithmetic.pra")
        .assert()
        .success()
        .stdout("\\frac{11}{15}\n1\n");
}

#[test]
fn run_differentiation_example() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("examples/differentiation.pra")
        .assert()
        .success()
        .stdout("2 x + \\cos\\left(x\\right)\n-\\left(\\sin\\left(x\\right)\\right) + 2\n2 x y\nx^{2} + 3 \\left(y^{2}\\right)\n(2 x, 2 y)\n1\n9\n");
}

#[test]
fn run_parfor_example() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("examples/parfor.pra")
        .assert()
        .success()
        .stdout("[0, 1, 4, 9, 16, 25]\n[100, 0, 104, 0, 116, 0]\n[0, 1, 2, 3] [10, 9, 8, 7]\n");
}

#[test]
fn run_parallel_broadcast_example() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("examples/parallel.pra")
        .assert()
        .success()
        .stdout("1 3996002\n1 8994002\n");
}

#[test]
fn run_all_examples_succeed() {
    let examples = [
        "broadcast.pra",
        "tex_literals.pra",
        "euler_identity.pra",
        "rational_arithmetic.pra",
        "symbolic_math.pra",
        "pipeline.pra",
        "number_literals.pra",
        "simple.pra",
        "config_fraction.pra",
        "config_simplify.pra",
        "loop_optimization.pra",
        "collapse.pra",
        "control_flow.pra",
        "try_catch.pra",
        "imports.pra",
        "for_step.pra",
        "classes.pra",
        "patterns.pra",
        "differentiation.pra",
        "parfor.pra",
        "parallel.pra",
        "console_io.pra",
        "arrays.pra",
        "dict_set.pra",
        "comprehension.pra",
        "convenience.pra",
        "linear_algebra.pra",
        "stats.pra",
        "io.pra",
        "physics.pra",
        "sys_time.pra",
        "mymath.pra",
        "fstring.pra",
        "jit.pra",
        "autodiff.pra",
        "opt_levels.pra",
        "builtin_layers.pra",
        "capi.pra",
        "strings.pra",
        "collections.pra",
        "number_methods.pra",
    ];
    for name in examples {
        Command::cargo_bin("prima")
            .unwrap()
            .arg("run")
            .arg(format!("examples/{name}"))
            .assert()
            .success();
    }
}

#[test]
fn repl_evaluates_input() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("repl")
        .write_stdin("1 + 2\n:q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("3"));
}

#[test]
fn repl_multiline_completes() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("repl")
        .write_stdin("let f(x) = x^2\nf(3)\n:q\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("9"));
}

#[test]
fn fmt_rewrites_file_in_place() {
    let mut file = std::env::temp_dir();
    file.push(format!("prima_fmt_{}.pra", std::process::id()));
    std::fs::write(&file, "let a=1;let b=2;").unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("fmt")
        .arg("-w")
        .arg(&file)
        .assert()
        .success();
    let content = std::fs::read_to_string(&file).unwrap();
    assert!(
        content.contains("let a = 1;\nlet b = 2;"),
        "got {content:?}"
    );
    let _ = std::fs::remove_file(&file);
}

#[test]
fn fmt_check_detects_unformatted() {
    let mut file = std::env::temp_dir();
    file.push(format!("prima_fmt_check_{}.pra", std::process::id()));
    std::fs::write(&file, "let a=1;let b=2;").unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("fmt")
        .arg("--check")
        .arg(&file)
        .assert()
        .failure();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("fmt")
        .arg("-w")
        .arg(&file)
        .assert()
        .success();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("fmt")
        .arg("--check")
        .arg(&file)
        .assert()
        .success();
    let _ = std::fs::remove_file(&file);
}

#[test]
fn test_runs_examples() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("test")
        .arg("examples/")
        .assert()
        .success()
        .stdout(predicate::str::contains("passed"));
}

#[test]
fn test_reports_failure() {
    let mut dir = std::env::temp_dir();
    dir.push(format!("prima_test_fail_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bad.pra"), "let x = 1/0;\n").unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("test")
        .arg(&dir)
        .assert()
        .failure()
        .stdout(predicate::str::contains("FAIL"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn doc_lists_definitions() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("doc")
        .arg("examples/classes.pra")
        .assert()
        .success()
        .stdout(predicate::str::contains("class"))
        .stdout(predicate::str::contains("increment"));
}

#[test]
fn doc_stdlib_outputs_module_docs() {
    // `prima doc --stdlib` lists the embedded stdlib modules offline (spec §20).
    Command::cargo_bin("prima")
        .unwrap()
        .arg("doc")
        .arg("--stdlib")
        .assert()
        .success()
        .stdout(predicate::str::contains("core::string"))
        .stdout(predicate::str::contains("to_upper"))
        .stdout(predicate::str::contains("core::array"))
        .stdout(predicate::str::contains("core::number"))
        .stdout(predicate::str::contains("symmetric_difference"))
        .stdout(predicate::str::contains("linalg"));
}

#[test]
fn doc_stdlib_test_reports_blocks() {
    // `--stdlib --test` must validate the embedded modules, not silently render Markdown.
    Command::cargo_bin("prima")
        .unwrap()
        .args(["doc", "--stdlib", "--test"])
        .assert()
        .success()
        .stdout(predicate::str::contains("passed"))
        .stdout(predicate::str::contains("failed"));
}

#[test]
fn doc_stdlib_run_requires_test() {
    Command::cargo_bin("prima")
        .unwrap()
        .args(["doc", "--stdlib", "--run"])
        .assert()
        .failure();
}

#[test]
fn doc_class_member_example_keeps_fence_lines() {
    let mut file = std::env::temp_dir();
    file.push(format!("prima_docmember_{}.pra", std::process::id()));
    std::fs::write(
        &file,
        "class Demo {\n    /// Splits text.\n    ///\n    /// ```pra\n    /// let s = \"a,b\".split(\",\");\n    /// println(s);\n    /// // expect: [a, b]\n    /// ```\n    pub fn split(self, sep: String) -> Array<String> @builtin,\n}\n",
    )
    .unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("doc")
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::contains("```pra\n"))
        .stdout(predicate::str::contains("Splits text."));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn doc_writes_markdown_to_output_file() {
    let mut out = std::env::temp_dir();
    out.push(format!("prima_doc_{}.md", std::process::id()));
    Command::cargo_bin("prima")
        .unwrap()
        .arg("doc")
        .arg("examples/classes.pra")
        .arg("-o")
        .arg(&out)
        .assert()
        .success();
    let text = std::fs::read_to_string(&out).expect("doc output file written");
    assert!(text.contains("# Module"), "unexpected doc output: {text}");
    let _ = std::fs::remove_file(&out);
}

#[test]
fn doc_comment_renders_in_doc_output() {
    // A `///` doc comment is part of the AST and shows up in `prima doc` (spec §4.1/§20).
    let mut file = std::env::temp_dir();
    file.push(format!("prima_doccomment_{}.pra", std::process::id()));
    std::fs::write(&file, "/// Adds two integers.\n/// Returns the sum.\npub fn add(a: Integer, b: Integer) -> Integer { a + b }\n")
        .unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("doc")
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::contains("Adds two integers."))
        .stdout(predicate::str::contains("Returns the sum."));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn run_emits_overload_warning() {
    let mut file = std::env::temp_dir();
    file.push(format!("prima_warn_{}.pra", std::process::id()));
    std::fs::write(
        &file,
        "class V { pub x: F64 }\nimpl ops::Add for V { fn add(self, rhs) -> V { V { x: self.x } } }\nlet a = V { x: 1 };\na + a;\n",
    )
    .unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg(&file)
        .assert()
        .success()
        .stderr(predicate::str::contains("W0005"));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn run_method_error_attaches_doc_note_and_did_you_mean() {
    // A failed `String` method call renders a note with the suggested method's doc (spec §16.4).
    let mut file = std::env::temp_dir();
    file.push(format!("prima_methnote_{}.pra", std::process::id()));
    std::fs::write(&file, "let s = \"hi\";\nprint(s.toupper());\n").unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg(&file)
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "unknown `String` method `toupper`",
        ))
        .stderr(predicate::str::contains("to_upper"))
        .stderr(predicate::str::contains("did you mean"));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn check_warns_dangling_doc_comment() {
    // A `///` with no following item warns W0007 (spec §16.5) and does not fail the check.
    let mut file = std::env::temp_dir();
    file.push(format!("prima_dangling_{}.pra", std::process::id()));
    std::fs::write(&file, "let x = 1;\n/// nothing follows\n").unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("check")
        .arg(&file)
        .assert()
        .success()
        .stderr(predicate::str::contains("W0007"));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn check_rejects_newline_separated_statements() {
    // Newline-separated statements are a hard parse error (E0011, spec §4.2).
    let mut file = std::env::temp_dir();
    file.push(format!("prima_deny_{}.pra", std::process::id()));
    std::fs::write(&file, "let a = 1\nlet b = 2\n").unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("check")
        .arg(&file)
        .assert()
        .failure()
        .stderr(predicate::str::contains("E0011"));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn check_reports_type_errors() {
    let src = "let x: F64 = sqrt(2);\n";
    let mut file = std::env::temp_dir();
    file.push(format!("prima_check_{}.pra", std::process::id()));
    std::fs::write(&file, src).unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("check")
        .arg(&file)
        .assert()
        .failure()
        .stderr(predicate::str::contains("type mismatch"))
        .stderr(predicate::str::contains("-->"));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn run_reports_located_runtime_errors() {
    let src = "let a = 1;\nlet b = a + (1/0);\n";
    let mut file = std::env::temp_dir();
    file.push(format!("prima_run_err_{}.pra", std::process::id()));
    std::fs::write(&file, src).unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg(&file)
        .assert()
        .failure()
        .stderr(predicate::str::contains("division by zero"))
        .stderr(predicate::str::contains("-->"));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn check_passes_clean_file() {
    let src = "let y: F64 = to_f64(sqrt(2));\n";
    let mut file = std::env::temp_dir();
    file.push(format!("prima_check_ok_{}.pra", std::process::id()));
    std::fs::write(&file, src).unwrap();
    Command::cargo_bin("prima")
        .unwrap()
        .arg("check")
        .arg(&file)
        .assert()
        .success();
    let _ = std::fs::remove_file(&file);
}

#[test]
fn parse_dumps_ast() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("parse")
        .arg("examples/simple.pra")
        .assert()
        .success()
        .stdout(predicate::str::contains("Program {"));
}

#[test]
fn run_missing_file_fails() {
    Command::cargo_bin("prima")
        .unwrap()
        .arg("run")
        .arg("does_not_exist.pra")
        .assert()
        .failure();
}
