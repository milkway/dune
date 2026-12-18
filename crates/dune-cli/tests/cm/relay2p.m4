.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a relay with two contacts: one coil closes two circuits
spice_sub(X1, sp_relay_2no, `relay(2,O)', V1, V2, P1, O1, P2, O2)
line from X1.P1 left_ elen
spice_elem(V1, DC 5, `source(down_ elen); rlabel(+,v_c,-)')
gy = Here.y
spice_ground
line from X1.P2 to (X1.P2.x, gy)
spice_ground
line from X1.P4 right_ elen/2
A: Here
spice_elem(R1, 1k, `resistor(down_ elen); llabel(,R_1,)')
spice_ground
line from X1.P6 right_ elen*1.5
B: Here
spice_elem(R2, 1k, `resistor(down_ elen); llabel(,R_2,)')
spice_ground
line from X1.P3 left_ elen/2 then up_ elen*1.5 then right_ elen*3.5
Top: Here
spice_elem(V2, DC 12, `source(down_ elen); llabel(+,V_s,-)')
spice_ground
line from X1.P5 left_ elen/4 then up_ Top.y - X1.P5.y
spice_cards(`.include libspice.sub
.op')
.PE
