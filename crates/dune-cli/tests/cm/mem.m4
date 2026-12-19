.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a memristor under a sine: its state moves one way in a half period and comes back in the next
spice_rev(V1, SIN(0 1 1), `source(up_ elen); llabel(-,v_s,+)')
line right_ elen
spice_sub2(X1, sp_memristor, `memristor(down_ elen)')
line to V1.N
spice_ground
spice_cards(`.include libspice.sub
.tran 1m 1 uic
.measure tran half FIND v(x1.x) AT=0.5
.measure tran whole FIND v(x1.x) AT=1')
.PE
