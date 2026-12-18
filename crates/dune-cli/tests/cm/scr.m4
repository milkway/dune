.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a thyristor that a gate pulse turns on, and that then stays on
spice_rev(V1, DC 10, `source(up_ elen); llabel(-,v_s,+)')
spice_elem(R1, 100, `resistor(right_ elen); llabel(,R_1,)')
A: Here
spice_sub(X1, sp_scr, `thyristor(down_ elen)', A, K, G) with .P1 at A
line from X1.P2 to (X1.P2.x, V1.N.y) then to V1.N
spice_ground
line from X1.P3 right_ elen/4
Gate: Here
spice_elem(R2, 1k, `resistor(right_ elen); llabel(,R_2,)')
drop = Here.y - V1.N.y
spice_elem(V2, PULSE(0 5 1m 1u 1u 1m 1), `source(down_ drop); llabel(+,v_g,-)')
spice_ground
spice_cards(`.include libspice.sub
.tran 10u 4m
.measure tran before FIND v(A) AT=0.5m
.measure tran during FIND v(A) AT=1.5m
.measure tran after FIND v(A) AT=3.5m')
.PE
