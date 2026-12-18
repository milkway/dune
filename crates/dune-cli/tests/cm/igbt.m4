.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# an IGBT as a switch: off below its threshold, on above it
spice_sub(X1, sp_igbt, `igbt(up_ elen)', C, G, E)
line from X1.P3 down_ elen/2
spice_ground
line from X1.P2 left_ elen/2
drop = Here.y - X1.P3.y + elen/2
spice_elem(V1, DC 0, `source(down_ drop); rlabel(+,v_g,-)')
spice_ground
move to X1.P1
Out: Here
spice_elem(R1, 10, `resistor(up_ elen); llabel(,R_1,)')
line right_ elen
drop = Here.y - X1.P3.y + elen/2
spice_elem(V2, DC 100, `source(down_ drop); llabel(+,V_s,-)')
spice_ground
spice_cards(`.include libspice.sub
.dc V1 0 10 10
.print dc v(Out)')
.PE
