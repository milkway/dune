.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# an integrator and an amplifier in a row: a 1 V step becomes a ramp, then 5 times it
spice_rev(V1, DC 1, `source(up_ elen); llabel(-,v_i,+)')
line right_ elen/2
spice_sub2(X1, sp_integrator k=1k, `integrator(right_ elen)')
Mid: Here
spice_sub2(X2, sp_amp gain=5, `amp(right_ elen)')
Out: Here
spice_elem(R1, 1k, `resistor(down_ elen); llabel(,R_1,)')
line to V1.N
spice_ground
spice_cards(`.include libspice.sub
.tran 10u 1m uic
.measure tran mid FIND v(Mid) AT=1m
.measure tran out FIND v(Out) AT=1m')
.PE
