.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a bidirectional suppressor clamps a 30 V source either way
spice_rev(V1, DC 30, `source(up_ elen); llabel(-,v_s,+)')
spice_elem(R1, 1k, `resistor(right_ elen); llabel(,R_1,)')
Out: Here
spice_sub2(X1, sp_tvs bv=12, `diode(down_ elen,B)')
line to V1.N
spice_ground
spice_cards(`.include libspice.sub
.dc V1 -30 30 60
.print dc v(Out)')
.PE
