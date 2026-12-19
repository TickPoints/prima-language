//! Lowering tests: the numeric benchmark kernels and slice assignment must produce compilable IR.

use super::*;
use prima_syntax::ast::Stmt;

fn first_fn(src: &str) -> Option<(Vec<Param>, Block)> {
    let prog = prima_syntax::parse(src).ok()?;
    for stmt in &prog.stmts {
        let inner = match stmt {
            Stmt::Pub { inner: i, .. } => i.as_ref(),
            other => other,
        };
        if let Stmt::FnDef { params, body, .. } = inner {
            return Some((params.clone(), body.clone()));
        }
    }
    None
}

#[test]
fn lower_slice_assignment() {
    for (name, stmt) in [
        ("bounded", "a[1..3] = [10, 20, 30];"),
        ("insert", "a[0..0] = [7];"),
        ("open_end_value", "a[1..] = [9];"),
        ("negative_start_value", "a[-1..] = [9];"),
        ("open_end_empty", "a[1..] = [];"),
        ("negative_start_empty", "a[-1..] = [];"),
    ] {
        let src = format!(
            "pub fn main(n: Integer) -> Integer {{\n    let mut a = [];\n    for i in 0..n {{ a.push(i); }}\n    {stmt}\n    a.len()\n}}"
        );
        let (params, body) = first_fn(&src).expect("fn");
        let ir = lower_fn(&params, &body).unwrap_or_else(|| panic!("{name}: lowering failed"));
        assert!(
            prima_jit::compile_ir(&ir).is_some(),
            "{name}: cranelift compilation failed"
        );
    }
}

#[test]
fn lower_kernels() {
    for (name, src) in [
        (
            "sumsq",
            include_str!("../../../../benches/workloads/sumsq.pra"),
        ),
        ("pi", include_str!("../../../../benches/workloads/pi.pra")),
        ("fib", include_str!("../../../../benches/workloads/fib.pra")),
        (
            "sieve",
            include_str!("../../../../benches/workloads/sieve.pra"),
        ),
        ("dot", include_str!("../../../../benches/workloads/dot.pra")),
        (
            "poly",
            include_str!("../../../../benches/workloads/poly.pra"),
        ),
    ] {
        let (params, body) = first_fn(src).expect("fn");
        let ir = lower_fn(&params, &body).unwrap_or_else(|| panic!("{name}: lowering failed"));
        assert!(
            prima_jit::compile_ir(&ir).is_some(),
            "{name}: cranelift compilation failed"
        );
    }
}
