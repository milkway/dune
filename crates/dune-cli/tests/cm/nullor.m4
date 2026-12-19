.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a nullator and a norator make an ideal amplifier: here it inverts, with gain R2/R1
spice_rev(V1, DC 1, `source(up_ elen); llabel(-,v_i,+)')
spice_elem(R1, 1k, `resistor(right_ elen); llabel(,R_1,)')
X: Here
spice_elem(R2, 2k, `resistor(right_ elen*1.5); llabel(,R_2,)')
Out: Here
# the norator gives whatever holds the nullator at zero: a source of large gain
spice_ctl(E1, 1e6, `norator(down_ elen)', (Out.x, V1.N.y), X)
line to V1.N
spice_ground
# the nullator carries no current: drawing only
move to X
spice_none(`nullator(down_ elen)') with .n at X
spice_cards(`.op')
.PE
