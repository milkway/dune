divert(-1)
  libspice.m4 -- a Circuit_macros figure as a SPICE circuit.
  dune issue 25, level B: two-terminal elements, controlled ones,
  coupled windings, transistors, the operational amplifier and ground.

  Loaded after Circuit_macros (`include(libspice.m4)' after the
  configuration file). The element is drawn by Circuit_macros,
  unchanged, inside a block that says what it is for SPICE:

    spice_elem(R1, 1k,   `resistor(right_ elen_); llabel(,R_1,)')
    spice_rev(V1, DC 10, `source(up_ elen_); llabel(-,v_s,+)')
    spice_ground

  $1 is the SPICE name, $2 the value as the card takes it, $3 the
  element with its labels. Every two-terminal element of Circuit_macros
  ends with an invisible line from its first terminal to its second, so
  inside the block `last line' is the element. The block gets dune's
  pin markers there (P, N) and the value as its first text, which is
  not drawn. The drawing goes on from the far terminal, as it would
  without the block.

  The names start with `spice_' and none is `spice': the figure still
  says `spice = 1'.

`  The same figure in LaTeX: with spice_neutral defined
  (m4 -Dspice_neutral pgf.m4 fig.m4 | dpic -g) the macros draw the
  elements and keep the names (R1.N, Q1.E), and what is only for
  SPICE (the value texts, the cards given to spice_cards) is left out.

  The value of an element: the first text of its block, not drawn.'
define(`spice_value_',`ifdef(`spice_neutral',,`"$1" colored "none" at Here')')

`  SPICE cards (.model, .tran, ...), one a line; quote them:

    spice_cards(`.model qn npn(bf=100)
    .op')

  A card may also be written as a line of the figure, but then dpic
  copies it to the LaTeX it writes.'
define(`spice_cards',`ifdef(`spice_neutral',,`$1')')

define(`spice_elem',`$1: [ spice_value_(`$2')
  $3
  P: circle invis rad 0 at last line.start; N: circle invis rad 0 at last line.end ] with .P at Here
  move to $1.N')

  The same with P at the far terminal. SPICE names the + of a source
  first, and a source has no + of its own in Circuit_macros (its labels
  say where it is): use spice_elem when the + is where the stroke
  starts, spice_rev when it is where the stroke ends, as in
  `source(up_ elen_); llabel(-,v_s,+)'.
define(`spice_rev',`$1: [ spice_value_(`$2')
  $3
  N: circle invis rad 0 at last line.start; P: circle invis rad 0 at last line.end ] with .N at Here
  move to $1.P')

`  A two-terminal element with a controlling pair: a voltage-controlled
  source (E, G) or a voltage-controlled S element, whose value is its
  model:

    spice_ctl(E1, 10, `consource(up_ elen_)', Cp, Cn)

  $4 and $5 are the + and - of the controlling voltage, positions of
  the figure. P is where the stroke starts, as in spice_elem. What is
  controlled by a current (F, H, W) takes spice_elem: its value names
  the controlling V element (spice_elem(F1, Vsense 50, ...)).'
define(`spice_ctl',`spice_cpx_ = ($4).x - Here.x; spice_cpy_ = ($4).y - Here.y
spice_cnx_ = ($5).x - Here.x; spice_cny_ = ($5).y - Here.y
$1: [ spice_value_(`$2')
  $3
  P: circle invis rad 0 at last line.start; N: circle invis rad 0 at last line.end
  Cp: circle invis rad 0 at (P.x + spice_cpx_, P.y + spice_cpy_)
  Cn: circle invis rad 0 at (P.x + spice_cnx_, P.y + spice_cny_) ] with .P at Here
  move to $1.N')

`  Two coupled windings: two inductors and their coupling. $1, $2 are
  the primary and its inductance; $3, $4 the secondary; $5, $6 the
  coupling and its coefficient; $7 the element. The primary runs from
  P1 to P2 of the element ($1.P, $1.N), the secondary from S1 to S2
  ($3.P, $3.N); what else Circuit_macros names there is under $1.T.
  It ends at the block, as the transistors do:

    spice_xfmr(L1, 10m, L2, 40m, K1, 0.99, `transformer(down_ elen_)')'
define(`spice_xfmr',`$1: [ spice_value_(`$2')
  T: $7
  P: circle invis rad 0 at T.P1; N: circle invis rad 0 at T.P2 ]
$3: [ spice_value_(`$4')
  P: circle invis rad 0
  N: circle invis rad 0 at (P.x + $1.T.S2.x - $1.T.S1.x, P.y + $1.T.S2.y - $1.T.S1.y) ] with .P at $1.T.S1
$5: [ spice_value_(`$1 $3 $6')
  Mutual: circle invis rad 0 ] with .Mutual at $1.T.c
move to $1.T.c')

  Elements with three or more terminals. Circuit_macros draws each as
  a block with its terminals as labels (E, B, C; S, D, G; In1, In2,
  Out). The macro keeps that block, as T, inside one of its own with
  dune's pin markers on those terminals, in the order of the card. It
  ends at the block, so it is placed like the element itself:

    spice_bjt(Q1, qn, `bi_tr(up_)') with .B at Rb.N
    line from Q1.E down_ elen_/2

  `Q1.C', `Q1.B', `Q1.E' are the terminals; what else the element
  names is under T (`Q1.T.Bulk').

  Bipolar transistor (bi_tr and its kin): C B E.
define(`spice_bjt',`$1: [ spice_value_(`$2')
  T: $3
  C: circle invis rad 0 at T.C; B: circle invis rad 0 at T.B; E: circle invis rad 0 at T.E ]')

  MOSFET (e_fet, d_fet, mosfet): D G S, the bulk tied to the source.
define(`spice_mos',`$1: [ spice_value_(`$2')
  T: $3
  D: circle invis rad 0 at T.D; G: circle invis rad 0 at T.G; S: circle invis rad 0 at T.S
  B: circle invis rad 0 at T.S ]')

  MOSFET with its own bulk terminal (the element must draw one: B).
define(`spice_mos4',`$1: [ spice_value_(`$2')
  T: $3
  D: circle invis rad 0 at T.D; G: circle invis rad 0 at T.G; S: circle invis rad 0 at T.S
  B: circle invis rad 0 at T.B ]')

  JFET (j_fet): D G S.
define(`spice_jfet',`$1: [ spice_value_(`$2')
  T: $3
  D: circle invis rad 0 at T.D; G: circle invis rad 0 at T.G; S: circle invis rad 0 at T.S ]')

  Operational amplifier (opamp), a subcircuit with the nodes in the
  order + - out: In2 is the + input of Circuit_macros' opamp, In1 the -
  (give $4 as R when the element is drawn with its R option, which
  swaps them).
define(`spice_opamp',`$1: [ spice_value_(`$2')
  T: $3
  Inp: circle invis rad 0 at ifelse(`$4',R,`T.In1',`T.In2'); Inm: circle invis rad 0 at ifelse(`$4',R,`T.In2',`T.In1')
  Out: circle invis rad 0 at T.Out ]')

  A subcircuit with any element as its drawing: $1 the name (X...),
  $2 the subcircuit, $3 the element, and from $4 on the terminals the
  element names, in the order of the `.subckt' line (up to sixteen):

    spice_sub(X1, sp_scr, `thyristor(up_ elen)', A, K, G)

  The nodes are `X1.P1', `X1.P2'..., and what the element names is
  under T (`X1.T.G'). It ends at the block, as the transistors do.
  The body of the subcircuit comes from a file: `.include libspice.sub'
  for the ones dune carries (sp_scr, sp_darlington, sp_igbt, sp_xtal,
  sp_pot, sp_relay, sp_relay2, sp_relay_2no, sp_pv, sp_tvs, sp_sus,
  sp_diac, sp_tgate, sp_memristor, sp_gyrator, sp_ujt, sp_tunnel,
  sp_dac4, sp_adc4, sp_dac8, sp_adc8, sp_relay_2co, sp_contact,
  sp_kelvin, sp_ftcap, sp_scs, sp_contact2, sp_tap2, sp_motor, sp_amp,
  sp_integrator), or a file of yours. A subcircuit cannot have the
  name of a macro of Circuit_macros (scr, igbt, xtal): m4 would expand it.
define(`spice_sub',`$1: [ spice_value_(`$2')
  T: $3
  spice_pins_(1, shift(shift(shift($@)))) ]')
define(`spice_pins_',`ifelse(`$2',,,`P$1: circle invis rad 0 at T.$2
  spice_pins_(incr($1), shift(shift($@)))')')

`  The same for a two-terminal element (xtal, pvcell, memristor): the
  first node is where the stroke starts, and the drawing goes on from
  the far terminal, as with spice_elem:

    spice_sub2(X1, sp_xtal, `xtal(right_ elen)')'
define(`spice_sub2',`$1: [ spice_value_(`$2')
  $3
  P1: circle invis rad 0 at last line.start; P2: circle invis rad 0 at last line.end ] with .P1 at Here
  move to $1.P2')

`  A two-terminal element that is several statements and labels its
  own block, with more terminals inside it than its two ends: scr, scs,
  thyristor_t. Give T as the label of that block; the terminals follow
  as in spice_sub. It is placed from its first terminal to its second,
  and the others are P3 and on:

    spice_subt(X1, sp_scr, `scr(down_ elen,,T)', A, K, G)'
define(`spice_subt',`$1: [ spice_value_(`$2')
  $3
  spice_pins_(1, shift(shift(shift($@)))) ] with .P1 at Here
  move to $1.P2')

`  A transmission line (T, or O with a model) drawn by a two-terminal
  element (tline, delay). The stroke is the signal conductor, from port
  1 to port 2; $4 and $5 are positions of the figure, the return of
  each port:

    spice_tline(T1, Z0=50 TD=1n, `tline(right_ elen)', Gin, Gout)'
define(`spice_tline',`spice_cpx_ = ($4).x - Here.x; spice_cpy_ = ($4).y - Here.y
spice_cnx_ = ($5).x - Here.x; spice_cny_ = ($5).y - Here.y
$1: [ spice_value_(`$2')
  $3
  P1: circle invis rad 0 at last line.start; P2: circle invis rad 0 at last line.end
  N1: circle invis rad 0 at (P1.x + spice_cpx_, P1.y + spice_cpy_)
  N2: circle invis rad 0 at (P1.x + spice_cnx_, P1.y + spice_cny_) ] with .P1 at Here
  move to $1.P2')

  Any element drawn as a block, with each pin of the card on a terminal
  the element names: after the element come `pin=terminal' pairs, the
  pins being those of the card ($1's first letter says which: P N for
  R C L V I D, D G S B for M, C B E for Q, D G S for J):

    spice_map(L1, 10m, `relaycoil', P=V1, N=V2)
    spice_map(M1, pmod, `ptrans(right_ elen)', D=A, G=G, S=B, B=B)

  It ends at the block; the terminals are `L1.P', `L1.N', and what the
  element names is under T.
define(`spice_map',`$1: [ spice_value_(`$2')
  T: $3
  spice_mapped_(shift(shift(shift($@)))) ]')
define(`spice_mapped_',`ifelse(`$1',,,`patsubst(`$1',`^ *\([A-Za-z0-9_]+\) *= *\([A-Za-z0-9_]+\) *$',`\1: circle invis rad 0 at T.\2')
  spice_mapped_(shift($@))')')

`  An element that is drawing only (an antenna, a heat sink, a lamp
  beside the circuit): nothing of it is a wire or a node. Without this
  its lines would be wires, and short what they touch.

    spice_none(`antenna') with .T.T at Here

  The element is T inside the block, as in the macros above (the
  antenna's own T is `T.T').'
define(`spice_none',`[ ifdef(`spice_neutral',,`Drawing: circle invis rad 0 at Here')
  T: $1 ]')

  Node 0, with the ground symbol, at the current position.
define(`spice_ground',`{ [ Gnd: circle invis rad 0 at Here; ground ] with .Gnd at Here }')
divert(0)dnl
