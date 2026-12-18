.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a motor runs up to the speed at which its back-emf meets the supply
spice_rev(V1, DC 12, `source(up_ elen); llabel(-,v_s,+)')
line right_ elen
spice_sub2(X1, sp_motor, `ttmotor(down_ elen)')
line to V1.N
spice_ground
spice_cards(`.include libspice.sub
.op')
.PE
