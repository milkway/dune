//! The `dune` batch-mode simulator, flag-compatible with `spice3 -b`:
//! `dune -b input.cir [-r output.raw]`. With `-r` the results go to
//! a binary SPICE3 rawfile and `.print` cards are skipped, like the
//! 3f5; without it, `.print` cards render in the spice3 column
//! format (`print.rs`). Every analysis card runs through
//! `Circuit::run`, the dispatch the oracle and the wasm build share.
//! `.measure` cards print their results in ngspice's format
//! (`measure.rs`) after the analyses, in both modes — unlike
//! `ngspice -b -r`, which refuses measurements next to a rawfile;
//! a measurement never changes what is simulated or written.
//! `.four` cards print ngspice's Fourier tables (`four.rs`) in deck
//! order among the `.print` output, and — like `.measure`, unlike
//! `ngspice -b -r` ("ignored since rawfile was produced") — also in
//! rawfile mode, after the measurements.
//! `dune pic FIGURE.pic` extracts the netlist of an rpic figure
//! (`dune-pic`); `dune pic --run` simulates it the same way, and
//! `--svg OUT.svg` also writes the drawing. With the default
//! `texlabels` feature the binary registers rpic's RaTeX math
//! renderer, so a `$...$` label (in a figure that sets
//! `texlabels = 1`) is typeset; without it the label stays literal,
//! as in the wasm build.

#![forbid(unsafe_code)]

mod four;
mod measure;
mod print;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use dune_core::{Circuit, Options, OutExpr, Solution};
use dune_netlist::Severity;
use dune_netlist::ir::{Output, OutputKind, RandomMode};
use dune_raw::{Format, Rawfile};

const USAGE: &str = "usage: dune -b INPUT.cir [-r OUTPUT.raw]\n       \
                     dune pic [--run] FIGURE.pic [-r OUTPUT.raw] [--svg OUTPUT.svg]\n       \
                     dune pic --m4 [-I DIR]... [-D NAME[=VALUE]]... [FILE.m4]... FIGURE.m4 [...]\n       \
                     m4 -s FIGURE.m4 | dune pic --synclines - [...]\n       \
                     dune pic --libspice > libspice.m4\n       \
                     dune pic --libspice-sub > libspice.sub\n       \
                     dune draw DECK.cir [-o FIGURE.pic] [--svg FIGURE.svg] [--layout NAME]\n\n\
                     draw: write the netlist as a pic figure that `dune pic` reads back\n  \
                     -o FILE           the figure (default: standard output). The\n                    \
                     deck's `.subckt` definitions go beside it, in FILE with\n                    \
                     the extension `sub`, which the figure includes\n  \
                     --svg FILE        also write the figure's SVG\n  \
                     --layout NAME     wired: nodes as wires, ground below and supplies\n                    \
                     on top; grid: one element per cell, pins end in the\n                    \
                     name of their node; auto (default): wired when it can\n                    \
                     be made, else grid\n  \
                     --columns N       with the grid: elements per row (default: a\n                    \
                     near-square grid)\n  \
                     --no-verify       skip the check that the figure, extracted,\n                    \
                     is the deck\n  \
                     A `*pic: …` comment in the deck fixes part of the layout:\n                    \
                     layout wired|grid, order V1 R1 …, level NODE N,\n                    \
                     supply NODE, pose R1 up|down|flat\n\n\
                     pic options:\n  \
                     --run             simulate the extracted deck\n  \
                     -r FILE           with --run: write a rawfile\n  \
                     --svg FILE        also write the figure's SVG\n  \
                     --m4              the figure is m4 text: expand it first (built-in m4).\n                    \
                     Files named before the figure are read first, as m4\n                    \
                     reads them (`svg.m4 fig.m4`); `include(libspice.m4)`\n                    \
                     finds dune's own copy\n  \
                     -I DIR            with --m4: a directory `include` searches\n  \
                     -D NAME[=VALUE]   with --m4: define a macro\n  \
                     --synclines       the figure is the output of `m4 -s`: read its\n                    \
                     `#line` markers, so that messages name the lines of\n                    \
                     the source m4 read\n  \
                     -                 read the figure from standard input\n  \
                     --libspice        print libspice.m4 and stop: the file a figure\n                    \
                     includes to compile elsewhere (LaTeX: `m4\n                    \
                     -Dspice_neutral pgf.m4 fig.m4 | dpic -g`)\n  \
                     --libspice-sub    print libspice.sub and stop: the subcircuits\n                    \
                     (thyristor, Darlington, IGBT, crystal, potentiometer,\n                    \
                     relay, photovoltaic cell, suppressor, breakover diode,\n                    \
                     DIAC, transmission gate, memristor, gyrator,\n                    \
                     unijunction transistor, tunnel diode, converters, contacts,\n                    \
                     motor, amplifier, integrator) a figure reads with `.include libspice.sub`.\n                    \
                     With --run that card finds dune's own copy when no\n                    \
                     such file is next to the figure";

fn main() -> Result<()> {
    // rpic's math hook is process-wide and first-call-wins; nothing
    // else in this process registers one.
    #[cfg(feature = "texlabels")]
    rpic_core::set_math_renderer(rpic_render::math::render_math);
    let mut args = std::env::args().skip(1).peekable();
    if args.peek().map(String::as_str) == Some("pic") {
        args.next();
        return pic_main(args);
    }
    if args.peek().map(String::as_str) == Some("draw") {
        args.next();
        return draw_main(args);
    }
    let mut input: Option<PathBuf> = None;
    let mut rawfile: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "-b" => {} // batch is the only mode there is, so far
            "-r" => {
                rawfile = Some(PathBuf::from(args.next().context("-r needs a file name")?));
            }
            flag if flag.starts_with('-') => bail!("unknown flag `{flag}`\n{USAGE}"),
            _ => {
                if input.replace(PathBuf::from(&a)).is_some() {
                    bail!("more than one input file\n{USAGE}");
                }
            }
        }
    }
    let Some(input) = input else {
        bail!("no input file\n{USAGE}");
    };

    let parsed = dune_netlist::parse_file(&input)?;
    run_deck(&parsed, &input, rawfile.as_deref())
}

/// `dune draw DECK.cir` writes the deck as a pic figure (`dune-draw`):
/// the opposite of `dune pic`. The figure is extracted again and
/// compared with the deck before anything is written, unless
/// `--no-verify`.
fn draw_main(args: impl Iterator<Item = String>) -> Result<()> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut svg: Option<PathBuf> = None;
    let mut check = true;
    let mut opts = dune_draw::Options::default();
    let mut args = args;
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" => output = Some(PathBuf::from(args.next().context("-o needs a file name")?)),
            "--svg" => {
                svg = Some(PathBuf::from(
                    args.next().context("--svg needs a file name")?,
                ));
            }
            "--columns" => {
                let n = args.next().context("--columns needs a number")?;
                opts.columns = Some(
                    n.parse::<usize>()
                        .ok()
                        .filter(|n| *n > 0)
                        .with_context(|| format!("--columns: `{n}` is not a count"))?,
                );
            }
            "--layout" => {
                let name = args.next().context("--layout needs a name")?;
                opts.layout = match name.as_str() {
                    "auto" => dune_draw::Layout::Auto,
                    "grid" => dune_draw::Layout::Grid,
                    "wired" => dune_draw::Layout::Wired,
                    _ => bail!("--layout: `{name}` is not auto, grid or wired"),
                };
            }
            "--no-verify" => check = false,
            flag if flag.starts_with('-') => bail!("unknown flag `{flag}`\n{USAGE}"),
            _ => {
                if input.replace(PathBuf::from(&a)).is_some() {
                    bail!("more than one input file\n{USAGE}");
                }
            }
        }
    }
    let Some(input) = input else {
        bail!("no input file\n{USAGE}");
    };
    let deck = std::fs::read_to_string(&input)
        .with_context(|| format!("cannot read {}", input.display()))?;
    let sub_path = output.as_ref().map(|o| o.with_extension("sub"));
    if let Some(name) = sub_path.as_ref().and_then(|p| p.file_name()) {
        opts.subckt_file = name.to_string_lossy().into_owned();
    }

    let drawn = dune_draw::draw(&deck, &opts).map_err(|e| anyhow::anyhow!("{e}"))?;
    for w in &drawn.warnings {
        eprintln!("warning: {}:{}: {}", input.display(), w.line, w.text);
    }
    if check {
        dune_draw::verify(&deck, &input, &drawn, &opts).map_err(|e| {
            anyhow::anyhow!("{e}\n(a fault of `dune draw`; --no-verify writes the figure anyway)")
        })?;
    }
    if let Some(subckts) = &drawn.subckts {
        let Some(path) = &sub_path else {
            bail!(
                "the deck defines subcircuits, which go in a file beside the figure: name the figure with -o"
            );
        };
        std::fs::write(path, subckts)
            .with_context(|| format!("cannot write {}", path.display()))?;
    }
    if let Some(path) = &svg {
        let image = dune_pic::render_svg(&drawn.pic, &dune_pic::ExtractOptions::default())
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        std::fs::write(path, image).with_context(|| format!("cannot write {}", path.display()))?;
    }
    match &output {
        Some(path) => std::fs::write(path, &drawn.pic)
            .with_context(|| format!("cannot write {}", path.display()))?,
        None => print!("{}", drawn.pic),
    }
    Ok(())
}

/// `dune pic FIGURE.pic` prints the netlist extracted from an rpic
/// figure (diagnostics to stderr); `--run` simulates it like `-b`;
/// `--svg FILE` also writes the figure's SVG (`dune_pic::render_svg`),
/// before the extraction, so a figure with errors still draws.
fn pic_main(args: impl Iterator<Item = String>) -> Result<()> {
    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut rawfile: Option<PathBuf> = None;
    let mut svg: Option<PathBuf> = None;
    let mut run = false;
    let mut m4: Option<dune_pic::M4Options> = None;
    let mut include_dirs = Vec::new();
    let mut defines = Vec::new();
    let mut synclines = false;
    let mut args = args;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--run" => run = true,
            "-r" => {
                rawfile = Some(PathBuf::from(args.next().context("-r needs a file name")?));
            }
            "--svg" => {
                svg = Some(PathBuf::from(
                    args.next().context("--svg needs a file name")?,
                ));
            }
            "--libspice" => {
                print!("{}", dune_pic::m4::LIBSPICE_M4);
                return Ok(());
            }
            "--libspice-sub" => {
                print!("{}", dune_pic::LIBSPICE_SUB);
                return Ok(());
            }
            "--m4" => m4 = Some(dune_pic::M4Options::default()),
            "--synclines" => synclines = true,
            "-I" => include_dirs.push(args.next().context("-I needs a directory")?),
            "-D" => {
                let d = args.next().context("-D needs NAME[=VALUE]")?;
                let (name, value) = d.split_once('=').unwrap_or((&d, ""));
                defines.push((name.to_string(), value.to_string()));
            }
            flag if flag.starts_with("-I") => include_dirs.push(flag[2..].to_string()),
            flag if flag.starts_with("-D") => {
                let (name, value) = flag[2..].split_once('=').unwrap_or((&flag[2..], ""));
                defines.push((name.to_string(), value.to_string()));
            }
            flag if flag.starts_with('-') && flag != "-" => {
                bail!("unknown flag `{flag}`\n{USAGE}")
            }
            _ => inputs.push(PathBuf::from(&a)),
        }
    }
    // The figure is the last file; with --m4, the ones before it are
    // read first, as `m4 a.m4 b.m4 fig.m4` reads them.
    let Some(input) = inputs.pop() else {
        bail!("no input figure\n{USAGE}");
    };
    if m4.is_none() && !inputs.is_empty() {
        bail!("more than one input file\n{USAGE}");
    }
    if rawfile.is_some() && !run {
        bail!("-r only makes sense with --run\n{USAGE}");
    }
    if m4.is_none() && !(include_dirs.is_empty() && defines.is_empty()) {
        bail!("-I and -D only make sense with --m4\n{USAGE}");
    }
    if m4.is_some() && synclines {
        bail!(
            "--m4 expands the figure itself; --synclines is for a figure m4 already expanded\n{USAGE}"
        );
    }
    let from_stdin = input.as_os_str() == "-";
    let input = if from_stdin {
        PathBuf::from("stdin")
    } else {
        input
    };
    let src = if from_stdin {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s)
            .context("reading standard input")?;
        s
    } else {
        std::fs::read_to_string(&input).with_context(|| format!("reading {}", input.display()))?
    };
    // m4 on the command line is the user's own m4: it reads the files
    // the figure includes, as `m4` would. It still runs no command.
    if let Some(m4) = &mut m4 {
        m4.include_dirs = include_dirs;
        m4.defines = defines;
        m4.inputs = inputs.iter().map(|p| p.display().to_string()).collect();
        m4.source_name = Some(input.display().to_string());
        m4.read_disk = true;
        m4.files
            .push(("libspice.m4".into(), dune_pic::m4::LIBSPICE_M4.into()));
    }
    let opts = dune_pic::ExtractOptions {
        m4: m4.as_ref(),
        line_markers: synclines,
        ..Default::default()
    };
    let pic_err = |e: dune_pic::PicError| match &e {
        dune_pic::PicError::Compile { span: Some(s), .. } => {
            anyhow::anyhow!("{}:{s}: {e}", input.display())
        }
        _ => anyhow::anyhow!("{}: {e}", input.display()),
    };
    if let Some(svg) = &svg {
        let drawing = dune_pic::render_svg(&src, &opts).map_err(pic_err)?;
        std::fs::write(svg, drawing).with_context(|| format!("writing {}", svg.display()))?;
    }
    let ex = dune_pic::extract(&src, &opts).map_err(pic_err)?;
    for d in &ex.diagnostics {
        match &d.span {
            // m4's own words already name the file and the line
            _ if d.kind == dune_pic::PicDiagKind::M4 => eprintln!("{}", d.message),
            Some(s) if s.file.is_none() => eprintln!("{}:{d}", input.display()),
            _ => eprintln!("{}: {d}", input.display()),
        }
    }
    if !ex.is_clean() {
        if !run {
            print!("{}", ex.netlist);
        }
        bail!("figure has errors");
    }
    if !run {
        print!("{}", ex.netlist);
        return Ok(());
    }
    // `.include` in a directive resolves next to the figure, as it
    // would next to a deck.
    let deck_name = input.with_extension("cir");
    let parsed = dune_netlist::parse_with_loader(&deck_name, ex.netlist, &mut FigureLoader);
    run_deck(&parsed, &input, rawfile.as_deref())
}

/// The files a figure's deck includes: those of the file system, and
/// dune's own `libspice.sub` where the figure has none beside it.
struct FigureLoader;

impl dune_netlist::deck::IncludeLoader for FigureLoader {
    fn load(&mut self, path: &Path, limit: u64) -> Result<String, String> {
        match dune_netlist::deck::FsLoader.load(path, limit) {
            Err(_)
                if path.file_name().is_some_and(|n| n == "libspice.sub")
                    && dune_pic::LIBSPICE_SUB.len() as u64 <= limit =>
            {
                Ok(dune_pic::LIBSPICE_SUB.into())
            }
            other => other,
        }
    }
}

/// Simulate a parsed deck: every analysis card through `Circuit::run`,
/// results to a rawfile (`-r`) or as `.print` columns.
fn run_deck(
    parsed: &dune_netlist::ParseOutcome,
    input: &Path,
    rawfile: Option<&Path>,
) -> Result<()> {
    // `.options seed=random`: the CLI is the edge that picks the seed
    // (D-0075), and reports it so the run can be repeated.
    let resolved = match parsed.netlist.random_mode() {
        RandomMode::SeedRequested => {
            let seed = fresh_seed();
            Some((seed, parsed.netlist.with_seed(seed)))
        }
        _ => None,
    };
    // Diagnostics go to stderr, errors are fatal like the 3f5's deck
    // errors.
    let mut fatal = false;
    for d in &parsed.diags {
        if resolved.is_some()
            && (d.message.starts_with("`.options seed=random`")
                || d.message.starts_with("random functions (agauss"))
        {
            continue;
        }
        eprintln!("{}", d.render(&parsed.sources));
        fatal |= d.severity == Severity::Error;
    }
    let nl = match &resolved {
        Some((seed, (nl, diags))) => {
            for d in diags.iter().filter(|d| d.severity == Severity::Error) {
                eprintln!("{}", d.render(&parsed.sources));
                fatal = true;
            }
            eprintln!(
                "note: .options seed=random: random functions drawn with seed {seed} \
                 (.options seed={seed} repeats this run)"
            );
            nl
        }
        None => &parsed.netlist,
    };
    if let RandomMode::Seeded(seed) = parsed.netlist.random_mode() {
        eprintln!("note: random functions drawn with seed {seed}");
    }
    if fatal {
        bail!("deck has errors");
    }

    let (circuit, notes) =
        Circuit::from_netlist(nl).map_err(|e| anyhow::anyhow!("{}: {e}", input.display()))?;
    for n in &notes {
        eprintln!("note: {n}");
    }
    let mut opt_diags = Vec::new();
    let mut options = Options::default();
    options.apply(&nl.options, &mut opt_diags);
    let four_params = dune_core::FourParams::from_options(&nl.options, &mut opt_diags);
    for d in &opt_diags {
        eprintln!("{}", d.render(&parsed.sources));
    }

    let mut solutions: Vec<Solution> = Vec::new();
    for analysis in &nl.analyses {
        let (sols, notes) = circuit.run(analysis, &options)?;
        for n in &notes {
            eprintln!("note: {n}");
        }
        solutions.extend(sols);
    }
    if solutions.is_empty() {
        eprintln!("note: no analyses in the deck; nothing to do");
        return Ok(());
    }

    // `.measure`: pure post-processing of the plots, printed before
    // any `.print` output, as `ngspice -b` does.
    let measures = &nl.measures;
    if !measures.is_empty() {
        let outcomes = dune_core::measure_all(measures, &solutions);
        let (out, err) = measure::render(measures, &solutions, &outcomes);
        eprint!("{err}");
        print!("{out}");
    }

    // `.four`: pure post-processing too, on the last transient plot.
    let fourier = dune_core::four_all(&nl.outputs, &solutions, &four_params);

    match rawfile {
        Some(path) => {
            // Rawfile mode: like `spice3 -b -r`, everything goes to
            // the rawfile and `.print` cards are not rendered.
            let (out, err) = four::render_all(&fourier);
            eprint!("{err}");
            print!("{out}");
            let raw = Rawfile {
                plots: solutions.iter().map(|s| s.to_plot(&nl.title, "")).collect(),
                warnings: Vec::new(),
            };
            let mut f = std::fs::File::create(path)
                .with_context(|| format!("creating {}", path.display()))?;
            // Binary is the 3f5's default rawfile format.
            raw.write(&mut f, Format::Binary)?;
        }
        None => {
            run_prints(nl, &solutions, &options, &fourier)?;
        }
    }
    Ok(())
}

/// Render the deck's `.print` cards in the spice3 column format;
/// fall back to a bare value listing when the deck has none (so an
/// `.op`-only deck still shows its numbers).
fn run_prints(
    nl: &dune_netlist::ir::Netlist,
    solutions: &[Solution],
    options: &Options,
    fourier: &[dune_core::FourOutcome],
) -> Result<()> {
    let page = print::PageSetup {
        width: nl.width_out.unwrap_or(print::DEF_WIDTH),
        height: print::DEF_HEIGHT,
        nobreak: options.nopage,
    };
    let mut printed = false;
    for (card, output) in nl.outputs.iter().enumerate() {
        let Output {
            kind,
            analysis,
            vars,
            ..
        } = output;
        match kind {
            OutputKind::Print => {}
            OutputKind::Plot => {
                eprintln!("note: .plot (ascii graphs) is not implemented yet; use .print");
                continue;
            }
            // `ft_cktcoms` runs `.four` in deck order with `.print`.
            OutputKind::Four { .. } => {
                let mine: Vec<&dune_core::FourOutcome> =
                    fourier.iter().filter(|o| o.card == card).collect();
                let (out, err) = four::render_card(&mine);
                eprint!("{err}");
                print!("{out}");
                printed = true;
                continue;
            }
            // `.save` narrows what gets saved; Dune currently saves
            // everything.
            OutputKind::Save => continue,
        }
        let plotname = match analysis.as_deref() {
            Some("tran") => "Transient Analysis",
            Some("dc") => "DC transfer characteristic",
            Some("ac") => "AC Analysis",
            // The period in the time domain; the harmonics go to the
            // rawfile (`-r`).
            Some("pss") => dune_core::PSS_TIME_PLOT,
            Some(other) => {
                eprintln!("note: .print {other}: analysis not implemented yet");
                continue;
            }
            None => continue,
        };
        let Some(solution) = solutions.iter().find(|s| s.plotname == plotname) else {
            eprintln!(
                "note: .print {}: no such analysis in this run",
                analysis.as_deref().unwrap_or("")
            );
            continue;
        };
        let exprs: Vec<OutExpr> = vars.iter().map(OutExpr::from_ir).collect();
        match solution.select(&exprs) {
            Ok(sel) => {
                let mut out = String::new();
                print::print_columns(&mut out, &nl.title, &solution.plotname, "", &sel, &page);
                print!("{out}");
                printed = true;
            }
            Err(e) => eprintln!("warning: .print: {e}"),
        }
    }
    if !printed {
        for s in solutions {
            if s.num_points() == 1 {
                println!("{}", s.plotname);
                for (name, _) in &s.variables {
                    if let Some(col) = s.column(name) {
                        println!("{:<24} = {}", name, dune_raw::fmt_e(col[0], 6));
                    }
                }
            }
        }
    }
    Ok(())
}

/// A fresh seed for `.options seed=random` (ngspice seeds from the
/// clock): the clock's nanoseconds and the process id, mixed, in
/// `1..2^32` as ngspice's seeds are.
fn fresh_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut z = nanos ^ (u64::from(std::process::id()) << 32);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z & 0xFFFF_FFFF).max(1)
}
