.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a silicon controlled switch fired from its anode gate: a pulse that pulls it down
spice_rev(V1, DC 10, `source(up_ elen); llabel(-,v_s,+)')
spice_elem(R1, 100, `resistor(right_ elen*1.75); llabel(,R_1,)')
A: Here
spice_subt(X1, sp_scs, `scs(down_ elen,,T)', A, K, G, Ga)
line to V1.N
spice_ground
line from X1.P4 right_ elen/4
spice_elem(R2, 1k, `resistor(right_ elen); llabel(,R_2,)')
drop = Here.y - V1.N.y
spice_elem(V2, PULSE(10 5 1m 1u 1u 1m 1), `source(down_ drop); llabel(+,v_g,-)')
spice_ground
line from X1.P3 left_ elen/2
spice_elem(R3, 1k, `resistor(down_ X1.P3.y - V1.N.y); rlabel(,R_3,)')
spice_cards(`.include libspice.sub
.tran 10u 4m
.measure tran before FIND v(A) AT=0.5m
.measure tran after FIND v(A) AT=3.5m')
.PE
