//! Rank and linear correlation of two numeric series.

use prima_core::Value;
use prima_runtime::{Evaluator, RuntimeError};

use super::args::{arity, num, pair_arg};
use super::{mean_of, ranks, sample_variance};

/// Pearson correlation coefficient of two series (spec §B.3).
fn pearson(x: &[f64], y: &[f64]) -> f64 {
    let mx = mean_of(x);
    let my = mean_of(y);
    let cov: f64 = x
        .iter()
        .zip(y)
        .map(|(a, b)| (a - mx) * (b - my))
        .sum::<f64>()
        / (x.len() - 1) as f64;
    let sx = sample_variance(x).sqrt();
    let sy = sample_variance(y).sqrt();
    cov / (sx * sy)
}

pub(super) fn cov(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "stats::cov")?;
    let (x, y) = pair_arg(args, "stats::cov")?;
    let mx = mean_of(&x);
    let my = mean_of(&y);
    let s: f64 = x.iter().zip(&y).map(|(a, b)| (a - mx) * (b - my)).sum();
    Ok(num(s / (x.len() - 1) as f64))
}

pub(super) fn corr(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "stats::corr")?;
    let (x, y) = pair_arg(args, "stats::corr")?;
    Ok(num(pearson(&x, &y)))
}

pub(super) fn spearman(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "stats::spearman")?;
    let (x, y) = pair_arg(args, "stats::spearman")?;
    Ok(num(pearson(&ranks(&x), &ranks(&y))))
}
