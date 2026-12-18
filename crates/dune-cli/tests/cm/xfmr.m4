.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a transformer between a source and a load, then an amplifier (E) of gain 2
spice_xfmr(L1, 10m, L2, 40m, K1, 0.999, `transformer(down_ elen)')
line from L1.P left_ elen
In: Here
drop = Here.y - L1.N.y
spice_elem(V1, DC 0 AC 1, `source(down_ drop); rlabel(+,v_i,-)')
line to L1.N
spice_ground
line from L2.P right_ elen
Sec: Here
spice_elem(R1, 1k, `resistor(down_ drop); llabel(,R_1,)')
line to L2.N
spice_ground
move to Sec + (elen, 0)
Out: Here
spice_ctl(E1, 2, `consource(down_ drop); llabel(+,2 v_s,-)', Sec, L2.N)
spice_ground
move to Out
spice_elem(R2, 1k, `resistor(right_ elen); llabel(,R_2,)')
line down_ drop
spice_ground
spice_cards(`.ac dec 1 1k 10k
.print ac vm(Sec) vm(Out)')
.PE
