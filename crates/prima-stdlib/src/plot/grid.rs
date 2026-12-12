//! Scalar-grid builtins: `heatmap` and `contour` accumulate overlays rendered by `savefig`/`show`
//! (spec §18.6).

use prima_core::Value;
use prima_runtime::error::ValueProblem;
use prima_runtime::{Evaluator, RuntimeError};

use super::args::{grid_arg, integer_arg, optional_string};
use super::state::{GridKind, GridSeries, label, lock_state};

/// `heatmap(z, label = "")` — render the rectangular scalar grid `z` as a color-mapped image over
/// the current axes (spec §18.6). Row 0 is the top row; the value range is mapped linearly through
/// the built-in colormap and non-finite cells are left blank.
pub(super) fn heatmap(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    let z = grid_arg(args, 0, "plot::heatmap")?;
    let label = label(optional_string(args, 1, "", "plot::heatmap")?);
    let mut s = lock_state();
    s.grids.push(GridSeries {
        kind: GridKind::Heatmap,
        z,
        levels: 0,
        label,
    });
    Ok(Value::Nil)
}

/// `contour(z, levels, label = "")` — draw `levels` evenly spaced iso-lines across the rectangular
/// scalar grid `z` using marching squares (spec §18.6). `levels` must be at least 1.
pub(super) fn contour(_ev: &mut Evaluator, args: &[Value]) -> Result<Value, RuntimeError> {
    let z = grid_arg(args, 0, "plot::contour")?;
    let levels = integer_arg(args, 1, "plot::contour")?;
    if levels < 1 {
        return Err(RuntimeError::invalid(
            "plot::contour".into(),
            ValueProblem::BelowMinimum {
                what: "levels",
                minimum: 1,
                got: levels,
            },
        ));
    }
    let label = label(optional_string(args, 2, "", "plot::contour")?);
    let mut s = lock_state();
    s.grids.push(GridSeries {
        kind: GridKind::Contour,
        z,
        levels: levels as usize,
        label,
    });
    Ok(Value::Nil)
}
