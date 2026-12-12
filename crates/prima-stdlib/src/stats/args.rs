//! Argument helpers shared by the `stats` builtins.

use prima_core::{Number, Real, Value};
use prima_runtime::RuntimeError;
use prima_runtime::args::Args;

pub(super) fn arity(args: &[Value], n: usize, fname: &str) -> Result<(), RuntimeError> {
    Args::new(fname, args).exact(n)
}

/// A numeric argument converted to `f64` (spec §B.3: stats are computed in f64).
pub(super) fn f64_arg(args: &[Value], i: usize, fname: &str) -> Result<f64, RuntimeError> {
    Args::new(fname, args).real(i)
}

/// A numeric-array argument converted to `Vec<f64>`.
pub(super) fn data_arg(args: &[Value], i: usize, fname: &str) -> Result<Vec<f64>, RuntimeError> {
    Args::new(fname, args).f64_array(i)
}

/// Wrap an `f64` as a `Value::Number`.
pub(super) fn num(v: f64) -> Value {
    Value::Number(Number::Real(Real::F64(v)))
}

pub(super) fn nonempty(d: &[f64], fname: &str) -> Result<(), RuntimeError> {
    if d.is_empty() {
        Err(RuntimeError::Type(format!(
            "`{fname}` expects non-empty data"
        )))
    } else {
        Ok(())
    }
}

/// Pair of numeric arrays of equal length, length ≥ 2.
pub(super) fn pair_arg(args: &[Value], fname: &str) -> Result<(Vec<f64>, Vec<f64>), RuntimeError> {
    let x = data_arg(args, 0, fname)?;
    let y = data_arg(args, 1, fname)?;
    if x.len() != y.len() {
        return Err(RuntimeError::Type(format!(
            "`{fname}` expects equally sized arrays"
        )));
    }
    if x.len() < 2 {
        return Err(RuntimeError::Type(format!(
            "`{fname}` needs at least 2 data points"
        )));
    }
    Ok((x, y))
}
