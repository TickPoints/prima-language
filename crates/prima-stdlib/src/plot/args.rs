//! Argument coercion shared by the `plot` builtins: arity checks, string/number options, numeric
//! arrays, and rectangular scalar grids (spec §B.4 / §18.6).

use prima_core::Value;
use prima_runtime::RuntimeError;
use prima_runtime::args::Args;
use prima_runtime::error::ValueProblem;

pub(super) fn arity(args: &[Value], n: usize, fname: &str) -> Result<(), RuntimeError> {
    Args::new(fname, args).exact(n)
}

pub(super) fn string_arg(args: &[Value], i: usize, fname: &str) -> Result<String, RuntimeError> {
    Args::new(fname, args).string(i)
}

pub(super) fn number_arg(args: &[Value], i: usize, fname: &str) -> Result<f64, RuntimeError> {
    Args::new(fname, args).real(i)
}

pub(super) fn optional_string(
    args: &[Value],
    i: usize,
    default: &str,
    fname: &str,
) -> Result<String, RuntimeError> {
    match args.get(i) {
        Some(Value::String(s)) => Ok(s.to_string()),
        Some(other) => Err(RuntimeError::Type(format!(
            "`{fname}` argument {i} must be a string, got {other:?}"
        ))),
        None => Ok(default.to_string()),
    }
}

pub(super) fn optional_bool(
    args: &[Value],
    i: usize,
    default: bool,
    fname: &str,
) -> Result<bool, RuntimeError> {
    match args.get(i) {
        Some(Value::Bool(b)) => Ok(*b),
        Some(other) => Err(RuntimeError::Type(format!(
            "`{fname}` argument {i} must be a bool, got {other:?}"
        ))),
        None => Ok(default),
    }
}

/// Extract `x, y` number arrays; they must have equal length (spec §B.4).
pub(super) fn xy_arg(args: &[Value], fname: &str) -> Result<(Vec<f64>, Vec<f64>), RuntimeError> {
    Args::new(fname, args).at_least(2)?;
    let x = numeric_array(&args[0], fname, 0)?;
    let y = numeric_array(&args[1], fname, 1)?;
    if x.len() != y.len() {
        return Err(RuntimeError::invalid(
            fname.into(),
            ValueProblem::UnequalLengths {
                left: "x",
                right: "y",
                first: x.len(),
                second: y.len(),
            },
        ));
    }
    Ok((x, y))
}

pub(super) fn numeric_array(v: &Value, fname: &str, i: usize) -> Result<Vec<f64>, RuntimeError> {
    match v {
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for (j, item) in items.iter().enumerate() {
                match item {
                    Value::Number(n) => out.push(n.to_f64_lossy()),
                    other => {
                        return Err(RuntimeError::Type(format!(
                            "`{fname}` argument {i} must be an array of numbers; element {j} is {other:?}"
                        )));
                    }
                }
            }
            Ok(out)
        }
        other => Err(RuntimeError::Type(format!(
            "`{fname}` argument {i} must be an array of numbers, got {other:?}"
        ))),
    }
}

pub(super) fn integer_arg(args: &[Value], i: usize, fname: &str) -> Result<i64, RuntimeError> {
    Args::new(fname, args).i64(i)
}

/// Extract a rectangular, non-empty `Array<Array<F64>>` argument. Ragged or empty grids are
/// rejected (no panic, no out-of-bounds); complex elements are rejected because the color map needs
/// a total order (spec §18.6).
pub(super) fn grid_arg(
    args: &[Value],
    i: usize,
    fname: &str,
) -> Result<Vec<Vec<f64>>, RuntimeError> {
    let rows = match args.get(i) {
        Some(Value::Array(rows)) => rows,
        Some(other) => {
            return Err(RuntimeError::Type(format!(
                "`{fname}` argument {i} must be an array of arrays, got {other:?}"
            )));
        }
        None => {
            return Err(RuntimeError::MissingArgument {
                callable: fname.into(),
                position: i,
            });
        }
    };
    if rows.is_empty() {
        return Err(RuntimeError::invalid(
            fname.into(),
            ValueProblem::Empty { what: "grid" },
        ));
    }
    let ncols = match rows.get(0) {
        Some(Value::Array(r)) if !r.is_empty() => r.len(),
        Some(Value::Array(_)) => {
            return Err(RuntimeError::invalid(
                fname.into(),
                ValueProblem::Empty { what: "grid rows" },
            ));
        }
        _ => {
            return Err(RuntimeError::Type(format!(
                "`{fname}` argument {i} must be an array of arrays"
            )));
        }
    };
    let mut out = Vec::with_capacity(rows.len());
    for (ri, row) in rows.iter().enumerate() {
        let Value::Array(r) = row else {
            return Err(RuntimeError::Type(format!(
                "`{fname}` argument {i} row {ri} must be an array"
            )));
        };
        if r.len() != ncols {
            return Err(RuntimeError::invalid(
                fname.into(),
                ValueProblem::NotRectangular {
                    row: ri,
                    got: r.len(),
                    expected: ncols,
                },
            ));
        }
        let mut vals = Vec::with_capacity(ncols);
        for (ci, el) in r.iter().enumerate() {
            match el {
                Value::Number(n) if !n.is_complex() => vals.push(n.to_f64_lossy()),
                other => {
                    return Err(RuntimeError::Type(format!(
                        "`{fname}` grid element [{ri}][{ci}] must be a real number, got {other:?}"
                    )));
                }
            }
        }
        out.push(vals);
    }
    Ok(out)
}
