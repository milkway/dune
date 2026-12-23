# Install and run

One engine under every interface: a deck gives the same numbers in all of them.

| Interface | What it is | Good for |
|---|---|---|
| `dune` command | the Homebrew formula `dune` of the tap `milkway/tap` (macOS, Linux) · the `.deb` `dune-spice`, a static Linux binary, macOS and Windows binaries at https://github.com/milkway/dune/releases/latest | a number, a table, a rawfile |
| Python (`import spice`) | the package `spice3` on PyPI | data frames, plots, sweeps, Monte Carlo |
| R | the CRAN package `spice` | tibbles, ggplot2, `{spice}` chunks in Quarto / R Markdown |
| JavaScript | the npm package `@strategicprojects/dune-sim` | the browser and Node (WebAssembly) |
| Rust | the crates `dune-core`, `dune-netlist`, `dune-pic` | embedding |

Installing any of them is the user's step, not yours: when one is missing, say so and
give them https://milkway.github.io/dune/.

Homebrew's own `dune` and Debian's `dune` are the OCaml build system: the simulator is
the tap's formula and the `dune-spice` package. If a `dune` on the PATH answers with OCaml's help, it is the wrong
one.

## Command line

```sh
dune -b deck.cir                  # run; prints what the deck asks for
dune -b deck.cir -r out.raw       # the plots go to a SPICE3 rawfile instead of the screen
dune pic figure.pic               # the netlist of a figure (spice = 1)
dune pic --run figure.pic --svg figure.svg
dune draw deck.cir -o figure.pic --svg figure.svg   # a deck written as a figure (0.11 or later)
dune pic --m4 -I "$CM" svg.m4 --run fig.m4       # a Circuit_macros figure
```

What is printed: the operating point for `.op`, a table per `.print`, a line per
`.measure`, a harmonic table per `.four`, the transfer function for `.tf`. With `-r`
the operating point and the `.print` tables are written to the rawfile and not printed. Errors and
warnings carry `file:line:col`. The exit code is 1 for a deck that does not parse or a
run that fails, and 0 for a `.measure` that found nothing — read the output.

There is no `--help` flag: `dune` alone prints the usage.

## Python

```python
import spice

deck = """rc low-pass: fc = 159 Hz
V1 in 0 PULSE(0 1 0 1n 1n 1 2)
R1 in out 1k
C1 out 0 1u
.tran 10u 5m
.measure tran trise TRIG v(out) VAL=0.1 RISE=1 TARG v(out) VAL=0.9 RISE=1
.end
"""
run = spice.simulate(deck)            # a deck as text, or a pathlib.Path to a file
for d in run.diagnostics:             # warnings: read them
    print(d)
print(run.measurements)               # [<spice.Measurement trise = 0.00219723 …>]
plot = run.plot("tran")               # also "op", "dc", "ac"
df = plot.df()                        # polars DataFrame: time, v(in), i(v1), v(out)
vout = plot.column("v(out)")          # numpy array, zero-copy
assert abs(run.measurement("trise").value - 2.2e-3) < 1e-4
```

A plot of the waveform, when the user wants to see it (matplotlib is not a dependency
of `spice3`):

```python skip
import matplotlib.pyplot as plt
fig, ax = plt.subplots(figsize=(6, 3))
ax.plot(df["time"] * 1e3, df["v(out)"]); ax.set_xlabel("t (ms)"); ax.set_ylabel("v(out) (V)")
fig.savefig("rc.png", dpi=150, bbox_inches="tight")
```

Sweeps and Monte Carlo — one deck, many runs, in parallel and reproducible:

```python
import spice

deck = """divider with 5 % resistors
.param rv={gauss(1k, 0.05, 3)}
V1 in 0 DC 10
R1 in out {rv}
R2 out 0 {rv}
.op
.end
"""
mc = spice.sweep(deck, {"seed": range(1, 201)}, threads=0)   # 200 draws
vout = mc.df("op")["v(out)"]
print(vout.mean(), vout.std())        # about 5 V and 60 mV (5 V * 1.67 % / sqrt 2)

one = spice.simulate(deck, options={"seed": 17})             # one draw, repeatable
```

`spice.sweep(deck, {"name": values})` sweeps a `.param` the same way (a grid over
several names; `mode="zip"` pairs them).

A figure: `spice.pic.extract(source)` gives `.netlist` and `.diagnostics`;
`spice.simulate(extraction)` runs it; `spice.pic.render(source)` is the SVG. For a
Circuit_macros figure pass `m4={"include_dirs": [CM], "inputs": ["svg.m4"]}` (or `m4=True`
when the figure includes nothing).

The other way, a deck drawn as a figure: `drawn = spice.pic.draw(deck)` gives
`drawn.pic` (the source), `drawn.layout` and `drawn.warnings`; `drawn.extract()` is the
extraction, ready for `spice.simulate`. A deck that cannot be drawn raises
`spice.pic.DrawError`, whose `cards` name what stands in the way. `layout="grid"`
asks for the grid.

## R

```r
library(spice)

deck <- "rc low-pass: rise time 2.2*R*C = 2.2 ms
V1 in 0 PULSE(0 1 0 1n 1n 1 2)
R1 in out 1k
C1 out 0 1u
.tran 10u 5m
.measure tran trise TRIG v(out) VAL=0.1 RISE=1 TARG v(out) VAL=0.9 RISE=1
.end
"
run <- spice_run(deck)                # the deck as one string, or a path to a file
run$diagnostics                       # tibble of warnings: read it
run$measurements                      # tibble: name, value, trig, targ, at, ...
stopifnot(abs(run$measurements$value[1] - 2.2e-3) < 1e-4)
long <- spice_tidy(run)               # long tibble: plot, point, scale_name, scale, variable, type, value
wide <- spice_wide(run, "tran")       # one column per variable: time, v(in), i(v1), v(out)
plot <- spice_plots(run)[[1]]         # a spice_plot; ggplot2::autoplot(plot) draws it

op <- spice_run("divider: 7.5 V
V1 in 0 DC 10
R1 in out 1k
R2 out 0 3k
.op
.end
")
spice_op(op)                          # named vector: v(in), i(v1), v(out)
```

A figure and a Monte Carlo — these need version 0.2.0 or later (see below):

```r
library(spice)

fig <- spice_pic("spice = 1
In: (0,1.5); Out: (2.5,1.5)
V1: vsource(In, (0,0), DC 10)
R1: resistor(In, Out, 1k)
R2: resistor(Out, (2.5,0), 3k)
line from V1.N to R2.N
ground((1.25,0))
.op
")                                    # the figure as text, or a path; prints the netlist
spice_op(spice_run(fig))
svg <- spice_pic_svg(fig)             # the drawing, as SVG text

mc_deck <- "divider with 5 % resistors
.param rv={gauss(1k, 0.05, 3)}
V1 in 0 DC 10
R1 in out {rv}
R2 out 0 {rv}
.op
.end
"
mc <- spice_sweep(mc_deck, seed = 1:200, .threads = 0)       # 200 draws
vout <- subset(spice_tidy(mc), variable == "v(out)")$value
c(mean(vout), sd(vout))               # about 5 V and 60 mV
spice_op(spice_run(mc_deck, options = list(seed = 17)))      # one draw, repeatable
```

- **Which version**: CRAN has 0.1.0, which runs decks and pic figures but has an older
  engine: no random functions (`gauss(…)` in a `.param` is a parse error there), no
  seed, no `.four` (`spice_fourier()`), no m4 figures. Those need 0.2.0, which until it
  reaches CRAN is the development version in the `r/` folder of the dune repository (it
  compiles Rust) — the user's choice to install. `packageVersion("spice")` says which
  one is loaded.
- A Circuit_macros figure: `spice_pic("fig.m4", m4 = list(include_dirs = CM, inputs =
  "svg.m4"))`.
- A deck drawn as a figure (0.2.0): `drawn <- spice_draw(deck)`, then
  `spice_run(spice_pic(drawn$pic, includes = drawn$includes))`.
- `spice_fourier(plot, 60, "v(out)")` gives the harmonics of a transient plot as a
  tibble; a `.four` card in the deck lands in `run$fourier`.
- In Quarto and R Markdown a ```` ```{spice} ```` chunk holds a deck — or, from 0.2.0, a
  figure that is drawn in the document and simulated from the same text.

## JavaScript

```js
import { ready, simulate, simulatePic, renderPic, drawDeck } from '@strategicprojects/dune-sim';
await ready();                          // Node: pass the bytes of pkg/dune_wasm_bg.wasm
const run = simulate(deck, { options: { seed: 7 } });
// { plots: [{ plotname, variables, columns }], measurements, fourier, diagnostics, seed }
const fig = simulatePic(picSource);     // the same, plus fig.pic.netlist and fig.pic.diagnostics
const svg = renderPic(picSource);
const drawn = drawDeck(deck);           // { pic, layout, warnings }: a deck as a figure, verified
```

There is no file system in the browser: `.include` files go in `{ includes: { "name":
text } }`.

## Rawfiles

`-r out.raw` (on `dune -b` and on `dune pic --run`) writes SPICE3's binary rawfile, which ngspice, gwave and the usual viewers
open. `spice.simulate` and `spice_run` return the same plots in memory, so a script
rarely needs the file.

## Comparing with ngspice

The same deck runs under `ngspice -b deck.cir`. Add `.options compat=spice3` on dune's
side for a digit-by-digit comparison (dune's default transient method is TR-BDF2,
ngspice's the trapezoidal rule). Random functions will not agree: the generators differ.
The differences dune keeps on purpose are listed in
https://github.com/milkway/dune/blob/main/corpus/KNOWN_DIFFS.md.
