# spice 0.2.0

* **`spice_draw()`: a netlist written as a figure.** The way back from
  `spice_pic()`: the deck's elements, values, nodes, models and cards as
  a pic figure marked `spice = 1`, in a layout with wires (ground below,
  supplies on top) or in a grid with node names. The figure is read back
  and compared with the deck before it is returned; a card a figure
  cannot carry is a `spice_error_draw` that lists it with its line.
  A `*pic: ...` comment in the deck fixes part of the layout: `layout
  wired|grid`, `order V1 R1 ...`, `level NODE N`, `supply NODE`, `pose
  R1 up|down|flat`.

* **Distributed lines in a figure.** The prelude gains `urc` (a `U`
  card: the uniform RC line, its capacitance node as a third pin) and
  `cpline` (a `P` card: one to four coupled lines of a `cpl` model and
  the reference at each end). `spice_draw()` draws both.

* **Every transistor mirrored.** `npn4_m`, `pnp4_m`, `nmos3_m`,
  `pmos3_m`, `nmos4_m`, `pmos4_m`, `njfet_m` and `pjfet_m` join `npn_m`,
  `pnp_m`, `nmos_m` and `pmos_m`; `spice_draw()` uses them in a matched
  pair and in a current mirror. A current mirror is now one with a
  transistor wired as a diode: devices that only share a gate voltage
  are drawn as before 0.12.0.

* **A subcircuit written in the figure.** Between `.subckt` and `.ends`
  a line that is a dot, a blank and a card (`. R1 a b 1k`) is that
  card, so a figure can carry the body of a subcircuit and needs no
  file beside it. `spice_draw()` writes a deck's definitions that way:
  `subckts` is always `NA`, `includes` is empty and the `subckt_file`
  argument is not used.

* **A transistor mirrored in a figure.** The prelude gains `npn_m`,
  `pnp_m`, `nmos_m` and `pmos_m`: the symbols of `npn`, `pnp`, `nmos`
  and `pmos` with the base (or gate) at the right and the text at the
  left; same pins, same card. `spice_draw()` uses them for the second
  transistor of a matched pair, so a differential pair is symmetric,
  and for the left one of a current mirror, whose bases then face each
  other.

* **A MOSFET of three nodes in a figure.** The prelude gains `nmos3`
  and `pmos3`, with no body pin: the block extracts as `M d g s model`,
  the card of a power MOSFET (`vdmos`).

* **More of a deck in a figure.** `bvsource` and `bisource` draw a
  behavioural source (`B1 a b V=...` / `I=...`), and `subckt1` a
  subcircuit of one pin; `spice_draw()` draws those cards where it
  refused the deck.

* **A figure in a `{spice}` chunk.** The knitr engine takes a pic
  figure marked `spice = 1` as well as a deck: the chunk draws the
  figure in the document, extracts its netlist and runs it, and the
  result is the variable named after the chunk. New chunk options:
  `spice.figure`, `spice.m4`, `spice.snap`, `spice.pic.var`, and
  `spice.output = "netlist"`. The drawing is SVG in HTML, and PDF or
  PNG elsewhere through the rsvg package (now suggested). An example
  report: `system.file("examples/rc-report.qmd", package = "spice")`.

* Built on rpic 0.22.0 (it reads Circuit_macros closer to dpic; the package's figures draw the same). **Building
  the package needs Rust 1.89** (it was 1.88): rpic declares it.

* **Subcircuits for Circuit_macros elements.** `libspice.m4` gains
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
* **Figures written in m4.** `spice_pic(fig, m4 = TRUE)` expands the
  figure with a built-in m4 before pic reads it; `m4` also takes a list
  with `include_dirs` (m4's `-I`), `inputs` (files read before the
  figure, such as Circuit_macros' `svg.m4`) and `defines` (`-D`).
  `include(libspice.m4)` gives the `spice_*` macros that make a
  Circuit_macros element an element of the deck. Positions are those of
  the figure as written; a column, and the range of a value, hold only
  on a line m4 left untouched. The result keeps the argument in `$m4`
  and `spice_pic_svg()` uses it again. m4 reads the files the figure
  includes and runs no command.

* **A transient no longer dies at a jump that Newton cannot find.** In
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
* **A transient no longer dies at a jump that ngspice crosses.** A
  circuit that flips with no charge storage behind the flip (a
  multivibrator of BJTs with no capacitance in the model) has no nearby
  solution at any step size there: Newton has to land on the other
  branch. The transient gave up after `ITL4` = 10 iterations, as
  SPICE3f5 does, shrank the step to its floor and ended in "timestep
  too small". A timepoint now gets at least 100 iterations, as in
  ngspice. `compat=spice3` keeps `ITL4` as given. In 0.1.0,
  `.options itl4=100` has the same effect.
* **A deck can no longer run without end in the operating point.** The
  last convergence fallback, the transient operating point, had no step
  limit (ngspice has none either): a circuit that makes it crawl in
  picosecond steps kept a run busy for hours. It now gives up after the
  step budget the transient analysis has (10 000 attempts by default)
  and the operating point reports a convergence error.
* **Temperature sweeps re-evaluate the deck:** `temper` and the
  `tc1`/`tc2` of behavioural R, C and L follow every point of a
  `.dc temp` sweep, a `temp` option given after parsing and the
  session's temperature (before, `.dc temp` with `temper` was an
  error and other changes used the value read once).
* **Seeded random functions:** `options = list(seed = n)` is now exactly
  `.options seed=n` in the deck, in `spice_run()`, `spice_sweep()`,
  `spice_session()`, `spice_pss()` and figure runs: it draws the deck's
  `agauss`, `gauss`, `aunif`, `unif` and `limit` from the seed (before,
  it only seeded the transient noise). Without a seed they keep their
  nominal value. `seed = "random"`, and a deck with `.options
  seed=random`, draw a seed with R's random number generator, so
  `set.seed()` makes it reproducible. Results gain `seed` (the seed the
  run was drawn with, `NA` when nominal) and `random_mode` (`"nominal"`
  or `"seeded"`); `options = list(seed = res$seed)` repeats a run.
* **Monte Carlo of the deck's own random functions:** `spice_sweep()`
  takes `seed` as a swept parameter: run `i` is the deck with `.options
  seed=` its seed (`seed = 1:n` for `n` samples), composing with the
  other parameters in grid and zip mode, in parallel, bit for bit. The
  swept seed is a column of `params` and of `spice_tidy()`'s long
  tibble; on a deck without random functions each run notes that the
  seed only changes the transient noise (or nothing).
* A deck that reads `temper` follows the `temp` option,
  `spice_set_temp()` and a swept `temp` exactly as `.options temp=`
  written in it (now tested).
* `seed` must now be a whole number from 1 to `2^32 - 1` (was below
  `2^53`): ngspice reads a seed as an unsigned 32-bit integer, so a
  larger one only aliased a smaller one.

* **Models from ngspice-47:** BSIM4 4.8.3 (`LEVEL=14|54`; cards that
  declare version 4.0-4.7 run on the 4.8.3 equations, with a note), the
  VDMOS power MOSFET, the VBIC bipolar transistor (`LEVEL=4|9`, with
  self-heating), the KSPICE lossy and coupled transmission lines
  (elements `Y` and `P`), and the ngspice diode beyond the SPICE3 card
  (`LEVEL=3` geometry, sidewall junction, recombination, tunnelling,
  high injection, `TLEV`/`TLEVC`).
* **Open PDK model libraries are read directly:** `.lib`/`.endl`
  sections, the parameter expression language (`{...}`, `'...'`,
  functions, `?:`), subcircuit parameters, `.model` binning, `m` on
  `X` lines and on devices, `.option scale`, `.func`,
  `.if`/`.elseif`/`.else`/`.endif`, `temper`, and behavioural R, C and
  L. The gf180mcu and sky130 inverters run from the PDK files and
  match ngspice-47 within 1 mV.
* The `.temp` card is applied (it was ignored).
* `.pz`: a voltage source with an AC value is opened, as in SPICE3;
  differential ports keep their negative node; the search no longer
  loses poles when it converges onto a real root.
* The branch currents of a `Y` or `P` line are named `i(y1#1)`,
  `i(y1#2)`, ... (ngspice repeats `i(y1)`).
* The package now also contains code under the Educational Community
  License 2.0 (BSIM4); `inst/COPYRIGHTS` reproduces the notices.
* `.four` cards (Fourier analysis and THD, ngspice-47 semantics) come
  back in `res$fourier`: a long tibble with one row per harmonic of
  each vector (`card`, `vector`, `harmonic`, `frequency`, `magnitude`,
  `phase` in degrees, `norm_magnitude`, `norm_phase`, `thd` in
  percent, `gridsize`, `polydegree`, `nperiods`, `error`). The deck's
  `.options` `nfreqs`, `nperiods`, `polydegree` and `fourgridsize`
  apply. A vector that cannot be analysed is a row with `error` set.
  `spice_fourier()` analyses any transient plot the same way, as
  `spice_measure()` measures one. Sweep runs and session reruns carry
  their `fourier` too.

# spice 0.1.0

First release, aligned with Dune v0.1.0.

* `spice_run()` runs 'SPICE3' decks (text, a path or a `spice_pic()`
  extraction) through the 'Dune' engine: operating point, DC sweep,
  transient, AC, pole-zero, noise, distortion, transfer function,
  sensitivity and periodic steady state (`spice_pss()`), with the full
  'SPICE3f5' device set plus BSIM3v3. Results are long tibbles
  (`spice_tidy()`, `autoplot()`).
* Selecting from a result reads as a pipeline:
  `res |> spice_tidy("tran", "out")`. `plots` takes a short name of
  the analysis (`"op"`, `"dc"`, `"tran"`, `"ac"`, `"noise"`, ...)
  besides labels and positions; `vars` keeps the named variables,
  without regard to case, a bare node name standing for its voltage.
  The tidy table of a complex plot (`.ac`) has `mag`, `db` and `phase`
  (degrees) next to `re` and `im`. `spice_wide()` gives one plot with
  a column per variable, and `spice_op()` the operating point as a
  named vector.
* `spice_read_raw()` reads 'SPICE3' rawfiles; `spice_measure()`,
  `spice_session()` (`spice_alter()`, `spice_rerun()`), `spice_sweep()`
  and a 'knitr' engine (`spice_knitr()`) round out the workflow.
* Vignettes: `vignette("spice")` runs a deck end to end, and
  `vignette("defaults")` shows where the engine departs from 'SPICE3'
  by default and how `compat = "spice3"` turns it back. Four worked
  examples with their results computed in advance: an amplifier
  (`"amplifier"`), oscillators and periodic steady state
  (`"oscillators"`), sweeps and tolerances (`"sweeps"`) and
  transmission lines (`"lines"`).
* `spice_pic()` and `spice_pic_svg()` extract netlists from 'rpic'
  figures and draw them.
* A `.tran` integrates with TR-BDF2 by default, not the trapezoidal
  rule: it is closer to the converged answer at the same step on the
  whole test corpus and does not ring. The option `compat = "spice3"`
  (`.options compat=spice3` in a deck) restores the 'SPICE3f5'
  defaults. `spice_pss()` shoots with the same default; only the
  start-up transient of an autonomous oscillator stays on the
  trapezoidal rule, which lets the oscillation grow at any step.
* A switch (`S`, `W`) flips at the instant its control crosses the
  threshold, located to `reltol` times the maximum step, not at
  whatever timepoint first sees it crossed (`compat = "spice3"`
  restores that). A `u()` or `sgn()` in a 'B' source flips at the
  instant its argument crosses zero, too. A pulse narrower than the
  timestep is found when the point before the step shows it coming. 'LTRA' lines without an
  interpolation flag interpolate linearly. Their step is also
  limited by the error of reading the delayed wave between
  history points. A corner of a wave gets a timepoint where it
  arrives one delay later (the 'SPICE' rule almost never plants
  it), so reflections no longer round it. Under TR-BDF2 the step control is held to `trtol / 7`
  (its error estimate does not overestimate as the one `trtol`
  was made for), about 3% more timepoints for a third less error.
  The slope breakpoints of 'LTRA' lines are
  capped at 10 per maximum step (`ltrabkrate = 0` schedules every
  request, as 'SPICE' does).
* On Windows every simulation runs on a worker thread, so that a
  threaded `spice_sweep()` agrees bit for bit with the sequential one
  and with `spice_run()`: the 'Rtools' C runtime rounds `exp()` and
  `pow()` according to the thread's x87 precision mode, which differs
  between the R thread and new threads.
* The Rust sources are vendored in `src/rust/vendor.tar.xz` and the
  installation builds offline, with at most two jobs.
