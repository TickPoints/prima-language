//! CLI doc-test reporting (spec §20): the extraction/check/execution engine lives in
//! `prima_runtime::doctest`; this module only prints per-block outcomes and the summary.

use std::path::Path;
use std::process::ExitCode;

use prima_runtime::doctest::check_blocks;

/// Run `prima doc --test` for one file: statically check (and optionally execute) every doc block,
/// reporting each outcome and an all-pass summary. Returns `Ok(SUCCESS)` when every block passes.
pub fn run_doc_tests(file: &Path, source: &str, run: bool) -> anyhow::Result<ExitCode> {
    let results = check_blocks(file, source, run).map_err(|e| anyhow::anyhow!(e))?;
    Ok(report(&results, &mut |line, msg| {
        eprintln!("FAIL doc test at line {line}: {msg}");
    }))
}

/// Validate every embedded stdlib module's ` ```pra ` blocks (spec §20). `run` also executes each
/// block and compares its output to the `// expect:` line.
pub fn run_stdlib_doc_tests(run: bool) -> anyhow::Result<ExitCode> {
    let mut passed = 0usize;
    let mut failed = 0usize;
    for (module, source) in prima_runtime::stdlib::all_module_sources() {
        let label = format!("<stdlib:{module}>");
        let results = check_blocks(Path::new(&label), source, run)
            .map_err(|e| anyhow::anyhow!("cannot parse {label}: {e}"))?;
        for (block, outcome) in &results {
            match outcome {
                Ok(()) => {
                    println!("ok   {label} line {}", block.line);
                    passed += 1;
                }
                Err(msg) => {
                    failed += 1;
                    eprintln!("FAIL {label} line {}: {msg}", block.line);
                }
            }
        }
    }
    println!("{passed} passed, {failed} failed");
    Ok(if failed > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Print `ok` lines for passed blocks, report failures through `on_fail`, then print the summary.
pub fn report(
    results: &[(
        prima_runtime::doctest::DocBlock,
        prima_runtime::doctest::BlockOutcome,
    )],
    on_fail: &mut dyn FnMut(usize, &str),
) -> ExitCode {
    let mut failed = 0usize;
    let mut passed = 0usize;
    for (block, outcome) in results {
        match outcome {
            Ok(()) => {
                println!("ok   doc test at line {}", block.line);
                passed += 1;
            }
            Err(msg) => {
                failed += 1;
                on_fail(block.line, msg);
            }
        }
    }
    println!("{passed} passed, {failed} failed");
    if failed > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
