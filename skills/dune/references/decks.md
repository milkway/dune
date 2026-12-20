# Writing a deck

dune reads SPICE3f5's netlist language as ngspice reads it: a deck that runs under
`ngspice -b` runs here. This page is the working subset; the full coverage is at
https://milkway.github.io/dune/.

## Shape

```spice
divider: Vout = 10 * 3k/(1k+3k) = 7.5 V
* a line starting with * is a comment; $ starts one at the end of a line
V1 in 0 DC 10
R1 in out 1k
R2 out 0 3k
.op
.end
```

- Line 1 is the title, whatever it says. An element written there is lost with no
  message.
- A line starting with `+` continues the previous one.
- Names and keywords do not tell upper case from lower.
- Numbers take a scale letter: `t g meg k m u n p f a` (10¹², 10⁹, 10⁶, 10³, 10⁻³,
  10⁻⁶, 10⁻⁹, 10⁻¹², 10⁻¹⁵, 10⁻¹⁸). Letters after it are ignored (`10kohm`, `1uF`).
  **`m` is milli, `meg` is mega.**

## Elements

| Card | Meaning |
|---|---|
| `R1 a b 1k` · `C1 a b 1u [IC=0]` · `L1 a b 1m [IC=0]` | passives; `IC` is the initial condition a `UIC` transient uses |
| `K1 L1 L2 0.99` | coupling between two inductors |
| `V1 p n DC 5` · `I1 p n DC 1m` | sources; current flows from `p` through the source to `n` |
| `D1 anode cathode MODEL` | diode |
| `Q1 c b e MODEL` | bipolar transistor |
| `M1 d g s b MODEL W=10u L=1u` | MOSFET |
| `J1 d g s MODEL` | JFET |
| `E1 p n cp cn gain` · `G1 p n cp cn gm` | voltage-controlled voltage / current source |
| `F1 p n Vsense gain` · `H1 p n Vsense r` | current-controlled: the current is the one through the V source named |
| `S1 p n cp cn MODEL` | voltage-controlled switch (`.model SW1 SW(RON=1 ROFF=1meg VT=2.5)`) |
| `B1 p n V=v(a)*v(b)` or `I=…` | behavioural source: an expression of node voltages and branch currents, written bare — a `{param}` is not read inside it |
| `T1 p1 n1 p2 n2 Z0=50 TD=1n` | ideal transmission line |
| `X1 n1 n2 … NAME [param=value]` | an instance of a `.subckt` |

The current through an element is read through a voltage source: `i(V1)`. To read a
branch that has none, put a `Vs a b DC 0` in series and read `i(Vs)`. `i(V1)` is
positive into the + terminal, so a source that delivers power shows a negative current.

## Source waveforms

| Value | Waveform |
|---|---|
| `DC 5` | constant |
| `AC 1` | the stimulus of an `.ac` run (amplitude 1 makes every output a gain); combine: `DC 0 AC 1` |
| `PULSE(v1 v2 delay rise fall width period)` | a step or a square wave |
| `SIN(offset amplitude freq [delay [damping]])` | a sine |
| `EXP(v1 v2 delay1 tau1 delay2 tau2)` | exponential rise and fall |
| `PWL(t1 v1 t2 v2 …)` | straight lines through the points |
| `SFFM(offset amplitude fcarrier mod fsignal)` | frequency modulation |

A step is a pulse with short edges and a long width: `PULSE(0 5 0 1n 1n 1 2)`.

## Models and subcircuits

```spice
common emitter: bias point, Ic about (Vb - 0.7)/Re = 1.4 mA
V1 vcc 0 DC 12
R1 vcc b 47k
R2 b 0 10k
R3 vcc c 4.7k
R4 e 0 1k
Q1 c b e QN
.model QN NPN(IS=1e-14 BF=100 VAF=100)
.op
.end
```

A `.model NAME TYPE(params)` card gives a device its parameters; types are `D`, `NPN`,
`PNP`, `NMOS`, `PMOS`, `NJF`, `PJF`, `SW`, `CSW`. A generic model (the one above) is
fine for a textbook answer; for a real part, ask the user for the manufacturer's
`.model` or `.subckt` and read it with `.include file` or `.lib file section`. BSIM3,
BSIM4 and the open PDK libraries (sky130, gf180mcu) are read as shipped.

```spice
a divider as a subcircuit with a parameter
.subckt div top mid bot r=1k
R1 top mid {r}
R2 mid bot {r}
.ends
V1 in 0 DC 10
X1 in out 0 div r=2k
.op
.end
```

## Analyses

| Card | What it runs |
|---|---|
| `.op` | the DC operating point |
| `.dc V1 0 5 0.1` | sweeps a source (or `.dc V1 0 5 0.1 V2 0 3 1`, two nested) |
| `.tran tstep tstop [tstart [tmax]] [UIC]` | transient; the solver picks its own steps, bounded by `tstep` and by `tmax` when given — a coarse `tstep` rounds peaks off |
| `.ac dec N fstart fstop` | small-signal sweep, N points per decade (`oct`, `lin` too) |
| `.tf v(out) V1` | DC gain, input and output resistance |
| `.noise v(out) V1 dec 10 1 100k` | noise |
| `.four freq v(out)` | harmonics and THD of the last period of the transient |
| `.options temp=85` | the temperature of the run, in °C (default 27) |

A transient starts from the operating point. To start from given states instead
(a discharged capacitor under a DC source), write the `IC=` on the elements and `UIC`
on the card:

```spice
charging from zero: v(out) at t = tau is 5*(1 - 1/e) = 3.16 V
V1 in 0 DC 5
R1 in out 1k
C1 out 0 1u IC=0
.tran 10u 3m UIC
.measure tran vtau FIND v(out) AT=1m
.end
```

dune integrates a transient with TR-BDF2 and flips a switch at the instant its control
crosses the threshold. `.options compat=spice3` restores SPICE3f5's defaults (the
trapezoidal rule, switches on the time grid) — use it to compare with ngspice digit by
digit.

## Asking for the answer: `.print` and `.measure`

`.print tran v(out) i(V1)` prints a table (also `.print dc …`, `.print ac …`). In an AC
run a vector is complex: `vdb(out)` is the gain in dB, `vm(out)` the magnitude,
`vp(out)` the phase **in radians**, `vr`/`vi` the parts.

`.measure` gives one number, which is what a question usually wants:

| Card | Gives |
|---|---|
| `.measure tran tr TRIG v(out) VAL=0.5 RISE=1 TARG v(out) VAL=4.5 RISE=1` | a time between two crossings (rise time, delay) |
| `.measure tran vmax MAX v(out)` · `MIN` · `PP` · `AVG` · `RMS` | over the run, or over `FROM=2m TO=5m` |
| `.measure tran v1 FIND v(out) AT=1m` | a value at a time |
| `.measure tran t1 WHEN v(out)=2.5 CROSS=1` | the time of a crossing (`RISE=`, `FALL=`, `LAST`) |
| `.measure tran vmax MAX v(out)` prints `at=` too | the time (or frequency) of the extreme: the peak time, a resonance |
| `.measure tran ts WHEN v(out)=4.9 CROSS=LAST` | the last crossing: settling within 2 % of 5 V is the later of this and the same at `5.1` |
| `.measure ac f3db WHEN vdb(out)=-3.01` | the cutoff of a filter with 0 dB passband (half power is −3.01 dB, not −3) |
| `.measure ac flo WHEN vdb(out)=-3.01 RISE=1` · `fhi … FALL=1` | the two edges of a band-pass |
| `.measure ac bw TRIG vdb(out) VAL=-3.01 RISE=1 TARG vdb(out) VAL=-3.01 FALL=1` | its bandwidth |
| `.measure ac g1k FIND vdb(out) AT=1k` | the gain at a frequency |

Measure a steady-state quantity after the start-up transient: `FROM=` a few time
constants in.

A measure cannot compute from another: `.measure … PARAM='…'` is refused (`param/expr
measurements are not supported yet`). An overshoot in percent, or a level of "peak
− 3 dB" when the passband is not 0 dB, takes arithmetic on the printed numbers, a
second run with the level typed in, or Python (`references/run.md`).

```spice
half-wave rectifier: harmonics; the average is a little under (5 - 0.7)/pi = 1.37 V
V1 in 0 SIN(0 5 60)
D1 in out DMOD
R1 out 0 1k
.model DMOD D(IS=1e-14)
.tran 0.1m 50m
.four 60 v(out)
.measure tran vavg AVG v(out) FROM=16.667m TO=50m
.end
```

## Parameters and expressions

`{…}` holds an expression anywhere a card takes a number.

```spice
a filter designed from its cutoff: f3 must come out at 1 kHz
.param pi=3.14159265 fc=1k c=100n
.param r={1/(2*pi*fc*c)}
V1 in 0 DC 0 AC 1
R1 in out {r}
C1 out 0 {c}
.ac dec 50 10 100k
.measure ac f3 WHEN vdb(out)=-3.01
.end
```

- **No built-in constants**: `pi` and `e` are names you define.
- Operators `+ - * / % ^`, comparisons, `&& || !`, `c ? a : b`. `^` takes the base by
  its magnitude (`(-2)^3` is 8); `pow(a,b)` is C's.
- Functions: `sqrt abs sqr exp ln log log10 sin cos tan asin acos atan sinh cosh tanh
  floor ceil int nint sgn min max pow pwr`. `log` is the natural logarithm. There is no
  `atan2`, `round`, `if` or `rand` (ngspice 47 has none either); `.func name(a,b) {…}`
  makes more.
- Full reference: https://milkway.github.io/dune/expressions/.

## Tolerances and Monte Carlo

| Function | Draws |
|---|---|
| `agauss(nom, avar, sigma)` | Gaussian; `avar` is `sigma` standard deviations, absolute |
| `gauss(nom, rvar, sigma)` | the same with a relative deviation: `gauss(1k, 0.05, 3)` is 5 % at 3σ |
| `aunif(nom, avar)` · `unif(nom, rvar)` | uniform, absolute or relative |
| `limit(nom, avar)` | one of the two extremes |

```spice
divider with 5 % resistors: 5 V nominal, each run one draw
.param rv={gauss(1k, 0.05, 3)}
V1 in 0 DC 10
R1 in out {rv}
R2 out 0 {rv}
.options seed=7
.op
.end
```

- **Without a seed the functions give their nominal value**, with a warning: a deck
  gives the same numbers twice. `.options seed=N` draws, reproducibly; `seed=random`
  picks a seed and prints it. (ngspice draws anew at every run.)
- A `.param` whose own expression calls a random function is drawn **again at every
  use**: `R1` and `R2` above are two different resistors. A parameter that only reads
  it (`.param pair={rv}`) keeps one draw: every use of `pair` is the same value —
  that is a matched pair.
- N runs: sweep the seed from Python or R (`references/run.md`); the command line
  runs one draw per call.

## When it fails

| Message or symptom | Cause and fix |
|---|---|
| a source or element seems absent, a node reads 0 | the deck has no title line: the first card was taken as the title |
| `singular matrix: check node X` | X has no DC path to ground (no node `0` at all; a node between capacitors only may also float), or voltage sources / inductors form a loop. Add the ground, a large resistor to it (`Rleak x 0 1g`), or a small series resistor in the loop |
| `unable to find definition of model` | the `.model` card is missing or misnamed, or its `.include` did not load |
| `resistor has no value` | a card is short of a field |
| `unknown analysis type` on `.print` | `.print` takes `dc`, `ac` or `tran`; an `.op` prints by itself |
| an `.ac` result of exactly 0 | no source has `AC 1` |
| a value 1e9 times off | `M` read as milli: write `meg` |
| a transient that looks jagged or misses a peak | `tstep` too coarse: 50–100 points per period or time constant; or give `tmax` (4th number: `.tran 20u 1m 0 0.2u`) |
| `-r file` and nothing on the screen | with a rawfile, `.op` and `.print` go to the file only; run without `-r` |
| `.measure … failed!` (`out of interval`), and the exit code is still 0 | the crossing never happens in the run: lengthen `tstop`, check the level. Read the output, not the exit code |
| no convergence at the operating point | give the nonlinear nodes a start, `.nodeset v(out)=2.5`, or ramp the supply in a transient |

A series capacitor's far node, a current source into a capacitor: dune may solve these
through its minimum conductance and report a number without a warning. A node with no
resistive path to ground gives a number that means nothing — check the topology, not
only the exit code.
