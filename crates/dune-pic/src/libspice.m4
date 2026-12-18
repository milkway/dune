divert(-1)
  libspice.m4 -- a Circuit_macros figure as a SPICE circuit.
  Prototype (dune issue 25, level B): two-terminal elements and ground.

  Loaded after Circuit_macros (`include(libspice.m4)' after the
  configuration file). The element is drawn by Circuit_macros,
  unchanged, inside a block that says what it is for SPICE:

    spice_elem(R1, 1k,   `resistor(right_ elen_); llabel(,R_1,)')
    spice_src(V1, DC 10, `source(up_ elen_); llabel(-,v_s,+)')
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

  The same with P at the far terminal: Circuit_macros draws a source
  with its + at the end of the stroke, and SPICE names the + first.
define(`spice_src',`$1: [ "$2" colored "none" at Here
  $3
  N: circle invis rad 0 at last line.start; P: circle invis rad 0 at last line.end ] with .N at Here
  move to $1.P')

  Node 0, with the ground symbol, at the current position.
define(`spice_ground',`{ [ Gnd: circle invis rad 0 at Here; ground ] with .Gnd at Here }')
divert(0)dnl
