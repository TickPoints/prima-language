# Prima 语言 —— 实现方案（Implementation Plan）v2.3

> **定位**：本文档是 [`SPECIFICATIONS-zh_CN.md`](./SPECIFICATIONS-zh_CN.md) v2.3 的实现落地决策。
> 规范未覆盖处，以本文档为准；规范 §19.1 的若干**初步建议**（logos/chumsky/latex crate）经评估后**不采纳**，理由见 §2 与 §7。
> 本文档的读者：实现者（含 AI 代理）。后续所有开发工作按本文档的分工与顺序推进。
> **v2.1 增量**：基础类型可用性增强（可变长 `Array`、`Dict`/`Set`、便捷函数、`print`/`println` 区分、`input`、推导式）进入语言规范，落地排期见 §5；Phase 3（`@parallel` 广播并行 + `parfor` + 符号微分 `derivative`/`partial`/`grad`/`limit`）在本文档 v2.1 中落地。
> **v2.2 增量**：f-string 取代 `format`、文档注释稳定化、`@builtin(ON)` 分层优化、`opt_level` 优化等级、内置方法体系（`String` 等）、标准库扩充（`math`/`physics`/`sys`/`plot`/`render`/`mem`）。分块排期见 §5（Phase 6–11），**本 v2.2 文档只改规范与实现文档，不包含代码落地**。
> **v2.3 增量**：移除 `|>` 管道与换行分隔两个弃用特性——`|>` 不再参与解析，出现即报 `E0010`（removed-syntax 提示，与 `try/catch` 同风格），替代写法为类方法链 / 直接调用；语句分隔收敛为 `;` 唯一，换行分隔报 `E0011 expected_separator`；`W0001`/`W0002` 警告码与解析器 `pending_newline` 机制随之删除。

---

## 1. 技术选型总览

领域 | 选型 | 版本 | 备选 | 决策要点 |
------|------|------|------|---------|
 词法分析 | **手写** | — | logos 0.16 | §2.1 |
 语法分析 | **手写递归下降 + Pratt 爬升** | — | chumsky 1.0-alpha / lalrpop 0.23 / pest 2.8 | §2.2，附录 A BNF 全量覆盖 |
 任意精度整数 | `num-bigint` | 0.5 | `rug` 1.30（GMP，LGPL，feature 化） | 规范 §21-30 已定；纯 Rust，MIT/Apache-2.0 |
 任意精度有理数 | `num-rational` | 0.4 | 同上 | 分数默认偏好（`fraction := true`） |
 复数 | `num-complex` | 0.4 | 同上 | §6.4 提升规则在 `Number` 层自实现 |
 数字通用 trait | `num-traits` | 0.2 | — | 泛型算法（绝对值、幂、逆） |
 BigFloat（可选） | `num-bigfloat` | 1.7 | `rug` | `to_bigfloat` 需要；纯 Rust 备选，rug 作加速 feature |
 并发 interner | `dashmap` | 6.x（7 仍 RC，暂不追） | — | §8.1 `global: DashMap<u64, ExprId>` |
 并行 | `rayon` | 1.12 | — | §17.2 `parfor`、`@parallel` 广播，规范点名 |
 矩阵 / 线性代数 | `nalgebra` | 0.35 | `faer` 0.24 | §12.4 点名；MVP 用 nalgebra，faer 留作性能替换（§6） |
 CLI | `clap`（derive） | 4.6 | — | §20 子命令 run/compile/repl/fmt/check/test/doc |
 错误类型 | `thiserror` | 2.0 | — | §16.1 `Error` 枚举直接 derive |
 诊断渲染 | `codespan-reporting` | 0.13 | `miette` | §16.4 即 rustc 风格（`error[E00xx]: ...` + `--> file:line:col` + 脱字符） |
 REPL | `rustyline` | 18 | `reedline` 0.49 | `prima repl` |
 Unicode 标识符 | `unicode-ident` | 1.0 | — | §三：标识符可含希腊字母等 Unicode |
 惰性全局 | std `OnceLock` / `thread_local!` | — | `once_cell` | 标准库已覆盖，不引额外依赖 |
 LaTeX / Unicode / ASCII 渲染 | **手写渲染器** | — | `latex` 0.3（文档排版库，不适用） | §7 内置符号独立于 TeX，渲染与 ExprDAG 强耦合，§2.3 |
 测试 | cargo test + `insta` 1.48（快照）+ `assert_cmd` 2.2（CLI）+ `proptest`（解析器属性测试） | — | — | 见 §5 每阶段验收 |
 基准 | `criterion` | 0.8 | — | 化简引擎、JIT 触发阈值调优 |
 绘图（stdlib 阶段） | `plotly` | 0.14 | 自绘 SVG | §十八 plot 模块，SVG 起步 |
 公式图像渲染（v2.2 render 模块） | 手写 SVG + `resvg`/`tiny-skia` | 最新稳定 | — | §十八 render：ExprDAG → SVG →（可选）PNG 光栅化（PNG 为 Phase 13 计划） |
 终端公式渲染（v2.2 feature） | 复用手写 Unicode/ASCII 渲染器 | — | — | `term-render` cargo feature 开启 `print` 的终端公式渲染（§十八 render；Phase 13 计划） |
 文档生成（v2.2 `prima doc`） | 手写 Markdown 渲染（解析 `///`/`//!`） | — | `comrak` | 输出 Markdown；无生成步骤（§2.2 原则） |
 宿主层内存（§4.12） | **引用计数**（`Rc<RefCell>` + `mem::Arc`） | — | `gc-arena` / `shifgrethor` | 循环引用由用户显式处理（`mem::Arc`）；确定性优先 |
 JIT（Phase 5） | `cranelift-codegen` | 最新稳定 | `inkwell`（LLVM） | §2.4 / §5 |

**工具链约束**：保持 **stable Rust，edition 2024**（Cargo.toml 已定），不依赖 nightly；不引入 build.rs 生成代码的解析器框架（无生成步骤）。

---

## 2. 解析器选型论证（本文档最重要的决策）

### 2.1 词法：手写，不用 logos

Prima 的 token 集在 v2.0 中约 40 类，但形状特殊：

- TeX 符号字面量 `\pi`、`\speed_of_light`（§7），与反斜杠转义易混淆；
- `tex"..."` 字面量（§三）内含任意 TeX 文本，不能按普通字符串切词；
- **v2.2 字符串族**：普通 `"..."`/`'...'`（转义等价）、原始 `r"..."`/`r'...'`（不转义）、**f-string** `f"..."`/`f'...'`（含 `{}` 插值、`{:spec}`、`{{`/`}}` 转义）、`rf"..."` 组合——词法需按前缀 `f`/`r`/`rf` + 定界符分派，f-string 内插值体按表达式子扫描（`}` 平衡）切分；
- `///`/`//!` **文档注释**（v2.2）需保留原文与 span（供给 AST/`prima doc`/诊断 note），与普通注释分开收集；
- `@`（矩阵乘法）、`@.`（广播算子，§11.4）、`@parallel`/`@builtin`/`@builtin(O1)`/`@c_api::extern` 注解（`@` 起始、`::` 参与路径、`@builtin` 可带括号优化等级参数）；
- `..`（区间与切片）、`..=`（含端区间，模式用）、`^`/`**` 别名、`?`（try 运算符）、`|>`（v2.3 起仅保留 token 用于报告已移除语法的 `E0010`）；
- 保留关键字（async/yield/macro/trait）需保留为 token 供未来使用；`impl` 在 `ops` 模块中生效。

手写 lexer 约 400–500 行，能对上述每一项给出**精确的 token 级错误与 span**（如未闭合字符串/TeX 字面量定位），并天然产出 `Token { kind, span }` 流。logos 的派生宏对自定义字面量与错误恢复控制较弱，收益（速度）在当前规模下无意义。

**v2.0 新增 token**：`;`（语句分隔，规范）、`?`（try）、`..=`（含端区间）、关键字 `class`/`self`/`Self`/`impl`/`match`、注解起始 `@`。**v2.3 起**：换行 token 仅用于检测已被移除的换行分隔语句形式并报告 `E0011`（`expected_separator`）；`;` 是唯一合法的语句分隔符（规范 §4.2）。

### 2.2 语法：手写递归下降 + Pratt 优先级爬升

**结论：Parser 手写**，理由：

1. **精确诊断是硬需求**。§16.4 要求「编号 + 文件:行:列 + 相关表达式 + 提示」，且编译期错误要**收集多个**而非 fail-fast。手写解析器对 span 与错误同步点（`;`、`}`、文件尾）有完全控制；chumsky 的恢复机制与自定义诊断格式对接成本高。
2. **语法有上下文敏感结构**，表驱动文法（lalrpop/pest）处理别扭：
   - `let f(x) = expr`（数学定义 §4.3）vs `let x = v`（变量绑定）vs `let (a, b) = v`（模式解构）——`let` 后需前瞻区分；
   - `config {}` / `import` 必须位于文件顶部（三区顺序），违反即报错；
   - 注解后置：`let f(x) @parallel = x^2`（§17.1）；`@c_api::extern` 中的 `::`；
   - 模式（§4.4）与表达式的歧义（`Some(x)` 是构造器调用还是模式？在模式上下文解析为模式）；
   - `with config { ... } { ... }`（§13.3 局部策略）。
   这些在递归下降里只是几个分支，在 LR/PEG 里需要大量消歧与语义谓词。
3. **增量演进**：§22 预留 macro/async/trait 语法；手写 parser 加规则、加错误恢复是局部改动，组合子/文法文件的重写成本高。rustc、Zig、Gleam 等均采用手写递归下降，是语言实现的主流做法。
4. **无生成步骤**：AST 类型即代码，无 build.rs、无过程宏，利于调试与 AI 维护。

**表达式解析**：Pratt（优先级爬升）。优先级表（低 → 高）：

| 级别 | 算子 | 结合性 | 备注 |
|------|------|--------|------|
| 1 | `\|\|` | 左 | |
| 2 | `&&` | 左 | |
| 3 | `==` `!=` `<` `<=` `>` `>=` | 左 | |
| 4 | `+` `-` | 左 | |
| 5 | `*` `/` `%` `@` `@.` | 左 | `@`=矩阵乘、`@.`=广播（§11.4） |
| 6 | 一元 `-` `!` `+` | 右 | |
| 7 | `^` `**` | 右 | 幂高于一元负号（数学惯例：`-x^2 = -(x^2)`，同 Julia） |
| 8 | 后缀：调用 `()`、索引 `[]`（含切片 `..`）、路径 `::`、方法 `.name()`、字段 `.name`、`?` | — | `?` 绑定于第 8 级，优先于二元运算 |

`|>` 管道（§9.7）在 v2.3 已移除，不再参与优先级（解析即报 `E0010`）。

`^` 与 `**` 在解析层归一为同一个 BinOp 节点（别名，§三）。

**Parser 错误策略**：panic-mode + 同步 token 集（`;`、`}`、`)`、文件尾），一次编译收集全部语法错误。

**语句分隔策略**（§4.2）：

- 解析时以 `;` 为语句终止符；`;` 是唯一合法的语句分隔符。
- 非块级语句若未以 `;` 结束（且不在输入末尾或 `}` 之前）→ 一律报 `E0011`（`expected_separator`）。v2.3 移除换行分隔后，解析器不再有 `pending_newline` 换行兼容警告机制。
- 块级语句（`if`/`while`/`for`/`fn`/`class`/`match`/`with config` 后的 `{}`）结束后 `;` 可省略，不触发错误。

### 2.3 渲染：手写，不用 `latex` crate

crates.io 的 `latex` crate 是「程序化生成 LaTeX 文档/报告」的排版库，与本语言的符号渲染（ExprDAG → LaTeX/Unicode/ASCII 字符串）毫无关系。渲染器与 ExprDAG 结构强耦合（§8.4 规范形、§7 内置符号的 TeX 名、`print_format` 策略切换），必须手写三个后端实现同一 `Renderer` trait（§4.9）。该部分体量约 300–500 行，是 MVP 门槛之一（§19.1 里程碑 1）。

### 2.4 JIT 选型（Phase 5，预先定方向）

`cranelift-codegen` 优先于 `inkwell`：纯 Rust（无系统 LLVM 依赖）、编译速度快、API 稳定演进中；且与「查询式增量编译」（§19.3）兼容。LLVM（inkwell）仅当 AOT 需要深度优化与链接 BLAS 静态库时再评估。

---

## 3. 工作空间与 crate 划分

本仓库是 **Prima 工具链本体**（用户项目目录结构见规范 §20，与本仓库无关）。采用 Cargo workspace，依赖方向严格单向：

```text
prima-language/                        # workspace 根 = 根包（CLI 二进制，bin 名 prima）
├── Cargo.toml                         # [package] + [workspace] 成员声明
├── src/main.rs                        # prima 二进制（clap 子命令）+ src/lib.rs 再导出
├── crates/
│   ├── prima-syntax/                  # 词法、语法、AST、Span/SourceMap、语法诊断
│   ├── prima-core/                    # Number 塔、Value、ExprPool/ExprId、化简引擎、Symbol 表、渲染器
│   ├── prima-jit/                     # cranelift JIT：数值标量 ExprDAG → 字节码 → 原生码（Phase 5）
│   ├── prima-runtime/                 # 解释器、模块系统、策略系统(Config)、内置函数、类型检查、符号微分、parfor、AD、jit 注册表
│   └── prima-stdlib/                  # linalg(nalgebra 桥)/stats/io/physics/plot 等显式导入模块
├── tests/                             # 集成测试（根）：词法/解析快照、core、CLI、proptest
├── benches/                           # criterion 基准（化简、ExprPool、数值层）
└── examples/                          # .pra 样例（CLI 集成测试用）
```

依赖关系：`syntax → core → runtime → stdlib`，禁止反向；CLI 在根包依赖全部 crate。理由：rustc 同构；crate 间编译隔离（JIT 引入后尤其重要）；`prima-syntax` 可独立被 fmt/check 复用；根包承载 CLI 使 `cargo run`/`cargo test` 在仓库根直接可用，且测试统一放根 `tests/`。
> **Phase 5 定稿**：依赖序扩展为 `syntax → core → prima-jit → runtime → stdlib`（`prima-jit` 只依赖 core/syntax；runtime 触发编译并持有 `CompiledScalar`）。

> 注：原计划 `crates/prima-cli` 已改为根包承载（2026-08 落地调整）；`src/main.rs` 原 Hello world 占位已替换为 clap CLI。

---

## 4. 核心数据结构定稿（规范 → 具体 Rust 类型）

### 4.1 Span 与诊断基础设施（prima-syntax）

```rust
pub struct Span { pub start: u32, pub end: u32 }        // byte 区间（u32 紧凑）
pub struct SourceLocation { pub file: Arc<PathBuf>, pub line: usize, pub column: usize }
// SourceMap: file → 源码 + LineIndex（字节偏移 ↔ 行:列，由 codespan-reporting 或自实现）
// 诊断管线：DiagnosticCollector —— 编译期收集型（多个错误一次报全）
```

§16.4 的 `error[E00xx]: ...` / `warning[W00xx]: ...` 格式由 `codespan-reporting` 渲染；错误码（§16.4/附录 C）作为诊断标题前缀（`E`/`R`/`W` + 四位编号）。`Error` 枚举（§16.1）用 `thiserror` derive，其中 `location` 字段在解释器抛错时由当前执行帧自动填充。

**结构化错误码与建议（当前实现）**：`SyntaxError`/`TypeError` 各自携带 `code: &'static str` 与 `help: Option<String>`；`RuntimeError` 提供 `code()`（按变体映射 `R####`）与 `Coded { code, message }` 变体，使附录 C 的 `E####`/`R####` 成为数据结构的一部分，而非嵌在消息文本里。渲染层（根包 `src/diagnostics.rs`）据此输出 `error[CODE]:` / `warning[CODE]:` 头部。`prima_core::suggest` 提供无外部依赖的 `did_you_mean`（编辑距离 + 前缀/大小写启发式），在未定义名（`E0040`）、未知类型（`E0052`）、未知/缺失字段（`E0060`/`E0061`）、未知策略键（`E0022`）、`@builtin` 优化等级（`E0057`）、调用点参数个数与方法名等处生成 `= help:` 建议；类型不匹配（`E0050`）走规则化的显式坍塌提示。

**检查器与求值器一致性（v0.6.0）**：值位置未绑定的单段标识符按自由符号变量处理（不报 `E0040`），调用位置仍未定义名；仅含绑定字段的结构模式在 `let` 中视为不可反驳（与求值器同规则），类名/方法名不再计入 `W0003` 的未使用绑定。

**静态诊断收口（v0.6.0）**：`prima check` 新增四项编译期检查——`E0022`（未知 `config`/`with config` 键，键表与运行时共用 `config::KNOWN_KEYS`）、`E0030`（import 解析不到，按内嵌 stdlib → 宿主命名空间 → 文件系统的顺序复用模块加载器的解析规则）、`E0032`（`from` 导入或限定访问引用了存在但非 `pub` 的项）、`W0004`（同一块内 `return` 之后的语句）。检查只解析根文件的 import，不递归检查依赖源码；运行时仍以 `R0008` 兜底动态加载失败。

**CLI 人性化（当前实现）**：根包新增全局开关 `--color auto|always|never`、`--json`（stderr 上的 rustc 风格 NDJSON：`severity`/`code`/`message`/`spans`/`notes`/`help`）、`--quiet`；新增 `prima new <name>` / `prima init` 脚手架、`prima completions <shell>`，以及 `run`/`check`/`fmt`/`doc` 省略文件参数时的项目根发现（`prima.toml` 或 `src/main.pra`，§20）。

**警告收集**：`DiagnosticCollector` 同时收集错误与警告；警告不阻止编译，`prima check --deny W0005` 可将指定警告升级为错误（工具层）。`W0001`（换行分隔）与 `W0002`（`|>` 管道）两码随对应弃用特性在 v2.3 移除而删除。

### 4.2 AST（prima-syntax）

**单一 AST 覆盖全部语法**，三区顺序（config → import → statement）在解析期校验。**v2.2 新增**：文档注释、f-string、`@builtin(ON)`：

```rust
// v2.2：文档注释（§4.1）——原文 + 来源位置，随项保留
pub struct DocComment { pub lines: Vec<(String, Span)>, pub span: Span }

pub struct Program {
    pub config: Option<ConfigBlock>,
    pub module_docs: Option<DocComment>,     // //! 模块文档（§4.1）
    pub imports: Vec<Import>,                // Import { docs: Option<DocComment>, ... }
    pub stmts: Vec<Stmt>,
}

pub enum Stmt {
    Let { pat: Pattern, type_ann: Option<Type>, value: Expr, annotation: Option<Annotation>, docs: Option<DocComment> }, // let (a, b) = ...
    Const { name: Ident, type_ann: Type, value: Expr, docs: Option<DocComment> },
    FnDef { name: Ident, params: Vec<Param>, ret: Option<Type>, annotation: Option<Annotation>, body: Block, docs: Option<DocComment> },
    MathDef { name: Ident, params: Vec<Param>, ret: Option<Type>, annotation: Option<Annotation>, body: Expr, docs: Option<DocComment> },
    ClassDef { name: Ident, vis: Visibility, members: Vec<ClassMember>, docs: Option<DocComment> },
    Impl { op: ImplOp, target: Ident, members: Vec<FnDef> },            // ops::Add for T（§18.5）
    Expr(Expr),
    For { var: Ident, range: (Expr, Expr), step: Option<Expr>, body: Block },
    ParFor { /* 同 For */ },
    While { cond: Expr, body: Block },
    If { cond: Expr, then: Block, elifs: Vec<(Expr, Block)>, else_: Option<Block> },
    IfLet { pat: Pattern, value: Expr, then: Block, else_: Option<Block> },   // if let（§4.4）
    WhileLet { pat: Pattern, value: Expr, body: Block },                      // while let（§4.4）
    Match { scrutinee: Expr, arms: Vec<MatchArm> },                           // match（表达式；语句形态同）
    Return(Option<Expr>),
    WithConfig { entries: Vec<ConfigEntry>, body: Block },
    Pub(Box<Stmt>),
}

pub enum Visibility { Private, Module, Public }   // 无 / pub(mod) / pub（§15.2）

pub struct ClassMember {                          // §4.5
    pub vis: Visibility,
    pub kind: ClassMemberKind,
}
pub enum ClassMemberKind {
    Field { name: Ident, ty: Type, docs: Option<DocComment> },  // 字段
    Method { name: Ident, params: Vec<Param>, ret: Option<Type>, body: Block, docs: Option<DocComment> }, // 方法
    // 关联函数与普通方法同构；首个参数为 self 即方法
}

pub enum Param {
    Normal { name: Ident, ty: Option<Type> },
    Self_ { ty: Option<Type> },                   // self 参数（方法）
    MutSelf { ty: Option<Type> },                 // mut self（保留扩展）
}

pub enum Pattern {                                // §4.4 全模式
    Wildcard,                                     // _
    Binding { name: Ident },                      // x
    Literal(Literal),                             // 0 / "s" / true / \pi
    Tuple(Vec<Pattern>, bool /* .. 尾 */),        // (a, b, ..)
    Array(Vec<Pattern>, bool /* .. */),           // [x, ..]
    Struct { name: Ident, fields: Vec<FieldPattern>, rest: bool }, // Point { x, y: 0, .. }
    Variant { name: Ident, inner: Option<Box<Pattern>> },          // Some(x) / Ok(v) / None
    Range { lo: Literal, hi: Literal, inclusive: bool },           // 0..9 / 1..=5
    Or(Vec<Pattern>),                             // pat1 | pat2
    Group(Box<Pattern>),
}
pub struct FieldPattern { pub name: Ident, pub pat: Option<Pattern> }

pub struct MatchArm { pub pat: Pattern, pub guard: Option<Expr>, pub body: Expr }

// v2.2：@builtin 可带优化等级参数；@builtin(O0) == @builtin
pub enum Annotation {
    Parallel, Jit, Gpu,
    Builtin { opt_level: u8 },                    // O0..=O3，§10.2/18.4
    CApiExtern,
}

pub enum Expr {
    Literal(Literal),            // Integer/Float/Hex/Bin/String/Char/Bool/TexString
    // v2.2：f-string `f"..."`（§18.1）——模板字面片段与插值表达式交替
    FString { parts: Vec<FStringPart> },
    Symbol(Ident),               // 含 \pi 形式的 TeX 名
    Self_,                       // self
    SelfType,                    // Self（类型位置出现于方法返回/字段）
    Path(Vec<Ident>),            // a::b::c（模块路径 / 限定访问）
    Call { f: Box<Expr>, args: Vec<Expr> },
    MethodCall { receiver: Box<Expr>, name: Ident, args: Vec<Expr> }, // obj.method(...)（§4.5）
    Index { base: Box<Expr>, index: Index },          // Index::Elem / Index::Slice(RangeExpr)
    Field { base: Box<Expr>, name: Ident },           // obj.field（类字段访问）
    StructLiteral { name: Ident, fields: Vec<FieldValue>, base: Option<Box<Expr>> }, // T { a, b } / T { ..base }
    Binary { op: BinOp, lhs: Box<Expr>, rhs: Box<Expr> },  // op 携带优先级、幂右结合
    Unary { op: UnOp, e: Box<Expr> },
    Try(Box<Expr>),              // expr?（§16.3）
    Array(Vec<Expr>),            // 可变长数组字面量（v2.1 元素任意值，§11.3）
    Dict(Vec<(Expr, Expr)>),     // v2.1 Dict 字面量 { k: v, ... }（§4.6）
    Set(Vec<Expr>),              // v2.1 Set 字面量 { a, b, ... }（§4.6）
    Comprehension {              // v2.1 推导式（§11.7）：
        frame: CompFrame,        //   Array/Dict/Set/Tuple 外框
        clauses: Vec<CompClause>,//   for x in iterable [if cond] 链
        body: Expr,              //   元素表达式（Dict 推导式元素为 (k, v) 对）
    },
    Tuple(Vec<Expr>),
    Lambda { params: Vec<Param>, body: Box<Expr> },   // |x| expr
    Match { scrutinee: Box<Expr>, arms: Vec<MatchArm> },  // match 表达式
    // v2.3：`Pipeline` 变体已移除 —— `|>` 不再进入 AST（解析即报 `E0010`）；`BinOp` 亦不再含 `Pipeline`
}
// v2.2：FStringPart = Literal(String) | Interp { expr: Box<Expr>, spec: Option<String> } | EscapedBrace
// v2.2：Literal::String 增加 `Single`/`Raw` 标记（定界符与是否转义）；f-string 嵌套字面量编译期报错
pub struct FieldValue { pub name: Ident, pub value: Option<Expr> }
// CompFrame: 产出容器（Array | Dict | Set | Tuple）；CompClause: For{var, iter} | If{cond}（§4.6/11.7）
// 每个节点携带 Span；Block = Vec<Stmt>
```

**关键设计：数学表达式与宿主表达式共用同一 AST**（规范 §4.3：`math_expr := expr`）。「符号世界 / 数值世界」的区分**不在解析层**，而在**降级（lowering）层**：同一棵 AST 子树按上下文走两条路（§4.8）——这是「三世界架构」的落地缝隙，规范 §二 的示意图落位于此。

### 4.3 Number 塔与 Value（prima-core）

```rust
pub enum Number {
    Integer(BigInt),             // §6.1 精确；溢出升级由 num_to_big 策略决定
    Rational(BigRational),       // 自动约分、分母为正（§6.4 规则 3）
    Real(Real),                  // F32(f32) | F64(f64)；NaN/Inf 仅存在于此（§6.2）
    Complex(Box<Complex<Number>>), // 递归；re/im 归一到 Rational 或 Real
}

// v2.0：定宽坍缩数值类型（§6.1）——实现策略：折叠进 Number::Real 的 F32/F64 变体 + 新增定宽整型变体
pub enum Number {                // v2.0 定稿
    Integer(BigInt),             // 符号/精确层
    Rational(BigRational),
    Real(Real),                  // F32 | F64
    Complex(Box<Complex<Number>>),
    // —— 坍缩层（§6.1 与 Rust 一一对应）——
    I8(i8), I16(i16), I32(i32), I64(i64), I128(i128),
    U8(u8), U16(u16), U32(u32), U64(u64), U128(u128),
    Isize(isize), Usize(usize),
    BigFloat(BigFloat),
}

pub struct Complex<T> { pub re: T, pub im: T }   // 不直接依赖 num-complex 的类型，
                                                 // 但复用其 trait 实现（T: Num）辅助泛型运算
pub enum Value {  // §5 逐字落地
    Number(Number), Bool(bool), Char(char), String(String),
    Array(Array),            // v2.1：可变长序列，`Vec<Value>`（§11.3，见下方 v2.1 注）
    Dict(Dict),              // v2.1：`HashMap<ValueKey, Value>`（§11.6）
    Set(Set),                // v2.1：`HashSet<ValueKey>`（§11.6）
    Matrix(Matrix), Function(Function),
    Class(ClassId),            // §5 类实例句柄（§4.7）
    Expr(ExprId), Symbol(SymbolId),
    Option(Option<Box<Value>>), // §5 Option<T>：Some(T)/None
    Indeterminate(IndeterminateForm), Undefined, Error(Error), Nil,
    Tuple(Vec<Value>), Result(Result<Box<Value>, Error>),
}
```

> **v2.1 落地注**：`Value::Array` 由 v1.x 的 `Vec<Number>` 改为 `Vec<Value>`（元素可为任意值）；`Dict`/`Set` 为新增变体，键/元素用 `ValueKey` 包装（`Number`/`String`/`Char`/`Bool`/`Expr`/`Symbol` 的可哈希形式）。广播/矩阵接口在**调用点**校验数组元素为数值（`R0009`），不再于字面量构造层强制同构。`grad` 等返回多表达式的接口在 `Vec<Value>` 化完成前暂以 `Value::Tuple` 承载。

**提升（promotion）规则实现**（§6.4 定稿）：`promote(a, b) -> (Number, Number)` 把两个数抬到公共层——序列 `Integer < Rational < Complex<Rational> < F64 < Complex<F64>`；遇 `Real` 即整个 Complex 提升为 Complex<Real>。约分/规范化在 `Rational` 构造时完成（`num-rational` 原生支持）。

**定宽坍缩类型**：`I8/U8/.../F64` 只在**显式坍缩后**存在（§6.1），`promote` 不参与（坍缩后数值不参与隐式提升，定宽间转换需显式 `to_*`，§6.3）。数值算术在定宽层按 Rust 原生语义进行（溢出按 `checked_*` 报 `R0001`，`+` 等运算符在定宽层直接溢出为 Rust 语义）。

> 性能注记：MVP 直接 `BigInt`；`num-bigint` 在值较小时内部已有小整数优化，无需自定义小整数快速路径。若基准显示热点，再做 `i64` 内联标签。

### 4.4 ExprPool：hash-consing DAG（prima-core）

规范 §8.1 直接落地，改动仅一处：`ExprData` 中的大整数用 `Box` 装（规范示例已如此）：

```rust
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
pub struct ExprId(u32);

pub enum ExprData {
    Symbol(SymbolId),
    Integer(Box<BigInt>),
    Rational(Box<BigRational>),
    Add(Box<[ExprId]>), Mul(Box<[ExprId]>),
    Pow { base: ExprId, exp: ExprId },
    Apply { f: ExprId, args: Box<[ExprId]> },
    Indeterminate(IndeterminateForm),
}

pub struct ExprPool {
    global: DashMap<u64, ExprId>,           // 内容哈希 → 已存在节点
    store: RwLock<Vec<ExprData>>,           // 中心存储（追加式，无删除：符号层无环常驻）
}
thread_local! { static LOCAL_CACHE: RefCell<HashMap<u64, ExprId>> }   // §8.1 线程本地缓存
```

**intern 流程**：计算节点内容哈希 `h = hash(ExprData)` → 查 `LOCAL_CACHE` → 未中查 `global` → 仍未中则分配新 `ExprId`、`store` 追加、写回两级缓存。相等即 `ExprId ==`（O(1)，§8.2）。

**规范形**（§8.4）：`Add`/`Mul` 子项按固定序（数字/常数 → 符号 → 复合节点，再按 (kind, id)）排序后 intern，保证 `x+1 ≡ 1+x`。

**化简分级**（§8.3）：

- intern 时只做 **等级 0/1** 的本地规则：`0*x→0`、`1*x→x`、`x+0→x`、同层数字合并（`2+3→5`）；
- **等级 2** 于数值上下文 / `simplify()` 触发（`sin(0)→0`、`2*5→10`）；
- **等级 3** 仅显式 `simplify()`（有理化、三角恒等、因式分解，Phase 3+ 逐步扩充规则库）；
- 打印/渲染始终用**等级 0**（保留原形态，除非先 `simplify()`，§8.3 默认策略）。

### 4.5 符号体系（prima-core）

```rust
pub struct SymbolId(u32);
enum SymbolKey { TeX(&'static str), Ident(String), Physics(&'static str) }  // 登记表 + 全局表
```

- **内置符号**（§7）：数学常数（`\e` `\pi` `\i` `\tau` `\infty` `\gamma` `\phi`）、算子（`\log` `\ln` `\exp` `\sqrt` `\sin` `\cos` `\tan` `\sigma` `\prod` `\int` `\partial`）、物理常数（§7.3 CODATA 2022，高精度存储，默认不坍缩）。物理常数值以 `BigRational` 或 `num-bigfloat` 存储，需 `to_f64(...)` 等显式坍缩。
- **名字解析与冲突**（§15.4）在 `prima-runtime` 模块表完成：`import` 将公开项登记进当前作用域，同名冲突报编译期错误。

### 4.6 策略系统 Config（prima-runtime）

```rust
pub struct Config {
    pub domain: Domain,                       // §6.5
    pub undefined_handling: UndefinedHandling,// strict | custom(HashMap<ExprKey, Value>)
    pub fraction: bool,                       // true
    pub broadcast: bool,                      // true
    pub loop_optimization: bool,              // true
    pub opt_level: OptLevel,                  // v2.2：O0..=O3，默认 O2（§10.2）
    pub simplify_level: u8,                   // 0..=3，默认 2（符号层，独立于 opt_level）
    pub num_to_big: bool,                     // true
    pub print_format: PrintFormat,            // latex | unicode | ascii
    pub overload_policy: OverloadPolicy,      // warn | allow | deny（v2.0 新增，§13.2/18.5）
}

// v2.2：O0 < O1 < O2 < O3，提供 ordering 比较（`@builtin(ON)` 按 >= 判定）
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum OptLevel { O0, O1, O2, O3 }
```

- **存储**：`thread_local! { RefCell<ConfigStack> }` —— 栈式模型：全局（入口文件）→ 模块（压栈）→ 局部 `with config`（临时压栈），出块弹栈，天然实现「局部 > 模块 > 全局」（§13.1）。
- **并行传播**：`parfor`/`@parallel` 任务创建时**快照 Config 传入 rayon 闭包**（工作线程的 thread_local 不继承），任务内局部策略在快照上再叠加。
- **污染性检查**（§13.2）：`domain`/`undefined_handling` 出现在非入口文件 → 编译期报错。

### 4.7 模块系统（prima-runtime）

- `FileResolver`：根模块 `src/main.pra`；`import` 解析按 §15.3 文件映射（`physics.pra` → 模块 `physics`；目录 → 子模块，`main.pra` 为入口）；import 环检测。
- `Module`：`{ items: HashMap<String, (Visibility, Value)>, path: Vec<Ident>, config: Config, module_docs: Option<DocComment> }`；**默认私有，`pub`/`pub(mod)` 公开**（§15.2）；模块间变量不互通。**v2.2：items 的值附 `docs`**（项级 `DocComment`），供 `prima doc` 与诊断 note（§4.10）读取。
- **类注册表**：`ClassRegistry`（进程级 `OnceLock`）：`ClassId → ClassDef { name, fields: Vec<(Ident, Type, Option<DocComment>)>, methods: HashMap<Ident, MethodDef>, vis, docs }`。类实例 `Value::Class(u32)` + 运行时 `Rc<RefCell<ClassInstance>>` 句柄（§4.12；`mem::Arc` 提供显式引用计数）。
- 预导入 `core`（§15.5）：启动时把 core 全部公开项注入根作用域。
- 求值序：解析时**预扫描**所有可达模块（两遍：先收集符号表，再求值），使 `pub` 项在 import 后立即可解析；模块体按 import 依赖序求值。

### 4.8 求值模型（prima-runtime 解释器）

统一 AST 的**双重降级**（§4.2 的落点）：

```text
expr_ast
 ├─ Symbolic 上下文（MFn 体、let 右值默认为符号）→ lower_to_expr() → ExprDAG → 化简 → Value::Expr(ExprId)
 └─ Host 上下文（fn 体、控制流条件/循环变量）      → eval() → Value（数值栈值 / 宿主对象）
```

- **MFn**（`let f(x) = body`）：闭包持有 body AST；调用时 `substitute(参数 → 实参 ExprId)` 得实例化 DAG → 化简 → 返回 `Expr`。实参是数值时按需坍缩（§10 例：`f(3.0) → 15.0`）。
- **Fn**（`fn`）：宿主闭包，解释执行 Block；可有副作用（§11.2）；可返回 `Result`（§16.3）。
- **广播**（§11.4）：调用点检查——参数为 `Array` 且 `broadcast := true` 时逐元素；**数组元素须为数值**（非数值 → `R0009`），**拒绝空数组**（`R0014`，§16 诊断）；`@.` 是显式广播算子；`broadcast := false` 时提供 `map`/`@.`。
- **集合与推导式**（v2.1，§4.6/11.6/11.7）：`Array`/`Dict`/`Set` 字面量求值为对应 `Value`；`for`/`parfor`/`in`/推导式统一迭代协议（`iter_values(v) -> Vec<Value>`：Array 元素、Dict 键、Set 元素、range、String 字符）；推导式求值 = 嵌套循环 + 过滤 + 收集到外框容器；`in` 二元运算在 Array 线性查找、Dict/Set O(1)。
- **可变集合方法**（v2.1，§11.3/11.6）：`v.push`/`pop`/`append`/`extend`/`insert`/`remove`/`clear`、`d[k]=v`/`get`/`insert`/`remove`/`keys`/`values`/`items`、`s.add`/`remove`/`discard`/`union`/`intersection`/`difference` 由 `eval_method_call` 对 `Value::Array/Dict/Set` 特判分发；切片赋值 `v[a..b] = [...]` 改写为 splice。
- **模式与解构**（§4.4）：`match`/`if let`/`while let`/`let` 统一走 `match_pattern(pattern, value) -> Result<Bindings, MatchFail>`；构造器模式（`Some`/`Ok`/`Err`）按内建变体匹配；`..` 通配其余。
- **类**（§4.5/12.3）：`Test::new(...)` 查类注册表关联函数；`obj.method(...)` 依 `Value::Class` 的 id 查方法表；`self` 绑定为实例的 `Rc<RefCell>` 句柄浅拷贝；字段访问 `obj.x` 按可见性检查；`T { a, b }` 构造新实例（缺字段 `E0061`，未知字段 `E0060`）。
- **f-string**（v2.2，§18.1）：求值 `ExprKind::FString` = 按 `parts` 逐段处理——`Literal` 段原样拼接、`Interp` 段求值 `expr` 后按 `print_format` 渲染（复用 `Renderer::render_to_string`）、`EscapedBrace` 段输出 `{`/`}`；`spec` 精化（如浮点精度）在渲染前应用；v2.2 解析期即拒绝嵌套 f-string 字面量。
- **`format` 弃用**（v2.2）：`format` 不再预导入、不再注册为内建；求值器遇名为 `format` 的调用发出 `W0006` 提示改用 f-string（过渡期），之后按未定义名处理。
- **`@builtin(ON)` 分派**（v2.2，§18.4）：`bind_builtin` 对 `Annotation::Builtin{ opt_level }` 分派——`O0`：必须已注册（`E0055`）、禁止函数体（`E0056`），直接绑 Rust 实现；`O1..O3`：必须**有** `.pra` 函数体（回退实现），Rust 实现可选；调用点按 `config.opt_level >= opt_level && 已注册` 决定用 Rust 实现还是求值 `.pra` 体；等级参数非法 → `E0057`。
- **方法调用诊断 note**（v2.2，§16.4）：`eval_method_call`/`check` 在方法解析失败或方法内抛错时，从类注册表/模块表取该方法（或所属类）的 `DocComment` 与签名，追加到诊断 note。
- **`?` 运算符**（§16.3）：`expr?` 在返回 `Result` 的函数内：`Err(e)` → 提前返回 `Err(e)`；返回 `Option` 的函数内：`None` → 提前返回 `None`；上下文不匹配 → 编译期 `E0054`。
- **`|>` 管道**（§9.7，v2.3 移除）：`|>` 不再参与解析，出现即报 `E0010`（removed-syntax 提示，与 `try/catch` 同风格）；替代写法为类方法链 / 直接调用。
- **循环优化**（§10）：`loop_optimization := true` **且 `opt_level >= O1`** 时，`for i in a..b { acc += i }` 形态识别为闭式公式（Phase 2 实现，先 `0..n` 与 `1..n` 等差模式）。
- **parfor**（§17.2，v2.1 落地）：`rayon::par_iter`；迭代体**副作用静态检查**——仅允许对索引槽 `A[i]`/`A[i] +=` 赋值与纯函数调用，违规报 `E0082`；各槽位独立求值（每线程块一个独立 Evaluator，共享进程级 `ExprPool`/`SymbolTable`），结束后整数组回写绑定。
- **@parallel 广播并行**（§17.1/17.4，v2.1 落地）：`Function::User` 增加 `parallel: bool`（`MathDef` 带 `Annotation::Parallel` 时为真）；广播路径中当数组长度 ≥ 阈值（默认 1024）时按 `rayon` 线程数分块，每块一个**独立 Evaluator**（快照当前 Config，输出 sink 丢弃），块内对 `@parallel` MFn 的形参环境求值（要求函数体**自包含**，不引用自由变量）；小数组走顺序路径。
- **符号微分**（§19.4，v2.1 落地）：`crates/prima-runtime/src/diff.rs` 基于 `ExprPool` DAG 实现 `derivative`/`partial`/`grad`/`limit`；`eval_call` 拦截这四个名字，`derivative(f, x)`/`grad(f)` 接受 MFn 名（经 `resolve_func` 取函数体并绑定形参为符号）或符号表达式；`limit` 先直接代入，遇 0/0 用洛必达（最多 8 轮）。
- **控制台**（§18.1b，v2.1 落地）：`print` 不追加换行、`println` 追加换行（`Builtin::Print`/`Println` 分派差异）；`input`/`read_line` 读 stdin（EOF/错误返回空串）。
- **错误流**（§16.2/16.3）：可恢复错误以 `Value::Result` 表达；`to_*`/`unwrap`/`expect` 在解释器内转为**终止性 panic**（`panic!`，§16.2 第 3 类）。**不存在 `try/catch`**；解析 `try` 关键字即报 `E0010` 并提示改用 `Result`。
- **Undefined 严格性**（§6.2）：`Undefined` 参与任何一元/二元运算即抛 `UndefinedError`（不传播运算）；`Indeterminate` 只在符号层存在，坍缩失败时转 `Undefined`。

### 4.9 渲染器（prima-core）

```rust
trait Renderer { fn render_expr(&self, pool: &ExprPool, id: ExprId, out: &mut String); }
// 实现：LatexRenderer / UnicodeRenderer / AsciiRenderer，由 print_format 策略选择
```

- LaTeX 是 MVP 门槛（§19.1 里程碑 1）：`\sqrt{2} + \pi` 级输出；`tex"..."` 字面量解析为渲染树（内嵌小型 TeX 解析器，Phase 1 先支持 MVP 子集，逐步扩充）。
- 规范 §7 强调「内置符号独立于 TeX，TeX 仅是视图」：`ExprDAG → (LaTeX|Unicode|ASCII)` 是纯视图转换，反向（`tex"..."` → DAG）才是解析，二者解耦。
- **v2.2 复用**：f-string 插值、`render` 模块（`to_svg`/`to_png`/`to_terminal`）与 `print` 的终端公式渲染（cargo feature `term-render`）都复用这三个后端，仅改变输出目标；其中 `to_png` 与 `term-render` 为 Phase 13 计划。

### 4.10 错误模型汇总

| 类别 | 时机 | 形态 |
|------|------|------|
| 语法 / 类型 / 导入 / 可见性 / 污染性 | 编译期 | 收集型诊断（§16.2），编号 `E####`，codespan-reporting 渲染 |
| `Undefined` 参与运算 | 可静态判定则编译期，否则运行时 | `R0006`，以 `Result` 返回（不 panic） |
| 越界 / 维度 / I/O / 坍缩失败（`try_*`） | 运行时 | `R####`，以 `Result` 返回 |
| 显式放弃错误（`to_*` / `unwrap` / `expect`） | 运行时 | 终止性 panic（带跨语言堆栈） |
| 内部不可恢复错误 | 运行时 | panic（兜底） |

### 4.11 `prima doc`（v2.2，工具层）

- 输入：入口 `.pra` 及其全部可达模块（含内嵌 stdlib 模块，§4.7）；`--stdlib` 只输出内置标准库。
- 输出：Markdown（默认 stdout；`-o` 写文件），结构 = 模块（`//!` 文档）+ 各公开项（`fn`/`let`（MFn）/`class`/方法/字段/`const`）的签名 + `///` 文档文本；可配置渲染风格。
- 文档数据源唯一：`Module.items` 的 `docs` 与 `ClassRegistry` 的 `docs`（§4.7），与诊断 note 共用同一数据（§4.8）。
- `prima check` 与解释器共享该数据，保证「文档能看到的，就是诊断能给出的」。

### 4.12 宿主层内存（引用计数，prima-runtime）

- 范围：`Value::Class(id)` 的类实例；`Value::Array/Dict/Set` 的缓冲由所有权链管理；`ExprPool`/`SymbolTable`/数值层不参与。
- 结构：类实例以 `Rc<RefCell<ClassInstance>>` 持有（§4.7），`Value::Class(u32)` 是进程内实例句柄；浅拷贝共享同一个 `Rc` 的底层对象。
- **无追踪式 GC**：循环引用无法自动回收；需要确定性生命周期或跨 FFI 保持存活时使用标准库 `mem::Arc`（显式引用计数包装，未被任何追踪器管理）。
- 确定性：单线程、同步；不引入后台扫描线程。
- 对外接口（规划中，Phase 11）：`mem::Arc::new`/`strong_count`，为显式引用计数路径（`.pra`/宿主命名空间形式待定稿）。
- 语义红线（§12.3）：无析构、无 `finalize`；`mem::Arc` 提供显式释放路径。

---

## 5. 实施路线图（Phase 0 → 13）

每个 Phase 结束都有可运行的验收命令。Phase 0–10 已全部落地（落地记录见各 Phase 末尾「落地」块）；Phase 11–12 为规划中。Phase 0–2 已按 v1.x 落地；v2.0 变更分布在各 Phase 的增量任务中，见各 Phase 的「v2.0 增量」小节。

### Phase 0：工程骨架 + 前端（syntax crate）

- workspace 建 4 个 lib crate + 根 CLI 包；CLI 用 clap 搭 `run`（其余子命令占位报「未实现」）。
- `SourceMap` / `Span` / 词法器（§2.1 全 token 集）→ 单测覆盖每个 token 类型与错误分支。
- 递归下降 Parser + Pratt（§2.2 优先级表），**覆盖附录 A BNF 全部产生式**。
- 诊断收集器：一处源码可报多个错误。
- **验收**：`cargo test` 通过；`insta` 快照测试（`tests/parsing/*.pra` → AST dump）；`proptest` 随机 token 序列不 panic 不挂起。

**v2.0 增量**：

- token：`;`、`?`、`..=`、`class`/`self`/`Self`/`impl`/`match`、注解 `@builtin`/`@c_api::extern`。
- 模式解析器（§4.4 全模式）+ `match`/`if let`/`while let`/`let` 解构。
- 语句分隔：`;` 规范 + 换行兼容（`W0001` 警告，§2.2）。（v2.3 起：换行分隔已移除，报 `E0011`，`W0001` 删除。）
- Class 语法（字段/方法/`Self`/可见性）+ `impl ops::X for T`。
- 字符串转义全量（含 `\u{XXXX}`）+ `format` 函数签名（求值在 core/runtime）。

### Phase 1：MVP 符号引擎（core crate，对应 §19.1 里程碑 1–3）

- `Number`/`Value`/提升规则；`ExprPool` + 化简等级 0/1 + 规范形。
- 内置符号表（§7.1–7.2 常数与算子）；LaTeX 渲染器（等级 0 原形态）。
- 解释器最小集：`let`/`const`、MFn（符号替换求值）、数组字面量、`print`、一元/二元运算、`\pi` 等符号参与化简（`simplify(tex"\e^{i\pi}+1") → 0` 目标）。
- **验收**：

  ```text
  prima run 里程碑样例：f(v) 广播 → [1, 4, 9]；
  tex"\sqrt{2}+\pi" 打印出 LaTeX；
  simplify(tex"\e^{i\pi}+1") → 0
  ```

> **Phase 1 落地记录（2026-08）**：全部完成，验收样例见 `examples/phase1.pra`。与本文档的偏差/定稿：
>
> - `ExprData` 增加了 `Real(Real)` 变体（规范 v1.0 §8.1 未列，为使浮点可进入符号 DAG）；`ExprData::Symbol(SymbolId)` 用 `core::symbol::SymbolId` 新类型。
> - 化简规则实现在 `core::simplify::simplify(pool, builtins, id)`（无 level 参数，MVP 全量应用）：intern 层（`ExprPool::add2/mul2/pow2/sub2/div2` + `add_n/mul_n` 扁平化/常量合并）做 0/1 级；`simplify` 做 2/3 级。
> - TeX 字面量解析器放在 `prima-syntax::tex`（MVP 子集），产出与普通语法相同的 AST。
> - 解释器在 `prima-runtime::eval`；广播在调用点对纯函数逐元素，拒空/嵌套数组；`a |> f` 管道改写为调用（该管道降级在 v2.3 已移除，现报 `E0010`）。
> - `print`/`println` 当时都换行；**v2.1 起区分**：`print` 不换行、`println` 换行（§4.8 控制台）；默认 LaTeX 输出。

### Phase 2：策略、数值层与错误处理（对应里程碑 4、5、7）

- Config 三级策略（§4.6）；`fraction := false` 生效；F64 不精确传染（§6.4）。
- 坍缩函数族（v1.0 规模）含 Result 包装、`unwrap` 家族。
- `fn` 宿主函数、`if`/`while`/`for step`/`return`（v1.0 含 `try-catch`，**v2.0 移除**）。
- 循环优化（等差闭式）；`Undefined` 严格性检查（§6.2）。
- 模块系统（§4.7）+ `pub`/`import`/冲突检测 + 预导入 core。
- **验收**：里程碑 4/5/7 样例通过；`prima check` 报 §16.4 格式的类型错误。

> **Phase 2 落地记录（2026-08，v1.x）**：`examples/config_fraction.pra`、`examples/loop_optimization.pra`、`examples/try_catch.pra`。与本文档的偏差/定稿：
>
> - 作用域实现为 `Rc<RefCell<Env>>` 共享链（`EnvRef`）。
> - `Value::Result`/`Value::Error` 以消息字符串承载错误（结构化 `Error` 枚举在 v2.0 补齐）。
> - `to_bigfloat` 为退化实现；`print_format` 仅 latex 渲染器可用。
> - `prima check` 先做字面量-注解级静态检查。
> - 循环优化先覆盖 `0..n` 与 `1..n`。

**v2.0 增量**：

- **移除 `try/catch`**：解析器删除 `try` 语句产生式；`examples/try_catch.pra` 改写为 `Result` + `match` 版本；`E0010` 对 `try` 关键字给出「改用 Result」提示。
- **语句分隔**：全仓示例/测试改用 `;`；新增 `W0001` 警告通道。（v2.3 起：`W0001` 随换行分隔移除而删除，换行分隔报 `E0011`。）
- **`?` 运算符**：求值器 `eval_try` 实现（§4.8）。
- **`Result`/`Option` 一等待遇**：`match`/`if let`/`unwrap` 家族、`Some/None/Ok/Err` 构造器模式。
- **坍缩族扩展**：`i8…u128/isize/usize` 全部 `to_*`/`try_*`/`checked_*`/`clamped_*`（§九全量）。
- **编号诊断**：`E`/`R`/`W` 码接入 `DiagnosticCollector` 与 `codespan-reporting` 标题（§16.4/附录 C）。

### Phase 3：并行与符号微分（对应里程碑 6 + §19.4 MVP）

- `@parallel` 注解 + `parfor`（rayon，Config 快照传播，§4.6）；副作用静态检查。
- 符号微分引擎：`derivative`/`partial`/`grad` 递归求导规则（§19.4 MVP）；`limit`（泰勒展开/洛必达起步）。
- **验收**：`derivative(f, x)` 对 `x^2 + sin(x)` 输出 `2x + cos(x)`；百万级 `@parallel` 广播验证加速（criterion 基准）。

**v2.0 增量**：

- 自动内联（§10.2）：`InlinePass` 在类型检查后、求值/代码生成前运行；启发式（MFn/无副作用 fn、规模阈值、非递归）由编译器内部判定，不暴露注解。
- 常量折叠/CSE/循环不变量提升：作为化简/求值旁路增量实现，与 `simplify_level` 协同。

> **Phase 3 落地记录（2026-08，v2.1）**：全部完成。与本文档的偏差/定稿：
>
> - `@parallel` 以 `Function::User.parallel` 标记；广播路径对 `parallel && len ≥ 1024` 走 rayon 分块（每块一个独立 `Evaluator`，快照 Config、丢弃输出）。要求 `@parallel` 函数体**自包含**（不引用自由变量）。
> - `parfor` 副作用静态检查在 `eval_stmt` 的 `ParFor` 分支执行（报 `E0082`）；允许索引槽赋值（`A[i] = …`/`+=`）与纯函数调用；各槽位独立求值后整数组回写绑定。
> - 符号微分在 `crates/prima-runtime/src/diff.rs`：`derivative`/`partial`（同一求导，一个变量）、`grad`（自动收集自由符号逐偏导，`Vec<Value>` 化完成前返回 `Value::Tuple`）、`limit`（直接代入 → 洛必达 ≤8 轮）；`eval_call` 拦截四个名字，接受 MFn 名或符号表达式。
> - `print`/`println` 区分（print 不换行）、`input`/`read_line` 一并落地。

### Phase 4：标准库与工具链

- `prima-stdlib`：`linalg`（nalgebra：Matrix 构造/运算/分解/求解）、`stats`、`io`（JSON/CSV）、`physics`（§7.3 常数）、`plot`（SVG）。
- CLI 补齐：`repl`（rustyline，续行检测）、`fmt`（AST printer 复用渲染器）、`check`（纯类型检查，支持 `--deny W####`）、`test`、`doc`。
- **验收**：附录 B 函数速查表逐项可用（对应模块 import 后 golden 测试）。

**v2.0 增量**：

- **`String` 类**（`@builtin`，§18.1）：全方法集（`push/insert/len/...`）+ `format`/`to_string`。
- **`sys`**（`path`/`env`/`os`）、**`time`**、**`num`** 模块（§18.2/18.3，附录 B.5）。
- **`ops`**（§18.5）：`impl ops::Add for T` 注册到运算符分派表；调用点按 `overload_policy` 决定 `W0005`/放行/报错。
- **`@builtin`**（§18.4）：内置注册表（`BuiltinRegistry`），签名绑定 + 可见性校验（`E0055`/`E0056`）。
- **`@c_api::extern`**（§18.4）：AST 级标注 + 类型校验（`E0071`/`E0072`）；MVP 先产出「导出清单」+ ABI 头文件骨架，实际二进制导出在 Phase 5 AOT 落地。

**v2.1 增量（基础类型可用性，排期于 Phase 4 + 后续增量）**：

- **`Array` 可变长化**：`Value::Array` → `Vec<Value>`；`push/pop/append/extend/insert/remove/clear`、切片赋值、负索引、`+`/`+=` 拼接、`in` 成员测试（§4.3/4.8）。
- **`Dict`/`Set` 变体**：`ValueKey` 可哈希包装；字面量/索引/方法/集合代数（`∪`/`∩`/`\`）；`R0012`/`R0013`/`R0014` 错误码接入。
- **推导式**：`ExprKind::Comprehension` 求值 + 统一迭代协议；BNF 见规范附录 A。
- **便捷函数**：`len/enumerate/zip/sorted/reversed/sum/prod/min/max/all/any/join/count/index/first/last`（core 预导入）。
- **控制台**：`print`（不换行）/`println`（换行）区分已随 Phase 3 落地；`input`/`read_line` 随 `print` 分派落地。

> **Phase 4 落地记录（2026-08，v2.1）**：全部完成。与本文档的偏差/定稿：
>
> - **stdlib 采用「嵌入式 `.pra` 签名模块 + `@builtin` 实现注册表」**（对齐规范 §18.4 的设计意图，ADR 见 §7）：每个模块是一份内嵌进二进制的 `.pra`，只声明带类型的 `@builtin pub fn` 签名（如 `linalg::determinant(M: Matrix<F64>) -> F64`）；Rust 侧按 `"模块::函数"` 键注册实现（`register_impl`），`.pra` 经 `register_module_source` 内嵌。`import <module>` 解析到内嵌源码并**按普通模块求值**（`collect_pub` 导出绑定到实现的 `Function::Native`），API 表面单一来源。
> - **模块解析优先级**：内嵌 stdlib 源码 → 宿主命名空间 → 本地文件；**注册的 stdlib 路径名保留**（类 Rust `std`，本地 `linalg.pra` 不能遮蔽 `import linalg`）。物理常数（纯数据，无逻辑）保持宿主命名空间 `NamespaceItem::Val`，是唯一不经 `.pra` 的模块。
> - **`@builtin` 绑定**：根模块按 core builtin 名（`Builtin::from_name`）；stdlib 模块内**先查实现注册表**（`"模块::名"`），未注册 → `E0055`（core builtin 不遮蔽模块内同名实现）。`@builtin` 函数名支持 `::` 路径（`Matrix::zeros`、`Duration::from_secs`）。
> - **`prima check` 调用点类型检查**：从内嵌签名表校验 stdlib 调用（`E0050` 参数个数/类型），重载（如 `stats::quantile` 数组/分布双形态）任一签名匹配即通过；`Value` 类型名作通配；未知类型不误报。参数少于声明的个数允许（可选尾参）。
> - **`@c_api::extern`**：`E0071`/`E0072` 静态校验；`prima compile --emit-headers` 从导出清单生成 C 头（`crate::capi`）。
> - **CLI 补齐**：`repl`（rustyline，括号续行）、`fmt`（AST printer，`-w`/`--check`）、`test`（默认跑 `examples/` 全部样例）、`doc`（定义清单 + `///` 注释）、`check --deny W####`（警告提升为错误）。
> - **偏差记录**：物理常数以 `physics::planck_const`（裸名）访问，规范 §7.3 的 `physics::\planck_const` TeX 名不作模块键；`import sys::path` 绑定**全路径**（§15.3 约定，`sys::path::join`），规范 §18.2 示例的 `path::join` 简写不支持；`String.split` 返回 `Array<String>`（§18.1 v2.1）；`linalg::norm/solve/lstsq` 首参或 RHS 用 `Value` 通配以覆盖向量/矩阵双形态。

### Phase 5：JIT（§19.2）

- `cranelift-codegen` 热点编译：调用计数阈值触发（默认 100）或 `@jit` 注解；`ExprDAG → 字节码 → cranelift IR → 原生码`；符号层保持解释。
- AD 前向（Dual）与反向（Tape）模式（§19.4 第二、三阶段）；`jit(grad(f))` 组合。
- 优化管道接入（§10.2 全量）：常量折叠、CSE、循环优化、自动内联、TCO、DCE。
- C ABI 导出（§18.4）：`--emit-c-abi` 生成动态库 + 头文件。
- **验收**：`f(to_f64(101))` 走原生路径；criterion 对比解释/编译耗时，阈值调优。

> **Phase 5 落地记录（2026-08）**：全部完成。与本文档的偏差/定稿：
>
> - **新 crate `prima-jit`**（依赖方向 `syntax → core → prima-jit → runtime`）：`ExprDAG → Bytecode → cranelift IR → 原生码`。字节码是纯 `f64` 栈机（`Const`/`Param`/四则/`Pow`/超越函数）；**超越函数不依赖 cranelift 的 libcall 符号名解析**，而是经 `#[unsafe(no_mangle)] extern "C"` trampoline（`pj_sin/pj_cos/...`）在 `JITBuilder::symbol` 注册后由生成码直接 `call`。`CompiledScalar::call` 无锁线程安全；编译在进程级 `OnceLock<Mutex<JitEngine>>` 下串行。cranelift 0.135 注意：无 `frem`（`Rem` 走 `pj_rem`）、`MemFlagsData`/`Offset32` 路径、`JITModule::new` 需 `is_pic=false`。
> - **自动热点编译**：`Function::User` 增加 `hot: Arc<HotState>`（`force` + `AtomicU64` 调用计数 + `OnceLock<Option<Arc<CompiledScalar>>>`，克隆共享）。**自动**热点编译只在实参全为 `Real` 时启用（`Integer`/`Rational` 实参照常走精确路径，§6.1）；`@jit`（`MathDef` 注解）首调用即编译，接受任意非复数 `Number` 实参并按 `F64` 返回。第 `JIT_CALL_THRESHOLD`（默认 100）次 `Real` 调用触发自动编译，失败结果缓存（不重试）；非数值实参回落到解释路径。**v0.7.1 修正**：原表述「语义不变」不成立——整数实参会在阈值后被降为 `F64`；现以「自动编译仅限 `Real` 实参，`@jit` 为显式 `F64` 选择」为定稿语义（规范 §19.2）。
> - **`jit(...)` 内建**（`Builtin::Jit`，`eval_call` 拦截）：接受 MFn 名 → 编译前向标量；`jit(grad(f))` → **反向模式**（`ad::Tape`）多变量梯度（`Value::Array`）；裸符号表达式 → 以自由符号为参数编译；`grad` 的符号元组 → 逐分量数值求值。产物是 **`Value::JitFunction(u32)`**（`prima-core` 新变体，句柄指向 `runtime::jit` 进程级注册表，含 `compiled`/`tape`/`expressions`/`fallback` 多形态，编译不可用时自动回落）；调用点在 `eval_call` 支持该值作被调对象。
> - **AD**（`crates/prima-runtime/src/ad.rs`）：前向 `Dual`（`forward_derivative`）+ 反向 `Tape`（post-order DFS + memo 建图，`grad(inputs)` 一次反向传播得全偏导，支持 `Pow` 对数导数链式、内置常数）。反向 Tape 是 `jit(grad(f))` 的运行引擎。
> - **优化管道**（§10.2）：`core::opt`（`const_fold`=simplify、`cse`=hash-consing 天然共享、`optimize`）；`runtime::opt`（`tail_call_of` 纯 AST 尾调用分析：末语句直接 `return f(args)` 且前置语句 effect-free）；解释器 `Function::Host` 分支以 trampoline 实现 **TCO**（常量栈空间跑 10 万层尾递归；前置 `if` 内提前 `return` 正确退出）。自动内联=MFn 替换天然内联；循环优化沿用 Phase 2；标量字节码无分支故 DCE 为空（常量折叠已消死）。
> - **C ABI 导出**（`--emit-c-abi`）：按维护者决策采用 **cdylib 壳工程**——解析后收集 `@c_api::extern` 导出清单，生成头文件（`-o` 基名 + `.h`），并在临时目录生成 `cdylib` 壳 crate（绝对路径依赖 `prima-runtime`/`prima-core`，内嵌源文件绝对路径，每个导出一个 `#[unsafe(no_mangle)] extern "C"` 包装函数，`call_file_export` 线程本地缓存求值后按 C 类型转换），`cargo build --release` 产出 `.so`/`.dylib`/`.dll`。运行时需 cargo；`--emit-headers` 仍为离线路径。ctypes 实测 `add(2.5,3.0)=5.5`、`hello("world")` 往返成功。
> - **criterion 基准**（`benches/bench_jit.rs`）：同一 `x^4 + sin(x)·x + exp(x)` DAG，解释递归 ~373ns vs 原生 ~34ns（约 11× 加速），`f(101)` 双路结果一致——即验收 `f(to_f64(101))` 走原生路径。
> - **执行路径覆盖率补齐（v0.7.1 之后）**：VM 支持类方法（`self` 作为首参 + `Op::Field` 字段读，方法体走 `try_vm_single` 并保持 `self_stack`/`self_values` 语义）、非捕获嵌套 `fn`（定义语句由 `Op::EvalStmt` 委托 AST，其余函数体保持编译；捕获外层局部仍整体回退）、`Dict`/`Set` 变异方法（槽/环境绑定原位更新，AST 与 VM 共用 `mutate_*_handle`）以及多维索引（`Op::IndexMulti` + 共享的 `IndexSelection`，支持 `A[i,j]`/`A[..,j]`/子矩阵；AST 同步实现）。
> - **v0.7.1 修正（JIT 数组别名）**：整函数 JIT 的局部数组绑定 `let b = a` 原先直接共享 arena 头，`b[i] = v` 会同时改写 `a`（违反 §11.3 值语义）。现新增 IR `ArrayCopy`，在别名绑定处深拷贝头与缓冲区；`push` 后各自独立增长。同时 VM 补充索引复合赋值（`a[i] += v`/`-=`，含负索引）编译；整函数 JIT 补充索引复合赋值与切片赋值（`ArraySplice` IR + `pj_array_splice`，支持开区间/负边界/空右值），减少回退 AST。回归用例见 `tests/exec_paths.rs`（别名写入、别名后 `push`、索引复合赋值与切片赋值的路径计数及非法区间错误一致性）。

> AOT（§19.3，WASM/独立可执行）不在本路线图内，待 Phase 5 完成后再立项评估。

### Phase 6：字符串与格式化体系重做（v2.2，规范 §三/18.1，优先级 max）

**对应工作项 1**（`format` 移除 → Python 式 f-string）。**分块排期理由**：词法/AST/求值/示例/文档一次性对齐，属破坏性变更，最先落地以冻结语言表面。

- 词法：`'...'` 单引号字符串（与 `"..."` 转义等价）、`r"..."`/`r'...'` 原始字符串（不转义）、`f"..."`/`f'...'`/`rf"..."` f-string（`{}` 插值、`{:spec}`、`{{`/`}}` 转义）；`Literal::String` 增加 `Single`/`Raw` 标记。
- 解析：`ExprKind::FString`（`Vec<FStringPart>`，§4.2）；**嵌套 f-string 字面量 → 编译期错误**；`format` 不再是关键字/内建，调用名为 `format` 的函数产出 `W0006`（§4.8）。
- 求值：f-string 逐段拼接 + 插值渲染（`print_format`，§4.8）；`time::format`/`plot::savefig(format=…)` 等模块内同名函数不受影响。
- 迁移：全仓 `.pra`/测试/示例把 `format("...{}...", x)` 改写为 `f"...{x}..."`；insta 快照全部更新。
- **验收**：

  ```text
  cargo test                        # 新快照（f-string 正/负用例）
  prima run examples/fstring.pra    # 输出与 Python 语义对齐
  prima check 样例：W0006 提示改用 f-string
  ```

> **Phase 6 落地记录（2026-08，v2.2）**：全部完成。与本文档的偏差/定稿：
>
> - **`'...'` 的 Char/String 消歧**：规范附录 A 的 `char ::= "'" character "'"` 与 `string ::= "'" char* "'"` 对单字符同时匹配。实现定稿：单字符（转义处理后）→ `Char`，多字符/空串 → 单引号字符串（保留原有 `Char` 字面量写法，范围模式 `'a'..'z'` 继续可用；§4.4）。
> - **f-string 词法**：lexer 在 `read_fstring` 内扫描模板，`{{`/`}}` 折叠进字面段，`{expr[:spec]}` 插值体用 `read_fstring_interp` 扫描（跟踪 `{}`/`()`/`[]` 深度与嵌套字符串；深度 0 处、非 `::` 的 `:` 起为 `:spec`）；表达式体经 `lex_range` 子词法得到**绝对 span** 的 token 流，parser 以嵌套 `Parser` 递归解析。嵌套 f-string 在子 token 流检测，lex 期报错（编译期错误，§18.1）。**f-string 字面段不做 `{{`/`}}` 之外的反斜杠处理**（`raw` 位），但插值体内表达式一律按转义解析（Python 同语义）。
> - **`W0006` 在 parser 层发出**（`parse_postfix` 对裸 `format(...)` 调用推警告）：`prima check` 的警告通道与求值器警告（`parse_checked` 汇入 `Evaluator.warnings`）因此同时生效；模块函数（`time::format`）不触发。`format` 从 `Builtin::from_name`、`Env::core` 预导入与 `collapse::call` 三处移除，调用即按未定义名报错。
> - **`{:spec}` 子集**：`[[fill]align][width][.precision]` + 前导 `0` 零填充旗标（Python `format` 迷你语言）；精度仅作用于 `Value::Number` 的 `Real`（F64/F32），其余值忽略精度、保留渲染文本；默认对齐数字/零填充右对齐、其余左对齐。`apply_spec` 在 `eval.rs`。
> - **`Literal::Str` 更名 `Literal::String { value, quote, raw }`**；`TokenKind::Str` 同步为 struct 形态。`prima fmt` 对 `Literal::String` 保留 `r"..."`/`'...'` 原始写法（值含定界符时回退转义形式），f-string 统一输出转义规范形，均通过幂等测试。
> - **`\a \b \f \v` 转义补全**（§18.1 全量转义表），`read_quoted`/`read_escape`/`read_unicode_escape` 拆分供普通/原始/f-string 共用。

> **Phase 7 落地记录（2026-08，v2.2）**：全部完成。与本文档的偏差/定稿：
>
> - **词法/解析**：lexer 新增 `TokenKind::Doc { text, module }`（`///`=item、`//!`=module，剥离标记后一个可选前导空格）；parser 的 `take_docs` 收集连续 doc 行（空行不打断，§4.1 合并语义）并入 `DocComment`，挂到 `Program.module_docs`/`Import.docs`/`Stmt::{Let,Const,FnDef,MathDef,ClassDef}.docs`/`ClassMember.docs`（§4.2）。`//!` 仅限文件顶部（config/import 之前）；悬空 `///`（后无文档项）或非顶部 `//!` → **`W0007 unattached_doc_comment`**（§16.5 新码）。`prima fmt` 保留并重排 doc 注释（幂等）。
> - **数据面**：`ClassDef.docs`/`MethodDef.docs` 由 AST 复制；新增 `prima-runtime::docs` 注册表（`register_doc`/`get_doc`/`class_methods`，键 `"String::to_upper"`、类级 `"String"`），由 `prima-stdlib::init` 解析 `core/string.pra` 在启动时填充。`prima-stdlib` 新增直接依赖 `prima-syntax`（解析内嵌源码）。
> - **诊断 note**（§16.4）：`RuntimeError::WithNotes { notes, help, error }` 包装层，`notes()`/`help()` 沿链收集；方法调用失败（未知/参数个数/可见性/方法体运行时报错）与 `T::name` 关联调用失败均附 **签名 + 定义位置 + `///` 文档** note 与 `did you mean`（Levenshtein ≤2 或共享前缀）help；原生 `String`/`Array`/`Dict`/`Set` 未知方法回退类级文档。`prima check` 的 `E0050`（`TypeError.notes`）附 stdlib 函数签名 + 定义位置 + 文档。**用户类方法 note 不附行号**（运行期类模型未记录源位置，仅模块路径；stdlib 有完整 `core/string.pra:<line>:<col>`）。
> - **`prima doc`**：改为从 AST `docs` 渲染 Markdown（`#` 模块标题 + `//!` + `##` 每项 + 类成员行内文档）；新增 `-o FILE` 与 `--stdlib`（经 `stdlib::all_module_sources` 列出全部内嵌模块，离线可查，§16.4）。
> - **`core/string.pra`**：`class String` 文档模块，覆盖当前原生方法集（`len/is_empty/push/insert/char_at/substring/contains/starts_with/ends_with/replace/trim/strip/split/join/find/to_upper/to_lower/repeat` + 关联 `new`）；`from` 是保留字故不入成员，在 `//!` 头说明。`Result<T>` 单参数不可解析，`insert` 声明为 `Result<String, String>`。

### Phase 7：文档注释与诊断增强（v2.2，规范 §4.1/16.4，优先级 max）

**对应工作项 2**（doc 稳定化 + stdlib 文档可达 + 方法错误 note 附带定义与文档）。

- 词法/解析：`///`/`//!` 收集为 `DocComment`（保留原文与 span），随 `Program.module_docs`/`Stmt`/`ClassMember`/`Import` 入 AST（§4.2）。
- 数据面：`Module.items` 与 `ClassRegistry` 携带 `docs`（§4.7）；内嵌 stdlib 模块源码同步补齐 `///`（`core/string.pra` 等）。
- 工具：`prima doc`（Markdown 输出、`-o`、`--stdlib`，§4.11）；`prima check` 校验文档注释合法性（如悬空 `///`）并给出 `W` 级提示（可选）。
- 诊断：方法调用失败（`E0040`/`E0050`/参数个数/R 码）在 note 中附带**方法签名 + 定义位置 + `///` 文档**（§4.8）；stdlib 方法文档离线可查（`prima doc --stdlib`）。
- **验收**：

  ```text
  prima doc --stdlib                # 输出 core/string.pra 等完整方法文档
  prima run 触发 name.toUpperCase() # 诊断 note 含 to_upper 定义与文档
  cargo test                        # 快照：文档 note 稳定输出
  ```

### Phase 8：优化等级体系（v2.2，规范 §10.2/13.2，优先级 low，但为 Phase 9/10 前置）

**对应工作项 4**（`opt_level` 策略 + 各等级优化通道）。

- 策略：`Config::opt_level: OptLevel`（`O0..=O3`，默认 `O2`，§4.6）；三级策略照常（`with config { opt_level := O3 }`）。
- 通道闸门：按等级启用——`O1`：常量折叠/DCE/循环闭式；`O2`：+CSE/自动内联/TCO/JIT 自动编译；`O3`：+SIMD 识别/向量化/循环展开/无条件内联小函数。`loop_optimization`/`simplify_level` 等既有策略与 `opt_level` 协同（§4.8 循环优化一条）。
- **SIMD 识别**（`O3`）：`runtime::simd` 识别稠密数值数组的逐元素模式（广播、`for i in 0..n` 内元素操作），映射到 `std::simd`（portable SIMD）或按块并行；仅数值语义可证不变时应用；`R0009`/`R0014` 等检查顺序不因向量化改变。
- **验收**：

  ```text
  cargo run -- run examples/opt_levels.pra   # 各等级行为一致、性能不同
  cargo bench --bench bench_jit              # O3 vs O2 的 SIMD 加速对比
  cargo test                                 # 各等级结果等价性（数值语义不变）
  ```

> **Phase 8 落地记录（2026-08，v2.2）**：全部完成。与本文档的偏差/定稿：
>
> - `Config::opt_level: OptLevel`（`config.rs`，默认 `O2`），`OptLevel` 新增 `tier() -> u8`/`from_tier(u8)` 辅助比较（`@builtin(ON)` 按 `.pra` 注解等级判定）。
> - 通道闸门落地在求值器调用点：循环闭式公式 → `loop_optimization && opt_level >= O1`（eval.rs `For` 分支）；JIT 自动热点编译 → `hot.force || (opt_level >= O2 && c+1 >= threshold)`（`@jit` 强制编译在任何等级生效）；TCO → `opt_level >= O2`（Host 调用 trampoline 重构为 `apply_host_tco`）。
> - **CSE/自动内联**：规范列为 `O2` 通道，但由 hash-consing（结构相等自动去重）与 MFn 调用代入天然满足，不额外引入等级闸门；宿主 `fn` 的自动内联未实现（体积/纯性启发式风险高），留待后续。
> - **SIMD**：`runtime::simd` 用 portable `wide` crate（`f64x4`，stable Rust——`std::simd` 仍 nightly-only）实现稠密 `F64` 数组逐元素二元运算（数组⊕数组、数组⊕标量、标量⊕数组）的向量化；仅 `opt_level >= O3` 且全元素为 `Real::F64`（`len >= 4`）时启用，其余回退标量循环（空/嵌套/非 `F64`/`Pow`/`Mod`/比较不动）。IEEE 逐位语义与标量一致（含 `Div` 的 `0.0/0.0 → NaN`，custom `0/0` 只作用于精确层）。`R0009`/`R0014` 检查顺序不变。
> - **`simplify_level` 接线**：`core::simplify::{simplify, simplify_at}`，`simplify_at(level)` 使 `level >= 2` 才应用符号规则（内置常量折叠、`sqrt` 消除、欧拉公式），`level >= 3` 为未来有理化规则的超集；intern 层等级 0/1 恒存。求值器新增 `simplify_current`，把 `Config.simplify_level` 接入用户面符号化简调用点；显式 `simplify(...)` 内建恒用等级 3；`diff.rs` 内部 `simplify` 保持全量（求导正确性）。
> - **验收样例**：`examples/opt_levels.pra`（`O3` SIMD 数组运算）、`examples/config_simplify.pra`（`simplify_level` 深度差异）；`tests/opt_levels.rs`（跨等级结果等价性 + simplify_level 深度 + 显式 simplify 恒全量）。

### Phase 9：`@builtin` 注册简化与分层优化（v2.2，规范 §18.4，优先级 normal）

**对应工作项 3**（`@builtin(ON)` + 注册更简单）。

- 语法/校验：`Annotation::Builtin{ opt_level }`（§4.2）；`O0` 禁函数体（`E0056`）/必须注册（`E0055`）；`O1..O3` 必须有 `.pra` 函数体（回退实现）、Rust 实现可选；非法等级 → `E0057`。
- 分派：调用点按 `config.opt_level >= opt_level && 已注册` 择 Rust / `.pra`（§4.8）；两实现语义一致性由集成测试保证（对同一输入比对输出）。
- 注册简化：提供 `builtin!` 声明式宏（在 `stdlib.rs` 内 `builtin!("linalg::determinant", det_impl, MinLevel::O1)` 形态），替代手工 `register_impl` 字符串键；保留按名回退（core builtin 不遮蔽模块内同名实现）。
- **验收**：

  ```text
  cargo test                                 # @builtin(O1) 正/负用例 + 两实现一致性
  cargo run -- run examples/builtin_layers.pra
  ```

> **Phase 9 落地记录（2026-08，v2.2）**：全部完成。与本文档的偏差/定稿：
>
> - `Annotation` 由 `Builtin`（单元）改为 `Builtin { opt_level: u8 }`（`prima-syntax::ast`），新增 `is_builtin()`/`builtin_level()` 辅助；解析器 `@builtin(ON)` 解析可选 `(O0|O1|O2|O3)`（默认 `O0`），非法等级 → 解析期 `E0057`；`prima fmt` 对 `opt_level > 0` 输出 `@builtin(O{N})`。
> - 解析器对任意等级 `@builtin` 无 `{` 时仍解析为签名-only（空体），把「O0 必须有体/ O1+ 必须有体」的约束交给 `check.rs`（`E0056`）与求值器 `bind_builtin_annotated`（E0056/E0055）统一把关——避免在 parser 层产生两种错误形态。
> - 新增 `Function::Layered { params, ret, body, env, native: Option<NativeCall>, level: u8 }`（eval.rs）：`apply_function` 分派为「`opt_level >= level && native.is_some()` → 调 Rust 实现；否则求值 `.pra` 体（Host 语义，TCO 与 `apply_host_tco` 复用）」。`collect_pub`/`eval_stmt` 的 FnDef 分支改用 `bind_builtin_annotated(name, level, params, ret, body, env)`。
> - 注册简化：`stdlib.rs` 由手工字符串键 `register_impl` 升级为 `builtin!` 声明式宏（`builtin!(key, func)` 与 `builtin!(key, func, O1)`），并保留 `register_impl`/`register_impl_level` 作为底层 API；全仓 stdlib crate（`linalg/io/stats/num/plot/sys/time`）改用宏。**等级权威**：分派只看 `.pra` 里的 `@builtin(ON)`，宏记录的 `MinLevel` 仅是元数据（`get_impl_level` 不参与调用点判定），符合「`.pra` 是唯一可观察语义来源」。
> - **两实现一致性样例**：`num::fibonacci` 声明为 `@builtin(O1)`（`num.pra` 线性递推 `.pra` 体 + `num.rs` 迭代 Rust 实现）；`O0/O2` 结果一致（tests `builtin_layers.rs`），负用例覆盖 `E0055`/`E0056`/`E0057`。

### Phase 10：内置方法体系（String 全方法集，v2.2，规范 §18.1，优先级 xhigh）

**对应工作项 5**（Python 稳定 `str` 方法全量落地；方法清单与文档以 `.pra` 为准）。

- 将 `core/string.pra` 扩为完整 `String` 类：以 **Python 3 稳定 `str` 方法**为参照逐项适配（大小写、查找/替换、拆分/连接、填充对齐、Unicode 规范化、切片/迭代、编码转换等），每个方法带 `///` 文档注释。
- 性能分层（Phase 9 机制）：热点（`split`/`replace`/`to_upper`/`to_lower`/`strip`/`find` 等）标 `@builtin(O1)`/`@builtin(O2)` + Rust 实现；低频/易读方法直接 `.pra` 书写。
- 顺带：`Array`/`Dict`/`Set` 现有方法补齐 Python 对照清单中空缺项（同样以 `.pra` 文档注释为准）。
- **验收**：

  ```text
  prima doc --stdlib                 # String 方法全量文档（含签名与说明）
  cargo test -p prima-stdlib         # String 方法 vs Python 行为对照表（golden）
  cargo test                         # 分层：同一方法 O0 与 O2 输出一致
  ```

> **Phase 10 落地记录（2026-08，v2.2）**：全部完成，且范围按用户确认扩展为**全部内置类型**的方法体系。与本文档的偏差/定稿：
>
> - **归属**：所有内置类型方法模块（`core/{string,array,dict,set,number,char,tuple,option,result}.pra`）均为 stdlib 内嵌**可执行**源；runtime 的 `ensure_class` 从 `get_module_source("core::<class>")` 惰性加载类定义（方法级 `@builtin` 校验 E0055/E0056、`@builtin(ON)` 分层），`dispatch_builtin_method` 统一分派。**无 `prima_stdlib::init()` 时内置类型方法不可用**（报「standard library is not initialized」）；runtime 自身用到内置方法语法的单测/集成测试迁至根 `tests/`。
> - **分层（Phase 9 机制）**：热点分层 `@builtin(O2)` 且 Rust 快路径与 `.pra` 回退体 O0/O2 输出一致（`method_layers.rs`）；`String.split/replace/strip/find/join`、`Array.copy`、`Dict.copy`、`Set.symmetric_difference`、`Char.is_digit`。`to_upper/to_lower` 等不可 `.pra` 表达者保持原生 O0；数值类型按用户意见原生为主。
> - **方法级 `@builtin` 注解在类成员内位于签名之后**（如 `pub fn split(self, sep: String) -> Array<String> @builtin(O2) { … }`），与解析器 `parse_annotations` 的既有位置一致。
> - **`split("")` 语义**：返回单字符数组（对齐 Python `list(s)`，规范 §18.1 定稿）；`casefold` 为简化 lowercase（标注与 Python 差异）；`is_digit` 用 Unicode `Numeric`；`Array.remove` 保持索引语义（既有行为）；`Tuple.count` 原生（`.pra` 回退无法安全比较异质元组元素）；`Number.floor/ceil/round` 对 Real 返回 F64。
> - **方法集规模**：String ~50、Array 18、Dict 13、Set 16、Number ~60、Char 12、Tuple 6、Option 5、Result 6；全部 `///` 文档化，`prima doc --stdlib` 与失败调用诊断 note 覆盖全部内置类型（`native_docs.rs` 统一注册）。

### Phase 11：标准库扩充（v2.2，规范 §18.6，优先级 high）

**对应工作项 6**（`math` 数值工具、`physics` 常用公式、`sys` 交互、`plot`/`render` 渲染）。

- `math`：因式分解（试除/Pollard rho）、素数筛、`taylor`（截断幂级数）、多项式运算——`.pra` 为主，热点 `@builtin(ON)` 分层。
- `physics`：常用公式**直接 Rust 实现**（运动学/力学/简谐/热学/电磁基础，便于快速优化）+ 常用 Class（如 `Vector3`）；保留 CODATA 常数（§7.3）。
- `sys`：`sys::process`/`sys::fs`/`sys::term` 子模块（运行命令、文件元数据、终端尺寸等）。
- `plot`：线/散点/柱/等高线/热图，SVG 默认、PNG 可选（`resvg`）。
- `render`：`to_svg`/`to_png`/`to_terminal`（复用 §4.9 渲染器）；`print` 终端公式渲染由 cargo feature `term-render` 提供。
- 每个模块以 `///`/`//!` 文档注释维护方法清单（规范 §十八 管理原则）。
- **验收**：

  ```text
  cargo test -p prima-stdlib        # math/physics/sys/plot/render golden 测试
  prima run examples/plot_render.pra # 产出 SVG/PNG 与终端公式
  cargo build --features term-render # feature 编译通过
  ```

> **Phase 11 分块落地记录（进行中）**：
>
> - **stdlib 四层 feature（前置）**：`core`/`system`/`advanced`/`render` + `full`，隔离重依赖；`prima` 二进制默认 `full`，`prima-stdlib` 库基线 `core`（精简二进制用 `--no-default-features --features <tier>`），CI `--all-features` 且逐层 `check`。详见 §7「v2.3+ 工具链 ADR」。
> - **`math` 已落地**（`advanced`）：`gcd`/`lcm`/`factor`/`primes`/`crt`/`mod_pow` + 多项式（`poly_eval`/`poly_add`/`poly_mul`/`poly_derivative`/`poly_roots`，Durand–Kerner）+ `continued_fraction`。**偏差**：`factor` 在小 n 上走确定性试除，大数走 Miller–Rabin + Brent-Pollard rho（结果仍升序）；`taylor(f,x,x0,n)` 列入 Phase 13（需调用点拦截，超出 builtin 参数求值模型）；`primes` 为唯一 `@builtin(O1)` 分层（`factor` 因 `n<=0` 报错无法在 `.pra` 回退中表达而保持 O0）。`num::gcd/lcm` 与 `math::gcd/lcm` 共用实现。
> - **`sys` 扩展已落地**（`system`）：`sys::process`（`run`/`exit_code`，平台 shell）、`sys::fs`（`exists`/`is_file`/`is_dir`/`size`/`read_dir`/`metadata`）、`sys::term`（`size`/`is_tty`）；raw 模式列入 Phase 13。**偏差**：`sys::fs::metadata` 返回 `Result<Dict,String>`（附录 B.7 草图为 `Option<Dict>`）、`sys::term::size` 返回 `Dict{rows,cols}`（草图为元组）——以 `.pra` 文档为方法清单唯一来源（§十八 管理原则）。
> - **`physics` 已落地**（`advanced`）：由宿主命名空间改为内嵌 `.pra` 模块，CODATA 2022 常数改为带类型的 `pub const`（SI 精确值保留 `Integer`/`Rational`），新增 Rust `@builtin` 初等公式（运动学/力学/简谐/热学/电磁基础）与 `Vector3` Class。**偏差**：`ideal_gas_pressure(n, T, V)` 用玻尔兹曼常数（`n·k_B·T/V`）；另补规范附录 B.7 示例 `simple_pendulum(L, g)`（小角度周期）。
> - **`plot` 扩展已落地**（`advanced`）：`heatmap`（viridis 色条）/`contour`（marching squares）/`hist`；网格非法即 `RuntimeError`，`NaN`/`Inf` 跳过。
> - **`render` 已落地**（`render` tier）：`to_svg`（core LaTeX → RaTeX `parse`/`layout`/`to_display_list`/`render_to_svg`，`embed-fonts` 自包含 SVG）+ `to_terminal`（LaTeX→Unicode 转写）。**偏差**：`to_png` 与 `print` 终端公式渲染 `term-render` feature 列入 Phase 13。
> - **收口（v0.6.0）**：`mem::Arc` 已落地（Phase 12）；`factor` 的 Pollard rho 已落地；`math::taylor`、`sys::term` raw 模式、`render::to_png`/`term-render` 列入 Phase 13（v0.7，见下）。

### Phase 12：`mem::Arc` 显式引用计数（规范 §12.3/12.4，优先级 low）

**对应工作项 7**（标准库提供显式引用计数；宿主层不引入追踪式 GC）。

- 宿主层类实例保持 `Rc<RefCell<ClassInstance>>`（§4.7/§4.12）；**不做 GC**，循环引用由用户显式管理。
- `mem` 模块：`mem::Arc::new(x)`/`strong_count`（打包一层显式引用计数，不被任何追踪器管理）；`prima-core` 的 `SourceLocation`/`HotState` 等 Rust 内部 `Arc` 保留（与语言层无关）。
- **验收**：

  ```text
  cargo test                       # 类语义回归（浅拷贝/方法）
  cargo test -p prima-stdlib       # mem::Arc 行为测试
  ```

> **Phase 12 落地记录（v0.6.0）**：`mem` 是 `core` 层的内嵌模块（`modules/mem.pra` + `src/mem.rs`）；`Arc` 是普通类，`count` 字段由 runtime 提供的窄接口维护，不新增 `Value` 变体。计数语义见规范 §12.3：`new` 初始为 1，`clone` 显式加一，`get` 取回载荷，`strong_count` 读取计数；`let b = a` 是句柄共享、不计数。无析构钩子，计数单调不减。四个方法均有 `///` 文档，`prima doc --stdlib` 可见。

> **v2.2 分块总序**：Phase 6（f-string）→ 7（doc）→ 8（opt_level，item 4 前置）→ 9（`@builtin(ON)`）→ 10（String）→ 11（stdlib 扩充）→ 12（`mem::Arc`）→ 13（标准库收尾）。各块验收独立；块与块之间的共享文件冲突由主会话按 §「大型任务工作方式」收口。

### Phase 13：标准库收尾（v0.7，规范 §18.6，优先级 normal）

**对应工作项 8**（v0.6.0 收口时列入下一步的四项能力；其余标准库项已完成）。

- **`math::taylor(f, x, x0, n)`**：在 `eval_call` 调用点拦截（与 `derivative`/`map` 同层），不对 `f` 求值；接受 MFn 名、lambda 或表达式，按 `f^(k)(x0)/k!` 生成截断到 `n` 阶的符号多项式。`n < 0` 或非整数报错；结果沿用 `simplify` 的规范形。验收：`taylor(sin(x), x, 0, 5)` 化简为 `x - x^3/6 + x^5/120`，并与逐阶 `derivative` 的结果一致。
- **`sys::term` raw 模式**：新增 `sys::term::raw_mode(enable: Bool) -> Result<Nil, String>` 与 `is_raw() -> Bool`；Unix 走 termios、Windows 走控制台模式，失败返回 `Result` 而非 panic。宿主层无析构钩子，文档要求显式恢复；REPL 与 `term-render` 不自动开启。
- **`render::to_png`**：`render` tier 引入光栅化依赖（`resvg`/`tiny-skia`），把 RaTeX 的布局结果栅格化为 PNG；返回 `Result<Array<Integer>, String>` 字节数组，不直接写入文件（以 `.pra` 为方法清单唯一来源）。
- **`term-render` cargo feature**：根包与 stdlib 增加 feature；runtime 提供 `set_term_formula_renderer` 钩子，stdlib 在 feature 开启时注册终端公式渲染后端。`print`/`println` 输出 `Expr` 时，TTY 可按 `print_format` 使用终端公式排版；非 TTY 不使用终端专属排版，而按 `print_format` 使用普通文本渲染。

**验收**：

```text
cargo test -p prima-stdlib --test math --test render --test sys_time_num
cargo build --features term-render
cargo run -- run examples/taylor.pra
cargo run -- run examples/render.pra
```

> **Phase 13 状态**：四项能力已实现；全工作区测试、Clippy 和 Windows MSVC 交叉编译检查已通过。Windows 真实终端验证延期，v0.7 尚未发布。

**raw 模式人工验收**：在 Unix 和 Windows 的真实交互终端中运行预先编写的脚本，依次调用 `sys::term::raw_mode(true)`、`sys::term::is_raw()` 和 `sys::term::raw_mode(false)`；在恢复后输出记录的结果，确认启用状态为 `true`、终端输入和回显恢复。再将标准输入重定向，确认启用失败时返回 `Err`。异常退出后若终端未恢复，Unix 执行 `stty sane`，Windows 关闭并重新打开终端。记录平台、终端、命令和结果。

### 下一步：语义一致性与性能（先建立门槛，再并行）

**目标**：先建立可复现的语义与性能基线，再并行修复语义偏差和优化经测量确认的热点；任何优化都不得改变规范语义。规范与实现不一致时先与用户确认，按规范 → 实现方案 → 代码顺序处理。以下为工作路线图，不预设具体性能收益或提前宣布 v0.7 发布。

1. **语义门槛**：扩展 `tests/vm_parity.rs` 等现有测试，覆盖精确数值及溢出、数组及别名、控制流、配置、错误传播、输出与副作用。对同一程序比较 AST、VM 和 JIT 的结果及错误；对非纯程序核对副作用是否仅发生一次。分别验证目标路径确实执行，测试有意回退的情况，不能把回退后结果一致误作 VM/JIT 覆盖。以规范为判定依据，而非自动以当前 AST 行为为准。
2. **性能基线**：复用 `benches/bench_suite.rs` 与 `benches/RESULTS.md`，记录机器、操作系统、工具链、构建选项、输入规模及重复次数；区分启动/解析与预热后稳态，并尽可能分别测量 AST、VM、JIT。保留可复现的原始结果和同机前后比较；现有结果是历史参考，不作为跨机器硬性阈值。新增代表符号运算及集合的负载，先核对结果正确。
3. **并行工作流**：正确性方向按严重程度处理已复现的差异，每项先建立回归测试；性能方向依据基线和剖析选少量热点，逐项记录假设、改动、语义测试和前后数据。两个方向涉及同一执行路径时由集成方协调；不相关模块可并行，依赖和共享文件统一收口。
4. **验收**：执行 `cargo test --workspace --all-features`、`cargo clippy --workspace --all-targets --all-features`，检查各 stdlib tier 与 `term-render` 的精简构建，并复跑受影响基准。记录未覆盖路径、误差与测量条件；无法解释的语义差异或不可复现的性能收益不能作为完成项。Windows 真实终端实测继续延期，交叉编译不视为实测，发布前保留其验收状态。

---

## 6. 风险与备选方案

| 风险 | 缓解 |
|------|------|
| 手写 parser 覆盖不全 | 附录 A BNF 是验收清单；insta 快照 + proptest 持续补盲 |
| 模式解析歧义（构造器 vs 调用） | 模式上下文单独解析器函数 `parse_pattern`，与表达式解析隔离；快照覆盖 `Some(x)`/`Ok(v)`/嵌套 |
| 换行兼容解析的误判 | 该风险随 v2.3 移除换行分隔而消失——非块语句未以 `;` 结束（且不在输入末尾/`}` 前）一律报 `E0011`（`expected_separator`）；proptest 断言错误报告稳定 |
| 化简规则库膨胀（等级 3） | 规则表驱动（`Vec<(Pattern, Rewrite)>`），不写进控制流；等级 3 推迟到 Phase 3+ |
| 类实例所有权（浅/深拷贝）语义复杂 | `Rc<RefCell>` 句柄 + 字段值按基本值/类实例分派拷贝（§12.3）；方法参数/返回的拷贝语义做专门集成测试（Phase 12 回归） |
| f-string 插值解析歧义/嵌套 | 插值体独立子扫描（`}` 平衡），v2.2 显式禁止嵌套 f-string；proptest 断言不误判、不 panic |
| 文档注释解析与 AST 一致性 | `DocComment` 保留原文与 span，`prima doc`/诊断 note 共用数据源（§4.11）；快照覆盖 doc 输出 |
| `@builtin(ON)` 双实现语义漂移 | 两实现一致性集成测试（同一输入比对输出，Phase 9）；`.pra` 是唯一可观察语义来源 |
| `opt_level` 通道与既有策略冲突 | 语义策略（`fraction`/`broadcast`/`simplify_level`）优先于 `opt_level`；各等级结果等价性测试 |
| SIMD（O3）数值语义漂移 | 仅可证不变时向量化；IEEE 舍入按精度策略保守处理；等价性基准兜底 |
| 类实例循环引用无法回收 | `mem::Arc` 提供显式引用计数路径，供用户确定性管理；文档化约束（§4.12） |
| 标准库方法清单不再由文档管理 | 方法文档唯一来源为 `.pra` `///`；`prima doc --stdlib` 与 CI 校验（缺 doc 即失败）保证不遗漏 |
| `?` 传播的上下文校验遗漏 | 静态检查 `?` 所在函数返回类型；`E0054` 在 check 阶段全量覆盖 |
| `num-bigint` 性能不达标 | `rug`（GMP）feature flag 替换底层，`Number` 封装层已隔离（§21 决策 30） |
| `nalgebra` 性能不足 | `faer` 0.24 作为替换后端，stdlib 层 trait 化（`MatrixBackend`） |
| dashmap 7.0 RC 不稳 | 锁 6.x；7 正式发布后评估升级 |
| ExprId 不可跨进程序列化 | hash-consing 的 Id 依赖进程内创建顺序 → **禁止缓存/序列化 ExprId**；查询式增量编译（§19.3）只缓存「可重放输入」，文档化约束 |
| rayon 工作线程的 thread_local 策略漂移 | 任务创建时快照 Config（§4.6），集成测试覆盖 parfor 内策略 |

---

## 7. 与规范冲突的决策记录（ADR 摘要）

| 规范条款 | 规范建议 | 本方案 | 理由 |
|---------|---------|--------|------|
| §19.1 | 词法用 `logos` | 手写 lexer | §2.1：token 形状特殊，错误定位优先 |
| §19.1 | 语法用 `chumsky` | 手写递归下降 + Pratt | §2.2：诊断精确性、上下文敏感语法、增量演进 |
| §19.1 | LaTeX 输出用 `latex` crate | 手写渲染器（LaTeX/Unicode/ASCII） | §2.3：该 crate 是文档排版库，与符号渲染无关 |
| §19.1 | nalgebra 或 faer | MVP 用 nalgebra，faer 为替换后端 | API 成熟度与文档，§6 风险表留切换口 |
| §19.2 | inkwell（LLVM）或 cranelift | 优先 cranelift | 纯 Rust、无系统依赖、编译快（§2.4） |
| §19.2 | 阈值触发 JIT | 默认阈值 100 次 + `@jit` 注解 | 与规范一致，仅将「如 100 次」定为默认值 |

**v2.0 ADR 新增**：

| 规范条款 | 规范建议 | 本方案 | 理由 |
|---------|---------|--------|------|
| §16.3（v1.0） | `try/catch` 错误处理 | **移除**，`Result` + `?` + `match` | 规范 §16.3（v2.0）定稿：错误是值；`?` 传播、`unwrap` 家族显式兜底；避免隐式异常流对符号求值的干扰 |
| §4.2（v1.0） | 换行分隔语句 | **`;` 规范，换行弃用（W0001）** | 规范 §4.2（v2.0）定稿：与 Rust 对齐、消除跨行歧义；过渡期警告并逐步移除 |
| §9.7（v1.0） | `\|>` 管道组合 | **弃用（W0002），由类方法链取代** | 规范 §9.7/4.5（v2.0）定稿：方法与链式调用表达力更强，避免多层管道可读性下降 |
| §6.1（v1.0） | 坍缩类型 I32/F32/F64 | **扩展为 i8…u128/isize/usize/f32/f64 全量** | 规范 §6.1（v2.0）定稿：与 Rust 基本数值一一对应，互操作与数值控制更细 |
| §18（v1.0） | stdlib 模块集 | **新增 sys/time/num/ops/c_api** | 规范 §十八（v2.0）定稿：系统层/时间/数值扩展/运算符重载/互操作 |

**v2.1 ADR 新增**：

| 规范条款 | 规范建议 | 本方案 | 理由 |
|---------|---------|--------|------|
| §5/§11.3（v2.0） | `Value::Array(Vec<Number>)`，同构、拒嵌套 | **`Vec<Value>` 可变长，可嵌套作数据；广播在调用点校验数值同质（R0009）** | 规范 §11.3（v2.1）定稿：Python 式可用性优先；符号层/数值层不变量仍在广播与矩阵接口处保持 |
| §5（v2.0） | 无 Dict/Set | **新增 `Dict`/`Set` 变体与 `ValueKey`** | 规范 §4.6/11.6（v2.1）定稿：映射/集合是科学计算高频需求 |
| §17.1（v2.0） | `@parallel` 无自包含要求 | **要求函数体自包含（不引用自由变量）** | 并行子任务各自求值、无共享环境；违反在求值时以未定义名报错，文档化约束 |
| §17.2（v2.0） | parfor 副作用检查时机未定 | **求值期静态检查，报 `E0082`** | 与 `prima check` 的增量检查并存；Phase 4 后移入编译期 |
| §19.4（v2.0） | `derivative(f, var)` 需函数值 | **`eval_call` 拦截 + 接受 MFn 名/表达式** | 当前 `Value` 无 `Function` 变体、函数不可作值；拦截方案支持 `derivative(f, x)` 且不扩张值系统 |
| §18（v2.1） | stdlib 模块为 Rust 命名空间 | **嵌入式 `.pra` 签名模块 + `@builtin` 实现注册表** | API 表面单一来源、`prima check` 调用点类型检查（E0050）、错误反馈与文档一体；物理常数（纯数据）例外保留 `Val` 命名空间 |
| §18.4（v2.1） | `@builtin` 按名称绑定内置 | **模块内先查实现注册表（`"模块::名"`），core builtin 只在根模块按名绑定** | 避免 `sys::path::join` 等被同名 core 便捷函数遮蔽 |
| §15.3（v2.1） | 模块解析仅文件映射 | **解析顺序：内嵌 stdlib → 宿主命名空间 → 本地文件；stdlib 路径名保留** | 确定性、类 Rust `std`；本地同名文件不再遮蔽内建模块 |
| §18.2（v2.1） | `import sys::path` 后以 `path::join` 访问 | **绑定全路径 `sys::path::join`** | 与 §15.3 嵌套导入约定一致（`import linalg::fft` → `linalg::fft::double`）；§18.2 示例的简写不支持 |
| §7.3（v2.1） | 物理常数以 `\planck_const` 符号名访问 | **模块键用裸名 `physics::planck_const`** | 注册表键是纯字符串；TeX 名仅作显示层概念 |

**v2.1 Phase 5 ADR 新增**：

| 规范条款 | 规范建议 | 本方案 | 理由 |
|---------|---------|--------|------|
| §19.3（v2.0） | C ABI 导出（`--emit-c-abi`）直接生成动态库 | **cdylib 壳工程**：生成内嵌源文件绝对路径的 `cdylib` crate（`#[no_mangle] extern "C"` 包装经 `call_file_export` 走解释器），用 cargo 编译产出 `.so/.dylib/.dll` | 导出目标是任意控制流的 `pub fn`（`print`/字符串/分支），纯 cranelift 无法直接编译；壳工程复用完整语言语义、跨平台可靠；要求运行时 cargo，`--emit-headers` 保留离线路径 |
| §19.4（v2.0） | `grad`/`jit` 组合需函数作值 | **新增 `Value::JitFunction(u32)` 句柄 + runtime `jit` 进程级注册表** | `jit(grad(f))` 返回可调用值；句柄模式与 `Value::Class` 一致，不引入 `Function` 值变体；编译不可用时回落解释 |
| §19.2（v2.0） | JIT 触发阈值「如 100 次」 | **默认 `JIT_CALL_THRESHOLD = 100`，第 100 次数值调用触发编译** | 与规范 §19.2 示例对齐：`for i in 1..100` 预热后 `f(to_f64(101))` 走原生路径 |

**v2.2 ADR 新增**：

| 规范条款 | 规范建议 | 本方案 | 理由 |
|---------|---------|--------|------|
| §18.1（v2.1） | `format("...{}...", args)` 函数 | **移除，改用 f-string `f"...{expr}..."`；过渡期 `W0006`** | Python 惯例、可读性/静态可分析性更强（插值即表达式）；消除函数式模板的占位符索引问题；与 `print` 多参渲染并存 |
| 附录 A `char`/`string`（v2.2） | `'a'` 同时匹配 `char` 与 `string` 产生式（BNF 歧义） | **单字符 → `Char`，多字符/空串 → 单引号字符串** | 保留 `Value::Char` 的字面量写法（含范围模式 §4.4）；多字符 `'...'` 按 §18.1 与 `"..."` 等价 |
| §18.1（v2.1） | `String` 类方法清单由规范维护 | **清单与文档移入内嵌 `core/string.pra` 的 `///` 注释；规范只保留原则** | 方法集随 Python `str` 演进，文档贴近实现（§4.11 同源），避免规范/实现文档漂移 |
| §16.4（v2.1） | 诊断 note 仅 help/expression | **方法调用错误追加方法签名 + 定义位置 + `///` 文档 note** | 语言内文档（`.pra` 注释）是唯一可信来源；错误即文档入口 |
| §18.4（v2.1） | `@builtin` 无参、禁函数体 | **`@builtin(ON)` 分层优化：`opt_level ≥ N` 用 Rust 实现，否则求值 `.pra` 函数体** | 同一 API 双实现满足「快」与「可读/可移植」；`.pra` 为语义权威，Rust 为性能分层（Phase 9） |
| §13.2（v2.1） | 无优化等级策略 | **新增 `opt_level`（`O0`–`O3`，默认 `O2`）** | 与 `simplify_level`（符号层）分离；`O3` 承载 SIMD/激进通道，按需开启 |
| §10.2（v2.0） | 优化「开发者不可干预」 | **保留逐函数不可干预；等级化（全局/模块/局部策略）可选** | 统一等级让性能可配置又不暴露指令级注解；语义策略优先 |
| §12.3/12.4（v2.1） | 类实例 `Rc<RefCell>` 引用计数 | **保留引用计数；`mem::Arc` 提供显式引用计数** | 循环引用由用户显式管理（`mem::Arc`）；无追踪式 GC，确定性优先（§4.12） |
| §18（v2.1） | stdlib 模块集固定 | **新增 `render`/`mem`；扩充 `math`/`physics`/`sys`/`plot`** | 科学绘图/公式渲染/内存控制是科学计算高频需求；物理公式 Rust 实现便于优化（Phase 11） |

**v2.3 ADR 新增**：

| 规范条款 | 规范建议 | 本方案 | 理由 |
|---------|---------|--------|------|
| §9.7（v2.0） | `\|>` 管道弃用（W0002），逐步移除 | **移除 `\|>`，改报解析错误 `E0010`（removed-syntax 提示，同 `try/catch`）；删除 `W0002`** | 规范 §9.7（v2.3）定稿：类方法链已完全取代管道，语法层不再接受该形式 |
| §4.2（v2.0） | 换行分隔弃用（W0001），逐步移除 | **移除换行分隔，`;` 为唯一语句分隔符，报 `E0011`（`expected_separator`）；删除 `W0001` 与 `pending_newline` 机制** | 规范 §4.2（v2.3）定稿：`;` 统一分隔，消除跨行歧义；无过渡期警告 |

**v2.3+ 工具链 ADR 新增**：

| 规范条款 | 规范建议 | 本方案 | 理由 |
|---------|---------|--------|------|
| §18（v2.2 ADR） | stdlib 模块集固定编译进二进制 | **四层 Cargo feature：`core`（库默认）/ `system` / `advanced` / `render`，加 `full` 聚合；`prima` 二进制默认 `full`，精简构建用 `--no-default-features --features <tier>`** | 隔离重依赖（`nalgebra` 在 `advanced`、LaTeX→SVG 在 `render`）与库默认构建；库基线保持精简，工具链发布物默认完整。CI 跑 `--all-features` 并逐层 `cargo check` 防退化 |

其余所有设计（三世界架构、Number 塔、ExprPool、策略三级、模块系统、错误模型、并行哲学、类所有权）与规范完全一致。

## 8. 遗留优化与后续修复清单（v0.4.0 性能评估后，已完成）

> v0.4.0 完成了执行引擎整体重构（字节码 VM 默认开启、`Small(i64)` 小整数内联、`Value` 装箱
> 瘦身 64B→32B、数组 CoW、融合指令、per-call-site callee 缓存等），跨语言基准从「比 CPython
> 慢 11.8×–4159×」收敛到「1.07×–7.1×」（`benches/RESULTS.md`）。`perf` 剖析显示剩余差距的
> 结构性根因是装箱 `Value`（32B）在栈机中的搬运（约 40% 运行时）。以下清单按预期收益排序，
> 作为下一轮工作的直接依据；验收基线见 §8.3。
>
> **落地结果（本轮完成）**：P1 以「局部槽即寄存器 + 融合指令」实现（`RegBin`/`RegBinImm`/
> `RegMulAdd`/`RegNeg`/`RegToF64`/`RegIndex*`/`RegPush*`/`RegFill`/`BranchLocalCmpSum`/
> `RegIndexBranchFalse`；`Op: Copy`，分派对 `Small`/`F64` 直接按槽引用运算、不再克隆），
> P4 将 `ArrayVal` 改为无锁 `Arc<Vec<Value>>` + `Arc::make_mut`，P7 以 `rustc-hash` 替换
> SipHash；P2/P3/P5/P6 未实施——P1 已使全部 6 内核达到 Python 平价，无需进一步改造。
> `perf` 显示剩余成本为 `Arc::make_mut` 唯一性检查、`Value` 的 clone/drop 与分派本身。
>
> **第二轮落地结果（JIT）**：P6 实现了纯数值子集的整函数 cranelift JIT（`prima-jit` 的 `ir`/`func`/
> `rt` + `prima-runtime::jit_fn`；`opt_level >= O2` 时对 `fn` 体编译一次并缓存，精确整数运算与数组
> 越界检查失败即去优化回解释器，循环回边轮询取消标志），使 6 个内核达到 Python 的 **7×–1700×**；
> P3 池化 VM 帧/操作数栈缓冲；P5 补充字典索引赋值、切片赋值、索引复合赋值（`a[i] += v`）与字典/
> 集合字面量的 VM 编译（字典/集合变异方法仍回退 AST）。**P2（`Value` 瘦身至 24B）未实施**：JIT 已覆盖热点数值循环，跨 ~250 处
> `Number::Real`/`Real` 的机械改造收益有限而风险高，保留为后续可选项。
>
> **第三轮落地结果（P2）**：`Number` 瘦身至 16B、`Value` 至 24B 已完成，语义零变化：`Complex`
> 收为单装箱指针（`Number::Complex(Box<Complex>)`，`Number::from_complex`/`as_complex_parts`），
> `Value::String`/`Error` 改 `Box<str>`、`Tuple` 改 `Box<[Value]>`（16B 胖指针，无额外分配），
> 并以编译期 `const` 断言锁定尺寸。**修正原估计**：无需扁平化 `Real` —— `Complex` 装箱后，`Real`
> 变体（16B）的判别式 niche 恰好承载 `Number` 标签，故 `Number` 直接到 16B，改动面远小于「~250
> 处 `Number::Real` 机械改造」；默认整函数 JIT 路径不变，解释器路径无回归（`benches/RESULTS.md`）。

### 8.1 性能优化（下一轮）

| 项 | 内容 | 预期收益 | 说明 |
|---|---|---|---|
| P1 | 寄存器式/非装箱数值通道：热点算术不经过 `Value`（槽位直接持有 unboxed `f64`/`i64`，或按类型特化的指令组），需编译期类型推断或运行期反 Box 化 | sieve/poly/pi 类内核 2–5× | 剩余差距的结构性修复；与现有 AST 解释器保持结果一致（vm_parity 扩展） |
| P2 | ~~`Value` 瘦身至 24B~~ **已落地（第三轮）**：`Complex` 收为单装箱指针（`Number` 24B→16B），`Value::String`/`Error`→`Box<str>`、`Tuple`→`Box<[Value]>`（`Value` 32B→24B）；无需扁平化 `Real` | 尺寸断言锁定；解释器路径无回归 | 机械性改造、语义零变化；16B 胖指针不增加分配，字符串密集负载基准核对 |
| P3 | 用户函数调用开销：每次调用进入 VM 都新建 `Vm`（frames/stack 分配）；引入可复用调用栈或调用约定 | 递归/互调内核 2–3× | 微基准：用户 `fn` 调用 ≈335ns/次（含 `Vm` 构造与参数绑定） |
| P4 | `ArrayVal::with_mut` 的 `Arc strong_count` + `RwLock` 每操作开销（~70–90ns；Python list ≈40ns）：唯一持有快通道（去锁，需重新论证 `Send/Sync`）或批量变异指令 | sieve/dot 1.5–2× | parfor 与 VM/AST 共享数组时的正确性必须有回归覆盖 |
| P5 | VM 子集继续扩充：多维索引 `M[.., 1]`、切片赋值、字典/集合变异方法（目前 `Method` 层整体回退） | 真实代码覆盖率 | 减少整函数回退 AST；回退判别已区分「不支持」与「运行期错误」 |
| P6 | 热点 `fn`（Host）的阈值 JIT：当前 JIT 仅覆盖 MFn 单表达式体；把 VM chunk → cranelift 翻译接入 `Function::Host` 的 `HotState` | 循环密集 2–10× | Phase 5 既有基础设施（`prima-jit`）可复用 |
| P7 | 名字查找哈希：`Env`/`vm.table` 的 `HashMap<String, _>`（SipHash）→ FNV/FxHash 短串哈希 | 调用密集 5–10% | `get_value`/`get_func`/`LoadName`/`CallName` 全部受益 |

### 8.2 较弱问题修复（遗留，低危）

| 项 | 内容 | 位置 |
|---|---|---|
| F1 | `ExprPool::number` 对 Complex panic（应返回 `Result`/`None`；公开 API 防御性修复） | prima-core/src/expr_pool.rs |
| F2 | CSV 解析按 Latin-1 转码非 ASCII 字节（UTF-8 数据损坏）；改 `char_indices`/`from_utf8_lossy` 感知解析 | prima-stdlib/src/io.rs |
| F3 | VM `u16` 截断：>65535 参数/数组元素/常量时 `as u16` 错位（静默错值）；编译期校验上限并回退 AST | prima-runtime/src/vm/comp.rs |
| F4 | stdlib 任意路径读写与终端转义注入的信任边界：`prima test`/`doc --test` 执行磁盘代码即授予文件读写（文档明示）；`print` 输出汇过滤 C0 控制字符（`\u{1b}` ANSI 注入） | prima-stdlib/src/io.rs、src/doctest.rs |
| F5 | f-string `{:spec}` fill 按字节长度对齐（多字节 fill/正文时偏差，纯外观） | prima-runtime/src/eval/helpers.rs |
| F6 | REPL 每条入口重放完整会话（会话级 O(n²)，长会话卡顿） | src/repl.rs |
| F7 | `collapse::round` 对大浮点仍有 `as i64` 饱和（与 `as_bigint` 的 M6 修复同类，漏网） | prima-runtime/src/collapse.rs |
| F8 | 「表达式嵌套过深」现使用规范附录 C 新增的专用错误码 `E0012 expression_nesting_too_deep`（规范已同步双语文档） | prima-syntax/src/parser.rs |
| F9 | 非局部名接收者的变异方法（全局数组 `g.push(x)`）在 VM 下仍编译拒绝→回退 AST（结果正确，仅性能）；可加 `MethodName` 变异指令覆盖 | prima-runtime/src/vm |
| F10 | `parse_checked` 在专用 32MB 线程上运行属行为可见变化（panic 经 `resume_unwind` 保留语义）；若不可接受，退回低递归上限方案 | prima-syntax/src/parser.rs |

### 8.3 验收基线（已达成）

- 6 个基准内核全部 Python × ≤ 1.0（本轮 0.3–0.9；`cargo bench --bench bench_suite` 重生成 `benches/RESULTS.md`）。
- 全 workspace `cargo test` / `cargo clippy` 绿；VM/AST parity、数组值语义（CoW）、溢出报错、深度上限回归保持。

### 8.4 语义与可见性收口
- **统一迭代协议（SEM-01）**：`Stmt::For`/`ParFor` 改为 `pat: Pattern + iter: ForIter::{Range, Iterable}`；`for`/`parfor` 支持 Array/Tuple/Dict 键/Set/String 字符与解构绑定；VM/JIT 仅下降「范围 + 简单绑定」，其余回退 AST；闭式求和仍只作用于范围 + 简单绑定。
- **可见性模型**：`Stmt::Pub { vis, inner }` 保留 `pub(mod)`；模块导出仅 `pub`；`module_decls` 记录模块声明可见性；类成员/字段/关联函数/结构字面量/模式解构统一检查并报 `E0032`；`prima check` 静态检查类成员可见性与 `E0062`（`self`/`Self` 类外）；函数/方法调用期间恢复定义模块上下文以正确判定 `pub(mod)`。
- **执行路径差异收口**：自动 MFn JIT 仅对纯算术/整数幂体生效（避免把符号 `sin`/`exp` 结果坍缩为 F64）；融合 F64 比较遇 `NaN` 回退通用比较（`R0009`）；VM 范围循环入口校验并规范化动态整数边界（`NormalizeLoopBounds`）；指令携带完整源 span 并在 VM 操作边界附加；闭式求和仅用于精确累加器；`did you mean` 确定性排序。

---

*实现方案 Prima v2.3 · 与 SPECIFICATIONS-zh_CN.md v2.3 配套 · 实现工作的唯一依据*
