.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# four wires: the sense taps read the resistor alone, without the leads
spice_sub(X1, sp_kelvin r=1 rlead=10m, `KelvinR', Start, End, T1, T2)
line from X1.P1 left_ elen/2
spice_elem(V1, DC 1.02, `source(down_ elen); rlabel(+,v_s,-)')
gy = Here.y
spice_ground
line from X1.P2 right_ elen/2 then down_ X1.P2.y - gy
spice_ground
line from X1.P3 up_ elen/4
Sa: Here
line from X1.P4 up_ elen/4
Sb: Here
move to Sa
spice_elem(R1, 100Meg, `resistor(right_ Sb.x - Sa.x); llabel(,R_m,)')
spice_cards(`.include libspice.sub
.op')
.PE
