.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a gyrator turns the 1 k on its second port into 1/(g g 1 k) = 1 k on the first
spice_sub(X1, sp_gyrator g=1m, `gyrator', W1a, W1b, E1a, E1b)
line from X1.P1 up_ elen/2 then left_ elen/2
In: Here
spice_elem(R1, 1k, `resistor(left_ elen); llabel(,R_1,)')
drop = Here.y - X1.P2.y + elen/2
spice_elem(V1, DC 1, `source(down_ drop); rlabel(+,v_i,-)')
line to (X1.P2.x, Here.y) then to X1.P2
spice_ground
line from X1.P3 up_ elen/2 then right_ elen
drop = Here.y - X1.P4.y + elen/2
spice_elem(R2, 1k, `resistor(down_ drop); llabel(,R_2,)')
line to (X1.P4.x, Here.y) then to X1.P4
spice_ground
spice_cards(`.include libspice.sub
.op')
.PE
