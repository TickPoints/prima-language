use num_bigint::BigInt;
use num_rational::BigRational;

use crate::builtins::BuiltinSymbols;
use crate::expr_pool::{ExprData, ExprId, ExprPool};
use crate::number::Number;

/// Pre-interned symbol/constant node ids reused across one simplification pass, so the recursive
/// rules do not hash-cons the same handful of nodes on every visited expression.
struct CachedIds {
    sqrt: ExprId,
    e: ExprId,
    sin: ExprId,
    cos: ExprId,
    tan: ExprId,
    exp: ExprId,
    log: ExprId,
    ln: ExprId,
    abs: ExprId,
    i: ExprId,
    zero: ExprId,
    one: ExprId,
    two: ExprId,
    minus_one: ExprId,
}

impl CachedIds {
    fn new(pool: &ExprPool, builtins: &BuiltinSymbols) -> CachedIds {
        CachedIds {
            sqrt: pool.symbol(builtins.sqrt),
            e: pool.symbol(builtins.e),
            sin: pool.symbol(builtins.sin),
            cos: pool.symbol(builtins.cos),
            tan: pool.symbol(builtins.tan),
            exp: pool.symbol(builtins.exp),
            log: pool.symbol(builtins.log),
            ln: pool.symbol(builtins.ln),
            abs: pool.symbol(builtins.abs),
            i: pool.symbol(builtins.i),
            zero: pool.integer(0),
            one: pool.integer(1),
            two: pool.integer(2),
            minus_one: pool.integer(-1),
        }
    }
}

struct SimplifyCtx<'a> {
    pool: &'a ExprPool,
    builtins: &'a BuiltinSymbols,
    ids: CachedIds,
}

/// Full simplification (spec §8.3 levels 2/3): fold recursively, then apply rules on demand —
/// `Pow(sqrt(x), 2) → x`, Euler's `e^{iθ} → cos + i·sin`, constant folding for `sin/cos/exp/log/ln/abs/sqrt`,
/// `Pow(x, 1/2) → \sqrt{x}`. Simplification never changes the mathematical value.
pub fn simplify(pool: &ExprPool, builtins: &BuiltinSymbols, id: ExprId) -> ExprId {
    simplify_at(pool, builtins, id, 3)
}

/// Simplification gated by a level (spec §8.3/§13.2): a lower `simplify_level` reduces how many
/// rules are applied, while intern-time level-0/1 canonicalization (`0*x→0`, `1*x→x`, constant
/// merging) always holds. Level `>= 2` enables the symbolic rules (builtin constant folding,
/// `sqrt`-elimination, Euler's formula); level `3` is a superset for future rationalization rules.
pub fn simplify_at(pool: &ExprPool, builtins: &BuiltinSymbols, id: ExprId, level: u8) -> ExprId {
    let ctx = SimplifyCtx {
        pool,
        builtins,
        ids: CachedIds::new(pool, builtins),
    };
    simplify_node(&ctx, id, level)
}

fn simplify_node(ctx: &SimplifyCtx<'_>, id: ExprId, level: u8) -> ExprId {
    let pool = ctx.pool;
    let node = match pool.get_shared(id) {
        Some(n) => n,
        None => return id,
    };
    match node.as_ref() {
        ExprData::Add(items) => {
            if items.is_empty() {
                return id;
            }
            let simplified: Vec<ExprId> = items
                .iter()
                .map(|&it| simplify_node(ctx, it, level))
                .collect();
            pool.add_n(&simplified)
        }
        ExprData::Mul(items) => {
            if items.is_empty() {
                return id;
            }
            let simplified: Vec<ExprId> = items
                .iter()
                .map(|&it| simplify_node(ctx, it, level))
                .collect();
            pool.mul_n(&simplified)
        }
        ExprData::Pow { base, exp } => {
            let (base, exp) = (*base, *exp);
            let b = simplify_node(ctx, base, level);
            let e = simplify_node(ctx, exp, level);
            if level >= 2 {
                if let Some(ExprData::Apply { f, args }) = pool.get_shared(b).as_deref()
                    && *f == ctx.ids.sqrt
                    && args.len() == 1
                    && e == ctx.ids.two
                {
                    return simplify_node(ctx, args[0], level);
                }
                if b == ctx.ids.e
                    && let Some(r) = euler(ctx, e)
                {
                    return r;
                }
            }
            pool.pow2(b, e)
        }
        ExprData::Apply { f, args } => {
            let f = *f;
            let mut new_args = Vec::with_capacity(args.len());
            for &a in args.iter() {
                new_args.push(simplify_node(ctx, a, level));
            }
            if level >= 2
                && let Some(r) = apply_rule(ctx, f, &new_args)
            {
                return r;
            }
            pool.apply(f, &new_args)
        }
        _ => id,
    }
}

fn apply_rule(ctx: &SimplifyCtx<'_>, f: ExprId, args: &[ExprId]) -> Option<ExprId> {
    let pool = ctx.pool;
    let ids = &ctx.ids;
    if args.len() != 1 {
        return None;
    }
    let arg = args[0];
    if f == ids.sqrt {
        if let Some(n) = pool.const_number(arg)
            && let Some(s) = n.sqrt()
        {
            return Some(pool.number(&s));
        }
        return None;
    }
    if f == ids.sin || f == ids.cos || f == ids.tan {
        if let Some((c, s)) = trig_of_angle(ctx, arg) {
            if f == ids.sin {
                return Some(pool.number(&s));
            }
            if f == ids.cos {
                return Some(pool.number(&c));
            }
            if !c.is_zero() {
                return Some(pool.number(&(s / c)));
            }
        }
        return None;
    }
    if f == ids.exp {
        if arg == ids.zero {
            return Some(ids.one);
        }
        return None;
    }
    if f == ids.log || f == ids.ln {
        if arg == ids.one {
            return Some(ids.zero);
        }
        if arg == ids.e {
            return Some(ids.one);
        }
        return None;
    }
    if f == ids.abs {
        if let Some(n) = pool.const_number(arg) {
            return Some(pool.number(&n.abs()));
        }
        return None;
    }
    None
}

/// An angle of the form `k·\pi`: extract the rational coefficient k, then consult the exact trig table (spec §7 built-in symbol simplification).
fn trig_of_angle(ctx: &SimplifyCtx<'_>, expr: ExprId) -> Option<(Number, Number)> {
    let c = rational_pi_coefficient(ctx, expr)?;
    exact_trig(&c)
}

fn rational_pi_coefficient(ctx: &SimplifyCtx<'_>, expr: ExprId) -> Option<BigRational> {
    let pool = ctx.pool;
    let node = pool.get_shared(expr)?;
    match node.as_ref() {
        ExprData::Symbol(s) if *s == ctx.builtins.pi => {
            Some(BigRational::new(BigInt::from(1), BigInt::from(1)))
        }
        ExprData::Integer(_) | ExprData::Rational(_) | ExprData::Real(_) => {
            let n = pool.const_number(expr)?;
            if n.is_zero() {
                Some(BigRational::new(BigInt::from(0), BigInt::from(1)))
            } else {
                None
            }
        }
        ExprData::Mul(items) => {
            let mut coeff: Option<BigRational> = None;
            let mut found_pi = false;
            for &it in items.iter() {
                let item = pool.get_shared(it)?;
                match item.as_ref() {
                    ExprData::Symbol(s) if *s == ctx.builtins.pi => found_pi = true,
                    ExprData::Integer(_) | ExprData::Rational(_) => {
                        let c = match pool.const_number(it)? {
                            Number::Integer(i) => BigRational::from_integer(*i),
                            Number::Rational(r) => *r,
                            _ => return None,
                        };
                        coeff = Some(match coeff {
                            Some(acc) => acc * c,
                            None => c,
                        });
                    }
                    _ => return None,
                }
            }
            if !found_pi {
                return None;
            }
            Some(coeff.unwrap_or_else(|| BigRational::new(BigInt::from(1), BigInt::from(1))))
        }
        _ => None,
    }
}

fn exact_trig(c: &BigRational) -> Option<(Number, Number)> {
    let two = BigRational::new(BigInt::from(2), BigInt::from(1));
    let mut c = c % two.clone();
    if c < BigRational::new(BigInt::from(0), BigInt::from(1)) {
        c += two;
    }
    let zero = BigRational::new(BigInt::from(0), BigInt::from(1));
    let half = BigRational::new(BigInt::from(1), BigInt::from(2));
    let one = BigRational::new(BigInt::from(1), BigInt::from(1));
    let three_halves = BigRational::new(BigInt::from(3), BigInt::from(2));
    if c == zero {
        Some((Number::from(1), Number::from(0)))
    } else if c == half {
        Some((Number::from(0), Number::from(1)))
    } else if c == one {
        Some((Number::from(-1), Number::from(0)))
    } else if c == three_halves {
        Some((Number::from(0), Number::from(-1)))
    } else {
        None
    }
}

/// Euler's formula (spec §7.4): fold `e^{iθ}` into `cosθ + i·sinθ` using the exact trig values of θ.
fn euler(ctx: &SimplifyCtx<'_>, z: ExprId) -> Option<ExprId> {
    let pool = ctx.pool;
    let ids = &ctx.ids;
    let i = ids.i;
    let z_node = pool.get_shared(z)?;
    let theta = match z_node.as_ref() {
        ExprData::Symbol(s) if *s == ctx.builtins.i => return None,
        ExprData::Mul(items) => {
            let mut theta_items = Vec::new();
            let mut has_i = false;
            for &it in items.iter() {
                if it == i {
                    has_i = true;
                } else {
                    theta_items.push(it);
                }
            }
            if !has_i || theta_items.is_empty() {
                return None;
            }
            let mut acc = theta_items[0];
            for &it in &theta_items[1..] {
                acc = pool.mul2(acc, it);
            }
            acc
        }
        _ => return None,
    };
    let (c, s) = trig_of_angle(ctx, theta)?;
    if s == Number::from(0) {
        Some(pool.number(&c))
    } else if c == Number::from(0) && s == Number::from(1) {
        Some(i)
    } else if c == Number::from(0) && s == Number::from(-1) {
        Some(pool.mul2(ids.minus_one, i))
    } else {
        None
    }
}
