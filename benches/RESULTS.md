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
- Commit: `d22d6ae`
- Measured: 2026-12-19T07:28:43Z
- Samples: 9 timed runs after 3 warmup runs per combination

| workload | n | AST (ns) | VM (ns) | default (ns) | Python (ns) | Rust (ns) | AST/default | VM/default | Python × | Rust × |
|---|---|---|---|---|---|---|---|---|---|---|
| sumsq | 200000 | 117275652 ns | 5093791 ns | 893894 ns | 15112000 ns | 91682 ns | 131.2× | 5.7× | 0.06× | 9.7× |
| pi | 100000 | 155219123 ns | 8070177 ns | 509747 ns | 9980000 ns | 111151 ns | 304.5× | 15.8× | 0.05× | 4.6× |
| fib | 30 | 27062 ns | 2215 ns | 312 ns | 4000 ns | 57 ns | 86.7× | 7.1× | 0.08× | 5.5× |
| sieve | 5000 | 142705479 ns | 516379 ns | 92754 ns | 454000 ns | 4707 ns | 1538.5× | 5.6× | 0.2× | 19.7× |
| dot | 3000 | 142785348 ns | 725230 ns | 63847 ns | 717000 ns | 10001 ns | 2236.4× | 11.4× | 0.09× | 6.4× |
| poly | 50000 | 109357406 ns | 7573160 ns | 247492 ns | 6521000 ns | 100654 ns | 441.9× | 30.6× | 0.04× | 2.5× |
| simplify | 2000 | 51643085 ns | 52149787 ns | 51749071 ns | - | - | 1.0× | 1.0× | - | - |
| derivative | 2000 | 28785639 ns | 28284320 ns | 27692000 ns | - | - | 1.0× | 1.0× | - | - |
| sort | 5000 | 838651560 ns | 4496597 ns | 4605923 ns | - | - | 182.1× | 1.0× | - | - |
| dict | 2000 | 218896694 ns | 108689131 ns | 108529215 ns | - | - | 2.0× | 1.0× | - | - |
| strings | 5000 | 51358663 ns | 53333689 ns | 52843476 ns | - | - | 1.0× | 1.0× | - | - |
