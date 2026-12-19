.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a relay of two change-over contacts: eight pins on one subcircuit
spice_sub(X1, sp_relay_2co, `relay(2)', V1, V2, P1, C1, O1, P2, C2, O2)
line from X1.P1 left_ elen
In: Here
spice_elem(V1, DC 0, `source(down_ elen); rlabel(+,v_c,-)')
gy = Here.y
spice_ground
line from X1.P2 to (X1.P2.x, gy)
spice_ground
line from X1.P5 right_ elen/2
OnA: Here
drop = Here.y - gy
spice_elem(R1, 1k, `resistor(down_ drop); llabel(,R_1,)')
spice_ground
line from X1.P4 right_ elen*1.25
OffA: Here
drop = Here.y - gy
spice_elem(R2, 1k, `resistor(down_ drop); llabel(,R_2,)')
spice_ground
line from X1.P8 right_ elen*2
OnB: Here
drop = Here.y - gy
spice_elem(R3, 1k, `resistor(down_ drop); llabel(,R_3,)')
spice_ground
line from X1.P7 right_ elen*2.75
OffB: Here
drop = Here.y - gy
spice_elem(R4, 1k, `resistor(down_ drop); llabel(,R_4,)')
spice_ground
line from X1.P6 left_ elen/2 then up_ elen then right_ elen*4.5
Top: Here
drop = Here.y - gy
spice_elem(V2, DC 12, `source(down_ drop); llabel(+,V_s,-)')
spice_ground
line from X1.P3 left_ elen/4 then up_ Top.y - X1.P3.y
spice_cards(`.include libspice.sub
.dc V1 0 5 5
.print dc v(OnA) v(OffA) v(OnB) v(OffB)')
.PE
