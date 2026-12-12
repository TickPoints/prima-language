//! `num` module (spec §18.3 note / appendix B.5): integer number theory (`gcd`/`lcm`/`is_prime`/
//! `next_prime`), a self-contained PRNG (`random_integer`), and base conversion (`to_base`/`from_base`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use num_bigint::BigInt;
use prima_core::{Number, Value};
use prima_runtime::args::Args;
use prima_runtime::builtin;
use prima_runtime::error::ValueProblem;
use prima_runtime::{Evaluator, RuntimeError};

fn arity(args: &[Value], n: usize, fname: &str) -> Result<(), RuntimeError> {
    Args::new(fname, args).exact(n)
}

fn int_arg(args: &[Value], i: usize, fname: &str) -> Result<BigInt, RuntimeError> {
    Args::new(fname, args).bigint(i)
}

fn string_arg(args: &[Value], i: usize, fname: &str) -> Result<String, RuntimeError> {
    Args::new(fname, args).string(i)
}

fn radix_arg(args: &[Value], i: usize, fname: &str) -> Result<u32, RuntimeError> {
    let radix = Args::new(fname, args).i64(i)?;
    if (2..=36).contains(&radix) {
        Ok(radix as u32)
    } else {
        Err(RuntimeError::invalid(
            fname.into(),
            ValueProblem::Unsupported {
                got: radix.to_string(),
                supported: "2..=36",
            },
        ))
    }
}

/// Register the `num` `@builtin` implementations (spec §18.4 / §18.3 note / appendix B.5). Each
/// `@builtin` declaration in the embedded `num.pra` signature module binds to the implementation
/// registered under its fully-qualified `num::<name>` key (spec §18.4).
pub fn register() {
    builtin!("num::gcd", gcd);
    builtin!("num::lcm", lcm);
    builtin!("num::is_prime", is_prime);
    builtin!("num::next_prime", next_prime);
    builtin!("num::random_integer", random_integer);
    builtin!("num::to_base", to_base);
    builtin!("num::from_base", from_base);
    // Layered `@builtin(O1)` (spec §18.4): a Rust fast path used when `opt_level >= O1`, plus a `.pra`
    // fallback body in `num.pra`. The two implementations must agree (spec §18.4).
    builtin!("num::fibonacci", fibonacci, O1);
    builtin!("num::random_float", random_float);
    builtin!("num::random_choice", random_choice);
}

fn random_float(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "num::random_float")?;
    let a = Args::new("num::random_float", args).real(0)?;
    let b = Args::new("num::random_float", args).real(1)?;
    if !a.is_finite() || !b.is_finite() || a > b {
        return Err(RuntimeError::invalid(
            "num::random_float".into(),
            ValueProblem::MustBeFinite,
        ));
    }
    // 53 random mantissa bits in [0, 1).
    let t = (next_u64() >> 11) as f64 / (1u64 << 53) as f64;
    Ok(Value::Number(Number::from(a + (b - a) * t)))
}

fn random_choice(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "num::random_choice")?;
    let values = Args::new("num::random_choice", args).array(0)?;
    if values.is_empty() {
        return Ok(Value::Result(Err(Box::new(
            "random_choice values must not be empty".into(),
        ))));
    }
    let idx = (next_u64() % values.len() as u64) as usize;
    Ok(values[idx].clone())
}

fn fibonacci(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "num::fibonacci")?;
    let n = int_arg(args, 0, "num::fibonacci")?;
    if n < BigInt::from(0) {
        return Err(RuntimeError::invalid(
            "num::fibonacci".into(),
            ValueProblem::MustBeNonNegative,
        ));
    }
    let mut a = BigInt::from(0);
    let mut b = BigInt::from(1);
    let mut i = BigInt::from(0);
    while i < n {
        let t = &a + &b;
        a = std::mem::replace(&mut b, t);
        i += 1;
    }
    Ok(Value::Number(Number::Integer(Box::new(a))))
}

fn gcd(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "num::gcd")?;
    let a = int_arg(args, 0, "num::gcd")?;
    let b = int_arg(args, 1, "num::gcd")?;
    Ok(Value::Number(Number::Integer(Box::new(bigint_gcd(&a, &b)))))
}

fn lcm(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "num::lcm")?;
    let a = int_arg(args, 0, "num::lcm")?;
    let b = int_arg(args, 1, "num::lcm")?;
    let g = bigint_gcd(&a, &b);
    let result = if g == BigInt::from(0) {
        BigInt::from(0)
    } else {
        bigint_abs(a) * (bigint_abs(b) / g)
    };
    Ok(Value::Number(Number::Integer(Box::new(result))))
}

fn is_prime(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "num::is_prime")?;
    let n = int_arg(args, 0, "num::is_prime")?;
    Ok(Value::Bool(bigint_is_prime(&n)))
}

fn next_prime(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "num::next_prime")?;
    let n = int_arg(args, 0, "num::next_prime")?;
    Ok(Value::Number(Number::Integer(Box::new(bigint_next_prime(
        &n,
    )))))
}

fn random_integer(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "num::random_integer")?;
    let a = int_arg(args, 0, "num::random_integer")?;
    let b = int_arg(args, 1, "num::random_integer")?;
    if a > b {
        return Err(RuntimeError::argument_type(
            "num::random_integer".into(),
            1,
            "an upper bound greater than or equal to the lower bound",
            b.to_string(),
        ));
    }
    let range = &b - &a + BigInt::from(1);
    let offset = BigInt::from(next_u64()) % &range;
    Ok(Value::Number(Number::Integer(Box::new(a + offset))))
}

fn to_base(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "num::to_base")?;
    let n = int_arg(args, 0, "num::to_base")?;
    let radix = radix_arg(args, 1, "num::to_base")?;
    Ok(Value::String(n.to_str_radix(radix).into()))
}

fn from_base(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "num::from_base")?;
    let s = string_arg(args, 0, "num::from_base")?;
    let radix = radix_arg(args, 1, "num::from_base")?;
    match parse_base(&s, radix) {
        Some(v) => Ok(Value::Result(Ok(Box::new(Value::Number(Number::Integer(
            Box::new(v),
        )))))),
        None => Ok(Value::Result(Err(Box::new(format!(
            "cannot parse `{s}` in base {radix}"
        ))))),
    }
}

/// Euclidean algorithm for arbitrary-precision integers (spec §18.3 note). Shared with the `math`
/// module's `gcd`/`lcm`/`crt` so both keep identical semantics.
pub(crate) fn bigint_gcd(a: &BigInt, b: &BigInt) -> BigInt {
    let mut a = if *a < BigInt::from(0) { -a } else { a.clone() };
    let mut b = if *b < BigInt::from(0) { -b } else { b.clone() };
    while b != BigInt::from(0) {
        let r = &a % &b;
        a = b;
        b = r;
    }
    a
}

/// Absolute value of a `BigInt` (kept local so the module needs no `num-traits`). Shared with the
/// `math` module's `lcm`/`crt`.
pub(crate) fn bigint_abs(n: BigInt) -> BigInt {
    if n < BigInt::from(0) { -n } else { n }
}

/// Trial division by 2, 3, then `6k ± 1` up to `sqrt(n)`; `n < 2` is not prime.
fn bigint_is_prime(n: &BigInt) -> bool {
    let zero = BigInt::from(0);
    let two = BigInt::from(2);
    let three = BigInt::from(3);
    if *n < two {
        return false;
    }
    if *n == two || *n == three {
        return true;
    }
    if n % &two == zero || n % &three == zero {
        return false;
    }
    let limit = bigint_isqrt(n);
    let mut i = BigInt::from(5);
    while i <= limit {
        if n % &i == zero || n % &(&i + &two) == zero {
            return false;
        }
        i += &two;
    }
    true
}

/// Smallest prime `>= n` (spec §18.3 note).
fn bigint_next_prime(n: &BigInt) -> BigInt {
    let two = BigInt::from(2);
    let mut x = n.clone();
    if x < two {
        return BigInt::from(2);
    }
    if x == two {
        return BigInt::from(2);
    }
    // Beyond 2 every prime is odd; step to the first odd candidate first.
    if &x % &two == BigInt::from(0) {
        x += BigInt::from(1);
    }
    while !bigint_is_prime(&x) {
        x += &two;
    }
    x
}

/// Integer square root via Newton iteration (floor), for the trial-division bound.
fn bigint_isqrt(n: &BigInt) -> BigInt {
    if *n <= BigInt::from(0) {
        return BigInt::from(0);
    }
    let bits = n.bits();
    let mut x = BigInt::from(1u64) << bits.div_ceil(2);
    loop {
        let y = (&x + n / &x) >> 1;
        if y >= x {
            break;
        }
        x = y;
    }
    x
}

/// Parse `s` in the given radix, accepting a leading `-` (which `BigInt::parse_bytes` rejects).
fn parse_base(s: &str, radix: u32) -> Option<BigInt> {
    let (neg, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let mut v = BigInt::parse_bytes(digits.trim().as_bytes(), radix)?;
    if neg {
        v = -v;
    }
    Some(v)
}

/// xorshift64 PRNG (spec §18.3 note: no external `rand` dependency), seeded from the wall clock and
/// a process counter on first use. Not cryptographically secure; fine for sampling.
static PRNG_STATE: AtomicU64 = AtomicU64::new(0);
static PRNG_SEED_COUNTER: AtomicU64 = AtomicU64::new(0);

fn next_u64() -> u64 {
    let mut x = PRNG_STATE.load(Ordering::Relaxed);
    if x == 0 {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            ^ ((std::process::id() as u64) << 32)
            ^ PRNG_SEED_COUNTER.fetch_add(1, Ordering::Relaxed);
        x = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    PRNG_STATE.store(x, Ordering::Relaxed);
    x
}
