.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a change-over relay: the supply goes to one load or the other
spice_sub(X1, sp_relay2, `relay(1)', V1, V2, P1, C1, O1)
line from X1.P1 left_ elen
In: Here
spice_elem(V1, DC 0, `source(down_ elen); rlabel(+,v_c,-)')
gy = Here.y
spice_ground
line from X1.P2 to (X1.P2.x, gy)
spice_ground
line from X1.P5 right_ elen/2
On: Here
spice_elem(R1, 1k, `resistor(down_ elen); llabel(,R_1,)')
spice_ground
line from X1.P4 right_ elen*1.5
Off: Here
spice_elem(R2, 1k, `resistor(down_ elen); llabel(,R_2,)')
spice_ground
line from X1.P3 left_ elen/2 then up_ elen then right_ elen*3
spice_elem(V2, DC 12, `source(down_ elen); llabel(+,V_s,-)')
spice_ground
spice_cards(`.include libspice.sub
.dc V1 0 5 5
.print dc v(On) v(Off)')
.PE
