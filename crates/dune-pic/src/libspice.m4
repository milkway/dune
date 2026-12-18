divert(-1)
  libspice.m4 -- a Circuit_macros figure as a SPICE circuit.
  dune issue 25, level B: two-terminal elements, transistors, the
  operational amplifier and ground.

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

define(`spice_elem',`$1: [ "$2" colored "none" at Here
  $3
  P: circle invis rad 0 at last line.start; N: circle invis rad 0 at last line.end ] with .P at Here
  move to $1.N')

  The same with P at the far terminal. SPICE names the + of a source
  first, and a source has no + of its own in Circuit_macros (its labels
  say where it is): use spice_elem when the + is where the stroke
  starts, spice_rev when it is where the stroke ends, as in
  `source(up_ elen_); llabel(-,v_s,+)'.
define(`spice_rev',`$1: [ "$2" colored "none" at Here
  $3
  N: circle invis rad 0 at last line.start; P: circle invis rad 0 at last line.end ] with .N at Here
  move to $1.P')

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
define(`spice_bjt',`$1: [ "$2" colored "none" at Here
  T: $3
  C: circle invis rad 0 at T.C; B: circle invis rad 0 at T.B; E: circle invis rad 0 at T.E ]')

  MOSFET (e_fet, d_fet, mosfet): D G S, the bulk tied to the source.
define(`spice_mos',`$1: [ "$2" colored "none" at Here
  T: $3
  D: circle invis rad 0 at T.D; G: circle invis rad 0 at T.G; S: circle invis rad 0 at T.S
  B: circle invis rad 0 at T.S ]')

  MOSFET with its own bulk terminal (the element must draw one: B).
define(`spice_mos4',`$1: [ "$2" colored "none" at Here
  T: $3
  D: circle invis rad 0 at T.D; G: circle invis rad 0 at T.G; S: circle invis rad 0 at T.S
  B: circle invis rad 0 at T.B ]')

  JFET (j_fet): D G S.
define(`spice_jfet',`$1: [ "$2" colored "none" at Here
  T: $3
  D: circle invis rad 0 at T.D; G: circle invis rad 0 at T.G; S: circle invis rad 0 at T.S ]')

  Operational amplifier (opamp), a subcircuit with the nodes in the
  order + - out: In2 is the + input of Circuit_macros' opamp, In1 the -
  (give $4 as R when the element is drawn with its R option, which
  swaps them).
define(`spice_opamp',`$1: [ "$2" colored "none" at Here
  T: $3
  Inp: circle invis rad 0 at ifelse(`$4',R,`T.In1',`T.In2'); Inm: circle invis rad 0 at ifelse(`$4',R,`T.In2',`T.In1')
  Out: circle invis rad 0 at T.Out ]')

  Node 0, with the ground symbol, at the current position.
define(`spice_ground',`{ [ Gnd: circle invis rad 0 at Here; ground ] with .Gnd at Here }')
divert(0)dnl
