# @strategicprojects/dune-sim

> Package name is provisional.

The [Dune](https://github.com/milkway/dune) circuit simulator — a Rust port of
Berkeley SPICE3f5, with parts derived from ngspice-47 (BSIM3v3.3, BSIM4
4.8.3, VDMOS, VBIC, the KSPICE transmission lines, the extended diode,
`.sp`, `.measure`, `.four`) — compiled to WebAssembly. Run a SPICE3 netlist, or extract
the netlist of an [rpic](https://github.com/milkway/rpic-lang) schematic figure
(`spice = 1`) and simulate it. Browser and Node.

```js
import { ready, simulate, extractPic, simulatePic, renderPic } from '@strategicprojects/dune-sim';

await ready(); // Node: await ready(fs.readFileSync(require.resolve('…/pkg/dune_wasm_bg.wasm')))

const deck = simulate('divider\nv1 1 0 dc 10\nr1 1 2 1k\nr2 2 0 1k\n.op\n.end\n');
// { plots: [{ plotname: 'Operating Point', variables, columns, … }], measurements: [], notes, diagnostics }

const figure = `.PS
spice = 1
Vin: (0,1.5); Vout: (2.5,1.5)
V1: vsource(Vin, (0,0), PULSE(0 5 0 1u 1u 10m 20m))
R1: resistor(Vin, Vout, 1k)
C1: capacitor(Vout, (2.5,0), 1u)
line from V1.N to C1.N
ground((1.25,0))
.tran 20u 5m
.PE`;
const { netlist, diagnostics, map } = extractPic(figure);
const run = simulatePic(figure); // simulate's result + { pic: { netlist, diagnostics, map } }
const svg = renderPic(figure);   // <g id="sN"> ids match map
```

With Vite, pass the wasm URL explicitly:

```js
import wasmUrl from '@strategicprojects/dune-sim/pkg/dune_wasm_bg.wasm?url';
await ready(wasmUrl);
```

## API

- `ready(wasm?)` — initialize once (idempotent; a failed init can be retried).
- `ready(wasm, { math: true })` — the math build instead
  (`pkg/dune_wasm_math_bg.wasm`, 6.9 MB against 3.7 MB; gzipped 2.5 MB
  against 1.3 MB): it carries rpic's TeX typesetter (RaTeX). A figure call
  given `texlabels: true` then draws its `$…$` labels as math, as
  `rpic -t` and the `dune` command line do; the lean build draws them as
  written. `hasMath()` says which build is loaded. One build per page or
  worker. Give `extractPic`, `simulatePic`, `Session.fromPic` and
  `renderPic` the same `texlabels`: a typeset label changes the page, and
  the overlay map is that of the page it was extracted with.
- `simulate(netlist, { includes? })` → `{ plots, measurements, fourier, notes, diagnostics, pss }`. Plots
  mirror the SPICE rawfile: `variables` (first = scale) and `columns`
  (numbers, or `[re, im]` pairs in complex plots; NaN/±inf as `null`).
  `includes` maps `.include` paths to file text (there is no file system).
  A `.pss` card gives two plots on this same path: the period
  (`Time Domain Periodic Steady State Analysis`, real, like a `.tran`) and
  its complex harmonics (`Frequency Domain Periodic Steady State Analysis`,
  `[re, im]` pairs, like an `.ac`), and the result's `pss` list gets one
  entry per card: `{ plot, period, t0, residuals, periods }` — the period
  (the shooting's result for an autonomous oscillator), where it starts,
  and the residual and period of each shooting iteration (`[]` without a
  `.pss` card). A shooting that does not converge throws kind `pss` with
  `iterations`, `residuals` and `period` (the last period iterate of an
  autonomous oscillator, `null` for a driven circuit). Python's
  `spice.pss()` and R's `spice_pss()` carry the same numbers.
  `measurements` holds the deck's `.measure` results — the rows Python's
  `Result.measurements` and R's `res$measurements` carry, one per card and
  measured plot:

  ```js
  { name: 'trise', analysis: 'tran', plot: 0, value: 2.1972e-9,
    details: { trig: 1.106e-9, targ: 3.303e-9 } }
  { name: 'never', analysis: 'tran', plot: 0, value: null, details: {},
    error: 'out of interval (WHEN)' }
  ```

  `value` is `null` when the measurement failed (or is not finite);
  `error` is present only on failure; `details` is always an object
  (`trig`/`targ`, `at`, `with`, `from`/`to`, in ngspice's order). A
  `Session` re-measures on every `run()`.
  `fourier` holds the deck's `.four` results (harmonics and THD, with the
  `nfreqs`, `nperiods`, `polydegree` and `fourgridsize` of its `.options`)
  — the rows Python's `Result.fourier` and R's `res$fourier` carry, one per
  harmonic of each vector, `card` counting the `.four` cards from 0:

  ```js
  { card: 0, vector: 'v(out)', harmonic: 1, frequency: 1000,
    magnitude: 0.8463, phase: -32.15, norm_magnitude: 1, norm_phase: 0,
    thd: 0.000637, gridsize: 200, polydegree: 1, nperiods: 1 }
  { card: 0, vector: 'v(7)', harmonic: null, frequency: null, magnitude: null,
    phase: null, norm_magnitude: null, norm_phase: null, thd: null,
    gridsize: null, polydegree: null, nperiods: null,
    error: 'no such vector v(7)' }
  ```

  Phases are in degrees; `thd` is in percent and repeated on each row of a
  vector; `error` is present only on failure (a vector without a table is
  one row of `null`s). A `Session` re-evaluates them on every `run()`.
- `drawDeck(deck, { layout?, columns?, subcktFile?, includes?, verify? })` →
  `{ pic, layout, subckts, subcktFile, warnings }`: the deck written as a
  pic figure marked `spice = 1`, which `extractPic` reads back as the same
  circuit (it is read back before it is returned). `layout` is `wired`
  (nodes as wires, ground below, supplies on top), `grid` (one element per
  cell, pins ending in node names) or `auto`. A deck with subcircuits
  gives their definitions in `subckts`, for the `includes` of `simulatePic`
  under the name `subcktFile`. Throws kind `draw`, with one diagnostic per
  card, for what a figure cannot carry.
- `extractPic(src, { snap?, synclines?, origin?, texlabels? })` → `{ netlist, diagnostics, map }`. `map`
  relates netlist names to the shapes (`<g id="sN">`) of the figure as
  rpic compiles it with the dune prelude: `elements[{ refdes, shapes:
  { start, end } }]` and `nets[{ name, shapes: [n] }]`.
- `simulatePic(src, { snap?, includes? })` → `simulate`'s result plus
  `pic: { netlist, diagnostics, map }`.
- Engine overrides, in the `opts` of every `simulate*` and `Session.from*`
  (0.3.3): `options` — `.options` keys applied after the deck's cards
  (`{ trtol: 1, method: 'gear', temp: 50 }`, °C; a bad entry is a warning
  in `diagnostics`, not a throw; every key a `.options` card takes,
  including `method` (a `.tran` defaults to Dune's `'trbdf2'`),
  `compat: 'spice3'` (the SPICE3f5 defaults: a trapezoidal `.tran`,
  switches flipping on the time grid, no cap on LTRA breakpoints),
  `ltrafit`, `ltrabkrate`,
  `keepopinfo`, `seed`, `notrnoise`, `devnoise` and `devnt`) — and
  `tmaxDivisor` — a number ≥ 1 that
  divides every `.tran`'s maximum step (the card's TMAX, else
  `min(TSTEP, span/50)`). `{ options: { trtol: 1 }, tmaxDivisor: 10 }` is
  bit for bit the deck with `.options trtol=1` and the `.tran` card's TMAX
  at a tenth. On a `Session`, `session.options = {…}` and
  `session.tmaxDivisor = n` change them for the next `run()` without
  reopening (`null` restores the deck's): a "fine steps" toggle.
- Seeded random functions: `options.seed` is exactly `.options seed=` in
  the deck — an integer from 1 to 2^32 − 1 draws the deck's `agauss`,
  `gauss`, `aunif`, `unif` and `limit` from that seed (and seeds the
  transient noise); without a seed they take their nominal value.
  `seed: 'random'`, and a deck that says `.options seed=random`, draw a
  fresh seed from `crypto.getRandomValues` (`Math.random` where Web
  Crypto is missing). Every result carries `seed` (the seed it was drawn
  with, or `null`) and `randomMode` (`'nominal'` | `'seeded'`);
  `{ options: { seed: res.seed } }` repeats a run. A `Session` draws
  once, when it opens.
- `renderPic(src, { synclines?, texlabels? })` → SVG text of the figure, compiled with the dune
  prelude by dune's own rpic — the same compile `map` indexes, so the
  `<g id="sN">` groups always line up with it, whatever rpic version the
  page ships. Any figure rpic accepts renders (`spice = 1` is not
  required); a figure rpic rejects throws kind `pic` with one `compile`
  diagnostic. Supersedes rendering the figure with your own rpic and
  `prelude()` as a named prelude (`preludes: [{ name: "spice.pic", text:
  prelude() }]`); `prelude()` stays exported for that.
- `simulateTyped(netlist, opts?)` / `simulatePicTyped(src, opts?)` → the
  same results, but each plot's `columns` is an `Array` of `Float64Array`s:
  the values in a real plot, interleaved `re, im, re, im, …` (length
  `2 * npoints`) in a complex one; NaN/±inf are kept as such. Each array
  owns its buffer (a copy, not a view of wasm memory, which memory growth
  would detach), so it outlives later calls and moves out of a Worker
  without a copy:

  ```js
  const run = simulateTyped(deck);
  postMessage(run, run.plots.flatMap((p) => p.columns.map((c) => c.buffer)));
  ```

  On a 100k-point, 6-vector `.tran` (Node 24, Apple-silicon Mac):
  `simulate` 230 ms vs `simulateTyped` 178 ms; handing the result over
  costs 15 ms to structured-clone the JSON object (48 ms to
  `JSON.stringify` it) vs 0.8 ms to clone the typed one, ~0 ms to
  transfer it (`npm run bench`).

Errors are thrown as `Error`s with `kind` (`options`, `parse`, `elaborate`,
`analysis`, `pss`, `pic`, `alter`, `internal`), `diagnostics` (with line/column) and, from
`simulatePic`, `pic` (the extraction) once a netlist exists. Pic diagnostics
carry a `kind` (`dangling-pin`, `missing-value`, …) and `end_column`; `file:
null` is the figure itself. Types are in `index.d.ts`.

Simulation runs to completion on the calling thread: call it from a Web
Worker you can terminate.

## Figures written in m4

A figure may be m4 text: your own `define`s, loops and includes over the
prelude's elements. m4 is not part of this package; chain
[`@strategicprojects/rm4`](https://www.npmjs.com/package/@strategicprojects/rm4)
in front and say that its output carries line markers:

```js
import { expand } from '@strategicprojects/rm4';

const m4 = expand(source, { synclines: true, files, include: ['lib'] });
const pic = extractPic(m4.output, { synclines: true, origin: source });
```

With `synclines`, the `#line N "file"` lines m4 writes are read and taken
out, and every position in the result (diagnostics, errors, the range of a
value) names a line of `source`, not of the expanded text. `origin` tells
which lines m4 left untouched: only there do a column and
`map.elements[].value` hold. `simulatePic` and a session opened on a figure take
the same options; `renderPic` takes `synclines` and `texlabels`, and any other key
is an error. The output of GNU m4 (`m4 -s`) works as well.

A figure drawn with [Circuit_macros](https://ctan.org/pkg/circuit-macros)
says which of its elements are SPICE elements with `libspice.m4`, which
this package carries as text (`libspiceM4()`):

```js
// the same text is the file '@strategicprojects/dune-sim/libspice.m4'
const files = { ...circuitMacros, 'libspice.m4': libspiceM4() };
const m4 = expand(source, { synclines: true, files, inputs: ['svg.m4'] });
```

```
include(libspice.m4)
spice_elem(R1, 1k, `resistor(right_ elen_); llabel(,R_1,)')
```

The value keeps its place: `map.elements[].value` is the range of `1k` in
`source`, so an editor can write a new value back.

An element SPICE has no device for is a subcircuit: `spice_sub` takes the
terminals the element names, in the order of the `.subckt` line. The
package carries `libspice.sub` (`libspiceSub()`), with a thyristor, a
Darlington pair, an IGBT, a crystal, a potentiometer, relays, a
photovoltaic cell, a suppressor, a breakover diode, a DIAC, a transmission
gate, a memristor, a gyrator, a unijunction transistor, a tunnel diode,
4-bit and 8-bit converters, a manual contact, a Kelvin resistor, a
feed-through capacitor, a silicon controlled switch, a two-pole
contact, a resistor with two taps, a motor, an amplifier and an
integrator;
a deck that says `.include libspice.sub` finds it without `includes`.
`spice_map` puts the pins of a card on the terminals a block element
names, and `spice_none` keeps a drawing-only element out of the circuit.

```
spice_sub(X1, sp_scr, `thyristor(down_ elen)', A, K, G)
spice_cards(`.include libspice.sub')
```

## Building

```sh
crates/dune-wasm/npm/build.sh   # from the dune repository
cd crates/dune-wasm/npm && npm test
```

## Credits and license

The engine is a derived work: it is translated from SPICE3f5 (© 1985–1991
The Regents of the University of California; Thomas L. Quarles and many
others at UC Berkeley) and, for BSIM3v3.3, the `.sp` analysis, the
operating-point fallback chain, `.measure`, the transient noise sources and
the revisions of several device routines, from ngspice-47 (the ngspice team
and contributors; BSIM3v3.3.0 by the UC Berkeley BSIM Research Group). The
`NOTICE` file of this package lists the upstream files and reproduces their
copyright and licence notices.

Dune is an independent project: it is not affiliated with, sponsored by or
endorsed by the University of California, Berkeley, the UC Berkeley BSIM
Research Group or the ngspice project. The names "SPICE", "SPICE3" and
"ngspice" are used only descriptively, to identify the programs whose
netlist language and behaviour Dune implements.

License: BSD-3-Clause (© André Leite; portions © The Regents of the
University of California and the ngspice contributors).

## rpic version note

The embedded pic prelude relies on troff-style `.`-line passthrough,
available in rpic ≥ 0.13, and is compiled as a named prelude
(`preludes`, rpic ≥ 0.17). Do not put `prelude()` in front of the source
as text: since rpic 0.20 nothing ahead of a source's `.PS` is read, as in
dpic, so the elements would be undefined.
