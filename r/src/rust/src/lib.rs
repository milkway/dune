//! savvy layer of the `spice` R package: SEXP in, SEXP out. The
//! logic lives in [`engine`]; nothing here panics on user input, and
//! a bug-panic becomes an R error (`panic = "unwind"`, caught by the
//! savvy wrappers).
//!
//! The functions are internal (not exported from the R namespace):
//! the R side (`R/run.R`, `R/raw.R`) validates arguments, builds the
//! S3 objects and raises errors with `cli::cli_abort()`. Failures of
//! a run come back as data (`ok = FALSE`, `kind`, `message`,
//! diagnostics) rather than as R errors, so the R side can classify
//! them.

pub mod engine;
pub mod pic;

use std::collections::BTreeMap;
use std::path::Path;

use dune_raw::{Data, Plot, VarType, Variable};
use num_complex::Complex64;
use savvy::{
    ListSexp, OwnedIntegerSexp, OwnedListSexp, OwnedLogicalSexp, OwnedRealSexp, OwnedStringSexp,
    RealSexp, Sexp, StringSexp, TypedSexp, savvy,
};

use dune_core::{AlterValue, FourParams, PssParams};
use engine::{Diag, Failure, FourRow, MeasRow, OptValue, Source, SweepRunOutput};

fn strings<I, S>(it: I) -> savvy::Result<Sexp>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    // Not `try_from_iter`: in savvy 0.11 it reads element 0 of an
    // empty iterator (`new_len = last_index + 1`), an R error.
    let v: Vec<S> = it.into_iter().collect();
    if v.is_empty() {
        return Ok(OwnedStringSexp::new(0)?.into());
    }
    Ok(OwnedStringSexp::try_from_slice(&v)?.into())
}

fn string(s: &str) -> savvy::Result<Sexp> {
    Ok(OwnedStringSexp::try_from_scalar(s)?.into())
}

fn logical(b: bool) -> savvy::Result<Sexp> {
    Ok(OwnedLogicalSexp::try_from_scalar(b)?.into())
}

fn diag_list(diags: &[Diag]) -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(2, true)?;
    out.set_name_and_value(0, "severity", strings(diags.iter().map(|d| d.severity))?)?;
    out.set_name_and_value(
        1,
        "message",
        strings(diags.iter().map(|d| d.message.as_str()))?,
    )?;
    Ok(out.into())
}

fn real_columns<'a>(cols: impl ExactSizeIterator<Item = Vec<f64>> + 'a) -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(cols.len(), false)?;
    for (i, c) in cols.enumerate() {
        out.set_value(i, OwnedRealSexp::try_from_slice(c)?)?;
    }
    Ok(out.into())
}

/// One rawfile plot as a plain R list (see `R/plot.R`, `new_plot()`).
/// `scale` is 1-based, `NA` when the plot has none.
fn plot_to_r(p: &Plot, scale: Option<usize>) -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(13, true)?;
    out.set_name_and_value(0, "title", string(&p.title)?)?;
    out.set_name_and_value(1, "date", string(&p.date)?)?;
    out.set_name_and_value(2, "plotname", string(&p.name)?)?;
    out.set_name_and_value(3, "padded", logical(p.padded)?)?;
    out.set_name_and_value(4, "commands", strings(&p.commands)?)?;
    out.set_name_and_value(5, "options", strings(&p.options)?)?;
    let dims: Sexp = match &p.dimensions {
        Some(d) => {
            OwnedRealSexp::try_from_slice(d.iter().map(|&x| x as f64).collect::<Vec<_>>())?.into()
        }
        None => OwnedRealSexp::new(0)?.into(),
    };
    out.set_name_and_value(6, "dimensions", dims)?;
    out.set_name_and_value(
        7,
        "var_names",
        strings(p.variables.iter().map(|v| &v.name))?,
    )?;
    out.set_name_and_value(
        8,
        "var_types",
        strings(p.variables.iter().map(|v| v.vtype.name()))?,
    )?;
    let mut sc = OwnedIntegerSexp::new(1)?;
    match scale {
        Some(i) => sc[0] = i as i32 + 1,
        None => sc.set_na(0)?,
    }
    out.set_name_and_value(9, "scale", sc)?;
    out.set_name_and_value(10, "complex", logical(p.is_complex())?)?;
    match &p.data {
        Data::Real(cols) => {
            out.set_name_and_value(11, "re", real_columns(cols.iter().cloned())?)?;
            out.set_name_and_value(12, "im", savvy::NullSexp)?;
        }
        Data::Complex(cols) => {
            out.set_name_and_value(
                11,
                "re",
                real_columns(cols.iter().map(|c| c.iter().map(|z| z.re).collect()))?,
            )?;
            out.set_name_and_value(
                12,
                "im",
                real_columns(cols.iter().map(|c| c.iter().map(|z| z.im).collect()))?,
            )?;
        }
    }
    Ok(out.into())
}

fn plots_to_r<'a>(
    plots: impl ExactSizeIterator<Item = (&'a Plot, Option<usize>)>,
) -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(plots.len(), false)?;
    for (i, (p, s)) in plots.enumerate() {
        out.set_value(i, plot_to_r(p, s)?)?;
    }
    Ok(out.into())
}

fn includes_map(names: &StringSexp, texts: &StringSexp) -> BTreeMap<String, String> {
    names
        .iter()
        .zip(texts.iter())
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn user_options(names: &StringSexp, values: ListSexp) -> savvy::Result<Vec<(String, OptValue)>> {
    let mut user = Vec::with_capacity(names.len());
    for (name, value) in names.iter().zip(values.values_iter()) {
        let v = match value.into_typed() {
            TypedSexp::Real(x) if x.len() == 1 => OptValue::Num(x.as_slice()[0]),
            TypedSexp::Logical(x) if x.len() == 1 => OptValue::Bool(x.to_vec()[0]),
            TypedSexp::String(x) if x.len() == 1 => {
                OptValue::Str(x.iter().next().unwrap_or_default().to_string())
            }
            _ => return Err(savvy::Error::new(format!("bad value for option `{name}`"))),
        };
        user.push((name.to_string(), v));
    }
    Ok(user)
}

/// Measurements as parallel columns (see `R/measure.R`):
/// `plot` is 1-based (`NA` for `spice_measure()`), absent details
/// and failed values are `NA`, `error` is `NA` on success.
fn meas_columns(rows: &[MeasRow]) -> savvy::Result<Sexp> {
    const DETAILS: [&str; 6] = ["trig", "targ", "at", "with", "from", "to"];
    let mut out = OwnedListSexp::new(5 + DETAILS.len(), true)?;
    out.set_name_and_value(0, "name", strings(rows.iter().map(|r| r.name.as_str()))?)?;
    out.set_name_and_value(1, "analysis", strings(rows.iter().map(|r| r.analysis))?)?;
    let mut plot = OwnedIntegerSexp::new(rows.len())?;
    for (i, r) in rows.iter().enumerate() {
        match r.plot {
            Some(p) => plot[i] = p as i32 + 1,
            None => plot.set_na(i)?,
        }
    }
    out.set_name_and_value(2, "plot", plot)?;
    let reals = |f: &dyn Fn(&MeasRow) -> f64| -> savvy::Result<Sexp> {
        let mut v = OwnedRealSexp::new(rows.len())?;
        for (i, r) in rows.iter().enumerate() {
            let x = f(r);
            if x.is_nan() {
                v.set_na(i)?;
            } else {
                v[i] = x;
            }
        }
        Ok(v.into())
    };
    out.set_name_and_value(3, "value", reals(&|r| r.value)?)?;
    for (k, label) in DETAILS.iter().enumerate() {
        out.set_name_and_value(4 + k, label, reals(&|r| r.detail(label))?)?;
    }
    let mut err = OwnedStringSexp::new(rows.len())?;
    for (i, r) in rows.iter().enumerate() {
        match &r.error {
            Some(e) => err.set_elt(i, e)?,
            None => err.set_na(i)?,
        }
    }
    out.set_name_and_value(4 + DETAILS.len(), "error", err)?;
    Ok(out.into())
}

/// Measure one plot (a list as `plot_to_r` makes; `scale` 1-based,
/// 0 for none) with `.measure` bodies `specs` named `names`:
/// `list(ok, message, measurements)`.
/// @noRd
#[savvy]
fn ffi_measure(
    plot: ListSexp,
    scale: i32,
    names: StringSexp,
    specs: StringSexp,
) -> savvy::Result<Sexp> {
    let p = plot_from_r(&plot)?;
    let scale = usize::try_from(scale)
        .ok()
        .and_then(|s| s.checked_sub(1))
        .filter(|&s| s < p.variables.len());
    let specs: Vec<(String, String)> = names
        .iter()
        .zip(specs.iter())
        .map(|(n, s)| (n.to_string(), s.to_string()))
        .collect();
    let mut out = OwnedListSexp::new(3, true)?;
    match engine::compute(|| engine::measure_plot(p, scale, &specs)) {
        Ok(rows) => {
            out.set_name_and_value(0, "ok", logical(true)?)?;
            out.set_name_and_value(1, "message", savvy::NullSexp)?;
            out.set_name_and_value(2, "measurements", meas_columns(&rows)?)?;
        }
        Err(m) => {
            out.set_name_and_value(0, "ok", logical(false)?)?;
            out.set_name_and_value(1, "message", string(&m)?)?;
            out.set_name_and_value(2, "measurements", savvy::NullSexp)?;
        }
    }
    Ok(out.into())
}

/// Fourier rows as parallel columns (see `R/fourier.R`): `card` is
/// 1-based (`NA` for `spice_fourier()`), NaN numbers and absent
/// integers are `NA`, `error` is `NA` on success.
fn four_columns(rows: &[FourRow]) -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(13, true)?;
    let ints = |f: &dyn Fn(&FourRow) -> Option<usize>| -> savvy::Result<Sexp> {
        let mut v = OwnedIntegerSexp::new(rows.len())?;
        for (i, r) in rows.iter().enumerate() {
            match f(r).and_then(|x| i32::try_from(x).ok()) {
                Some(x) => v[i] = x,
                None => v.set_na(i)?,
            }
        }
        Ok(v.into())
    };
    let reals = |f: &dyn Fn(&FourRow) -> f64| -> savvy::Result<Sexp> {
        let mut v = OwnedRealSexp::new(rows.len())?;
        for (i, r) in rows.iter().enumerate() {
            let x = f(r);
            if x.is_nan() {
                v.set_na(i)?;
            } else {
                v[i] = x;
            }
        }
        Ok(v.into())
    };
    out.set_name_and_value(0, "card", ints(&|r| r.card.map(|c| c + 1))?)?;
    out.set_name_and_value(
        1,
        "vector",
        strings(rows.iter().map(|r| r.vector.as_str()))?,
    )?;
    out.set_name_and_value(2, "harmonic", ints(&|r| r.harmonic)?)?;
    out.set_name_and_value(3, "frequency", reals(&|r| r.frequency)?)?;
    out.set_name_and_value(4, "magnitude", reals(&|r| r.magnitude)?)?;
    out.set_name_and_value(5, "phase", reals(&|r| r.phase)?)?;
    out.set_name_and_value(6, "norm_magnitude", reals(&|r| r.norm_magnitude)?)?;
    out.set_name_and_value(7, "norm_phase", reals(&|r| r.norm_phase)?)?;
    out.set_name_and_value(8, "thd", reals(&|r| r.thd)?)?;
    out.set_name_and_value(9, "gridsize", ints(&|r| r.gridsize)?)?;
    out.set_name_and_value(10, "polydegree", ints(&|r| r.polydegree)?)?;
    out.set_name_and_value(11, "nperiods", ints(&|r| r.nperiods)?)?;
    let mut err = OwnedStringSexp::new(rows.len())?;
    for (i, r) in rows.iter().enumerate() {
        match &r.error {
            Some(e) => err.set_elt(i, e)?,
            None => err.set_na(i)?,
        }
    }
    out.set_name_and_value(12, "error", err)?;
    Ok(out.into())
}

/// Fourier analysis of one plot (a list as `plot_to_r` makes; `scale`
/// 1-based, 0 for none) at fundamental `freq`, for the `.print`-style
/// expressions `vectors`, with `nfreqs`, `nperiods`, `polydegree` and
/// `gridsize` already checked by the R side: `list(ok, message,
/// fourier)`.
/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
fn ffi_fourier(
    plot: ListSexp,
    scale: i32,
    freq: f64,
    vectors: StringSexp,
    nfreqs: i32,
    nperiods: i32,
    polydegree: i32,
    gridsize: i32,
) -> savvy::Result<Sexp> {
    let p = plot_from_r(&plot)?;
    let scale = usize::try_from(scale)
        .ok()
        .and_then(|s| s.checked_sub(1))
        .filter(|&s| s < p.variables.len());
    let count = |name: &str, v: i32| {
        usize::try_from(v).map_err(|_| savvy::Error::new(format!("`{name}` must not be negative")))
    };
    let params = FourParams {
        nfreqs: count("nfreqs", nfreqs)?,
        nperiods: count("nperiods", nperiods)?,
        polydegree: count("polydegree", polydegree)?,
        gridsize: count("gridsize", gridsize)?,
    };
    let vectors: Vec<String> = vectors.iter().map(str::to_string).collect();
    let mut out = OwnedListSexp::new(3, true)?;
    match engine::compute(|| engine::fourier_plot(p, scale, freq, &vectors, &params)) {
        Ok(rows) => {
            out.set_name_and_value(0, "ok", logical(true)?)?;
            out.set_name_and_value(1, "message", savvy::NullSexp)?;
            out.set_name_and_value(2, "fourier", four_columns(&rows)?)?;
        }
        Err(m) => {
            out.set_name_and_value(0, "ok", logical(false)?)?;
            out.set_name_and_value(1, "message", string(&m)?)?;
            out.set_name_and_value(2, "fourier", savvy::NullSexp)?;
        }
    }
    Ok(out.into())
}

/// A `tmax_divisor` from R: `numeric(0)` (what `NULL` becomes on the
/// R side) is none, else its one value.
fn divisor(d: &RealSexp) -> Option<f64> {
    d.as_slice().first().copied()
}

/// A `random_seed` from R — the seed R's RNG drew for a `seed =
/// "random"` — `numeric(0)` for none.
fn random_seed_of(s: &RealSexp) -> savvy::Result<Option<u64>> {
    engine::check_random_seed(s.as_slice().first().copied()).map_err(savvy::Error::new)
}

/// The seed of a run as R holds it: `NULL` (nominal) or a double.
fn seed_sexp(seed: Option<u64>) -> savvy::Result<Sexp> {
    match seed {
        Some(s) => Ok(OwnedRealSexp::try_from_scalar(s as f64)?.into()),
        None => Ok(savvy::NullSexp.into()),
    }
}

/// Run a deck. `deck` is a path when `is_path`, netlist text
/// otherwise; includes are parallel name/text vectors (text decks
/// only); options are names plus a list of length-1 values;
/// `tmax_divisor` and `random_seed` (the seed R drew for `seed =
/// "random"`) are `numeric(0)` for none.
/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
fn ffi_run_deck(
    deck: &str,
    is_path: bool,
    include_names: StringSexp,
    include_texts: StringSexp,
    opt_names: StringSexp,
    opt_values: ListSexp,
    tmax_divisor: RealSexp,
    random_seed: RealSexp,
) -> savvy::Result<Sexp> {
    let includes = includes_map(&include_names, &include_texts);
    let user = user_options(&opt_names, opt_values)?;
    let source = if is_path {
        Source::Path(Path::new(deck))
    } else {
        Source::Text {
            text: deck,
            includes: &includes,
        }
    };

    let tmax = divisor(&tmax_divisor);
    let seed = random_seed_of(&random_seed)?;
    run_list(engine::compute(|| engine::run(source, &user, tmax, seed)))
}

/// `list(ok = FALSE, message, plots = NULL, notes, diagnostics, kind,
/// measurements = NULL, fourier = NULL, iterations, residuals,
/// period)`; the last
/// three are the shooting history for kind `pss` (`period` `NULL` for
/// a driven circuit), `NULL` otherwise.
fn failure_list(f: &Failure) -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(11, true)?;
    out.set_name_and_value(0, "ok", logical(false)?)?;
    out.set_name_and_value(1, "message", string(&f.message)?)?;
    out.set_name_and_value(2, "plots", savvy::NullSexp)?;
    out.set_name_and_value(3, "notes", OwnedStringSexp::new(0)?)?;
    out.set_name_and_value(4, "diagnostics", diag_list(&f.diagnostics)?)?;
    out.set_name_and_value(5, "kind", string(f.kind)?)?;
    out.set_name_and_value(6, "measurements", savvy::NullSexp)?;
    out.set_name_and_value(7, "fourier", savvy::NullSexp)?;
    set_pss_history(&mut out, 8, f.pss.as_ref())?;
    Ok(out.into())
}

/// `iterations`, `residuals` and `period` at `at`, `at + 1`, `at + 2`
/// of `out`: the shooting history of a `.pss` that did not converge
/// (`period` `NULL` for a driven circuit), all `NULL` without one.
fn set_pss_history(
    out: &mut OwnedListSexp,
    at: usize,
    h: Option<&engine::PssHistory>,
) -> savvy::Result<()> {
    let Some(h) = h else {
        out.set_name_and_value(at, "iterations", savvy::NullSexp)?;
        out.set_name_and_value(at + 1, "residuals", savvy::NullSexp)?;
        return out.set_name_and_value(at + 2, "period", savvy::NullSexp);
    };
    out.set_name_and_value(
        at,
        "iterations",
        OwnedRealSexp::try_from_scalar(h.iterations as f64)?,
    )?;
    out.set_name_and_value(
        at + 1,
        "residuals",
        OwnedRealSexp::try_from_slice(&h.residuals)?,
    )?;
    match h.period {
        Some(t) => out.set_name_and_value(at + 2, "period", OwnedRealSexp::try_from_scalar(t)?),
        None => out.set_name_and_value(at + 2, "period", savvy::NullSexp),
    }
}

/// A run's outcome as the list `ffi_run_deck` returns.
fn run_list(result: Result<engine::RunOutput, Failure>) -> savvy::Result<Sexp> {
    match result {
        Ok(r) => Ok(ok_list(&r, 0)?.into()),
        Err(f) => failure_list(&f),
    }
}

/// The 9 fields of a successful run, in a list with room for `extra`
/// more after them.
fn ok_list(r: &engine::RunOutput, extra: usize) -> savvy::Result<OwnedListSexp> {
    let mut out = OwnedListSexp::new(9 + extra, true)?;
    out.set_name_and_value(0, "ok", logical(true)?)?;
    out.set_name_and_value(1, "title", string(&r.title)?)?;
    out.set_name_and_value(
        2,
        "plots",
        plots_to_r(r.plots.iter().map(|(p, s)| (p, *s)))?,
    )?;
    out.set_name_and_value(3, "notes", strings(&r.notes)?)?;
    out.set_name_and_value(4, "diagnostics", diag_list(&r.diagnostics)?)?;
    out.set_name_and_value(5, "kind", savvy::NullSexp)?;
    out.set_name_and_value(6, "measurements", meas_columns(&r.measures)?)?;
    out.set_name_and_value(7, "fourier", four_columns(&r.fourier)?)?;
    out.set_name_and_value(8, "seed", seed_sexp(r.seed)?)?;
    Ok(out)
}

/// The periodic steady state of a deck (`spice_pss()`): the deck,
/// includes, options and `tmax_divisor` as in `ffi_run_deck`; then the
/// `.pss` parameters (`freq` 0 takes the fundamental from the sources,
/// `osc_node` `""` for none). Returns `ffi_run_deck`'s list with the
/// two plots plus `period`, `t0`, `residuals` and `periods`, or its
/// failure list (kind `pss` with `iterations`, `residuals` and
/// `period` when the shooting did not converge).
/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
fn ffi_pss_deck(
    deck: &str,
    is_path: bool,
    include_names: StringSexp,
    include_texts: StringSexp,
    opt_names: StringSexp,
    opt_values: ListSexp,
    tmax_divisor: RealSexp,
    random_seed: RealSexp,
    freq: f64,
    tstab: f64,
    osc_node: &str,
    points: i32,
    harmonics: i32,
    max_iter: i32,
    steady_coeff: f64,
    uic: bool,
) -> savvy::Result<Sexp> {
    let includes = includes_map(&include_names, &include_texts);
    let user = user_options(&opt_names, opt_values)?;
    let count = |name: &str, v: i32| {
        usize::try_from(v).map_err(|_| savvy::Error::new(format!("`{name}` must not be negative")))
    };
    let params = PssParams {
        freq: (freq != 0.0).then_some(freq),
        tstab,
        osc_node: (!osc_node.is_empty()).then(|| osc_node.to_string()),
        points: count("points", points)?,
        harmonics: count("harmonics", harmonics)?,
        max_iter: count("max_iter", max_iter)?,
        steady_coeff,
        uic,
    };
    let source = if is_path {
        Source::Path(Path::new(deck))
    } else {
        Source::Text {
            text: deck,
            includes: &includes,
        }
    };
    let tmax = divisor(&tmax_divisor);
    let seed = random_seed_of(&random_seed)?;
    match engine::compute(|| engine::pss(source, &user, tmax, seed, &params)) {
        Ok(out) => {
            let mut list = ok_list(&out.run, 4)?;
            list.set_name_and_value(9, "period", OwnedRealSexp::try_from_scalar(out.period)?)?;
            list.set_name_and_value(10, "t0", OwnedRealSexp::try_from_scalar(out.t0)?)?;
            list.set_name_and_value(
                11,
                "residuals",
                OwnedRealSexp::try_from_slice(out.residuals)?,
            )?;
            list.set_name_and_value(12, "periods", OwnedRealSexp::try_from_slice(out.periods)?)?;
            Ok(list.into())
        }
        Err(f) => failure_list(&f),
    }
}

/// A live circuit (`spice_session()`, issue #12). Opening never
/// raises: a deck that fails leaves the failure for `status()`, so the
/// R side can classify it like `spice_run()` does. Every other method
/// on a failed session is an R error.
/// @noRd
#[savvy]
struct SpiceSession {
    live: Result<engine::LiveSession, Failure>,
}

impl SpiceSession {
    fn live(&self) -> savvy::Result<&engine::LiveSession> {
        self.live
            .as_ref()
            .map_err(|_| savvy::Error::new("the session failed to open"))
    }

    fn live_mut(&mut self) -> savvy::Result<&mut engine::LiveSession> {
        self.live
            .as_mut()
            .map_err(|_| savvy::Error::new("the session failed to open"))
    }
}

/// `NULL` on success, a failure list otherwise.
fn outcome(r: Result<(), Failure>) -> savvy::Result<Sexp> {
    match r {
        Ok(()) => Ok(savvy::NullSexp.into()),
        Err(f) => failure_list(&f),
    }
}

#[savvy]
impl SpiceSession {
    /// Arguments as `ffi_run_deck`'s.
    #[allow(clippy::too_many_arguments)]
    fn open(
        deck: &str,
        is_path: bool,
        include_names: StringSexp,
        include_texts: StringSexp,
        opt_names: StringSexp,
        opt_values: ListSexp,
        tmax_divisor: RealSexp,
        random_seed: RealSexp,
    ) -> savvy::Result<Self> {
        let includes = includes_map(&include_names, &include_texts);
        let user = user_options(&opt_names, opt_values)?;
        let source = if is_path {
            Source::Path(Path::new(deck))
        } else {
            Source::Text {
                text: deck,
                includes: &includes,
            }
        };
        let tmax = divisor(&tmax_divisor);
        let seed = random_seed_of(&random_seed)?;
        Ok(SpiceSession {
            live: engine::compute(|| engine::LiveSession::open(source, &user, tmax, seed)),
        })
    }

    /// `NULL` when the session opened, its failure list otherwise.
    fn status(&self) -> savvy::Result<Sexp> {
        match &self.live {
            Ok(_) => Ok(savvy::NullSexp.into()),
            Err(f) => failure_list(f),
        }
    }

    /// Alter one parameter: `value` is a number (`is_list = FALSE`,
    /// length 1) or a source function's arguments.
    fn alter(
        &mut self,
        refdes: &str,
        param: &str,
        value: RealSexp,
        is_list: bool,
    ) -> savvy::Result<Sexp> {
        let v = if is_list {
            AlterValue::List(value.to_vec())
        } else if value.len() == 1 {
            AlterValue::Num(value.as_slice()[0])
        } else {
            return Err(savvy::Error::new("a scalar value must have length 1"));
        };
        let live = self.live_mut()?;
        outcome(engine::compute(|| live.alter(refdes, param, v)))
    }

    /// `list(ok, value, is_list)` or a failure list: `value` a double
    /// vector (length 0 when the parameter was never given).
    fn param(&self, refdes: &str, param: &str) -> savvy::Result<Sexp> {
        match self.live()?.param(refdes, param) {
            Ok(v) => {
                let (vals, is_list) = match v {
                    Some(AlterValue::Num(x)) => (vec![x], false),
                    Some(AlterValue::List(v)) => (v, true),
                    None => (Vec::new(), false),
                };
                let mut out = OwnedListSexp::new(3, true)?;
                out.set_name_and_value(0, "ok", logical(true)?)?;
                out.set_name_and_value(1, "value", OwnedRealSexp::try_from_slice(vals)?)?;
                out.set_name_and_value(2, "is_list", logical(is_list)?)?;
                Ok(out.into())
            }
            Err(f) => failure_list(&f),
        }
    }

    /// The parameter names `alter` accepts, or a failure list.
    fn alterable(&self, refdes: &str) -> savvy::Result<Sexp> {
        match self.live()?.alterable(refdes) {
            Ok(names) => strings(names),
            Err(f) => failure_list(&f),
        }
    }

    fn set_temp(&mut self, celsius: f64) -> savvy::Result<Sexp> {
        let live = self.live_mut()?;
        outcome(engine::compute(|| live.set_temp(celsius)))
    }

    fn temp(&self) -> savvy::Result<Sexp> {
        Ok(OwnedRealSexp::try_from_scalar(self.live()?.temp())?.into())
    }

    fn set_warm_start(&mut self, on: bool) -> savvy::Result<()> {
        self.live_mut()?.set_warm_start(on);
        Ok(())
    }

    fn warm_start(&self) -> savvy::Result<Sexp> {
        logical(self.live()?.warm_start())
    }

    /// `numeric(0)` clears it; a failure list when out of range.
    fn set_tmax_divisor(&mut self, d: RealSexp) -> savvy::Result<Sexp> {
        outcome(self.live_mut()?.set_tmax_divisor(divisor(&d)))
    }

    /// The divisor, `NaN` when none.
    fn tmax_divisor(&self) -> savvy::Result<Sexp> {
        let d = self.live()?.tmax_divisor().unwrap_or(f64::NAN);
        Ok(OwnedRealSexp::try_from_scalar(d)?.into())
    }

    /// `c(hits, misses)` as doubles.
    fn warm_stats(&self) -> savvy::Result<Sexp> {
        let (h, m) = self.live()?.warm_stats();
        Ok(OwnedRealSexp::try_from_slice([h as f64, m as f64])?.into())
    }

    fn title(&self) -> savvy::Result<Sexp> {
        string(self.live()?.title())
    }

    /// Re-run every analysis card; the list `ffi_run_deck` returns
    /// (measurements included).
    fn run(&mut self) -> savvy::Result<Sexp> {
        let live = self.live_mut()?;
        run_list(engine::compute(|| live.run()))
    }
}

/// Sweep a deck (issue #10): the deck, includes and options as in
/// `ffi_run_deck`; `params` the swept names, `values` the runs as a
/// column-major matrix (one row per run, one column per parameter),
/// `threads` 1 for the sequential path, 0 for one per core. Returns
/// `list(ok, title, params, runs, diagnostics, kind, message)`; each
/// run is `list(ok, plots, notes, measurements, fourier)` or
/// `list(ok = FALSE, kind, message)`.
/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
fn ffi_sweep_deck(
    deck: &str,
    is_path: bool,
    include_names: StringSexp,
    include_texts: StringSexp,
    opt_names: StringSexp,
    opt_values: ListSexp,
    tmax_divisor: RealSexp,
    random_seed: RealSexp,
    params: StringSexp,
    values: RealSexp,
    threads: i32,
) -> savvy::Result<Sexp> {
    let includes = includes_map(&include_names, &include_texts);
    let user = user_options(&opt_names, opt_values)?;
    let names: Vec<String> = params.iter().map(str::to_string).collect();
    let k = names.len();
    let flat = values.as_slice();
    if k == 0 || !flat.len().is_multiple_of(k) || threads < 0 {
        return Err(savvy::Error::new("bad sweep shape"));
    }
    let n = flat.len() / k;
    let rows: Vec<Vec<f64>> = (0..n)
        .map(|r| (0..k).map(|c| flat[c * n + r]).collect())
        .collect();
    let source = if is_path {
        Source::Path(Path::new(deck))
    } else {
        Source::Text {
            text: deck,
            includes: &includes,
        }
    };

    let tmax = divisor(&tmax_divisor);
    let result = {
        let seed = random_seed_of(&random_seed)?;
        engine::compute(|| {
            engine::sweep(source, &user, tmax, seed, &names, &rows, threads as usize)
        })
    };
    let mut out = OwnedListSexp::new(7, true)?;
    match result {
        Ok(r) => {
            out.set_name_and_value(0, "ok", logical(true)?)?;
            out.set_name_and_value(1, "title", string(&r.title)?)?;
            out.set_name_and_value(2, "params", strings(&r.params)?)?;
            let mut runs = OwnedListSexp::new(r.runs.len(), false)?;
            for (i, run) in r.runs.iter().enumerate() {
                let item = match run {
                    SweepRunOutput::Ok {
                        plots,
                        measures,
                        fourier,
                        notes,
                        seed,
                    } => {
                        let mut item = OwnedListSexp::new(6, true)?;
                        item.set_name_and_value(0, "ok", logical(true)?)?;
                        item.set_name_and_value(
                            1,
                            "plots",
                            plots_to_r(plots.iter().map(|(p, s)| (p, *s)))?,
                        )?;
                        item.set_name_and_value(2, "notes", strings(notes)?)?;
                        item.set_name_and_value(3, "measurements", meas_columns(measures)?)?;
                        item.set_name_and_value(4, "fourier", four_columns(fourier)?)?;
                        item.set_name_and_value(5, "seed", seed_sexp(*seed)?)?;
                        item
                    }
                    // Kind `pss` carries the shooting history too.
                    SweepRunOutput::Failed { kind, message, pss } => {
                        let mut item = OwnedListSexp::new(8, true)?;
                        item.set_name_and_value(0, "ok", logical(false)?)?;
                        item.set_name_and_value(1, "kind", string(kind)?)?;
                        item.set_name_and_value(2, "message", string(message)?)?;
                        item.set_name_and_value(3, "measurements", savvy::NullSexp)?;
                        item.set_name_and_value(4, "fourier", savvy::NullSexp)?;
                        set_pss_history(&mut item, 5, pss.as_ref())?;
                        item
                    }
                };
                runs.set_value(i, item)?;
            }
            out.set_name_and_value(3, "runs", runs)?;
            out.set_name_and_value(4, "diagnostics", diag_list(&r.diagnostics)?)?;
            out.set_name_and_value(5, "kind", savvy::NullSexp)?;
            out.set_name_and_value(6, "message", savvy::NullSexp)?;
        }
        Err(f) => {
            out.set_name_and_value(0, "ok", logical(false)?)?;
            out.set_name_and_value(1, "title", savvy::NullSexp)?;
            out.set_name_and_value(2, "params", savvy::NullSexp)?;
            out.set_name_and_value(3, "runs", savvy::NullSexp)?;
            out.set_name_and_value(4, "diagnostics", diag_list(&f.diagnostics)?)?;
            out.set_name_and_value(5, "kind", string(f.kind)?)?;
            out.set_name_and_value(6, "message", string(&f.message)?)?;
        }
    }
    Ok(out.into())
}

/// The option names `ffi_run_deck` accepts.
/// @noRd
#[savvy]
fn ffi_option_names() -> savvy::Result<Sexp> {
    strings(engine::OPTION_NAMES)
}

/// Read a rawfile: `list(plots, warnings)`. The 3f5 reader takes the
/// first vector of each plot as its scale; so do we.
/// @noRd
#[savvy]
fn ffi_read_raw(path: &str) -> savvy::Result<Sexp> {
    let raw = engine::read_raw(Path::new(path)).map_err(savvy::Error::new)?;
    let mut out = OwnedListSexp::new(2, true)?;
    out.set_name_and_value(
        0,
        "plots",
        plots_to_r(
            raw.plots
                .iter()
                .map(|p| (p, (!p.variables.is_empty()).then_some(0))),
        )?,
    )?;
    out.set_name_and_value(1, "warnings", strings(&raw.warnings)?)?;
    Ok(out.into())
}

fn field(l: &ListSexp, k: &str) -> savvy::Result<Sexp> {
    l.get(k)
        .ok_or_else(|| savvy::Error::new(format!("plot is missing `{k}`")))
}

fn field_strings(l: &ListSexp, k: &str) -> savvy::Result<Vec<String>> {
    let s = StringSexp::try_from(field(l, k)?)?;
    Ok(s.iter().map(str::to_string).collect())
}

fn field_string(l: &ListSexp, k: &str) -> savvy::Result<String> {
    Ok(field_strings(l, k)?.into_iter().next().unwrap_or_default())
}

fn field_columns(l: &ListSexp, k: &str) -> savvy::Result<Vec<Vec<f64>>> {
    let cols = ListSexp::try_from(field(l, k)?)?;
    cols.values_iter()
        .map(|c| Ok(RealSexp::try_from(c)?.to_vec()))
        .collect()
}

fn plot_from_r(l: &ListSexp) -> savvy::Result<Plot> {
    let names = field_strings(l, "var_names")?;
    let types = field_strings(l, "var_types")?;
    if names.len() != types.len() {
        return Err(savvy::Error::new(
            "var_names and var_types differ in length",
        ));
    }
    let re = field_columns(l, "re")?;
    let im_sexp = field(l, "im")?;
    let data = if im_sexp.is_null() {
        Data::Real(re)
    } else {
        let im = field_columns(l, "im")?;
        if im.len() != re.len() || im.iter().zip(&re).any(|(a, b)| a.len() != b.len()) {
            return Err(savvy::Error::new("re and im columns differ in shape"));
        }
        Data::Complex(
            re.iter()
                .zip(&im)
                .map(|(r, i)| {
                    r.iter()
                        .zip(i)
                        .map(|(&a, &b)| Complex64::new(a, b))
                        .collect()
                })
                .collect(),
        )
    };
    let dims = RealSexp::try_from(field(l, "dimensions")?)?;
    let dimensions = if dims.is_empty() {
        None
    } else {
        Some(
            dims.iter()
                .map(|&d| {
                    if d.is_finite() && d >= 0.0 && d.fract() == 0.0 {
                        Ok(d as usize)
                    } else {
                        Err(savvy::Error::new("dimensions must be whole numbers"))
                    }
                })
                .collect::<savvy::Result<Vec<_>>>()?,
        )
    };
    let padded = savvy::LogicalSexp::try_from(field(l, "padded")?)?
        .to_vec()
        .first()
        .copied()
        .unwrap_or(true);
    Ok(Plot {
        title: field_string(l, "title")?,
        date: field_string(l, "date")?,
        name: field_string(l, "plotname")?,
        padded,
        commands: field_strings(l, "commands")?,
        options: field_strings(l, "options")?,
        dimensions,
        variables: names
            .into_iter()
            .zip(types)
            .map(|(n, t)| Variable::new(n, VarType::from_name(&t)))
            .collect(),
        data,
    })
}

/// Write plots (each a list as `plot_to_r` makes) to a rawfile.
/// @noRd
#[savvy]
fn ffi_write_raw(path: &str, plots: ListSexp, binary: bool) -> savvy::Result<()> {
    let plots = plots
        .values_iter()
        .map(|p| plot_from_r(&ListSexp::try_from(p)?))
        .collect::<savvy::Result<Vec<_>>>()?;
    engine::write_raw(Path::new(path), plots, binary).map_err(savvy::Error::new)
}

// --- the figure path (issue #21) -----------------------------------

/// A column of optional strings (`NA` for `None`).
fn opt_strings<'a>(it: impl ExactSizeIterator<Item = Option<&'a str>>) -> savvy::Result<Sexp> {
    let mut v = OwnedStringSexp::new(it.len())?;
    for (i, s) in it.enumerate() {
        match s {
            Some(s) => v.set_elt(i, s)?,
            None => v.set_na(i)?,
        }
    }
    Ok(v.into())
}

/// A column of optional integers (`NA` for `None`).
fn opt_ints(it: impl ExactSizeIterator<Item = Option<i64>>) -> savvy::Result<Sexp> {
    let mut v = OwnedIntegerSexp::new(it.len())?;
    for (i, x) in it.enumerate() {
        match x {
            Some(x) => v[i] = x as i32,
            None => v.set_na(i)?,
        }
    }
    Ok(v.into())
}

fn reals(v: Vec<f64>) -> savvy::Result<Sexp> {
    Ok(OwnedRealSexp::try_from_slice(v)?.into())
}

/// Figure diagnostics as parallel columns (`R/pic.R` makes the tibble).
fn pic_diag_list(diags: &[pic::PicDiag]) -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(7, true)?;
    out.set_name_and_value(0, "severity", strings(diags.iter().map(|d| d.severity))?)?;
    out.set_name_and_value(1, "kind", strings(diags.iter().map(|d| d.kind))?)?;
    out.set_name_and_value(
        2,
        "message",
        strings(diags.iter().map(|d| d.message.as_str()))?,
    )?;
    out.set_name_and_value(
        3,
        "file",
        opt_strings(diags.iter().map(|d| d.file.as_deref()))?,
    )?;
    out.set_name_and_value(
        4,
        "line",
        opt_ints(diags.iter().map(|d| d.line.map(i64::from)))?,
    )?;
    out.set_name_and_value(
        5,
        "column",
        opt_ints(diags.iter().map(|d| d.column.map(i64::from)))?,
    )?;
    out.set_name_and_value(
        6,
        "end_column",
        opt_ints(diags.iter().map(|d| d.end_column.map(i64::from)))?,
    )?;
    Ok(out.into())
}

/// The overlay map as column lists: `elements` (one row per element),
/// `pins` and `params` (one row per pin / spelled parameter, keyed by
/// `refdes`), `nets` (`name` plus a list of shape numbers) and
/// `canvas`.
fn pic_map_list(map: &dune_pic::OverlayMap) -> savvy::Result<Sexp> {
    let els = &map.elements;
    let mut el = OwnedListSexp::new(10, true)?;
    el.set_name_and_value(0, "refdes", strings(els.iter().map(|e| e.refdes.as_str()))?)?;
    el.set_name_and_value(
        1,
        "shape_start",
        opt_ints(els.iter().map(|e| Some(e.shapes.start as i64)))?,
    )?;
    el.set_name_and_value(
        2,
        "shape_end",
        opt_ints(els.iter().map(|e| Some(e.shapes.end as i64)))?,
    )?;
    el.set_name_and_value(3, "ids", strings(els.iter().map(|e| e.ids()))?)?;
    el.set_name_and_value(
        4,
        "principal",
        opt_strings(els.iter().map(|e| e.principal.as_deref()))?,
    )?;
    el.set_name_and_value(
        5,
        "value",
        opt_strings(
            els.iter()
                .map(|e| e.value.as_ref().map(|v| v.text.as_str())),
        )?,
    )?;
    let span = |f: fn(&dune_pic::PicRange) -> u32| {
        opt_ints(
            els.iter()
                .map(move |e| e.value.as_ref().map(|v| i64::from(f(&v.span)))),
        )
    };
    el.set_name_and_value(6, "value_line", span(|r| r.line)?)?;
    el.set_name_and_value(7, "value_col", span(|r| r.col)?)?;
    el.set_name_and_value(8, "value_end_line", span(|r| r.end_line)?)?;
    el.set_name_and_value(9, "value_end_col", span(|r| r.end_col)?)?;

    let pins: Vec<(&str, &dune_pic::PinOverlay)> = els
        .iter()
        .flat_map(|e| e.pins.iter().map(move |p| (e.refdes.as_str(), p)))
        .collect();
    let mut pn = OwnedListSexp::new(5, true)?;
    pn.set_name_and_value(0, "refdes", strings(pins.iter().map(|(r, _)| *r))?)?;
    pn.set_name_and_value(
        1,
        "pin",
        strings(pins.iter().map(|(_, p)| p.name.as_str()))?,
    )?;
    pn.set_name_and_value(2, "net", strings(pins.iter().map(|(_, p)| p.net.as_str()))?)?;
    pn.set_name_and_value(3, "x", reals(pins.iter().map(|(_, p)| p.x).collect())?)?;
    pn.set_name_and_value(4, "y", reals(pins.iter().map(|(_, p)| p.y).collect())?)?;

    let params: Vec<(&str, &dune_pic::ParamSpanOverlay)> = els
        .iter()
        .flat_map(|e| e.params.iter().map(move |p| (e.refdes.as_str(), p)))
        .collect();
    let mut pa = OwnedListSexp::new(7, true)?;
    pa.set_name_and_value(0, "refdes", strings(params.iter().map(|(r, _)| *r))?)?;
    pa.set_name_and_value(
        1,
        "name",
        strings(params.iter().map(|(_, p)| p.name.as_str()))?,
    )?;
    pa.set_name_and_value(
        2,
        "text",
        strings(params.iter().map(|(_, p)| p.text.as_str()))?,
    )?;
    let pspan = |f: fn(&dune_pic::PicRange) -> u32| {
        opt_ints(params.iter().map(move |(_, p)| Some(i64::from(f(&p.span)))))
    };
    pa.set_name_and_value(3, "line", pspan(|r| r.line)?)?;
    pa.set_name_and_value(4, "col", pspan(|r| r.col)?)?;
    pa.set_name_and_value(5, "end_line", pspan(|r| r.end_line)?)?;
    pa.set_name_and_value(6, "end_col", pspan(|r| r.end_col)?)?;

    let mut shapes = OwnedListSexp::new(map.nets.len(), false)?;
    for (i, n) in map.nets.iter().enumerate() {
        let v: Vec<i32> = n.shapes.iter().map(|&s| s as i32).collect();
        let col: Sexp = if v.is_empty() {
            OwnedIntegerSexp::new(0)?.into()
        } else {
            OwnedIntegerSexp::try_from_slice(v)?.into()
        };
        shapes.set_value(i, col)?;
    }
    let mut nets = OwnedListSexp::new(2, true)?;
    nets.set_name_and_value(
        0,
        "name",
        strings(map.nets.iter().map(|n| n.name.as_str()))?,
    )?;
    nets.set_name_and_value(1, "shapes", shapes)?;

    let c = &map.canvas;
    let mut canvas = OwnedListSexp::new(4, true)?;
    canvas.set_name_and_value(0, "w", OwnedRealSexp::try_from_scalar(c.w)?)?;
    canvas.set_name_and_value(1, "h", OwnedRealSexp::try_from_scalar(c.h)?)?;
    canvas.set_name_and_value(2, "origin", reals(c.origin.to_vec())?)?;
    canvas.set_name_and_value(3, "rescale", OwnedRealSexp::try_from_scalar(c.rescale)?)?;

    let mut out = OwnedListSexp::new(5, true)?;
    out.set_name_and_value(0, "elements", el)?;
    out.set_name_and_value(1, "pins", pn)?;
    out.set_name_and_value(2, "params", pa)?;
    out.set_name_and_value(3, "nets", nets)?;
    out.set_name_and_value(4, "canvas", canvas)?;
    Ok(out.into())
}

/// `list(ok = FALSE, kind, message, diagnostics)` of a figure that gave
/// no netlist or no drawing.
fn pic_failure_list(f: &pic::PicFailure) -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(4, true)?;
    out.set_name_and_value(0, "ok", logical(false)?)?;
    out.set_name_and_value(1, "kind", string(f.kind)?)?;
    out.set_name_and_value(2, "message", string(&f.message)?)?;
    out.set_name_and_value(3, "diagnostics", pic_diag_list(&f.diagnostics)?)?;
    Ok(out.into())
}

/// The `m4` argument of the figure functions, from R: `None` when
/// `on` is false (the figure is pic).
fn m4_arg(
    on: bool,
    dirs: &StringSexp,
    inputs: &StringSexp,
    define_names: &StringSexp,
    define_values: &StringSexp,
) -> Option<pic::M4Arg> {
    on.then(|| pic::M4Arg {
        include_dirs: dirs.iter().map(str::to_string).collect(),
        inputs: inputs.iter().map(str::to_string).collect(),
        defines: define_names
            .iter()
            .zip(define_values.iter())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    })
}

/// Extract the netlist of a figure (`spice_pic()`): `src` is a path
/// when `is_path`, figure text otherwise (with its includes as
/// parallel name/text vectors); `snap` is `numeric(0)` for the
/// default; `m4` says the figure is m4 text, with m4's `-I`
/// directories, the files read before the figure and its `-D`
/// definitions as parallel name/value vectors. Returns `list(ok, netlist, source, diagnostics,
/// include_names, include_texts, map)` or `list(ok = FALSE, kind,
/// message, diagnostics)`.
/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
fn ffi_pic_extract(
    src: &str,
    is_path: bool,
    include_names: StringSexp,
    include_texts: StringSexp,
    snap: RealSexp,
    m4: bool,
    m4_dirs: StringSexp,
    m4_inputs: StringSexp,
    m4_define_names: StringSexp,
    m4_define_values: StringSexp,
) -> savvy::Result<Sexp> {
    let includes = includes_map(&include_names, &include_texts);
    let m4 = m4_arg(
        m4,
        &m4_dirs,
        &m4_inputs,
        &m4_define_names,
        &m4_define_values,
    );
    let source = if is_path {
        pic::PicSource::Path(Path::new(src))
    } else {
        pic::PicSource::Text {
            text: src,
            includes: &includes,
        }
    };
    match pic::extract(source, snap.as_slice().first().copied(), m4.as_ref()) {
        Ok(out) => {
            let mut l = OwnedListSexp::new(7, true)?;
            l.set_name_and_value(0, "ok", logical(true)?)?;
            l.set_name_and_value(1, "netlist", string(&out.netlist)?)?;
            l.set_name_and_value(2, "source", string(&out.source)?)?;
            l.set_name_and_value(3, "diagnostics", pic_diag_list(&out.diagnostics)?)?;
            l.set_name_and_value(4, "include_names", strings(out.includes.keys())?)?;
            l.set_name_and_value(5, "include_texts", strings(out.includes.values())?)?;
            l.set_name_and_value(6, "map", pic_map_list(&out.map)?)?;
            Ok(l.into())
        }
        Err(f) => pic_failure_list(&f),
    }
}

/// Render a figure to SVG (`spice_pic_svg()`): `src` as in
/// `ffi_pic_extract`, and the `m4` arguments too. Returns
/// `list(ok, svg)` or the failure list.
/// @noRd
#[savvy]
fn ffi_pic_svg(
    src: &str,
    is_path: bool,
    m4: bool,
    m4_dirs: StringSexp,
    m4_inputs: StringSexp,
    m4_define_names: StringSexp,
    m4_define_values: StringSexp,
) -> savvy::Result<Sexp> {
    let empty = BTreeMap::new();
    let m4 = m4_arg(
        m4,
        &m4_dirs,
        &m4_inputs,
        &m4_define_names,
        &m4_define_values,
    );
    let source = if is_path {
        pic::PicSource::Path(Path::new(src))
    } else {
        pic::PicSource::Text {
            text: src,
            includes: &empty,
        }
    };
    match pic::render(source, m4.as_ref()) {
        Ok(svg) => {
            let mut l = OwnedListSexp::new(2, true)?;
            l.set_name_and_value(0, "ok", logical(true)?)?;
            l.set_name_and_value(1, "svg", string(&svg)?)?;
            Ok(l.into())
        }
        Err(f) => pic_failure_list(&f),
    }
}

/// `.include` from a map (deck given as text).
struct MapFiles<'a>(&'a BTreeMap<String, String>);

impl dune_netlist::deck::IncludeLoader for MapFiles<'_> {
    fn load(&mut self, path: &Path, limit: u64) -> Result<String, String> {
        match self.0.get(path.to_string_lossy().as_ref()) {
            Some(text) if text.len() as u64 <= limit => Ok(text.clone()),
            Some(_) => Err(format!(
                "larger than the deck's remaining {limit}-byte budget"
            )),
            None => Err("not among the supplied includes".to_string()),
        }
    }
}

/// `list(line, text)` columns of drawing messages.
fn draw_notes(notes: &[(usize, String)]) -> savvy::Result<Sexp> {
    let mut out = OwnedListSexp::new(2, true)?;
    out.set_name_and_value(
        0,
        "line",
        opt_ints(notes.iter().map(|n| i64::try_from(n.0).ok()))?,
    )?;
    out.set_name_and_value(1, "text", strings(notes.iter().map(|n| n.1.as_str()))?)?;
    Ok(out.into())
}

/// Write a deck as a pic figure (`spice_draw()`): `deck` is a path
/// (`is_path`) or the text, with its includes as parallel vectors;
/// `columns` is 0 for the default. Returns `list(ok = TRUE, pic,
/// layout, subckts, warnings)` (`subckts` is `NA` without subcircuits)
/// or `list(ok = FALSE, kind, message, cards)`, kind `draw`, `io` or
/// `options`.
/// @noRd
#[savvy]
#[allow(clippy::too_many_arguments)]
fn ffi_draw(
    deck: &str,
    is_path: bool,
    include_names: StringSexp,
    include_texts: StringSexp,
    layout: &str,
    columns: i32,
    subckt_file: &str,
    verify: bool,
) -> savvy::Result<Sexp> {
    let fail = |kind: &str, message: &str, cards: &[(usize, String)]| -> savvy::Result<Sexp> {
        let mut out = OwnedListSexp::new(4, true)?;
        out.set_name_and_value(0, "ok", logical(false)?)?;
        out.set_name_and_value(1, "kind", string(kind)?)?;
        out.set_name_and_value(2, "message", string(message)?)?;
        out.set_name_and_value(3, "cards", draw_notes(cards)?)?;
        Ok(out.into())
    };
    let layout = match layout {
        "auto" => dune_draw::Layout::Auto,
        "wired" => dune_draw::Layout::Wired,
        "grid" => dune_draw::Layout::Grid,
        _ => return fail("options", "layout is not auto, wired or grid", &[]),
    };
    let text = if is_path {
        match std::fs::read_to_string(deck) {
            Ok(t) => t,
            Err(e) => return fail("io", &format!("{deck}: {e}"), &[]),
        }
    } else {
        deck.to_string()
    };
    let opts = dune_draw::Options {
        layout,
        columns: usize::try_from(columns).ok().filter(|n| *n > 0),
        subckt_file: subckt_file.to_string(),
    };
    let drawn = match dune_draw::draw(&text, &opts) {
        Ok(d) => d,
        Err(e) => {
            let cards: Vec<(usize, String)> = e
                .messages
                .iter()
                .map(|m| (m.line, m.text.clone()))
                .collect();
            return fail("draw", "the deck cannot be drawn", &cards);
        }
    };
    if verify {
        let includes = includes_map(&include_names, &include_texts);
        let checked = if is_path {
            dune_draw::verify(&text, Path::new(deck), &drawn, &opts)
        } else {
            dune_draw::verify_with(
                &text,
                Path::new("deck.cir"),
                &drawn,
                &opts,
                &mut MapFiles(&includes),
            )
        };
        if let Err(e) = checked {
            return fail("draw", &e.to_string(), &[]);
        }
    }
    let warnings: Vec<(usize, String)> = drawn
        .warnings
        .iter()
        .map(|m| (m.line, m.text.clone()))
        .collect();
    let mut out = OwnedListSexp::new(5, true)?;
    out.set_name_and_value(0, "ok", logical(true)?)?;
    out.set_name_and_value(1, "pic", string(&drawn.pic)?)?;
    out.set_name_and_value(
        2,
        "layout",
        string(match drawn.layout {
            dune_draw::Layout::Wired => "wired",
            _ => "grid",
        })?,
    )?;
    out.set_name_and_value(
        3,
        "subckts",
        opt_strings(std::iter::once(drawn.subckts.as_deref()))?,
    )?;
    out.set_name_and_value(4, "warnings", draw_notes(&warnings)?)?;
    Ok(out.into())
}

/// Whether this build typesets `$...$` figure labels (the `texlabels`
/// feature).
/// @noRd
#[savvy]
fn ffi_pic_texlabels() -> savvy::Result<Sexp> {
    logical(pic::TEXLABELS)
}
