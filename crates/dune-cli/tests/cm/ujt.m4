.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a unijunction relaxation oscillator: the capacitor charges to the firing point and is discharged
spice_sub(X1, sp_ujt, `ujt(up_ elen)', E, B1, B2)
line from X1.P3 up_ elen/4
spice_elem(R2, 100, `resistor(up_ elen); rlabel(,R_2,)')
Top: Here
line from X1.P2 down_ elen/4
spice_elem(R3, 47, `resistor(down_ elen); llabel(,R_3,)')
gy = Here.y
spice_ground
line from X1.P1 left_ elen
Em: Here
drop = Here.y - gy
spice_elem(C1, 100n, `capacitor(down_ drop); rlabel(,C_1,)')
spice_ground
move to Em
rise = Top.y - Here.y
spice_elem(R1, 10k, `resistor(up_ rise); llabel(,R_1,)')
line to Top
line right_ elen
drop = Here.y - gy
spice_elem(V1, DC 12, `source(down_ drop); llabel(+,V_s,-)')
spice_ground
spice_cards(`.include libspice.sub
.ic v(Em)=0
.tran 5u 20m uic
.measure tran peak MAX v(Em) FROM=10m TO=20m
.measure tran valley MIN v(Em) FROM=10m TO=20m
.measure tran t1 WHEN v(Em)=4 RISE=3
.measure tran t2 WHEN v(Em)=4 RISE=4')
.PE
