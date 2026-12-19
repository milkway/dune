.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a tunnel diode: the current falls between the peak and the valley
spice_rev(V1, DC 0, `source(up_ elen); llabel(-,v_s,+)')
line right_ elen
spice_sub2(X1, sp_tunnel, `diode(down_ elen, T)')
line to V1.N
spice_ground
spice_cards(`.include libspice.sub
.dc V1 0 0.455 0.065
.print dc i(V1)')
.PE
