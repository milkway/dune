.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a pass transistor: it lets the source through while its gate is high
spice_map(M1, nsw, `ptrans(right_ elen)', D=A, G=G, S=B, B=B)
line from M1.D left_ elen/2
In: Here
spice_elem(V1, DC 1, `source(down_ elen); rlabel(+,v_i,-)')
gy = Here.y
spice_ground
line from M1.S right_ elen/2
Out: Here
drop = Here.y - gy
spice_elem(R1, 100k, `resistor(down_ drop); llabel(,R_1,)')
spice_ground
line from M1.G up_ elen/2 then right_ elen*2
drop = Here.y - gy
spice_elem(V2, DC 0, `source(down_ drop); llabel(+,v_g,-)')
spice_ground
spice_cards(`.model nsw nmos(vto=1 kp=1m)
.dc V2 0 5 5
.print dc v(Out)')
.PE
