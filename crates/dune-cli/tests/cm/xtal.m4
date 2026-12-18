.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a crystal in series with a load: the dip of its impedance at 10 MHz
spice_rev(V1, DC 0 AC 1, `source(up_ elen); llabel(-,v_s,+)')
spice_sub2(X1, sp_xtal, `xtal(right_ elen)')
Out: Here
spice_elem(R1, 50, `resistor(down_ elen); llabel(,R_1,)')
line to V1.N
spice_ground
spice_cards(`.include libspice.sub
.ac lin 3 9.9Meg 10.1Meg
.print ac vm(Out)')
.PE
