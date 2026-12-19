.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# a double-throw switch of two poles, thrown: each supply goes to its second side
spice_sub(X1, sp_contact2 pos=1, `NPDT(2)', T1, L1, R1, T2, L2, R2)
gy = X1.s.y - elen*1.25
line from X1.P2 left_ elen/2
RestA: Here
spice_elem(R1, 1k, `resistor(down_ Here.y - gy); rlabel(,R_1,)')
spice_ground
line from X1.P5 left_ elen*1.25
RestB: Here
spice_elem(R2, 1k, `resistor(down_ Here.y - gy); rlabel(,R_2,)')
spice_ground
line from X1.P3 right_ elen/2
OnA: Here
spice_elem(R3, 1k, `resistor(down_ Here.y - gy); llabel(,R_3,)')
spice_ground
line from X1.P6 right_ elen*1.25
OnB: Here
spice_elem(R4, 1k, `resistor(down_ Here.y - gy); llabel(,R_4,)')
spice_ground
line from X1.P1 down_ elen/4
spice_elem(V1, DC 12, `source(down_ Here.y - gy); llabel(+,V_a,-)')
spice_ground
line from X1.P4 up_ elen/4 then right_ elen*2
spice_elem(V2, DC 5, `source(down_ Here.y - gy); llabel(+,V_b,-)')
spice_ground
spice_cards(`.include libspice.sub
.op')
.PE
