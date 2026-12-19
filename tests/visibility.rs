// Visibility model (spec §4.5/§15.2, appendix C `E0032`/`E0062`): `pub(mod)`/private module items
// and class members are rejected across module boundaries with `E0032`, both at runtime and in
// `prima check`; `pub(mod)` stays usable inside the defining module.
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use prima_runtime::Evaluator;
use prima_runtime::check::check_path_checked;

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        let dir = std::env::temp_dir().join(format!(
            "prima_vis_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::write(&p, content).unwrap();
        p
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(dir: &TempDir, main: &str) -> Result<String, prima_runtime::RuntimeError> {
    let out = Rc::new(RefCell::new(String::new()));
    let out_c = Rc::clone(&out);
    let mut ev = Evaluator::with_sink(move |s| out_c.borrow_mut().push_str(&s));
    let root = dir.write("main.pra", main);
    ev.eval_file(&root)?;
    Ok(out.borrow().clone())
}

const LIB: &str = "\
pub fn helper(x: Integer) -> Integer { x + 1 }
pub(mod) fn modonly(x: Integer) -> Integer { x + 2 }
fn secret(x: Integer) -> Integer { x + 3 }
pub fn via_modonly(x: Integer) -> Integer { modonly(x) }
pub class Vec2 {
    pub x: F64,
    pub(mod) y: F64,
    hidden: F64,
    pub fn new(x: F64, y: F64) -> Self { Vec2 { x, y, hidden: 0.0 } }
    pub fn sum(self) -> F64 { self.x + self.y }
    pub(mod) fn norm(self) -> F64 { sqrt(self.x^2 + self.y^2) }
    fn priv_fn(self) -> F64 { self.hidden }
    pub fn read_modonly(self) -> F64 { self.norm() }
}
pub fn make_internal() -> F64 { Vec2::new(3.0, 4.0).norm() }
";

fn lib() -> &'static str {
    LIB
}

#[test]
fn pub_mod_items_and_members_work_within_the_defining_module() {
    let dir = TempDir::new();
    dir.write("m.pra", lib());
    assert_eq!(
        run(
            &dir,
            "import m;\nprintln(m::via_modonly(1));\nprintln(m::make_internal());"
        )
        .unwrap(),
        "3\n5\n"
    );
}

#[test]
fn private_and_pub_mod_items_rejected_across_modules() {
    let dir = TempDir::new();
    dir.write("m.pra", lib());
    for (src, needle) in [
        ("import m;\nm::modonly(1)", "modonly"),
        ("import m;\nm::secret(1)", "secret"),
        ("from m import modonly;\n1", "modonly"),
        ("from m import secret;\n1", "secret"),
    ] {
        let err = run(&dir, src).expect_err(src);
        assert_eq!(err.code(), "E0032", "{src}: {err}");
        assert!(err.to_string().contains(needle), "{src}: {err}");
    }
}

#[test]
fn private_and_pub_mod_class_members_rejected_across_modules() {
    let dir = TempDir::new();
    dir.write("m.pra", lib());
    for src in [
        "import m;\nlet v = m::Vec2::new(3.0, 4.0);\nv.norm()",
        "import m;\nlet v = m::Vec2::new(3.0, 4.0);\nv.priv_fn()",
        "import m;\nlet v = m::Vec2::new(3.0, 4.0);\nprintln(v.y)",
        "from m import Vec2;\nlet v = Vec2 { x: 1.0, y: 2.0, hidden: 0.0 };\nv.x",
    ] {
        let err = run(&dir, src).expect_err(src);
        assert_eq!(err.code(), "E0032", "{src}: {err}");
    }
}

#[test]
fn private_class_rejected_by_qualified_path() {
    let dir = TempDir::new();
    dir.write(
        "m.pra",
        "class Hidden {\n    pub x: Integer,\n    pub fn new() -> Self { Hidden { x: 1 } }\n}\n",
    );
    let err = run(&dir, "import m;\nlet h = m::Hidden::new();\n1").expect_err("private class");
    assert_eq!(err.code(), "E0032", "{err}");
}

#[test]
fn private_field_pattern_and_self_outside_method_report_codes() {
    let dir = TempDir::new();
    dir.write(
        "m.pra",
        "pub class P {\n    pub x: Integer,\n    hidden: Integer,\n    pub fn new() -> Self { P { x: 1, hidden: 2 } }\n}\n",
    );
    let err = run(
        &dir,
        "from m import P;\nlet p = P::new();\nlet P { hidden, .. } = p;\n1",
    )
    .expect_err("pattern");
    assert_eq!(err.code(), "E0032", "{err}");

    prima_stdlib::init();
    let err = Evaluator::new()
        .eval_value("let x = self; x")
        .expect_err("self outside method");
    assert_eq!(err.code(), "E0062", "{err}");
}

#[test]
fn check_detects_visibility_and_self_errors() {
    let dir = TempDir::new();
    dir.write("m.pra", lib());
    let file = dir.0.join("main.pra");

    let cases = [
        ("import m;\nm::modonly(1);", "E0032"),
        ("from m import modonly;\n1;", "E0032"),
        (
            "import m;\nlet v = m::Vec2::new(3.0, 4.0);\nv.norm();",
            "E0032",
        ),
        (
            "import m;\nlet v = m::Vec2::new(3.0, 4.0);\nv.priv_fn();",
            "E0032",
        ),
        ("import m;\nlet v = m::Vec2::new(3.0, 4.0);\nv.y;", "E0032"),
        ("let x: Self = 1;\nx;", "E0062"),
        ("fn f() -> Integer { self }\nf();", "E0062"),
    ];
    for (src, code) in cases {
        std::fs::write(&file, src).unwrap();
        let (errors, _) = check_path_checked(&file, src);
        assert!(
            errors.iter().any(|e| e.code == code),
            "{src}: expected {code}, got {errors:?}"
        );
    }

    // Public access and same-class private access are accepted.
    for src in [
        "import m;\nlet v = m::Vec2::new(3.0, 4.0);\nv.sum();\n",
        "class C {\n    x: Integer,\n    pub fn new() -> Self { C { x: 1 } }\n    pub fn get(self) -> Integer { self.x }\n}\nC::new().get();\n",
    ] {
        std::fs::write(&file, src).unwrap();
        let (errors, _) = check_path_checked(&file, src);
        assert!(errors.is_empty(), "{src}: {errors:?}");
    }
}
