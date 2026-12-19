.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a manual contact, thrown: the supply goes to the second load
spice_sub(X1, sp_contact pos=1, `contact', P, C, O)
line from X1.P1 left_ elen
spice_elem(V1, DC 12, `source(down_ elen); rlabel(+,V_s,-)')
gy = Here.y
spice_ground
line from X1.P2 right_ elen/2
Rest: Here
drop = Here.y - gy
spice_elem(R1, 1k, `resistor(down_ drop); llabel(,R_1,)')
spice_ground
line from X1.P3 right_ elen*1.5
Thrown: Here
drop = Here.y - gy
spice_elem(R2, 1k, `resistor(down_ drop); llabel(,R_2,)')
spice_ground
spice_cards(`.include libspice.sub
.op')
.PE
