.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# eight bits there and back, ten pins on each subcircuit: a step is 1/256 of the reference
spice_sub(X1, sp_adc8, `adc(,elen*1.5,1,1,8)', In1, N1, Out1, Out2, Out3, Out4, Out5, Out6, Out7, Out8)
spice_sub(X2, sp_dac8, `dac(,elen*1.5,8,1,1)', In1, In2, In3, In4, In5, In6, In7, In8, N1, Out1) with .T.NW at X1.T.NE + (elen, 0)
line from X1.P3 to X2.P1
line from X1.P4 to X2.P2
line from X1.P5 to X2.P3
line from X1.P6 to X2.P4
line from X1.P7 to X2.P5
line from X1.P8 to X2.P6
line from X1.P9 to X2.P7
line from X1.P10 to X2.P8
line from X1.P1 left_ elen/2
In: Here
spice_elem(V1, DC 0, `source(down_ elen); rlabel(+,v_i,-)')
gy = Here.y
spice_ground
line from X1.P2 up_ elen/2
Ref: Here
line to (X2.P9.x, Here.y) then to X2.P9
line from Ref left_ elen*2.5
drop = Here.y - gy
spice_elem(V2, DC 8, `source(down_ drop); rlabel(+,V_r,-)')
spice_ground
line from X2.P10 right_ elen/2
Out: Here
drop = Here.y - gy
spice_elem(R1, 10k, `resistor(down_ drop); llabel(,R_1,)')
spice_ground
spice_cards(`.include libspice.sub
.dc V1 0.3 7.8 1.5
.print dc v(Out)')
.PE
