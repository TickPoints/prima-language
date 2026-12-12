//! Series and layout builtins: `plot`/`scatter`/`line`/`bar`/`hist` accumulate series, while
//! `xlabel`/`ylabel`/`title`/`legend`/`xlim`/`ylim`/`grid` set layout options (spec §B.4 / §18.6).

use prima_core::Value;
use prima_runtime::args::Args;
use prima_runtime::error::ValueProblem;
use prima_runtime::{Evaluator, RuntimeError};

use super::args::{
    arity, integer_arg, number_arg, numeric_array, optional_bool, optional_string, string_arg,
    xy_arg,
};
use super::state::{Kind, Series, label, lock_state};

/// `plot(x, y, label = "", color = "blue")` — line series (spec §B.4).
pub(super) fn plot(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    let (x, y) = xy_arg(args, "plot::plot")?;
    let label = label(optional_string(args, 2, "", "plot::plot")?);
    let color = Some(optional_string(args, 3, "blue", "plot::plot")?);
    let mut s = lock_state();
    s.series.push(Series {
        kind: Kind::Line,
        x,
        y,
        label,
        color,
        marker: None,
        linestyle: None,
    });
    Ok(Value::Nil)
}

/// `scatter(x, y, label = "", marker = "o")` — point series (spec §B.4).
pub(super) fn scatter(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    let (x, y) = xy_arg(args, "plot::scatter")?;
    let label = label(optional_string(args, 2, "", "plot::scatter")?);
    let color = Some(optional_string(args, 4, "blue", "plot::scatter")?);
    let marker = Some(optional_string(args, 3, "o", "plot::scatter")?);
    let mut s = lock_state();
    s.series.push(Series {
        kind: Kind::Scatter,
        x,
        y,
        label,
        color,
        marker,
        linestyle: None,
    });
    Ok(Value::Nil)
}

/// `line(x, y, label = "", linestyle = "-")` — line series with a dash style (spec §B.4).
pub(super) fn line(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    let (x, y) = xy_arg(args, "plot::line")?;
    let label = label(optional_string(args, 2, "", "plot::line")?);
    let color = Some(optional_string(args, 4, "blue", "plot::line")?);
    let linestyle = Some(optional_string(args, 3, "-", "plot::line")?);
    let mut s = lock_state();
    s.series.push(Series {
        kind: Kind::Line,
        x,
        y,
        label,
        color,
        marker: None,
        linestyle,
    });
    Ok(Value::Nil)
}

/// `bar(x, y, label = "")` — bar series (spec §B.4).
pub(super) fn bar(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    let (x, y) = xy_arg(args, "plot::bar")?;
    let label = label(optional_string(args, 2, "", "plot::bar")?);
    let color = Some(optional_string(args, 3, "steelblue", "plot::bar")?);
    let mut s = lock_state();
    s.series.push(Series {
        kind: Kind::Bar,
        x,
        y,
        label,
        color,
        marker: None,
        linestyle: None,
    });
    Ok(Value::Nil)
}

/// `hist(values, bins, label = "")` — bin `values` into `bins` equal-width bins and add the counts
/// as a bar series (spec §18.6). `bins` must be at least 1; non-finite values are ignored.
pub(super) fn hist(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    Args::new("plot::hist", args).at_least(1)?;
    let values = numeric_array(&args[0], "plot::hist", 0)?;
    let bins = integer_arg(args, 1, "plot::hist")?;
    if bins < 1 {
        return Err(RuntimeError::invalid(
            "plot::hist".into(),
            ValueProblem::BelowMinimum {
                what: "bins",
                minimum: 1,
                got: bins,
            },
        ));
    }
    // Cap the allocation so an absurd bin count cannot exhaust memory (no panic).
    if bins > 1_000_000 {
        return Err(RuntimeError::invalid(
            "plot::hist".into(),
            ValueProblem::AboveMaximum {
                what: "bins",
                maximum: 1_000_000,
                got: bins,
            },
        ));
    }
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    let mut any = false;
    for v in &values {
        if v.is_finite() {
            lo = lo.min(*v);
            hi = hi.max(*v);
            any = true;
        }
    }
    if !any {
        return Err(RuntimeError::invalid(
            "plot::hist".into(),
            ValueProblem::NoFinite { what: "values" },
        ));
    }
    let (lo, hi) = if (hi - lo).abs() < 1e-12 {
        (lo - 0.5, hi + 0.5)
    } else {
        (lo, hi)
    };
    let nbins = bins as usize;
    let width = (hi - lo) / bins as f64;
    let mut counts = vec![0.0f64; nbins];
    for v in &values {
        if !v.is_finite() {
            continue;
        }
        let mut idx = ((*v - lo) / width).floor() as isize;
        // The maximum lands one past the last bin; fold it back in.
        if idx >= bins as isize {
            idx = bins as isize - 1;
        }
        if idx >= 0 && idx < bins as isize {
            counts[idx as usize] += 1.0;
        }
    }
    let centers: Vec<f64> = (0..nbins).map(|i| lo + (i as f64 + 0.5) * width).collect();
    let label = label(optional_string(args, 2, "", "plot::hist")?);
    let mut s = lock_state();
    s.series.push(Series {
        kind: Kind::Bar,
        x: centers,
        y: counts,
        label,
        color: Some("steelblue".into()),
        marker: None,
        linestyle: None,
    });
    Ok(Value::Nil)
}

/// `xlabel(text)` (spec §B.4).
pub(super) fn xlabel(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "plot::xlabel")?;
    lock_state().xlabel = Some(string_arg(args, 0, "plot::xlabel")?);
    Ok(Value::Nil)
}

/// `ylabel(text)` (spec §B.4).
pub(super) fn ylabel(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "plot::ylabel")?;
    lock_state().ylabel = Some(string_arg(args, 0, "plot::ylabel")?);
    Ok(Value::Nil)
}

/// `title(text)` (spec §B.4).
pub(super) fn title(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 1, "plot::title")?;
    lock_state().title = Some(string_arg(args, 0, "plot::title")?);
    Ok(Value::Nil)
}

/// `legend(location = "best")` — enable the legend; only `"best"` is supported, any value enables it.
pub(super) fn legend(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    let location = optional_string(args, 0, "best", "plot::legend")?;
    if !args.is_empty() && location != "best" {
        return Err(RuntimeError::invalid(
            "plot::legend".into(),
            ValueProblem::Unsupported {
                got: format!("{location:?}"),
                supported: "\"best\"",
            },
        ));
    }
    lock_state().legend = true;
    Ok(Value::Nil)
}

/// `xlim(min, max)` (spec §B.4).
pub(super) fn xlim(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "plot::xlim")?;
    let lo = number_arg(args, 0, "plot::xlim")?;
    let hi = number_arg(args, 1, "plot::xlim")?;
    lock_state().xlim = Some((lo, hi));
    Ok(Value::Nil)
}

/// `ylim(min, max)` (spec §B.4).
pub(super) fn ylim(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    arity(args, 2, "plot::ylim")?;
    let lo = number_arg(args, 0, "plot::ylim")?;
    let hi = number_arg(args, 1, "plot::ylim")?;
    lock_state().ylim = Some((lo, hi));
    Ok(Value::Nil)
}

/// `grid(visible = true)` (spec §B.4).
pub(super) fn grid(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    let visible = optional_bool(args, 0, true, "plot::grid")?;
    lock_state().grid = visible;
    Ok(Value::Nil)
}
