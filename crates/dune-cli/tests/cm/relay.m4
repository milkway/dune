.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a relay: 5 V on the coil closes the contact and the load sees the supply
spice_sub(X1, sp_relay, `relay(1,O)', V1, V2, P1, O1)
line from X1.P1 left_ elen
spice_elem(V1, DC 5, `source(down_ elen); rlabel(+,v_c,-)')
gy = Here.y
spice_ground
line from X1.P2 to (X1.P2.x, gy)
spice_ground
line from X1.P4 right_ elen/2
Out: Here
spice_elem(R1, 1k, `resistor(down_ elen); llabel(,R_1,)')
spice_ground
line from X1.P3 up_ elen/2 then right_ elen*2
spice_elem(V2, DC 12, `source(down_ elen); llabel(+,V_s,-)')
spice_ground
spice_cards(`.include libspice.sub
.op')
.PE
