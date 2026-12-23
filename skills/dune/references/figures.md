# A schematic that simulates

One text draws the circuit and carries its deck. dune reads a figure written in
[rpic](https://rpic.dev)'s pic language, finds the elements, follows the wires and
writes the netlist. Use it when the user wants the drawing *and* the numbers; for
numbers alone a deck is shorter.

```sh
dune pic figure.pic                              # print the extracted netlist
dune pic --run figure.pic --svg figure.svg       # simulate it and draw it
```

**Always read the extracted netlist once** (`dune pic figure.pic`): it shows what dune
understood — which nodes are joined, what each element is worth.

## A figure in pic

```pic
.PS
# RC low-pass: rise time 10-90 % = 2.2*R*C = 2.2 ms
spice = 1
texlabels = 1
In: (0,1.5); Out: (2.5,1.5)
V1: vsource(In, (0,0), PULSE(0 5 0 1u 1u 10m 20m), "$v_i$")
R1: resistor(In, Out, 1k, "$R_1 = 1\,\mathrm{k}\Omega$")
C1: capacitor(Out, (2.5,0), 1u, "$C_1 = 1\,\mu\mathrm{F}$")
line from V1.N to C1.N
ground((1.25,0))
dot at Out
line right 0.5 from Out; "$v_o$" ljust at last line.end + (0.05,0)
.tran 20u 5m
.measure tran trise TRIG v(out) VAL=0.5 RISE=1 TARG v(out) VAL=4.5 RISE=1
.PE
```

## Labels are LaTeX, always

Every label of a schematic is written as TeX math, between dollars, and the figure
says `texlabels = 1`: part names (`$R_1$`), values with their units
(`$1\,\mathrm{k}\Omega$`, `$1\,\mu\mathrm{F}$`), node and signal names (`$v_o$`,
`$V_{CC}$`), and **the polarity signs, `$+$` and `$-$`** — a typed `-` is a hyphen,
shorter and lower than the minus that pairs with a plus. One backslash per command in
the pic source.

- The value on the card stays plain SPICE (`1k`, `PULSE(…)`); the label is the
  *display text*, the optional argument after it.
- An element drawn without a display text shows its raw value (`1k`, `DC 12`): fine
  for a quick check, not for a figure you deliver.
- In a Circuit_macros figure the signs are arguments of the label macros:
  `llabel($-$,$v_s$,$+$)`.
- `dune pic --svg` typesets them (the `dune` command carries the math renderer). Look
  at the PNG: a label that shows its dollars means `texlabels = 1` is missing.

## How it is read


- **`spice = 1`** marks the figure. Without it nothing is extracted.
- **An element is a labelled call**: `R1: resistor(A, B, 1k)`. The label is the SPICE
  name, and **its first letter decides the card** (`R C L V I D Q M J …`): a resistor
  labelled `Load:` is written as an inductor, with no message. The last argument is
  the value or model, copied to the card as written.
- **Pins**: every element exports its terminals as places. Two-terminal elements have
  `.P` (the first point: + of a source, anode of a diode) and `.N`.
- **Wires** are plain `line`s. A line end on a pin, or on a point of another line, is a
  connection; two lines that merely cross are not — put a `dot at` the crossing to join
  them.
- **Node names** are labelled places: `Out: (2.5,1.5)` names the net `Out`, read as
  `v(out)`. Unnamed nets are `n1`, `n2`, ….
- **Ground**: `ground(P)` is node `0`. Do not give the ground net a label of its own.
- **Cards** are lines starting with `.` in column 1, inside the picture: `.tran`,
  `.ac`, `.model`, `.measure`, `.include`. A `+` line in column 1 continues one.
- **Anything else is drawing**: text, a stub with a node's name (`line right 0.5 from
  Out; "$v_o$" ljust at last line.end + (0.05,0)`), a `#` comment with the hand
  estimate. None of it reaches the netlist, whose title is always `* netlist extracted
  by dune-pic`.
- **Look at the drawing** before delivering it: `rsvg-convert figure.svg -o figure.png`
  (or any browser) and read the PNG. A schematic that simulates can still have a label
  on top of a wire.
- Lay it on a 0.5 in grid so that ends meet exactly; a wire that stops short is a
  `pin … is dangling` warning.

## The elements

Two points and a value. The drawing shows the value as written (`2.2k`, `DC 12`); an
optional last argument is a text drawn in its place, which is how a part gets its
name on the schematic: `R1: resistor(In, Out, 2.2k, "$R_1 = 2.2\,\mathrm{k}\Omega$")`,
`V1: vsource(In, (0,0), DC 12, "$12\,\mathrm{V}$")`. The card still takes the value.

| Macro | Card | Pins |
|---|---|---|
| `resistor` `capacitor` `inductor` `diode` | R C L D | `P N` |
| `vsource` (DC, pulse) · `acsource` (sine symbol) · `battery` | V | `P N`, + at P |
| `isource` | I | `P N`, the arrow from P to N |
| `vcvs(P, N, Cp, Cn, gain)` · `vccs(…)` | E, G | `P N Cp Cn` |
| `cccs(P, N, Vname gain)` · `ccvs(…)` | F, H | `P N` |
| `switch(P, N, model)` · `cswitch(P, N, Vname model)` | S, W | `P N` and, drawn beside the contact, `Cp Cn` to wire the control to · `P N` |
| `coupling(L1, L2, k)` | K | none: names two inductors already drawn |
| `bvsource(P, N, V=expression)` · `bisource(P, N, I=expression)` | B | `P N` |
| `tline(P1, P2, Z0=50 TD=1n)` · `ltraline(P1, P2, model)` | T, O (and Y) | `P1 N1 P2 N2`: the two points are the ends of the signal conductor |
| `urc(P1, P2, model L=1m)` | U | `P1 P2 N1`, the plate's terminal beside the strip |
| `cpline(P1, P2, model, n)` | P | n coupled lines of a `cpl` model (1 to 4): `I1 … In Ri O1 … On Ro` |

A centre and a model:

| Macro | Card | Pins |
|---|---|---|
| `npn(At, model)` `pnp` | Q | `C B E` (`npn4`/`pnp4` add the substrate, `S`) |
| `nmos(At, model W=… L=…)` `pmos` | M | `D G S` (the body tied to S; `nmos4`/`pmos4` add `B`; `nmos3`/`pmos3` are the three-node card of a `vdmos` model) |
| `njfet(At, model)` `pjfet` · `nmes` `pmes` | J, Z | `D G S` |
| `opamp(At, subckt)` | X | `Inp Inm Out` |
| `subckt1(P1, name)` … `subckt7(…)` | X | `P1 … PN`, a box with its pins where you put them |

Every transistor macro but the MESFET's has a mirrored twin with the suffix `_m`
(`npn_m`, `pmos4_m`, `njfet_m`, …): the same pins and the same card, the base or gate
at the right. Use it for the right-hand transistor of a differential pair and the
left-hand one of a current mirror, so that the two face each other.

A subcircuit's definition goes in the figure with its cards after a dot and a space
(only a line that starts with `.` passes through a figure), or in a file read with
`.include`:

```pic
.PS
# a divider whose lower arm is a subcircuit: 10 V * 3k/(1k + 3k) = 7.5 V
spice = 1
texlabels = 1
In: (0,1.5); Out: (2,1.5)
V1: vsource(In, (0,0), DC 10, "$10\,\mathrm{V}$")
R1: resistor(In, Out, 1k, "$R_1$")
X1: subckt1(Out, load, "$Z_L$")
ground((0,0))
.subckt load a
. R1 a 0 3k
.ends
.op
.PE
```

```pic
.PS
# common emitter: gain about -R3/R4 = -4.7
spice = 1
texlabels = 1
Q1: npn((3,1.5), QN, "$Q_1$")
Vb: (2,1.5); Vin: (1,1.5); Vout: (3.16,2.4)
V2: acsource((0.3,1.5), (0.3,0), SIN(0 10m 1k), "$v_i$")
C1: capacitor(Vin, Vb, 10u, "$C_1$")
R1: resistor((2,3.5), Vb, 47k, "$R_1$")
R2: resistor(Vb, (2,0), 10k, "$R_2$")
R3: resistor((3.16,3.5), Vout, 4.7k, "$R_3$")
R4: resistor(Q1.E, (3.16,0), 1k, "$R_4$")
V1: vsource((5,3.5), (5,0), DC 12, "$V_{CC}$")
line from V2.P to C1.P
line from C1.N to Q1.B
line from R3.N to Q1.C
line from R1.P to V1.P
line from V2.N to V1.N
dot at R1.N; dot at R3.P; dot at R2.N; dot at R4.N
ground((3.9,0))
.model QN NPN(IS=1e-14 BF=100 VAF=100)
.tran 10u 5m
.measure tran vpp PP v(vout) FROM=2m TO=5m
.PE
```

The drawing language itself (positions, labels, text, margins) is pic: the rpic skill
and https://rpic.dev cover it. Labels: see "Labels are LaTeX" above.

## From a deck to a figure: `dune draw`

When the netlist already exists — the user's `.cir`, or a deck you wrote and checked —
do not redraw it by hand:

```sh
dune draw deck.cir -o figure.pic --svg figure.svg
dune pic --run figure.pic          # the figure is the circuit: it simulates
```

```spice draw
current mirror: Iout = Iref = (5 - 0.65)/4.3k = 1 mA
vcc vcc 0 dc 5
rref vcc ref 4.3k
q1 ref ref 0 qn
q2 out ref 0 qn
rl vcc out 1k
.model qn npn(bf=150)
.op
.end
```

- The figure is **verified before it is written**: it is extracted and compared with
  the deck (elements, values, nodes, models, cards). What you get connects what the
  deck connects.
- It is pic text over the same macros as above, one labelled call per element
  (`Q1: npn_m((2.985,0.75), qn, "q1 qn")`), one wire per node, the cards at the end:
  made to be edited.
- **The labels come out plain** (`"rref 4.3k"`). Before delivering the figure, add
  `texlabels = 1` after `spice = 1` and rewrite each display text as LaTeX
  (`"$R_{ref} = 4.3\,\mathrm{k}\Omega$"`), then run `dune pic --run` again and look
  at the PNG. The display text is the last argument; the value before it is the card's
  and stays.
- A node whose name is not a pic label gets one that is (`1` becomes `N1`, `out`
  becomes `Out`), and the cards that name it follow.
- The layout is chosen for you: supplies on top, ground symbols at the bottom, a
  differential pair symmetric around its tail, a current mirror face to face. When a
  part of it is not what the user wants, a comment in the deck fixes it — `*pic: order
  V1 R1 Q1` (the first columns, left to right), `*pic: level out 2`, `*pic: supply
  vcc`, `*pic: pose R1 up` (or `down`, `flat`), `*pic: layout grid`. To SPICE these are
  comments.
- **What is refused**, with the line of each card in the way: an element inside an
  `.if` block, a controlled source with `POLY` or `VALUE=`, a subcircuit instance of
  more than seven pins, a letter with no macro (`A`, `N`), a `?` or `|` in a value. A
  `.control` block is left out with a warning.
- `dune` alone prints the usage: no `draw` line there means a version older than 0.11
  (the mirrored transistors and a subcircuit's body in the figure need 0.12).
- From Python `spice.pic.draw(deck)`, from R `spice_draw(deck)`, in JavaScript
  `drawDeck(deck)` (`references/run.md`). The page:
  https://milkway.github.io/dune/draw/.

## A Circuit_macros figure (m4)

A figure written with Dwight Aplevich's Circuit_macros simulates too. After m4 an
element is anonymous strokes, so each one is wrapped by a macro of `libspice.m4` that
says what it is to SPICE:

```m4
.PS
include(libspice.m4)
cct_init
spice = 1
texlabels = 1
spice_rev(V1, DC 0 AC 1, `source(up_ elen_, AC); llabel($-$,$v_s$,$+$)')
spice_elem(R1, 1k, `resistor(right_ elen_); llabel(,$R$,)')
Out: Here
spice_elem(C1, 1u, `capacitor(down_ elen_); rlabel(,$C$,)')
line to V1.N
spice_ground
.ac dec 10 1 100k
.measure ac f3db WHEN vdb(out)=-3.01
.PE
```

```sh
dune pic --m4 -I "$CM" svg.m4 fig.m4                 # the netlist
dune pic --m4 -I "$CM" svg.m4 --run fig.m4 --svg fig.svg
```

`$CM` is the Circuit_macros directory (a full TeX Live has it at
`texmf-dist/doc/latex/circuit-macros`; otherwise https://ctan.org/pkg/circuit-macros).
dune expands the m4 itself and serves `libspice.m4` to the `include`.

| Macro | For | Pins |
|---|---|---|
| `spice_elem(name, value, elem)` | any two-terminal element | `P` at its start, `N` |
| `spice_rev(name, value, elem)` | the same, `P` at its end: a source drawn upwards has its + on top | `P N` |
| `spice_ctl(E1, gain, elem, Cp, Cn)` | voltage-controlled source or switch | `P N Cp Cn` |
| `spice_bjt(Q1, model, elem)` | `bi_tr` | `C B E` |
| `spice_mos(M1, model…, elem)` · `spice_mos4` | `e_fet`, `d_fet`, `mosfet` | `D G S` (`B`) |
| `spice_jfet(J1, model, elem)` | `j_fet` | `D G S` |
| `spice_opamp(X1, subckt, elem)` | `opamp` | `Inp Inm Out` |
| `spice_xfmr(L1, v1, L2, v2, K1, k, elem)` | `transformer` | two inductors and their coupling |
| `spice_sub(X1, subckt, elem, t1, …)` | any block element, as a subcircuit | `P1 … PN` on the terminals named |
| `spice_none(elem)` | an element that is drawing only (antenna, heatsink) | none |
| `spice_ground` | the ground | node 0 |

- The element goes **inside** the macro, quoted m4's way (`` `…' ``). Drawn loose, its
  own strokes count as wires and short it.
- Inside a macro `Here` is the element's own origin: compute a length that depends on
  the current position before the call.
- No element may be named `spice` (the figure says `spice = 1`).
- Elements SPICE has no device for (thyristor, relay, crystal, potentiometer, IGBT,
  DIAC, converters, …) come as subcircuits `sp_*` in `libspice.sub`: write `.include
  libspice.sub` among the cards and wrap the element with `spice_sub`. `dune pic
  --libspice-sub` prints the file, each subcircuit with its pins and parameters.
- The inventory of what simulates:
  https://github.com/milkway/dune/blob/main/docs/circuit-macros-elements.md.

## In the browser

https://studio.rpic.dev runs the same engine: a figure with `spice = 1` (pic or m4)
gets a Simulate tab with sliders on the values and probes on the nets. Paste the source
there when the user wants to explore instead of a fixed answer.

## When it fails

| Message | Fix |
|---|---|
| `pin R1.N is dangling: net … reaches no other element pin` | the wire does not end on the pin: use the pin itself (`line from R1.N to …`) or the same coordinates |
| `singular matrix: check node nK` | usually a consequence of the line above; or no `ground(...)` |
| a node-name-conflict warning | a labelled place sits on the ground net, or a place has an element's name |
| two nets that should be one | lines cross without a `dot` |
| a value missing | the value is the last argument of the call: `resistor(A, B, 1k)` |
| an element of the wrong kind in the netlist | the label's first letter is the card's letter: `Rload:` is a resistor, `Load:` an inductor |
