# Install and run

One engine under every interface: a deck gives the same numbers in all of them.

| Interface | Install | Good for |
|---|---|---|
| `dune` command | `brew install milkway/tap/dune` (macOS, Linux) · `.deb` (`dune-spice`), static Linux binary, macOS and Windows binaries at https://github.com/milkway/dune/releases/latest | a number, a table, a rawfile |
| Python `spice3` (`import spice`) | `pip install spice3` | data frames, plots, sweeps, Monte Carlo |
| R `spice` | `install.packages("spice")` | tibbles, ggplot2, `{spice}` chunks in Quarto / R Markdown |
| JavaScript `@strategicprojects/dune-sim` | `npm i @strategicprojects/dune-sim` | the browser and Node (WebAssembly) |
| Rust `dune-core`, `dune-netlist`, `dune-pic` | `cargo add dune-core dune-netlist` | embedding |

`brew install dune` and Debian's `dune` are the OCaml build system: use the tap and the
`dune-spice` package. If a `dune` on the PATH answers with OCaml's help, it is the wrong
one.

## Command line

```sh
dune -b deck.cir                  # run; prints what the deck asks for
dune -b deck.cir -r out.raw       # the plots go to a SPICE3 rawfile instead of the screen
dune pic figure.pic               # the netlist of a figure (spice = 1)
dune pic --run figure.pic --svg figure.svg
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
Circuit_macros figure pass `m4=True` or `m4={…}` with the include directories.

## R

```r
library(spice)
run <- spice_run("rc.cir")            # a path, or the deck as one string
spice_tidy(run)                       # long tibble: plot, variable, scale, value
spice_wide(run, "tran")               # one column per variable
spice_op(run)                         # the operating point
fig <- spice_pic("figure.pic")        # a pic figure marked spice = 1
spice_run(fig)
mc <- spice_sweep(deck, seed = 1:200, .threads = 0)
```

`autoplot()` gives a quick look with ggplot2. In Quarto and R Markdown a
```` ```{spice} ```` chunk holds a deck — or, in the development version, a figure that
is drawn in the document and simulated from the same text.

## JavaScript

```js
import { ready, simulate, simulatePic, renderPic } from '@strategicprojects/dune-sim';
await ready();                          // Node: pass the bytes of pkg/dune_wasm_bg.wasm
const run = simulate(deck, { options: { seed: 7 } });
// { plots: [{ plotname, variables, columns }], measurements, fourier, diagnostics, seed }
const fig = simulatePic(picSource);     // the same, plus fig.pic.netlist and fig.pic.diagnostics
const svg = renderPic(picSource);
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
