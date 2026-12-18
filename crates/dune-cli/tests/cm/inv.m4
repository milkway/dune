.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a CMOS inverter
spice_mos(M1, nch W=1u L=1u, `e_fet(up_)')
spice_mos(M2, pch W=2u L=1u, `e_fet(down_,R,P)') with .D at M1.D + (0, elen/2)
line from M1.D to M2.D
Out: 0.5 between M1.D and M2.D
line from M1.G to M2.G
In: 0.5 between M1.G and M2.G
line from M1.S down_ elen/4
spice_ground
line from M2.S up_ elen/4
Vdd: Here
line right_ elen
drop = Here.y - M1.S.y + elen/4
spice_elem(V1, DC 3.3, `source(down_ drop); llabel(+,V_{dd},-)')
spice_ground
line from In left_ elen
drop = Here.y - M1.S.y + elen/4
spice_elem(V2, DC 0, `source(down_ drop); rlabel(+,v_i,-)')
spice_ground
.model nch nmos(level=1 vto=0.7 kp=100u)
.model pch pmos(level=1 vto=-0.7 kp=40u)
.dc V2 0 3.3 0.1
.print dc v(Out)
.PE
