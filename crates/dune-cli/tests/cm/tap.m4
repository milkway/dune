.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a tapped resistor is a potentiometer with its wiper fixed
spice_sub(X1, sp_pot r=10k k=0.25, `tapped(`resistor(right_ elen)', , 0.25, elen/3)', Start, End, Tap1)
line from X1.P1 left_ elen/2
spice_elem(V1, DC 8, `source(down_ elen); rlabel(+,V_s,-)')
gy = Here.y
spice_ground
line from X1.P2 right_ elen/2 then down_ X1.P2.y - gy
spice_ground
line from X1.P3 up_ elen/4 then right_ elen*1.5
Out: Here
drop = Here.y - gy
spice_elem(R1, 100Meg, `resistor(down_ drop); llabel(,R_1,)')
spice_ground
spice_cards(`.include libspice.sub
.op')
.PE
