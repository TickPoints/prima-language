//! `stats` module (spec §18.4 / appendix B.3): descriptive statistics, rank correlation, and the
//! Normal/Uniform/Exponential/Binomial/Poisson distributions. Distribution constructors return a
//! descriptor `Dict` (`"kind"` + named f64 parameters); `pdf`/`cdf`/`quantile`/`sample` consume it.
//!
//! Only `prima_core` + `std` are used. The PRNG is a self-contained xorshift64 (spec §18.3 note:
//! no external `rand` dependency); normal samples use Box–Muller, discrete samples use inverse-CDF.

mod args;
mod correlation;
mod descriptive;
mod distribution;

pub(crate) use descriptive::{mean_of, ranks, sample_variance};

use prima_runtime::builtin;

use correlation::{corr, cov, spearman};
use descriptive::{
    max_val, mean, median, min_val, mode, percentile, quantile, range, std_dev, variance,
};
use distribution::{
    binomial_dist, cdf, exponential_dist, normal_dist, pdf, poisson_dist, sample, uniform_dist,
};

/// Register the `stats` `@builtin` implementations (spec §18.4 / appendix B.3). Each `@builtin`
/// declaration in the embedded `stats.pra` signature module binds to the implementation registered
/// under its fully-qualified `stats::<name>` key (spec §18.4).
pub fn register() {
    builtin!("stats::mean", mean);
    builtin!("stats::median", median);
    builtin!("stats::mode", mode);
    builtin!("stats::variance", variance);
    builtin!("stats::std", std_dev);
    builtin!("stats::quantile", quantile);
    builtin!("stats::percentile", percentile);
    builtin!("stats::range", range);
    builtin!("stats::min", min_val);
    builtin!("stats::max", max_val);
    builtin!("stats::cov", cov);
    builtin!("stats::corr", corr);
    builtin!("stats::spearman", spearman);
    builtin!("stats::Normal", normal_dist);
    builtin!("stats::Uniform", uniform_dist);
    builtin!("stats::Exponential", exponential_dist);
    builtin!("stats::Binomial", binomial_dist);
    builtin!("stats::Poisson", poisson_dist);
    builtin!("stats::pdf", pdf);
    builtin!("stats::cdf", cdf);
    builtin!("stats::sample", sample);
}
