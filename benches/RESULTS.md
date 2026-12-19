# Prima execution-path and cross-language baseline

Deterministic, scalar-valued kernels measured in steady state: Prima runs in-process
(warm environment, so parsing and module loading are excluded); Python times its own
kernel with `perf_counter` so interpreter startup is excluded too.

**Columns**: `AST` is the authoritative interpreter, `VM` forces the bytecode VM, and
`default` is the JIT → VM → AST dispatch. `AST/default` and `VM/default` are how many
times faster the default path is than each interpreter (higher = the fast path helps more).
`Python ×` and `Rust ×` are the multiplier by which the reference is *faster* than Prima
(1.0× = equal; below 1 means Prima is faster).

Numeric kernels have Python/Rust references; `-` marks symbolic and collection
workloads that only establish an internal before/after baseline.

**Comparability**: these results are only meaningful on the same machine, toolchain, and
build profile. Existing numbers are historical references, not cross-machine thresholds.

- CPU: Intel(R) Core(TM) i3-8100 CPU @ 3.60GHz
- OS: linux x86_64
- Toolchain: rustc 1.100.0 (0ef1bc386 2026-11-09)
- Build: `release` (cargo bench)
- Commit: `f14becb-dirty`
- Measured: 2026-12-19T07:46:10Z
- Samples: 9 timed runs after 3 warmup runs per combination

| workload | n | AST (ns) | VM (ns) | default (ns) | Python (ns) | Rust (ns) | AST/default | VM/default | Python × | Rust × |
|---|---|---|---|---|---|---|---|---|---|---|
| sumsq | 200000 | 123806522 ns | 5037396 ns | 965385 ns | 15162000 ns | 91705 ns | 128.2× | 5.2× | 0.06× | 10.5× |
| pi | 100000 | 154118595 ns | 8981009 ns | 506391 ns | 9819000 ns | 111152 ns | 304.3× | 17.7× | 0.05× | 4.6× |
| fib | 30 | 26445 ns | 2133 ns | 293 ns | 4000 ns | 56 ns | 90.3× | 7.3× | 0.07× | 5.2× |
| sieve | 5000 | 8349047 ns | 539352 ns | 91417 ns | 453000 ns | 4712 ns | 91.3× | 5.9× | 0.2× | 19.4× |
| dot | 3000 | 8119745 ns | 657073 ns | 60176 ns | 724000 ns | 9994 ns | 134.9× | 10.9× | 0.08× | 6.0× |
| poly | 50000 | 109174367 ns | 7409956 ns | 246363 ns | 6382000 ns | 100672 ns | 443.1× | 30.1× | 0.04× | 2.4× |
| simplify | 2000 | 40520802 ns | 40500671 ns | 40322055 ns | - | - | 1.0× | 1.0× | - | - |
| derivative | 2000 | 23103644 ns | 23013928 ns | 23645911 ns | - | - | 1.0× | 1.0× | - | - |
| sort | 5000 | 15769494 ns | 4463706 ns | 4463180 ns | - | - | 3.5× | 1.0× | - | - |
| dict | 2000 | 2577836 ns | 729865 ns | 498310 ns | - | - | 5.2× | 1.5× | - | - |
| strings | 5000 | 10337464 ns | 7597571 ns | 7884094 ns | - | - | 1.3× | 1.0× | - | - |
