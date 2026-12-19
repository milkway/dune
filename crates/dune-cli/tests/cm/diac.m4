.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a DIAC breaks over either way
spice_rev(V1, PWL(0 0 10m 20 20m 0 30m -20), `source(up_ elen); llabel(-,v_s,+)')
spice_elem(R1, 1k, `resistor(right_ elen); llabel(,R_1,)')
Out: Here
spice_sub2(X1, sp_diac vbo=8, `sbs(down_ elen)')
line to V1.N
spice_ground
spice_cards(`.include libspice.sub
.tran 10u 30m
.measure tran top MAX v(Out)
.measure tran bottom MIN v(Out)
.measure tran onp FIND v(Out) AT=9m
.measure tran onn FIND v(Out) AT=29m')
.PE
