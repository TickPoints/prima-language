//! `plot` module (spec §18 / appendix B.4): SVG charting MVP.
//!
//! Plotting keeps *state* between calls: series are accumulated and layout options set until
//! `savefig` renders the whole figure at once. State is process-global (`OnceLock<Mutex<PlotState>>`)
//! because the interpreter calls the `plot` functions sequentially; the module never runs inside rayon.
//!
//! Submodules: `state` (accumulated figure state), `args` (argument coercion), `series` (series and
//! layout builtins), `grid` (scalar-grid overlays) and `svg` (figure output and SVG rendering).

mod args;
mod grid;
mod series;
mod state;
mod svg;

use prima_runtime::builtin;

use self::grid::{contour, heatmap};
use self::series::{
    bar, grid, hist, legend, line, plot, scatter, title, xlabel, xlim, ylabel, ylim,
};
use self::svg::{clear, savefig, show};

/// Register the `plot` `@builtin` implementations (spec §18.4 / appendix B.4). Each `@builtin`
/// declaration in the embedded `plot.pra` signature module binds to the implementation registered
/// under its fully-qualified `plot::<name>` key (spec §18.4).
pub fn register() {
    builtin!("plot::plot", plot);
    builtin!("plot::scatter", scatter);
    builtin!("plot::line", line);
    builtin!("plot::bar", bar);
    builtin!("plot::xlabel", xlabel);
    builtin!("plot::ylabel", ylabel);
    builtin!("plot::title", title);
    builtin!("plot::legend", legend);
    builtin!("plot::xlim", xlim);
    builtin!("plot::ylim", ylim);
    builtin!("plot::grid", grid);
    builtin!("plot::heatmap", heatmap);
    builtin!("plot::contour", contour);
    builtin!("plot::hist", hist);
    builtin!("plot::savefig", savefig);
    builtin!("plot::show", show);
    builtin!("plot::clear", clear);
}
