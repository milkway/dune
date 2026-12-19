.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a breakover diode under a ramp: it blocks, breaks over near 9 V and stays on
spice_rev(V1, PWL(0 0 10m 20), `source(up_ elen); llabel(-,v_s,+)')
spice_elem(R1, 1k, `resistor(right_ elen); llabel(,R_1,)')
Out: Here
spice_sub2(X1, sp_sus vbo=8, `sus(down_ elen)')
line to V1.N
spice_ground
spice_cards(`.include libspice.sub
.tran 10u 10m
.measure tran peak MAX v(Out)
.measure tran early FIND v(Out) AT=2m
.measure tran late FIND v(Out) AT=9m')
.PE
