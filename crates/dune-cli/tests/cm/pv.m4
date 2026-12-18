.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a photovoltaic cell on a load: a current source until the diode takes over.
# The + of the subcircuit is where the stroke starts
Out: Here
spice_sub2(X1, sp_pv iph=1, `pvcell(down_ elen)')
spice_ground
move to Out
line right_ elen
spice_elem(R1, 0.1, `resistor(down_ elen); llabel(,R_1,)')
spice_ground
spice_cards(`.include libspice.sub
.dc R1 0.1 10 9.9
.print dc v(Out)')
.PE
