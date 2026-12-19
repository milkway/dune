.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a feed-through capacitor after 1 k: a low-pass of 1 ms
spice_rev(V1, PULSE(0 1 0 1u 1u 1 2), `source(up_ elen); llabel(-,v_s,+)')
spice_elem(R1, 1k, `resistor(right_ elen); llabel(,R_1,)')
In: Here
spice_sub(X1, sp_ftcap c=1u, `FTcap', T1, T2, Start, End) with .T.T1 at In + (elen/2, 0)
line from In to X1.P1
line from X1.P3 left_ elen/8 then down_ X1.P3.y - V1.N.y
spice_ground
line from X1.P4 right_ elen/8 then down_ X1.P4.y - V1.N.y
spice_ground
line from X1.P2 right_ elen
Out: Here
drop = Here.y - V1.N.y
spice_elem(R2, 100Meg, `resistor(down_ drop); llabel(,R_2,)')
spice_ground
move to V1.N
spice_ground
spice_cards(`.include libspice.sub
.tran 10u 5m
.measure tran tau WHEN v(Out)=0.632 RISE=1')
.PE
