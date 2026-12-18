.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a matched line: the step arrives one delay later, at half the source
spice_rev(V1, PULSE(0 2 0 1p 1p 1 2), `source(up_ elen); llabel(-,v_s,+)')
spice_elem(R1, 50, `resistor(right_ elen); llabel(,R_1,)')
In: Here
spice_tline(T1, Z0=50 TD=1n, `tline(right_ elen)', V1.N, V1.N)
Out: Here
spice_elem(R2, 50, `resistor(down_ elen); llabel(,R_2,)')
line to V1.N
spice_ground
spice_cards(`.tran 10p 3n
.measure tran early FIND v(Out) AT=0.5n
.measure tran late FIND v(Out) AT=2n')
.PE
