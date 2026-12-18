.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a common-emitter stage
spice_bjt(Q1, qn, `bi_tr(up_)')
line from Q1.E down_ elen/2
spice_ground
line from Q1.B left_ elen/4
spice_elem(Rb, 100k, `resistor(left_ elen); llabel(,R_b,)')
In: Here
drop = Here.y - Q1.E.y + elen/2
spice_elem(Vb, DC 1, `source(down_ drop); rlabel(+,v_b,-)')
spice_ground
move to Q1.C
Out: Here
spice_elem(Rc, 1k, `resistor(up_ elen); llabel(,R_c,)')
Vcc: Here
line right_ elen
drop = Here.y - Q1.E.y + elen/2
spice_elem(Vs, DC 5, `source(down_ drop); llabel(+,V_{cc},-)')
spice_ground
spice_cards(`.model qn npn(bf=100)
.op')
.PE
