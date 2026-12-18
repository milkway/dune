.PS
include(libspice.m4)
cct_init
spice = 1
elen = 0.75
# an inverting amplifier, gain -10
spice_opamp(X1, ideal, `opamp')
line from X1.Inp left_ elen/4 then down_ elen/2
spice_ground
line from X1.Inm left_ elen/4
Sum: Here
spice_elem(R1, 1k, `resistor(left_ elen); rlabel(,R_1,)')
In: Here
spice_elem(V1, DC 0.1, `source(down_ elen); rlabel(+,v_i,-)')
spice_ground
move to Sum
line up_ elen*0.8
# a length that depends on Here is worked out before the element:
# inside spice_elem, Here is the element's own origin
len2 = X1.Out.x - Here.x
spice_elem(R2, 10k, `resistor(right_ len2); llabel(,R_2,)')
line to X1.Out
Out: X1.Out
.include ideal.sub
.op
.PE
