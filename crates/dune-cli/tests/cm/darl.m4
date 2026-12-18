.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a Darlington pair as an emitter follower: two base-emitter drops
spice_sub(X1, sp_darlington, `Darlington', C, B, E)
line from X1.P2 left_ elen
In: Here
drop = Here.y - X1.P3.y + elen
spice_elem(V1, DC 5, `source(down_ drop); rlabel(+,v_i,-)')
spice_ground
move to X1.P3
Out: Here
spice_elem(R1, 1k, `resistor(down_ elen); llabel(,R_1,)')
spice_ground
line from X1.P1 up_ elen/2 then right_ elen
drop = Here.y - X1.P3.y + elen
spice_elem(V2, DC 10, `source(down_ drop); llabel(+,V_{cc},-)')
spice_ground
spice_cards(`.include libspice.sub
.op')
.PE
