//! Accumulated figure state: the series and scalar-grid overlays collected by the plotting calls
//! until `savefig`/`show` renders them (spec §B.4 / §18.6).
//!
//! State is process-global (`OnceLock<Mutex<PlotState>>`) because the interpreter calls the `plot`
//! functions sequentially; the module never runs inside rayon.

use std::sync::{Mutex, OnceLock};

/// Plot series kind (spec §B.4): `plot`/`line` draw lines, `scatter` draws point markers,
/// `bar` draws per-x rectangles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Line,
    Scatter,
    Bar,
}

/// Scalar-grid overlay kind (spec §18.6): `heatmap` renders a colored cell per value, `contour`
/// marches evenly spaced iso-lines across the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GridKind {
    Heatmap,
    Contour,
}

/// One accumulated series.
#[derive(Debug, Clone)]
pub(super) struct Series {
    pub(super) kind: Kind,
    pub(super) x: Vec<f64>,
    pub(super) y: Vec<f64>,
    pub(super) label: Option<String>,
    pub(super) color: Option<String>,
    // Stored for future marker styles; the MVP always renders circle markers (spec §B.4).
    #[allow(dead_code)]
    pub(super) marker: Option<String>,
    pub(super) linestyle: Option<String>,
}

/// One accumulated scalar-grid overlay (spec §18.6). `z[r][c]` is row `r`, column `c`; row 0 is
/// drawn at the top of the axes and the grid spans `[0, ncols]` x `[0, nrows]` in axis coordinates.
/// The grid is validated to be non-empty and rectangular at registration time.
#[derive(Debug, Clone)]
pub(super) struct GridSeries {
    pub(super) kind: GridKind,
    pub(super) z: Vec<Vec<f64>>,
    /// Number of iso-lines for `contour`; unused by `heatmap`.
    pub(super) levels: usize,
    pub(super) label: Option<String>,
}

/// Accumulated figure state, rendered by `savefig`/`show`.
#[derive(Debug, Default)]
pub(super) struct PlotState {
    pub(super) series: Vec<Series>,
    pub(super) xlabel: Option<String>,
    pub(super) ylabel: Option<String>,
    pub(super) title: Option<String>,
    pub(super) legend: bool,
    pub(super) xlim: Option<(f64, f64)>,
    pub(super) ylim: Option<(f64, f64)>,
    pub(super) grid: bool,
    pub(super) grids: Vec<GridSeries>,
}

pub(super) fn state() -> &'static Mutex<PlotState> {
    static STATE: OnceLock<Mutex<PlotState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(PlotState::default()))
}

pub(super) fn lock_state() -> std::sync::MutexGuard<'static, PlotState> {
    state().lock().unwrap_or_else(|e| e.into_inner())
}

/// An empty label means "no legend entry" rather than an empty legend text.
pub(super) fn label(text: String) -> Option<String> {
    if text.is_empty() { None } else { Some(text) }
}
