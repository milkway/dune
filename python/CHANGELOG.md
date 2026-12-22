# Changelog — spice3 (Python)

## 0.12.1

- Built on dune 0.12.1.

- **Distributed lines in a figure.** The prelude gains `urc` (a `U`
  card: the uniform RC line, its capacitance node as a third pin) and
  `cpline` (a `P` card: one to four coupled lines of a `cpl` model and
  the reference at each end). `spice.pic.draw` draws both.

- **Every transistor mirrored.** `npn4_m`, `pnp4_m`, `nmos3_m`,
  `pmos3_m`, `nmos4_m`, `pmos4_m`, `njfet_m` and `pjfet_m` join the
  four of 0.12.0, and `spice.pic.draw` uses them in a matched pair and
  in a current mirror. A current mirror is now one with a
  transistor wired as a diode: devices that only share a gate voltage
  are drawn as before 0.12.0.

## 0.12.0

- Built on dune 0.12.0.

- **A subcircuit written in the figure.** Between `.subckt` and `.ends`
  a line that is a dot, a blank and a card (`. R1 a b 1k`) is that
  card, so a figure can carry the body of a subcircuit and needs no
  file beside it. `spice.pic.draw` writes a deck's definitions that
  way: `Drawn.subckts` is always `None` now, `Drawn.includes` is empty
  and the `subckt_file` argument is not used.

- **A transistor mirrored in a figure.** The prelude gains `npn_m`,
  `pnp_m`, `nmos_m` and `pmos_m`: the symbols of `npn`, `pnp`, `nmos`
  and `pmos` with the base (or gate) at the right and the text at the
  left; same pins, same card. `spice.pic.draw` uses them for the second
  transistor of a matched pair, so a differential pair is symmetric,
  and for the left one of a current mirror, whose bases then face each
  other.

## 0.11.1

- Built on dune 0.11.1.
- `spice.pic.draw`: a tidier figure. A supply below ground is a rail at
  the bottom; a transistor's collector (or drain) node is above its
  emitter's; two elements joined pin to pin share a column, with one
  straight lead between them; a wire is no longer taken across the
  figure to save one crossing; and what hangs from a matched pair of
  transistors is drawn between the two.

## 0.11.0

- Built on dune 0.11.0.
- **`spice.pic.draw`: a deck written as a figure.** The way back from
  `spice.pic.extract`: the deck's elements, values, nodes, models and
  cards as a pic figure marked `spice = 1`, in a layout with wires
  (ground below, supplies on top) or in a grid with node names. The
  figure is read back and compared with the deck before it is returned;
  a card a figure cannot carry raises `spice.pic.DrawError` with its
  line. A deck's subcircuit definitions come in `Drawn.subckts`, and
  `Drawn.extract()` gives the extraction that `spice.simulate` runs.
  A `*pic: …` comment in the deck fixes part of the layout: `layout
  wired|grid`, `order V1 R1 …`, `level NODE N`, `supply NODE`, `pose R1
  up|down|flat`.
- **A MOSFET of three nodes in a figure.** The prelude gains `nmos3`
  and `pmos3`, with no body pin: the block extracts as `M d g s model`,
  the card of a power MOSFET (`vdmos`).
- **More of a deck in a figure.** `bvsource` and `bisource` draw a
  behavioural source (`B1 a b V=…` / `I=…`), and `subckt1` a subcircuit
  of one pin; `spice.pic.draw` draws those cards where it refused the
  deck.

## 0.10.2

- Built on dune 0.10.0. Nothing changes for Python: the engine's new
  minor is a field added to the Rust API of `dune-pic`
  (`ExtractOptions::texlabels`).

## 0.10.1

- Built on rpic 0.21.2 (no change to what a figure draws). **Building
  from source needs Rust 1.89** (it was 1.88): rpic declares it.

## 0.10.0

- **Subcircuits for Circuit_macros elements.** `libspice.m4` gains
  `spice_sub` (any block element, with the terminals it names),
  `spice_sub2` (a two-terminal element) and `spice_tline` (a
  transmission line). `.include libspice.sub` reads dune's own file of
  subcircuits — `sp_scr`, `sp_darlington`, `sp_igbt`, `sp_xtal`,
  `sp_pot`, `sp_relay` — when no file of that name is given.
  A second lot: `spice_map` puts each pin of a card on a terminal the
  element names (`spice_map(L1, 10m, `relaycoil', P=V1, N=V2)`),
  `spice_none` keeps a drawing-only element out of the circuit, and
  `libspice.sub` gains `sp_relay2`, `sp_pv`, `sp_tvs`, `sp_motor`,
  `sp_amp` and `sp_integrator`.
  A third lot of subcircuits: `sp_relay_2no`, `sp_sus`, `sp_diac`,
  `sp_tgate`, `sp_memristor` and `sp_gyrator`.
  A fourth lot: `sp_ujt`, `sp_tunnel`, `sp_dac4` and `sp_adc4`.
  A fifth lot: `sp_relay_2co`, `sp_contact`, `sp_kelvin`, `sp_ftcap`,
  `sp_dac8` and `sp_adc8`. A subcircuit of a figure takes up to 16 pins
  (it was 7).
  A sixth lot: `spice_subt` (a two-terminal element with its gate inside
  the block: `scr`, `scs`), `sp_scs`, `sp_contact2` and `sp_tap2`.
- **Figures written in m4.** `spice.pic.extract(fig, m4=True)` expands
  the figure with a built-in m4 before pic reads it; `m4` also takes a
  mapping with `include_dirs` (m4's `-I`), `inputs` (files read before
  the figure, such as Circuit_macros' `svg.m4`) and `defines` (`-D`).
  `include(libspice.m4)` gives the `spice_*` macros that make a
  Circuit_macros element an element of the deck. Positions are those of
  the figure as written; a column, and the range of a value, hold only
  on a line m4 left untouched. `PicExtraction.m4` keeps the argument and
  `spice.pic.render` uses it again. m4 reads the files the figure
  includes and runs no command.

## 0.9.3

- **A transient no longer dies at a jump that Newton cannot find.** In
  a circuit that flips with no charge storage behind the flip (a
  multivibrator of BJTs with no capacitance in the model), the
  solution next to the last timepoint stops existing at the flip, and
  the previous release crossed it only when a Newton iterate happened
  to land on the other branch. With a zero-volt current probe on a
  transistor pin it never did, and the run ended in "timestep too
  small" (ngspice ends the same way). Such a timepoint is now solved
  by pseudo-transient continuation, the path the stray capacitances of
  the real circuit would follow, in zero simulated time.
  `compat=spice3` keeps the SPICE3f5 behaviour.

## 0.9.2

- **A transient no longer dies at a jump that ngspice crosses.** A
  circuit that flips with no charge storage behind the flip (a
  multivibrator of BJTs with no capacitance in the model) has no nearby
  solution at any step size there: Newton has to land on the other
  branch. The transient gave up after `ITL4` = 10 iterations, as
  SPICE3f5 does, shrank the step to its floor and ended in "timestep
  too small". A timepoint now gets at least 100 iterations, as in
  ngspice. `compat=spice3` keeps `ITL4` as given. On 0.9.1 and earlier,
  `.options itl4=100` has the same effect.

## 0.9.1

- **A deck can no longer run without end in the operating point.** The
  last convergence fallback, the transient operating point, had no step
  limit (ngspice has none either): a circuit that makes it crawl in
  picosecond steps kept a run busy for hours. It now gives up after the
  step budget the transient analysis has (10 000 attempts by default)
  and the operating point reports a convergence error.

## 0.9.0

- **Temperature sweeps re-evaluate the deck:** `temper` and the
  `tc1`/`tc2` of behavioural R, C and L follow every point of a
  `.dc temp` sweep, a `temp` option given after parsing and the
  session's temperature (before, `.dc temp` with `temper` was an
  error and other changes used the value read once).
- **Seeded random functions:** `options={"seed": n}` is now exactly
  `.options seed=n` in the deck, in `simulate`, `sweep`, `Session`, `pss`
  and figure runs: it draws the deck's `agauss`, `gauss`, `aunif`, `unif`
  and `limit` from the seed (before, it only seeded the transient
  noise). Without a seed they keep their nominal value.
  `options={"seed": "random"}`, and a deck with `.options seed=random`,
  draw a fresh seed with `secrets`. `Result.seed` reports the seed a run
  was drawn with (`None` when nominal) and `Result.random_mode` is
  `"nominal"` or `"seeded"`; `options={"seed": result.seed}` repeats a
  run. New type alias `spice.RandomMode`.
- **Monte Carlo of the deck's own random functions:** `spice.sweep()`
  takes `"seed"` as a parameter: run `i` is the deck with `.options
  seed=s_i` in it (`{"seed": range(base, base + n)}` for n samples),
  composing with the other parameters in grid and zip mode, in
  parallel, bit for bit. The swept seed is an `Int64` column of
  `SweepResult.params` and `SweepResult.df()`; on a deck without random
  functions each run notes that the seed only changes the transient
  noise (or nothing).
- A deck that reads `temper` follows `options={"temp": ...}`,
  `Session.temp` and a swept `temp` exactly as `.options temp=` written
  in it (now tested).
- **Breaking:** `seed` must be an int from 1 to `2**32 - 1` (was below
  `2**53`): ngspice reads a seed as an unsigned 32-bit integer, so a
  larger one only aliased a smaller one.

## 0.8.0

The engine gains the ngspice-47 models and the netlist language that the
open PDKs need. Decks, options and results keep their shapes.

- **Models from ngspice-47:** BSIM4 4.8.3 (`LEVEL=14|54`; cards that
  declare version 4.0-4.7 run on the 4.8.3 equations, with a note), the
  VDMOS power MOSFET, the VBIC bipolar transistor (`LEVEL=4|9`, with
  self-heating), the KSPICE lossy and coupled transmission lines
  (elements `Y` and `P`), and the ngspice diode beyond the SPICE3 card
  (`LEVEL=3` geometry, sidewall junction, recombination, tunnelling,
  high injection, `TLEV`/`TLEVC`).
- **Open PDK model libraries are read directly:** `.lib`/`.endl`
  sections, the parameter expression language (`{...}`, `'...'`,
  functions, `?:`), subcircuit parameters, `.model` binning, `m` on
  `X` lines and on devices, `.option scale`, `.func`,
  `.if`/`.elseif`/`.else`/`.endif`, `temper`, and behavioural R, C and
  L. The gf180mcu and sky130 inverters run from the PDK files and
  match ngspice-47 within 1 mV.
- The `.temp` card is applied (it was ignored).
- `.pz`: a voltage source with an AC value is opened, as in SPICE3;
  differential ports keep their negative node; the search no longer
  loses poles when it converges onto a real root.
- The branch currents of a `Y` or `P` line are named `i(y1#1)`,
  `i(y1#2)`, ... (ngspice repeats `i(y1)`).
- The package now also contains code under the Educational Community
  License 2.0 (BSIM4); the licence field is `BSD-3-Clause AND ECL-2.0`
  and `NOTICE` reproduces the notices.
- **`.four` cards** (Fourier analysis and THD, ngspice-47 semantics)
  come back in `Result.fourier`: a polars frame with one row per
  harmonic of each vector (`card`, `vector`, `harmonic`, `frequency`,
  `magnitude`, `phase` in degrees, `norm_magnitude`, `norm_phase`,
  `thd` in percent, `gridsize`, `polydegree`, `nperiods`, `error`;
  dtypes in `spice.FOURIER_SCHEMA`). The deck's `.options` `nfreqs`,
  `nperiods`, `polydegree` and `fourgridsize` apply. A vector that
  cannot be analysed is a row with `error` set (`nan` numbers, null
  integers). `spice.fourier(plot, freq, vectors, *, nfreqs, nperiods,
  polydegree, gridsize)` analyses any transient plot the same way, as
  `spice.measure()` measures one. Sweep runs and session runs carry
  their `fourier` too.

## 0.7.1

Metadata only; the code is that of 0.7.0.

- The package carries a `NOTICE` file crediting SPICE3f5, ngspice and
  BSIM3v3, with their copyright and licence notices, and the `LICENSE`
  file; both ship in the sdist and in the wheels. The description and
  the README say that Dune derives from Berkeley SPICE3f5 and, in
  parts, ngspice, and that it is an independent project.
- Author and maintainer e-mail: leite@castlab.org.
- Figures are compiled with rpic 0.19.0 (0.7.0 was built with 0.16.1).

## 0.7.0

- **Short names for plots**: `result.plot("tran")`, `"ac"`, `"op"`,
  `"dc"`, `"noise"`, `"inoise"`, `"tf"`, `"pz"`, `"sens"`, `"sp"`,
  `"pss"` and `"pss_spectrum"` stand for the rawfile plot names
  (`"Transient Analysis"`, ...), which keep working.
- **`Plot.df(vars)`** keeps the named vectors and the scale. Names
  are matched without regard to case, and a bare node name stands for
  its voltage: `plot.df("out")` is `plot.df(["v(out)"])`. The same
  rule applies to `Plot.column()` and `name in plot`.
- **`Plot.df(polar=True)`** adds `db:<name>`, `mag:<name>` and
  `phase:<name>` (degrees) for each vector of a complex plot.
- **`Result.op()`** gives the operating point as a dict, optionally
  restricted to some vectors: `result.op("out")`.

## 0.6.1

- A `u()`/`sgn()` whose argument crosses zero and comes back inside
  one timestep is no longer skipped: the pulse is found when the
  point before the step shows it coming (a comparator on the crest of
  a sine, 14 µs wide on a 50 µs grid, gives every pulse at its
  width). A pulse that leaves no trace on its neighbouring timepoints
  still needs a smaller maximum step.

## 0.6.0

- **LTRA lines find the corners of the waves they carry.** SPICE's
  rule for planting a breakpoint where a delayed corner arrives
  almost never fires with the model's default `rel=1`; the corner
  then falls between timepoints and is rounded a little more at
  every reflection. On a lossless line with a known exact answer the
  error over 60 ns of reflections goes from 1.0 % to 0.16 %.
- **`trytocompact`** no longer loses accuracy as the step shrinks:
  a history point is dropped only while the line through the last
  kept point still passes by every point dropped since.

## 0.5.0

- **LTRA lines**: the step is also limited by the error of reading
  the delayed wave between history points (the lossy-line test deck
  is 40 % closer to the converged answer for 2 % more timepoints),
  and with `trytocompact` a corner of the wave is never compacted
  away, which ends the breakpoint cascade of refined runs.
- A B source that feeds its own argument (a comparator with positive
  feedback) is located in about a third fewer timepoints.

## 0.4.0

- **B-source jumps are located.** A `u()` or `sgn()` whose argument
  crosses zero flips at that instant (to `reltol` times the maximum
  step) when the expression jumps there, like the switches.
- **LTRA lines**: a model without an interpolation flag interpolates
  linearly (the quadratic rule overshoots at corners; on the two
  line decks of the SPICE3 examples the error at the deck's step
  falls by more than half), and a settled line no longer plants
  breakpoints on numerical residue. `compat="spice3"` restores both.

## 0.3.0

- **Switch events are located.** An `S`/`W` switch flips at the
  instant its control crosses the threshold, to within `reltol` times
  the maximum step, instead of at whatever timepoint first sees it
  crossed; `compat="spice3"` restores the SPICE behaviour.
- **`spice.pss()` shoots with TR-BDF2 by default**, like `.tran`:
  about half the period error of the trapezoidal rule at the same
  `points`. Only the start-up transient of an autonomous oscillator
  stays on the trapezoidal rule, which lets the oscillation grow at
  any step, whatever `method=` says; `method=` decides the shooting.
- **Tighter step control under TR-BDF2.** `trtol` (7) is SPICE's
  allowance for an error estimate that overestimates; TR-BDF2's own
  estimate does not, so the default profile holds it to `trtol/7`.
  About 3 % more timepoints on the test corpus for roughly a third
  less error at the deck's step. `trtol=` still scales it;
  `compat="spice3"` and `method="trap"`/`"gear"` are unchanged.
- An autonomous `spice.pss()` over transmission lines converges in
  about a third of the iterations.
- **`ltrabkrate` defaults to 10** (the cap on the slope breakpoints
  of LTRA lines per maximum step): a transient whose line
  echoes cascade into breakpoints now ends instead of exhausting its
  step budget, and no result changes where there is no cascade.
  `ltrabkrate=0`, or `compat="spice3"`, schedules every request as
  SPICE does.

## 0.2.0

- **`.tran` integrates with TR-BDF2 by default** instead of the
  trapezoidal rule: closer to the converged answer at the same step
  on the whole test corpus, and it does not ring. The new option
  `compat="spice3"` (`.options compat=spice3` in a deck) restores the
  SPICE3f5 defaults; `method="trap"` restores just the method.
  `spice.pss()` keeps the trapezoidal rule unless `method` is given.

## 0.1.2

- `spice.pss()` refuses a deck with `devnoise` on (a `SpiceError`),
  as it already did for `TRNOISE`/`TRRANDOM` sources; the option used
  to be silently ignored by the shooting.

## 0.1.1

- The Linux wheel is now `manylinux2014` (glibc >= 2.17). The 0.1.0
  wheel was tagged `manylinux_2_39`, so pip fell back to the sdist
  (and needed a Rust toolchain) on anything older than Ubuntu 24.04.
- `spice.pss()` documentation: transmission lines are supported (the
  lossy RLC/RC lines of the O element need `.options ltrafit`); the
  0.1.0 docstring still said they were not.

## 0.1.0

First functional release, aligned with Dune v0.1.0.

- `spice.simulate()` over SPICE3 decks (text, path or a figure
  extraction): op, dc, ac, tran, pz, noise, disto, tf, sens, sp, pss,
  with the full SPICE3f5 device set plus BSIM3v3; results as `Plot`s
  with NumPy columns (zero-copy) and polars frames (`pandas` optional).
- Rawfile read/write, `.measure`, interactive sessions (`alter`,
  `rerun`), parallel sweeps, typed options (`py.typed`, `_spice.pyi`).
- `spice.pic`: netlist extraction from rpic figures and their SVG
  (`$...$` labels typeset with the `texlabels` renderer).
- Distribution: abi3 wheels (CPython >= 3.10) for Linux x86_64,
  Windows x86_64 and macOS arm64/x86_64, plus an sdist that builds on
  its own (needs a Rust toolchain >= 1.88).

## 0.0.1

Placeholder upload that reserved the `spice3` name on PyPI.
