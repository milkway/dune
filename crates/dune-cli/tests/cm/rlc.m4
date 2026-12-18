.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# an RLC low-pass with a diode clamp, drawn the Circuit_macros way
spice_rev(V1, PULSE(0 5 0 1n 1n 1m 2m), `source(up_ elen); llabel(-,v_i,+)')
spice_elem(L1, 1m, `inductor(right_ elen); llabel(,L,)')
spice_elem(R1, 10, `resistor(right_ elen); llabel(,R,)')
Out: Here
{ spice_elem(C1, 1u, `capacitor(down_ elen); rlabel(,C,)') }
line right_ elen*0.8
spice_elem(D1, dmod, `diode(down_ elen); rlabel(,D,)')
line to V1.N
spice_ground
.model dmod d
.tran 10u 4m
.PE
