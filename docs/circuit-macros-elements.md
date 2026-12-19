# Circuit_macros elements in dune

*Em português: [`circuit-macros-elementos.md`](circuit-macros-elementos.md).*

What each element of `libcct.m4` (Circuit_macros 10.8) is for the
simulator, through `libspice.m4` (see `dune-pic.md`). There are 107
elements; `liblog.m4` (logic gates) and `libSLD.m4` are left out.

The classification comes from reading `libcct.m4` and the extractor.
Only what is marked **tested** has a figure in
`crates/dune-cli/tests/cm/`; the rest has not been run yet.

## Simulates today

| Element | Macro | Card | |
|---|---|---|---|
| `resistor`, `capacitor`, `inductor` | `spice_elem` | R, C, L | tested |
| `source` | `spice_elem` / `spice_rev` | V, I | V tested |
| `battery`, `ebox` | `spice_elem` | V; any two-pin card | |
| `diode` (plain, LED, Schottky, zener, varicap: by the model) | `spice_elem` | D | tested |
| `consource` | `spice_ctl` (E, G), `spice_elem` (F, H) | E, G, F, H | E tested |
| `switch`, `bswitch`, `lswitch`, `dswitch`, `reed` | `spice_ctl` (S), `spice_elem` (W) | S, W | |
| `transformer` | `spice_xfmr` | L, L, K | tested |
| `bi_tr`, `bi_trans` (with a base) | `spice_bjt` | Q | tested |
| `e_fet`, `d_fet`, `c_fet`, `mosfet` | `spice_mos`, `spice_mos4` | M | `e_fet` tested |
| `j_fet` | `spice_jfet` | J (Z for a MESFET) | |
| `opamp` | `spice_opamp` | X | tested |
| `thyristor` | `spice_sub` + `sp_scr` | X | tested |
| `Darlington` | `spice_sub` + `sp_darlington` | X | tested |
| `igbt` | `spice_sub` + `sp_igbt` | X | tested |
| `potentiometer` | `spice_sub` + `sp_pot` | X | tested |
| `relay` (one normally open contact) | `spice_sub` + `sp_relay` | X | tested |
| `relay` (one changeover contact) | `spice_sub` + `sp_relay2` | X | tested |
| `relay` (two normally open contacts) | `spice_sub` + `sp_relay_2no` | X | tested |
| `tgate` | `spice_sub` + `sp_tgate` | X | tested |
| `gyrator` | `spice_sub` + `sp_gyrator` | X | tested |
| `ujt` | `spice_sub` + `sp_ujt` | X | tested |
| `dac` (4 bits) | `spice_sub` + `sp_dac4` | X | tested |
| `adc` (4 bits) | `spice_sub` + `sp_adc4` | X | tested |
| `dac`, `adc` (8 bits) | `spice_sub` + `sp_dac8`, `sp_adc8` | X | tested |
| `relay` (two changeover contacts) | `spice_sub` + `sp_relay_2co` | X | tested |
| `contact` | `spice_sub` + `sp_contact` | X | tested |
| `KelvinR` | `spice_sub` + `sp_kelvin` | X | tested |
| `FTcap` | `spice_sub` + `sp_ftcap` | X | tested |
| `tapped` (one tap) | `spice_sub` + `sp_pot` | X | tested |
| `norator` (with a `nullator`) | `spice_ctl`, large gain | E | tested |
| `nullator` | `spice_none` | — | tested |
| `scr`, `thyristor_t` (two-terminal) | `spice_subt` + `sp_scr` | X | `scr` tested |
| `scs` | `spice_subt` + `sp_scs` | X | tested |
| `NPDT(2)`, `contacts(2)` | `spice_sub` + `sp_contact2` | X | `NPDT` tested |
| `tapped` (two taps) | `spice_sub` + `sp_tap2` | X | tested |
| `xtal` | `spice_sub2` + `sp_xtal` | X | tested |
| `pvcell` | `spice_sub2` + `sp_pv` | X | tested |
| bidirectional `diode` (`B`), `arrester` | `spice_sub2` + `sp_tvs` | X | diode tested |
| `ttmotor` | `spice_sub2` + `sp_motor` | X | tested |
| `memristor` | `spice_sub2` + `sp_memristor` | X | tested |
| `sus`, Shockley diode (`Sh`) | `spice_sub2` + `sp_sus` | X | `sus` tested |
| `sbs`, DIAC (`D`) | `spice_sub2` + `sp_diac` | X | `sbs` tested |
| `diode(,T)`, tunnel diode | `spice_sub2` + `sp_tunnel` | X | tested |
| `amp` | `spice_sub2` + `sp_amp` | X | tested |
| `integrator` | `spice_sub2` + `sp_integrator` | X | tested |
| `relaycoil` | `spice_map` (`P=V1, N=V2`) | L, R | tested |
| `ptrans` | `spice_map` (`D=A, G=G, S=B, B=B`) | M | tested |
| `shielded`, `winding`, `speaker`, `earphone`, `bell`, `buzzer`, `microphone` | `spice_map`, with the two terminals of the element | R, L, V | |
| `tline`, `delay` | `spice_tline` | T, O | `tline` tested |
| `ground` | `spice_ground` | node 0 | tested |

With a simple stand-in, by the same `spice_elem`: `fuse`, `jumper`,
`heater`, `heatere`, `heatert`, `lamp` and the breakers (`cbreaker`,
`tbreaker`, `mbreaker`) as R; `thermocouple` as V; `g_fet` and
`Fe_fet` with a MOS model.

## The subcircuit is missing

These already run with `spice_sub`/`spice_sub2` and a `.subckt` of the
user's; what is missing is a model in `libspice.sub`.

`NPDT` and `contacts` with more than two poles, `nport`, `nterm`; `dac`
and `adc` with a number of bits other than 4 and 8; `tapped` with more
than two taps.

Limits: an `X` of a figure has up to 16 pins; a behavioural source (B)
only inside a `.subckt`, not as an element of the figure.

## Drawing only

`geiger`, `Proxim`, `Magn`, `gap`, `arrowline`, `crossover`, `antenna`,
`heatsink`, `adjust`, `ccoax`, `tconn`, `tbox`, `pconnex`, `Header`,
`HeaderPin`, `proximity`, `ACsymbol`, `DCsymbol`, `Deltasymbol`,
`Ysymbol`, `Wyesymbol`, `sfgline`, `sfgnode`, `sfgarc`, `sfgself`,
`winding`, `tstrip`, `jack`, `plug`, `SQUID`.

Loose in the figure, one of these counts as wire: its lines short the
points they touch. `spice_none` puts it in a block from which the
extractor takes neither wire nor node (tested with `antenna`).
