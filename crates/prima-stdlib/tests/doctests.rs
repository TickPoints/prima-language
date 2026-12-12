//! Every ` ```pra ` block in the embedded stdlib modules must pass static checking and, when run,
//! match its `// expect:` output (spec §20). This is the guard that makes the docs executable.

#[test]
fn every_embedded_stdlib_doc_block_passes() {
    prima_stdlib::init();
    let mut checked = 0usize;
    for (module, source) in prima_runtime::stdlib::all_module_sources() {
        let label = format!("<stdlib:{module}>");
        let results = prima_runtime::doctest::check_source(&label, source, true)
            .unwrap_or_else(|e| panic!("cannot parse {module}: {e}"));
        for (block, outcome) in results {
            if let Err(msg) = outcome {
                panic!("{module} doc block at line {} failed:\n{msg}", block.line);
            }
            checked += 1;
        }
    }
    println!("checked {checked} stdlib doc blocks");
}
