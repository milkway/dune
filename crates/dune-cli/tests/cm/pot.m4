.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a potentiometer as a divider, the wiper at 30% from its start
spice_rev(V1, DC 10, `source(up_ elen); llabel(-,v_s,+)')
line right_ elen
spice_sub(X1, sp_pot k=0.3, `potentiometer(down_ elen)', Start, End, T1) with .P1 at Here
line from X1.P2 to V1.N
spice_ground
line from X1.P3 right_ elen/2
Out: Here
spice_elem(R1, 100Meg, `resistor(down_ elen); llabel(,R_1,)')
spice_ground
spice_cards(`.include libspice.sub
.op')
.PE
