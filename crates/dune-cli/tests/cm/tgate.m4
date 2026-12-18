.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a transmission gate passes the source while its gate is above the inverted one
spice_sub(X1, sp_tgate, `tgate(right_ elen)', A, B, G, Gb)
line from X1.P1 left_ elen
In: Here
spice_elem(V1, DC 1, `source(down_ elen*1.5); rlabel(+,v_i,-)')
gy = Here.y
spice_ground
line from X1.P3 down_ elen/4
drop = Here.y - gy
spice_elem(V2, DC 0, `source(down_ drop); rlabel(+,v_g,-)')
spice_ground
line from X1.P2 right_ elen
Out: Here
drop = Here.y - gy
spice_elem(R1, 100k, `resistor(down_ drop); llabel(,R_1,)')
spice_ground
line from X1.P4 up_ elen/2 then right_ elen*2.5
drop = Here.y - gy
spice_elem(V3, DC 2.5, `source(down_ drop); llabel(+,v_r,-)')
spice_ground
spice_cards(`.include libspice.sub
.dc V2 0 5 5
.print dc v(Out)')
.PE
