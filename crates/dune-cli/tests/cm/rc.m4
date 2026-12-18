.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
spice_rev(V1, DC 0 AC 1, `source(up_ elen); llabel(-,v_s,+)')
spice_elem(R1, 1k, `resistor(right_ elen); llabel(,R,)')
Out: Here
spice_elem(C1, 1u, `capacitor(down_ elen); rlabel(,C,)')
line to V1.N
spice_ground
.ac dec 10 1 100k
.print ac vm(Out)
.PE
