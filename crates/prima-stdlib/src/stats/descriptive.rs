//! Descriptive statistics: central tendency, spread, and data-array quantiles.

use std::cmp::Ordering;

use prima_core::Value;
use prima_runtime::{Evaluator, RuntimeError};

use super::args::{arity, data_arg, f64_arg, nonempty, num};
use super::distribution::quantile_dist;

pub(crate) fn mean_of(d: &[f64]) -> f64 {
    d.iter().sum::<f64>() / d.len() as f64
}

fn sorted(d: &[f64]) -> Vec<f64> {
    let mut s = d.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    s
}

/// Sample variance (n − 1 denominator, spec §B.3); `len` must be ≥ 2.
pub(crate) fn sample_variance(d: &[f64]) -> f64 {
    let m = mean_of(d);
    d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (d.len() - 1) as f64
}

/// Type-7 quantile: linear interpolation between the closest ranks (spec §B.3).
fn data_quantile(d: &[f64], q: f64) -> f64 {
    let s = sorted(d);
    let h = (s.len() as f64 - 1.0) * q;
    let lo = h.floor() as usize;
    let hi = h.ceil() as usize;
    let frac = h - h.floor();
    s[lo] + frac * (s[hi] - s[lo])
}

/// Average ranks (midranks) of the data, ties sharing the mean of their ranks (spec §B.3).
pub(crate) fn ranks(d: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..d.len()).collect();
    idx.sort_by(|&a, &b| d[a].partial_cmp(&d[b]).unwrap_or(Ordering::Equal));
    let mut r = vec![0.0; d.len()];
    let mut i = 0usize;
    while i < idx.len() {
        let mut j = i + 1;
        while j < idx.len() && d[idx[j]] == d[idx[i]] {
            j += 1;
        }
        // Ranks are 1-based positions i+1..=j; the tied block shares their average.
        let avg = ((i + 1) as f64 + j as f64) / 2.0;
        for r in r.iter_mut().take(j).skip(i) {
            *r = avg;
        }
        i = j;
    }
    r
}

pub(super) fn mean(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "stats::mean")?;
    let d = data_arg(args, 0, "stats::mean")?;
    nonempty(&d, "stats::mean")?;
    Ok(num(mean_of(&d)))
}

pub(super) fn median(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "stats::median")?;
    let d = data_arg(args, 0, "stats::median")?;
    nonempty(&d, "stats::median")?;
    let s = sorted(&d);
    let n = s.len();
    let v = if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    };
    Ok(num(v))
}

pub(super) fn mode(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "stats::mode")?;
    let d = data_arg(args, 0, "stats::mode")?;
    nonempty(&d, "stats::mode")?;
    let s = sorted(&d);
    let mut best_val = s[0];
    let mut best_cnt = 0usize;
    let mut i = 0usize;
    while i < s.len() {
        let mut j = i + 1;
        while j < s.len() && s[j] == s[i] {
            j += 1;
        }
        // Strict `>` keeps the lowest value on ties (data is ascending).
        if j - i > best_cnt {
            best_cnt = j - i;
            best_val = s[i];
        }
        i = j;
    }
    Ok(num(best_val))
}

pub(super) fn variance(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "stats::variance")?;
    let d = data_arg(args, 0, "stats::variance")?;
    if d.len() < 2 {
        return Err(RuntimeError::Type(
            "`stats::variance` needs at least 2 data points".into(),
        ));
    }
    Ok(num(sample_variance(&d)))
}

pub(super) fn std_dev(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "stats::std")?;
    let d = data_arg(args, 0, "stats::std")?;
    if d.len() < 2 {
        return Err(RuntimeError::Type(
            "`stats::std` needs at least 2 data points".into(),
        ));
    }
    Ok(num(sample_variance(&d).sqrt()))
}

/// `stats::quantile` is overloaded (spec §B.3): `quantile(data, q)` interpolates ranks for a data
/// array, while `quantile(dist, p)` is the inverse CDF of a distribution descriptor.
pub(super) fn quantile(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "stats::quantile")?;
    match args.first() {
        Some(Value::Array(_)) => quantile_data(args),
        Some(Value::Dict(_)) => quantile_dist(args),
        _ => Err(RuntimeError::Type(
            "`stats::quantile` first argument must be a data array or a distribution descriptor"
                .into(),
        )),
    }
}

fn quantile_data(args: &[Value]) -> Result<Value, RuntimeError> {
    let d = data_arg(args, 0, "stats::quantile")?;
    nonempty(&d, "stats::quantile")?;
    let q = f64_arg(args, 1, "stats::quantile")?;
    if !(0.0..=1.0).contains(&q) {
        return Err(RuntimeError::Domain(format!(
            "`stats::quantile` q must be in [0, 1], got {q}"
        )));
    }
    Ok(num(data_quantile(&d, q)))
}

pub(super) fn percentile(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "stats::percentile")?;
    let d = data_arg(args, 0, "stats::percentile")?;
    nonempty(&d, "stats::percentile")?;
    let p = f64_arg(args, 1, "stats::percentile")?;
    if !(0.0..=100.0).contains(&p) {
        return Err(RuntimeError::Domain(format!(
            "`stats::percentile` p must be in [0, 100], got {p}"
        )));
    }
    Ok(num(data_quantile(&d, p / 100.0)))
}

pub(super) fn range(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "stats::range")?;
    let d = data_arg(args, 0, "stats::range")?;
    nonempty(&d, "stats::range")?;
    Ok(num(max_of(&d) - min_of(&d)))
}

fn min_of(d: &[f64]) -> f64 {
    d.iter().copied().fold(f64::INFINITY, f64::min)
}

fn max_of(d: &[f64]) -> f64 {
    d.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

pub(super) fn min_val(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "stats::min")?;
    let d = data_arg(args, 0, "stats::min")?;
    nonempty(&d, "stats::min")?;
    Ok(num(min_of(&d)))
}

pub(super) fn max_val(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "stats::max")?;
    let d = data_arg(args, 0, "stats::max")?;
    nonempty(&d, "stats::max")?;
    Ok(num(max_of(&d)))
}
