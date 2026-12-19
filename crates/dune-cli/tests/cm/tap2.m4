.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a resistor with two taps: three resistors in a row
spice_sub(X1, sp_tap2 r=10k k1=0.25 k2=0.75, `tapped(`resistor(right_ elen)', , 0.25, elen/3, 0.75, elen/3)', Start, End, Tap1, Tap2)
line from X1.P1 left_ elen/2
spice_elem(V1, DC 8, `source(down_ elen); rlabel(+,V_s,-)')
gy = Here.y
spice_ground
line from X1.P2 right_ elen/2 then down_ X1.P2.y - gy
spice_ground
line from X1.P3 up_ elen/2 then right_ elen*2.75
Hi: Here
spice_elem(R1, 100Meg, `resistor(down_ Here.y - gy); llabel(,R_1,)')
spice_ground
line from X1.P4 up_ elen/4 then right_ elen*1.5
Lo: Here
spice_elem(R2, 100Meg, `resistor(down_ Here.y - gy); llabel(,R_2,)')
spice_ground
spice_cards(`.include libspice.sub
.op')
.PE
