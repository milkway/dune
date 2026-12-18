.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a relay coil as an inductor: the current rises with L/R; an antenna beside it is drawing only
spice_rev(V1, PULSE(0 5 0 1u 1u 1 2), `source(up_ elen); llabel(-,v_s,+)')
spice_elem(R1, 100, `resistor(right_ elen); llabel(,R_1,)')
Out: Here
spice_none(`antenna') with .T.T at Out
spice_map(L1, 10m, `relaycoil', P=V1, N=V2) with .P at Out + (elen/2, -elen/2)
line from Out to (L1.P.x, Out.y) then to L1.P
line from L1.N to (L1.N.x, V1.N.y) then to V1.N
spice_ground
spice_cards(`.tran 1u 1m
.measure tran tau WHEN v(Out)=1.8394 FALL=1')
.PE
