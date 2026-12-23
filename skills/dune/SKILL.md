---
name: dune
description: Simulate electronic circuits with dune, a SPICE3 simulator written in Rust (the same netlists as SPICE3f5 and ngspice; command line, Python, R, JavaScript). Use this skill whenever the user wants to simulate, analyse or check a circuit — operating point, DC sweep, transient, AC/Bode, a filter's cutoff, rise time, gain, harmonics or THD, tolerances and Monte Carlo — or mentions a SPICE netlist or deck, a `.cir` file, ngspice, `.tran`/`.ac`/`.op`/`.measure`, a schematic that simulates (a pic figure marked `spice = 1`, a Circuit_macros figure), a schematic drawn from a netlist (`dune draw`), or says "simular circuito", "netlist", "resposta em frequência" — even when no tool is named.
license: BSD-3-Clause
metadata:
  version: "0.3"
---

# dune — a circuit in text, numbers out

You write a SPICE deck (or a schematic in pic that carries one), run it with `dune`,
**read the numbers and check them against a hand estimate**, and deliver the deck with
the result. The deck is the artifact: it diffs, anyone can rerun it, and ngspice reads
the same file.

dune is a translation of Berkeley SPICE3f5, with parts from ngspice 47, checked circuit
by circuit against ngspice. Docs: https://milkway.github.io/dune/.

## 1. Decide before writing

- **What number answers the question?** A cutoff frequency, a rise time, a bias point, a
  gain, a THD. Ask the simulator for *that* with a `.measure` card; do not deliver a
  table of 500 points for the user to squint at.
- **Which analysis gives it?**

  | The question | Analysis | Card |
  |---|---|---|
  | bias voltages and currents | operating point | `.op` |
  | a curve against a source or a temperature | DC sweep | `.dc V1 0 5 0.1` |
  | behaviour in time: step, switching, oscillation | transient | `.tran 10u 5m` |
  | gain and phase against frequency (small signal) | AC | `.ac dec 20 1 100k` |
  | harmonics of a periodic waveform | transient + Fourier | `.four 60 v(out)` |
  | spread from part tolerances | Monte Carlo | random functions + a seed |

- **A hand estimate first**, one line: `fc = 1/(2πRC) = 159 Hz`, `τ = RC = 1 ms`,
  `Vout = Vin·R2/(R1+R2)`. Put it in the deck's title (in a figure, a `#` comment). A result far from
  it is a wrong deck until proven otherwise.
- **In a schematic, every label is LaTeX**: `$R_1$`, `$v_o$`, `$10\,\mathrm{k}\Omega$`, and
  above all the polarity signs, `$+$` and `$-$` — never a typed `+` or `-`. The figure
  says `texlabels = 1` (`references/figures.md`).
- **Deck or figure?** A deck when the user wants numbers. A figure (`references/figures.md`)
  when they also want the schematic drawn: one text gives both. When the deck already
  exists, `dune draw` writes the figure from it — do not redraw a netlist by hand.

Then route:

| The task | Read |
|---|---|
| writing a deck: elements, sources, models, analyses, `.measure`, `.four`, parameters, tolerances | `references/decks.md` |
| a schematic that simulates: pic with `spice = 1`, or Circuit_macros in m4; the schematic of a deck that exists (`dune draw`) | `references/figures.md` |
| install; running from the command line, Python, R or JavaScript; sweeps; plots | `references/run.md` |

## 2. Write the deck

```spice
rc low-pass: fc = 1/(2*pi*R*C) = 159 Hz
V1 in 0 DC 0 AC 1
R1 in out 1k
C1 out 0 1u
.ac dec 20 1 100k
.measure ac f3db WHEN vdb(out)=-3.01
.end
```

The rules that are not negotiable:

- **The first line is the title** and is never read as a card. A deck that starts with
  an element loses it silently.
- **There is a node `0`**, the ground, and every node has a DC path to it.
- **Name the nodes** you will read (`in`, `out`), not `1` and `2`.
- `m` is milli and `meg` is mega: `1M` is a thousandth of an ohm.
- An element's first letter is its kind (`R C L V I D Q M …`); first node is the
  positive one (`V1 in 0` is + at `in`; a diode's anode comes first).
- End with `.end`.

## 3. Run and read

```sh
dune -b deck.cir                 # prints .op, .print tables, .measure and .four results
dune -b deck.cir -r out.raw      # the plots go to a rawfile (SPICE3 format) INSTEAD of the screen
dune pic --run figure.pic --svg figure.svg     # a schematic: extract, simulate, draw
dune draw deck.cir -o figure.pic --svg figure.svg   # a deck, written as a schematic
```

`dune` prints what the deck asks for: an operating point for `.op`, a table for each
`.print`, a value for each `.measure`, a harmonic table for each `.four`. A deck with
only `.tran` prints nothing — add the `.measure` or `.print` that answers the question.
With `-r`, `.op` and `.print` results are written to the file and not printed (only
`.measure` and `.four` still are): run without `-r` to read them.
For the waveform itself (a plot, a data frame), use Python or R (`references/run.md`).

No `dune` binary: do not install it yourself. Tell the user it is missing and point them
to https://milkway.github.io/dune/ (the Homebrew formula of the tap `milkway/tap` — the
plain Homebrew `dune` is the OCaml build system —, a `.deb`, binaries, and the Python, R
and JavaScript packages); the names are in `references/run.md`.

## 4. Check before you believe it

- Is the result within a few percent of the hand estimate? If not, find out why before
  writing a word to the user.
- Warnings are findings: `random functions … at their nominal value` (no seed was
  given), `pin … is dangling` (a figure's wire does not reach).
- `singular matrix: check node X` — X floats: no DC path to ground, or a loop of
  voltage sources and inductors. Fixes in `references/decks.md`.
- A transient: is the step (`.tran` first number) at least 50 points per period or per
  time constant, and does the run last long enough to see the thing settle? A peak or a
  crossing read from a coarse run is off by a fraction of a percent: for a measured
  extreme, shorten the step (or give a `tmax`, the fourth number) and see that the
  number stays.
- An AC run on a nonlinear circuit linearises around the bias point: check `.op` first.
- A figure: rasterize the SVG and look. Are all labels typeset (no dollars showing, no
  plain `+`/`-`), none on top of a wire or a symbol?

## 5. Deliver

The deck (or the figure source) first, then the numbers with their units next to the
hand estimate, then the one command that reproduces them. Say which model values you
assumed (a transistor's `BF`, a diode's `IS`) — a generic `.model` is an assumption,
not the user's part.

## Credits

SPICE3f5: the EECS Department of the University of California, Berkeley (Thomas L.
Quarles and many others). ngspice: the ngspice team and contributors. dune is an
independent project, BSD-3-Clause, https://github.com/milkway/dune.
