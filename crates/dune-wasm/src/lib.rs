//! WebAssembly build of the Dune simulator (PLAN.md §4), the engine
//! behind the Studio's "Simulate" panel.
//!
//! The JS surface:
//!
//! * `simulate(netlist, opts?)` parses the deck with `dune-netlist`,
//!   builds it with [`Circuit::from_netlist`], runs every analysis card
//!   in deck order (exactly what `dune -b` runs) and returns the plots,
//!   with the deck's `.measure` results evaluated on them
//!   ([`MeasurementJson`]), as a JS object of shape [`RawfileJson`];
//! * `extract_pic(src, opts?)` extracts the SPICE deck of an rpic
//!   figure with [`dune_pic::extract`] (embedded prelude) and returns
//!   it with its diagnostics and overlay map ([`PicJson`]);
//! * `simulate_pic(src, opts?)` does both: extraction, then the deck
//!   through `simulate`'s pipeline ([`PicRunJson`]);
//! * `render_pic(src, opts?)` renders the figure to SVG with
//!   [`dune_pic::render_svg`] — the same rpic compile (prelude
//!   included) whose shape ids the overlay map refers to; it does not
//!   require `spice = 1`;
//! * `simulate_typed`/`simulate_pic_typed` are `simulate`/`simulate_pic`
//!   with each plot's `columns` as `Float64Array`s instead of JSON
//!   arrays (see [`simulate_typed`]);
//! * `prelude()` is the embedded pic prelude.
//!
//! Every run takes the engine overrides of [`SimOptions`] (issue #16):
//! `options`, `.options` keys applied after the deck's cards, and
//! `tmaxDivisor`, which divides each `.tran`'s maximum step
//! ([`Overrides`]); a `Session` swaps both between runs.
//!
//! On failure each throws a JS `Error` whose `message` is the
//! engine's, parser's or extractor's message, with `kind` and
//! `diagnostics` properties (and `pic`, for the pic entry points;
//! `iterations`/`residuals`/`period` for a `.pss` that did not
//! converge, kind `pss`) as in [`SimError`].
//!
//! Native builds (the `rlib`) expose the same paths as
//! [`simulate_json`]/[`run`], [`extract_pic_json`]/[`extract`],
//! [`simulate_pic_json`]/[`run_pic`] and [`render_pic_svg`], plus
//! [`run_data`]/[`run_pic_data`] and [`column_buffers`] behind the
//! typed variants, which is what the tests exercise.
//!
//! The deck and the figure are hostile input: nothing here panics on
//! malformed input (the parser's no-panic contract carries over; every
//! engine failure is an `Err`). A long-running deck, however, blocks
//! the calling thread until it finishes — call it from a Web Worker.

mod overrides;
mod schema;
mod session;

pub use schema::{
    CanvasJson, Columns, DiagnosticJson, DrawJson, DrawMessageJson, DrawOptionsJson,
    ElementOverlayJson, ExtractOptionsJson, FourierJson, MeasurementJson, NetOverlayJson,
    OverlayMapJson, ParamSpanJson, PicFront, PicJson, PicRunJson, PicSimOptions, PlotJson,
    PssFailureJson, PssJson, RawfileJson, RenderOptionsJson, ShapeRangeJson, SimError, SimOptions,
    SourceRangeJson, ValueSpanJson, VariableJson,
};

pub use overrides::Overrides;
pub use session::{JsSession, SimSession};

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use dune_core::{CardOutput, Circuit, FourParams, Options, Solution};
use dune_netlist::ir::RandomMode;
use dune_netlist::{IncludeLoader, Severity};
use dune_pic::{ExtractOptions, PicError};
use dune_raw::{Data, Plot};
use overrides::SeedChoice;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;

/// File name the deck is parsed under; `.include` paths resolve
/// relative to it (i.e. as given).
pub const DECK_NAME: &str = "deck.cir";

/// Run a deck and return the result as JSON text ([`RawfileJson`]).
/// `opts_json` is a [`SimOptions`] object, or `None` for defaults.
pub fn simulate_json(netlist: &str, opts_json: Option<&str>) -> Result<String, SimError> {
    let opts: SimOptions = parse_options(opts_json)?;
    let raw = run(netlist, &opts)?;
    serde_json::to_string(&raw).map_err(|e| SimError::new("analysis", e.to_string()))
}

/// Extract a figure's deck and return it as JSON text ([`PicJson`]).
/// `opts_json` is an [`ExtractOptionsJson`] object, or `None`.
pub fn extract_pic_json(src: &str, opts_json: Option<&str>) -> Result<String, SimError> {
    guarded(|| {
        let opts: ExtractOptionsJson = parse_options(opts_json)?;
        let pic = extract_with(src, opts.front())?;
        serde_json::to_string(&pic).map_err(|e| SimError::new("internal", e.to_string()))
    })
}

/// Extract a figure's deck and run it; JSON text ([`PicRunJson`]).
/// `opts_json` is a [`PicSimOptions`] object, or `None`.
pub fn simulate_pic_json(src: &str, opts_json: Option<&str>) -> Result<String, SimError> {
    guarded(|| {
        let opts: PicSimOptions = parse_options(opts_json)?;
        let out = run_pic(src, &opts)?;
        serde_json::to_string(&out).map_err(|e| SimError::new("internal", e.to_string()))
    })
}

/// Render a figure to SVG text with the embedded prelude
/// ([`dune_pic::render_svg`]): the drawing the overlay map of
/// [`extract`] indexes (`<g id="sN">`). `opts_json` is a
/// [`RenderOptionsJson`] object (`synclines`), or `None`.
///
/// Any figure rpic compiles renders — `spice = 1` is not required. A
/// figure rpic rejects is a `pic` error with one `compile` diagnostic,
/// as in [`extract`].
pub fn render_pic_svg(src: &str, opts_json: Option<&str>) -> Result<String, SimError> {
    guarded(|| {
        let opts: RenderOptionsJson = parse_options(opts_json)?;
        let eo = ExtractOptions {
            line_markers: opts.synclines,
            texlabels: opts.texlabels,
            ..Default::default()
        };
        math_init();
        dune_pic::render_svg(src, &eo).map_err(pic_error)
    })
}

/// Draw a deck as a pic figure and return it as JSON text
/// ([`DrawJson`]). `opts_json` is a [`DrawOptionsJson`] object, or
/// `None`.
///
/// A deck that cannot be drawn is an error of kind `draw` with one
/// diagnostic for each card that stands in the way; so is a figure that
/// does not read back as the deck (a bug of the drawing: please report).
pub fn draw_deck_json(deck: &str, opts_json: Option<&str>) -> Result<String, SimError> {
    guarded(|| {
        let o: DrawOptionsJson = parse_options(opts_json)?;
        let layout = match o.layout.as_deref() {
            None | Some("auto") => dune_draw::Layout::Auto,
            Some("wired") => dune_draw::Layout::Wired,
            Some("grid") => dune_draw::Layout::Grid,
            Some(other) => {
                return Err(SimError::new(
                    "options",
                    format!("bad options: layout `{other}` is not auto, wired or grid"),
                ));
            }
        };
        let defaults = dune_draw::Options::default();
        let opts = dune_draw::Options {
            layout,
            columns: o.columns,
            subckt_file: o.subckt_file.clone().unwrap_or(defaults.subckt_file),
        };
        let message = |m: &dune_draw::Message| DiagnosticJson {
            severity: "error".into(),
            kind: None,
            message: m.text.clone(),
            file: None,
            line: u32::try_from(m.line).ok(),
            column: None,
            end_column: None,
        };
        let drawn = dune_draw::draw(deck, &opts).map_err(|e| {
            let mut err = SimError::new("draw", "the deck cannot be drawn");
            err.diagnostics = e.messages.iter().map(message).collect();
            err
        })?;
        if o.verify {
            dune_draw::verify_with(
                deck,
                Path::new(DECK_NAME),
                &drawn,
                &opts,
                &mut MapLoader(&o.includes),
            )
            .map_err(|e| SimError::new("draw", e.to_string()))?;
        }
        let out = DrawJson {
            pic: drawn.pic,
            layout: match drawn.layout {
                dune_draw::Layout::Wired => "wired".into(),
                _ => "grid".into(),
            },
            subckts: drawn.subckts,
            subckt_file: opts.subckt_file,
            warnings: drawn
                .warnings
                .iter()
                .map(|m| DrawMessageJson {
                    line: u32::try_from(m.line).unwrap_or(0),
                    text: m.text.clone(),
                })
                .collect(),
        };
        serde_json::to_string(&out).map_err(|e| SimError::new("internal", e.to_string()))
    })
}

/// Whether this build typesets `$…$` labels (cargo feature
/// `texlabels`): without it the `texlabels` option draws them as
/// written.
#[wasm_bindgen]
pub fn has_math() -> bool {
    cfg!(feature = "texlabels")
}

/// Register rpic's math renderer (RaTeX) once; the first call wins.
fn math_init() {
    #[cfg(feature = "texlabels")]
    rpic_core::set_math_renderer(rpic_render::math::render_math);
}

/// Parse an `opts` object (`None` = defaults) into `T`.
fn parse_options<T: DeserializeOwned + Default>(opts_json: Option<&str>) -> Result<T, SimError> {
    let Some(s) = opts_json else {
        return Ok(T::default());
    };
    let bad = |e: serde_json::Error| SimError::new("options", format!("bad options: {e}"));
    // An object only: serde would also accept a JSON array as a
    // (positional) struct.
    let v: serde_json::Value = serde_json::from_str(s).map_err(bad)?;
    if !v.is_object() {
        return Err(SimError::new("options", "bad options: expected an object"));
    }
    serde_json::from_value::<T>(v).map_err(bad)
}

/// Run `f`, turning a panic into an `internal` error. Effective on
/// native builds; wasm32 aborts on panic (the instance traps).
fn guarded<T>(f: impl FnOnce() -> Result<T, SimError>) -> Result<T, SimError> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        let what = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".into());
        Err(SimError::new(
            "internal",
            format!("internal error (please report): {what}"),
        ))
    })
}

/// Extract the deck of a pic figure with the embedded prelude.
///
/// `snap` (pic inches) must be positive and finite when given. A
/// figure rpic rejects, or one not marked `spice = 1`, is a `pic`
/// error; extraction diagnostics, errors included, come back in the
/// [`PicJson`].
pub fn extract(src: &str, snap: Option<f64>) -> Result<PicJson, SimError> {
    extract_with(
        src,
        PicFront {
            snap,
            ..Default::default()
        },
    )
}

/// [`extract`] for a figure that may be the output of `m4 -s`
/// ([`PicFront::synclines`]): positions in the result are then
/// positions of what m4 read.
pub fn extract_with(src: &str, front: PicFront<'_>) -> Result<PicJson, SimError> {
    let mut opts = ExtractOptions {
        line_markers: front.synclines,
        origin: front.origin,
        texlabels: front.texlabels,
        ..Default::default()
    };
    math_init();
    if let Some(snap) = front.snap {
        if !(snap.is_finite() && snap > 0.0) {
            return Err(SimError::new(
                "options",
                format!("bad options: snap must be a positive finite number, got {snap}"),
            ));
        }
        opts.snap = snap;
    }
    let ex = dune_pic::extract(src, &opts).map_err(pic_error)?;
    Ok(PicJson {
        netlist: ex.netlist,
        diagnostics: ex
            .diagnostics
            .iter()
            .map(DiagnosticJson::from_pic)
            .collect(),
        map: OverlayMapJson::from(&ex.map),
    })
}

/// A figure that produced no deck (or no drawing): a `pic` error with
/// one `compile` or `not-marked` diagnostic.
fn pic_error(e: PicError) -> SimError {
    let (kind, span) = match &e {
        PicError::Compile { span, .. } => ("compile", span.as_ref()),
        PicError::NotMarked => ("not-marked", None),
    };
    let message = match &e {
        PicError::Compile { message, .. } => message.clone(),
        PicError::NotMarked => e.to_string(),
    };
    let shown = match span {
        Some(s) => format!("{s}: {message}"),
        None => message.clone(),
    };
    SimError {
        kind: "pic".into(),
        message: shown,
        diagnostics: vec![DiagnosticJson::pic_located("error", kind, message, span)],
        pic: None,
        pss: None,
    }
}

/// Extract a figure's deck and run every analysis in it.
///
/// Extraction errors (any diagnostic of severity error) stop here with
/// a `pic` error; otherwise the deck goes through [`run`] and any
/// failure there carries the extraction in [`SimError::pic`].
pub fn run_pic(src: &str, opts: &PicSimOptions) -> Result<PicRunJson, SimError> {
    let (data, pic) = run_pic_data(src, opts)?;
    Ok(PicRunJson {
        raw: data.to_json(),
        pic,
    })
}

/// [`run_pic`] with the plots kept in engine form ([`RunData`]).
pub fn run_pic_data(src: &str, opts: &PicSimOptions) -> Result<(RunData, PicJson), SimError> {
    opts.overrides().check()?;
    let pic = extract_runnable(src, opts.front())?;
    match run_includes(&pic.netlist, &opts.includes, &opts.overrides()) {
        Ok(data) => Ok((data, pic)),
        Err(mut e) => {
            e.pic = Some(Box::new(pic));
            Err(e)
        }
    }
}

/// [`extract`], with extraction errors (any diagnostic of severity
/// error) turned into a `pic` error carrying the extraction.
pub(crate) fn extract_runnable(src: &str, front: PicFront<'_>) -> Result<PicJson, SimError> {
    let pic = extract_with(src, front)?;
    // dune_pic diagnostics map 1:1, so the severity string decides.
    let first_error = pic
        .diagnostics
        .iter()
        .find(|d| d.severity == "error")
        .map(|d| match d.line {
            Some(line) => format!("{}:{}: {}", line, d.column.unwrap_or(1), d.message),
            None => d.message.clone(),
        });
    if let Some(message) = first_error {
        return Err(SimError {
            kind: "pic".into(),
            message,
            diagnostics: pic.diagnostics.clone(),
            pic: Some(Box::new(pic)),
            pss: None,
        });
    }
    Ok(pic)
}

/// `.include` from the in-memory map of [`SimOptions::includes`], and
/// dune's own `libspice.sub` where the map has no file of that name.
struct MapLoader<'a>(&'a BTreeMap<String, String>);

impl IncludeLoader for MapLoader<'_> {
    fn load(&mut self, path: &Path, limit: u64) -> Result<String, String> {
        let key = path.to_string_lossy();
        let text = match self.0.get(key.as_ref()) {
            Some(text) => text.as_str(),
            None if path.file_name().is_some_and(|n| n == "libspice.sub") => dune_pic::LIBSPICE_SUB,
            None => return Err("not among the supplied includes".to_string()),
        };
        if text.len() as u64 > limit {
            return Err(format!(
                "larger than the deck's remaining {limit}-byte budget"
            ));
        }
        Ok(text.to_string())
    }
}

/// Parse, elaborate and run every analysis of `netlist`.
///
/// Each card runs through [`Circuit::run_card`], the dispatch
/// `dune-cli` shares through [`Circuit::run`] (same plot order, title
/// and empty date as its rawfile); a `.pss` card's result also fills
/// [`RawfileJson::pss`].
pub fn run(netlist: &str, opts: &SimOptions) -> Result<RawfileJson, SimError> {
    Ok(run_data(netlist, opts)?.to_json())
}

/// [`run`] with the plots kept in engine form ([`RunData`]).
pub fn run_data(netlist: &str, opts: &SimOptions) -> Result<RunData, SimError> {
    let overrides = opts.overrides();
    overrides.check()?;
    run_includes(netlist, &opts.includes, &overrides)
}

/// The outcome of a run before its plots become JSON: what the typed
/// entry points read their columns from.
#[derive(Clone, Debug)]
pub struct RunData {
    /// One per analysis result, in deck order (as [`RawfileJson::plots`]).
    pub plots: Vec<Plot>,
    /// The deck's `.measure` results (as [`RawfileJson::measurements`]).
    pub measurements: Vec<MeasurementJson>,
    /// The deck's `.four` results (as [`RawfileJson::fourier`]).
    pub fourier: Vec<FourierJson>,
    pub notes: Vec<String>,
    pub diagnostics: Vec<DiagnosticJson>,
    /// One per `.pss` card (as [`RawfileJson::pss`]).
    pub pss: Vec<PssJson>,
    /// The seed the run was drawn with (as [`RawfileJson::seed`]).
    pub seed: Option<u64>,
}

impl RunData {
    /// The full JSON result (what `simulate` returns).
    pub fn to_json(&self) -> RawfileJson {
        RawfileJson {
            plots: self.plots.iter().map(PlotJson::from).collect(),
            measurements: self.measurements.clone(),
            fourier: self.fourier.clone(),
            notes: self.notes.clone(),
            diagnostics: self.diagnostics.clone(),
            pss: self.pss.clone(),
            seed: self.seed,
            random_mode: random_mode(self.seed).into(),
        }
    }

    /// The JSON result without data: every plot's `columns` is an empty
    /// array (metadata only; `npoints` still counts the points).
    pub fn header_json(&self) -> RawfileJson {
        RawfileJson {
            plots: self.plots.iter().map(PlotJson::header).collect(),
            measurements: self.measurements.clone(),
            fourier: self.fourier.clone(),
            notes: self.notes.clone(),
            diagnostics: self.diagnostics.clone(),
            pss: self.pss.clone(),
            seed: self.seed,
            random_mode: random_mode(self.seed).into(),
        }
    }
}

/// A plot's data as flat `f64` buffers, one per variable in
/// `variables` order: the column itself in a real plot (borrowed), the
/// interleaved `re, im, re, im, …` (length `2·npoints`) in a complex
/// one. Non-finite values stay as they are (NaN, ±inf).
pub fn column_buffers(p: &Plot) -> Vec<Cow<'_, [f64]>> {
    match &p.data {
        Data::Real(cols) => cols.iter().map(|c| Cow::Borrowed(c.as_slice())).collect(),
        Data::Complex(cols) => cols
            .iter()
            .map(|c| Cow::Owned(c.iter().flat_map(|z| [z.re, z.im]).collect()))
            .collect(),
    }
}

fn run_includes(
    netlist: &str,
    includes: &BTreeMap<String, String>,
    overrides: &Overrides,
) -> Result<RunData, SimError> {
    let mut prepared = prepare(netlist, includes, overrides.seed_choice())?;
    let (options, override_diags) = overrides.apply(&prepared.options);
    prepared.override_diagnostics = override_diags;
    let mut out = Outcome::new(prepared.notes.clone());
    for analysis in &prepared.analyses {
        let card = prepared.circuit.run_card(analysis, &options);
        out.push(card.map_err(SimError::analysis)?);
    }
    Ok(prepared.finish(out))
}

/// The cards of a run so far, in deck order.
pub(crate) struct Outcome {
    solutions: Vec<Solution>,
    notes: Vec<String>,
    pss: Vec<PssJson>,
}

impl Outcome {
    /// An empty run whose notes start with `notes` (the elaboration's).
    pub fn new(notes: Vec<String>) -> Self {
        Outcome {
            solutions: Vec::new(),
            notes,
            pss: Vec::new(),
        }
    }

    /// Add one card's output ([`Circuit::run_card`]): a `.pss` keeps
    /// its period, `t0` and history for [`RawfileJson::pss`].
    pub fn push(&mut self, card: CardOutput) {
        match card {
            CardOutput::Plots { plots, notes } => {
                self.notes.extend(notes);
                self.solutions.extend(plots);
            }
            CardOutput::Pss(pss) => {
                self.pss.push(PssJson::new(&pss, self.solutions.len()));
                self.notes.extend(pss.notes);
                self.solutions.push(pss.time);
                self.solutions.push(pss.spectrum);
            }
        }
    }
}

/// A deck parsed and elaborated, ready to run: what a fresh run and a
/// [`session::SimSession`] share up to the first analysis.
pub(crate) struct Prepared {
    pub circuit: Circuit,
    /// The deck's options (its `.options` cards; no overrides).
    pub options: Options,
    pub analyses: Vec<dune_netlist::ir::Analysis>,
    /// The deck's `.measure` cards, evaluated on every run.
    pub measures: Vec<dune_netlist::ir::Measure>,
    /// The deck's output cards (its `.four` cards are evaluated on
    /// every run) and the `.options` variables they read.
    pub outputs: Vec<dune_netlist::ir::Output>,
    pub four: FourParams,
    pub title: String,
    /// Elaboration notes (each run's result starts with them).
    pub notes: Vec<String>,
    /// Parser and `.options` warnings.
    pub diagnostics: Vec<DiagnosticJson>,
    /// Warnings of the run's `SimOptions.options` (after the deck's).
    pub override_diagnostics: Vec<DiagnosticJson>,
    /// The seed the deck was drawn with (`None`: nominal).
    pub seed: Option<u64>,
    /// Whether the deck calls a random function.
    pub random: bool,
}

impl Prepared {
    /// A run's [`RunData`] from its plots and notes (the elaboration
    /// notes first), with the deck's `.measure` and `.four` cards
    /// evaluated on it.
    pub fn finish(&self, out: Outcome) -> RunData {
        let Outcome {
            solutions,
            mut notes,
            pss,
        } = out;
        if solutions.is_empty() {
            notes.push("no analyses in the deck; nothing to do".into());
        }
        let measurements = dune_core::measure::measure_all(&self.measures, &solutions)
            .iter()
            .map(|o| MeasurementJson::from_outcome(&self.measures[o.card], o.plot, &o.result))
            .collect();
        // `card` numbers the `.four` cards alone, in deck order.
        let ordinal: Vec<usize> = self
            .outputs
            .iter()
            .scan(0usize, |n, o| {
                let i = *n;
                if matches!(o.kind, dune_netlist::ir::OutputKind::Four { .. }) {
                    *n += 1;
                }
                Some(i)
            })
            .collect();
        let fourier = dune_core::four_all(&self.outputs, &solutions, &self.four)
            .iter()
            .flat_map(|o| FourierJson::rows(ordinal[o.card], &o.var, &o.result))
            .collect();
        RunData {
            measurements,
            fourier,
            plots: solutions
                .iter()
                .map(|s| s.to_plot(&self.title, ""))
                .collect(),
            notes,
            diagnostics: self
                .diagnostics
                .iter()
                .chain(&self.override_diagnostics)
                .cloned()
                .collect(),
            pss,
            seed: self.seed,
        }
    }
}

/// `"seeded"` or `"nominal"` ([`RawfileJson::random_mode`]).
fn random_mode(seed: Option<u64>) -> &'static str {
    if seed.is_some() { "seeded" } else { "nominal" }
}

/// Parse and elaborate `netlist` (`.include` from `includes`), its
/// random functions drawn from `seed` (the `seed` entry of
/// `SimOptions.options`; D-0075): an integer seed is `.options seed=N`
/// written in the deck; `"random"` — or, without a `seed` entry, the
/// deck's own `.options seed=random` — draws from [`fresh_seed`].
pub(crate) fn prepare(
    netlist: &str,
    includes: &BTreeMap<String, String>,
    seed: Option<SeedChoice>,
) -> Result<Prepared, SimError> {
    let mut parsed = dune_netlist::parse_with_loader(
        Path::new(DECK_NAME),
        netlist.to_string(),
        &mut MapLoader(includes),
    );
    let render = |diags: &[dune_netlist::Diagnostic], sources: &dune_netlist::SourceMap| {
        diags
            .iter()
            .map(|d| DiagnosticJson::from_diag(d, sources))
            .collect::<Vec<_>>()
    };
    if let Some(first) = parsed.diags.iter().find(|d| d.severity == Severity::Error) {
        return Err(SimError {
            kind: "parse".into(),
            message: first.render(&parsed.sources),
            diagnostics: render(&parsed.diags, &parsed.sources),
            pic: None,
            pss: None,
        });
    }
    let wanted = match seed {
        Some(SeedChoice::Seed(s)) => Some((s, false)),
        Some(SeedChoice::Random) => Some((fresh_seed(), true)),
        None if parsed.netlist.random_mode() == RandomMode::SeedRequested => {
            Some((fresh_seed(), true))
        }
        None => None,
    };
    // With a seed from the caller, the parser's request for one and
    // its note that random functions stay nominal are moot (the CLI
    // drops the same two).
    let kept: Vec<dune_netlist::Diagnostic> = parsed
        .diags
        .iter()
        .filter(|d| {
            wanted.is_none()
                || !(d.message.starts_with("`.options seed=random`")
                    || d.message.starts_with("random functions (agauss"))
        })
        .cloned()
        .collect();
    let mut diagnostics = render(&kept, &parsed.sources);
    let mut seed_note = None;
    if let Some((s, picked)) = wanted {
        // The deck drawn with the seed; its options carry `seed=N` for
        // the transient noise. The new evaluation's warnings repeat
        // the parse's, so only its errors are kept.
        let (nl, d) = parsed.netlist.with_seed(s);
        if let Some(first) = d.iter().find(|d| d.severity == Severity::Error) {
            diagnostics.extend(render(&d, &parsed.sources));
            return Err(SimError {
                kind: "parse".into(),
                message: first.render(&parsed.sources),
                diagnostics,
                pic: None,
                pss: None,
            });
        }
        parsed.netlist = nl;
        seed_note = picked.then(|| {
            format!(
                "seed \"random\": random functions drawn with seed {s} \
                 (options: {{ seed: {s} }} repeats this run)"
            )
        });
    }
    let netlist = &parsed.netlist;

    let (circuit, elab_notes) =
        Circuit::from_netlist(netlist).map_err(|e| SimError::new("elaborate", e.to_string()))?;
    let notes = seed_note.into_iter().chain(elab_notes).collect();
    let mut opt_diags = Vec::new();
    let mut options = Options::default();
    options.apply(&netlist.options, &mut opt_diags);
    let four = FourParams::from_options(&netlist.options, &mut opt_diags);
    diagnostics.extend(render(&opt_diags, &parsed.sources));
    Ok(Prepared {
        circuit,
        options,
        analyses: netlist.analyses.clone(),
        measures: netlist.measures.clone(),
        outputs: netlist.outputs.clone(),
        four,
        title: netlist.title.clone(),
        notes,
        diagnostics,
        override_diagnostics: Vec::new(),
        seed: match netlist.random_mode() {
            RandomMode::Seeded(s) => Some(s),
            _ => None,
        },
        random: netlist.uses_random(),
    })
}

/// A fresh seed in `1..=SEED_MAX` for `seed: "random"`.
///
/// In the browser and in Node ≥ 19, from Web Crypto
/// (`globalThis.crypto.getRandomValues`); where that global is missing
/// (older Node), from `Math.random()`, 16 bits at a time. Native
/// builds (the tests) mix the clock, the process id and a counter, as
/// the dune CLI does.
pub(crate) fn fresh_seed() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_seed()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut z = nanos
            ^ (u64::from(std::process::id()) << 32)
            ^ COUNT.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z & dune_core::SEED_MAX).max(1)
    }
}

#[cfg(target_arch = "wasm32")]
fn js_seed() -> u64 {
    use wasm_bindgen::JsCast;
    let crypto = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("crypto"))
        .ok()
        .filter(|c| c.is_object());
    if let Some(crypto) = crypto {
        let get = js_sys::Reflect::get(&crypto, &JsValue::from_str("getRandomValues")).ok();
        if let Some(f) = get.as_ref().and_then(|f| f.dyn_ref::<js_sys::Function>()) {
            let buf = js_sys::Uint32Array::new_with_length(1);
            if f.call1(&crypto, &buf).is_ok() {
                return u64::from(buf.get_index(0)).max(1);
            }
        }
    }
    let half = || (js_sys::Math::random() * 65536.0) as u64 & 0xFFFF;
    ((half() << 16) | half()).max(1)
}

/// `simulate(netlist, opts?)` — run a SPICE3 deck.
///
/// `opts` is `undefined`/`null` or a [`SimOptions`] object. Returns a
/// plain JS object of shape [`RawfileJson`]; throws an `Error` with
/// `kind` and `diagnostics` properties ([`SimError`]) on failure.
#[wasm_bindgen]
pub fn simulate(netlist: &str, opts: JsValue) -> Result<JsValue, JsValue> {
    #[cfg(feature = "console-panic")]
    console_error_panic_hook::set_once();
    let opts_json = opts_text(&opts)?;
    let out = simulate_json(netlist, opts_json.as_deref()).map_err(|e| js_error(&e))?;
    js_sys::JSON::parse(&out)
}

/// `prelude()` — the pic prelude dune-pic compiles ahead of the figure.
///
/// Kept for embedders that render with their own rpic: the SVG must
/// come from the figure compiled with this text as a named prelude
/// (`preludes: [{ name: "spice.pic", text: prelude() }]`, rpic's circuits
/// library on) for the overlay's `sN` shape ids to line up with the map.
/// Do not put it in front of the source as text: since rpic 0.20 nothing
/// ahead of a source's `.PS` is read. `render_pic` does all of this with
/// dune's own rpic and supersedes it.
#[wasm_bindgen]
pub fn prelude() -> String {
    dune_pic::PRELUDE.to_string()
}

/// `libspice.m4`: the m4 file a Circuit_macros figure includes to say
/// which of its elements are SPICE elements. m4 is not in this module:
/// the embedder gives this text to its m4 as the file `libspice.m4`.
#[wasm_bindgen]
pub fn libspice_m4() -> String {
    dune_pic::m4::LIBSPICE_M4.to_string()
}

/// `libspice.sub`: the subcircuits (thyristor, Darlington pair, IGBT,
/// crystal, potentiometer, relay) a figure reads with `.include
/// libspice.sub`. A deck finds it by that name without being given it;
/// a file of that name among the `includes` takes its place.
#[wasm_bindgen]
pub fn libspice_sub() -> String {
    dune_pic::LIBSPICE_SUB.to_string()
}

/// `draw_deck(deck, opts?)` — a SPICE deck written as a pic figure that
/// [`extract_pic`] reads back as the same circuit.
///
/// `opts` is `undefined`/`null` or a [`DrawOptionsJson`] object. Returns
/// a plain JS object of shape [`DrawJson`] (`{ pic, layout, subckts,
/// subcktFile, warnings }`). Throws an `Error` of kind `draw` when the
/// deck cannot be drawn (its `diagnostics` name the cards), or
/// `options`.
#[wasm_bindgen]
pub fn draw_deck(deck: &str, opts: JsValue) -> Result<JsValue, JsValue> {
    #[cfg(feature = "console-panic")]
    console_error_panic_hook::set_once();
    let opts_json = opts_text(&opts)?;
    let out = draw_deck_json(deck, opts_json.as_deref()).map_err(|e| js_error(&e))?;
    js_sys::JSON::parse(&out)
}

/// `extract_pic(src, opts?)` — the SPICE deck of an rpic figure.
///
/// `opts` is `undefined`/`null` or an [`ExtractOptionsJson`] object
/// (`{ snap }`). Returns a plain JS object of shape [`PicJson`]
/// (`{ netlist, diagnostics, map }`); extraction diagnostics, errors
/// included, are in the result. Throws an `Error` of kind `pic` when
/// there is no deck at all (rpic rejected the figure, or it is not
/// marked `spice = 1`), or `options`.
#[wasm_bindgen]
pub fn extract_pic(src: &str, opts: JsValue) -> Result<JsValue, JsValue> {
    #[cfg(feature = "console-panic")]
    console_error_panic_hook::set_once();
    let opts_json = opts_text(&opts)?;
    let out = extract_pic_json(src, opts_json.as_deref()).map_err(|e| js_error(&e))?;
    js_sys::JSON::parse(&out)
}

/// `render_pic(src, opts?)` — the SVG of an rpic figure.
///
/// Compiles `prelude + src` with dune's own rpic (circuits library on)
/// — the very compile [`extract_pic`]'s overlay map indexes, so its
/// `<g id="sN">` groups line up with the map whatever rpic version the
/// embedder has. Does not require `spice = 1`; the figure's `.`-lines
/// (SPICE directives) draw nothing. `opts` is `undefined`/`null` or
/// `{ synclines?, texlabels? }` ([`RenderOptionsJson`]). Throws an `Error` of kind `pic` (one
/// `compile` diagnostic) when rpic rejects the figure, or `options`.
#[wasm_bindgen]
pub fn render_pic(src: &str, opts: JsValue) -> Result<String, JsValue> {
    #[cfg(feature = "console-panic")]
    console_error_panic_hook::set_once();
    let opts_json = opts_text(&opts)?;
    render_pic_svg(src, opts_json.as_deref()).map_err(|e| js_error(&e))
}

/// `simulate_pic(src, opts?)` — extract an rpic figure's deck and run
/// it.
///
/// `opts` is `undefined`/`null` or a [`PicSimOptions`] object
/// (`{ snap, includes }`). Returns a plain JS object of shape
/// [`PicRunJson`]: `simulate`'s result plus the extraction under
/// `pic`. Throws as `extract_pic` does, also with kind `pic` when the
/// extraction has errors, and as `simulate` does for the deck; the
/// thrown error then carries the extraction as its `pic` property.
#[wasm_bindgen]
pub fn simulate_pic(src: &str, opts: JsValue) -> Result<JsValue, JsValue> {
    #[cfg(feature = "console-panic")]
    console_error_panic_hook::set_once();
    let opts_json = opts_text(&opts)?;
    let out = simulate_pic_json(src, opts_json.as_deref()).map_err(|e| js_error(&e))?;
    js_sys::JSON::parse(&out)
}

/// `simulate_typed(netlist, opts?)` — `simulate` with typed-array
/// columns.
///
/// Same arguments, errors and result object as `simulate`, except that
/// each plot's `columns` is a JS `Array` of `Float64Array`s, one per
/// variable: the values themselves in a `real` plot (`npoints` long),
/// interleaved `re, im, re, im, …` in a `complex` one (`2·npoints`
/// long). NaN and ±inf stay as they are (the JSON variant writes
/// `null`).
///
/// Each array is a **copy** into a JS-owned `ArrayBuffer` (one per
/// column), not a view of wasm memory — a view would be detached by
/// the next memory growth. They survive the instance, are
/// structured-cloneable and can be listed as transferables in
/// `postMessage`, which moves them without copying.
#[wasm_bindgen]
pub fn simulate_typed(netlist: &str, opts: JsValue) -> Result<JsValue, JsValue> {
    #[cfg(feature = "console-panic")]
    console_error_panic_hook::set_once();
    let opts_json = opts_text(&opts)?;
    let data = parse_options::<SimOptions>(opts_json.as_deref())
        .and_then(|o| run_data(netlist, &o))
        .map_err(|e| js_error(&e))?;
    let header = serde_json::to_string(&data.header_json())
        .map_err(|e| js_error(&SimError::new("internal", e.to_string())))?;
    typed_result(&header, &data.plots)
}

/// `simulate_pic_typed(src, opts?)` — `simulate_pic` with the plots'
/// `columns` as `Float64Array`s, as in [`simulate_typed`] (`pic` is
/// unchanged).
#[wasm_bindgen]
pub fn simulate_pic_typed(src: &str, opts: JsValue) -> Result<JsValue, JsValue> {
    #[cfg(feature = "console-panic")]
    console_error_panic_hook::set_once();
    let opts_json = opts_text(&opts)?;
    let (data, pic) = guarded(|| {
        let opts: PicSimOptions = parse_options(opts_json.as_deref())?;
        run_pic_data(src, &opts)
    })
    .map_err(|e| js_error(&e))?;
    let header = serde_json::to_string(&PicRunJson {
        raw: data.header_json(),
        pic,
    })
    .map_err(|e| js_error(&SimError::new("internal", e.to_string())))?;
    typed_result(&header, &data.plots)
}

/// Parse the data-less JSON `header` and fill each plot's `columns`
/// with the typed arrays of the matching engine plot.
fn typed_result(header: &str, plots: &[Plot]) -> Result<JsValue, JsValue> {
    let obj = js_sys::JSON::parse(header)?;
    let js_plots: js_sys::Array = js_sys::Reflect::get(&obj, &"plots".into())?.unchecked_into();
    let key: JsValue = "columns".into();
    for (i, p) in plots.iter().enumerate() {
        let cols = js_sys::Array::new();
        for buf in column_buffers(p) {
            // `From<&[f64]>` copies into a fresh JS-owned buffer.
            cols.push(&js_sys::Float64Array::from(buf.as_ref()));
        }
        js_sys::Reflect::set(&js_plots.get(i as u32), &key, &cols)?;
    }
    Ok(obj)
}

/// `opts` as JSON text; `None` for `undefined`/`null`.
fn opts_text(opts: &JsValue) -> Result<Option<String>, JsValue> {
    if opts.is_undefined() || opts.is_null() {
        return Ok(None);
    }
    let s = js_sys::JSON::stringify(opts)
        .map_err(|_| js_error(&SimError::new("options", "opts is not JSON-serializable")))?;
    Ok(Some(String::from(s)))
}

/// Serde value → JS value, through JSON text.
fn to_js<T: serde::Serialize>(v: &T) -> Option<JsValue> {
    serde_json::to_string(v)
        .ok()
        .and_then(|s| js_sys::JSON::parse(&s).ok())
}

/// A JS `Error` carrying `kind`, `diagnostics` and, when present, `pic`
/// and (kind `pss`) `iterations`, `residuals`, `period`.
fn js_error(e: &SimError) -> JsValue {
    let err = js_sys::Error::new(&e.message);
    let _ = js_sys::Reflect::set(&err, &"kind".into(), &e.kind.as_str().into());
    let diags = to_js(&e.diagnostics).unwrap_or_else(|| js_sys::Array::new().into());
    let _ = js_sys::Reflect::set(&err, &"diagnostics".into(), &diags);
    if let Some(pic) = e.pic.as_deref().and_then(to_js) {
        let _ = js_sys::Reflect::set(&err, &"pic".into(), &pic);
    }
    if let Some(p) = &e.pss {
        let _ = js_sys::Reflect::set(&err, &"iterations".into(), &(p.iterations as f64).into());
        let residuals = to_js(&p.residuals).unwrap_or_else(|| js_sys::Array::new().into());
        let _ = js_sys::Reflect::set(&err, &"residuals".into(), &residuals);
        let period = p.period.map_or(JsValue::NULL, JsValue::from);
        let _ = js_sys::Reflect::set(&err, &"period".into(), &period);
    }
    err.into()
}

#[cfg(test)]
mod tests;
