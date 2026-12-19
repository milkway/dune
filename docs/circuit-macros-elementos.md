# Elementos do Circuit_macros no dune

O que cada elemento do `libcct.m4` (Circuit_macros 10.8) é para o
simulador, por meio do `libspice.m4` (ver `dune-pic.md`). São 107
elementos; `liblog.m4` (portas lógicas) e `libSLD.m4` ficaram de fora.

A classificação veio da leitura do `libcct.m4` e do extrator. Só o que
está marcado **testado** tem figura em `crates/dune-cli/tests/cm/`; o
resto ainda não foi rodado.

## Simula hoje

| Elemento | Macro | Cartão | |
|---|---|---|---|
| `resistor`, `capacitor`, `inductor` | `spice_elem` | R, C, L | testado |
| `source` | `spice_elem` / `spice_rev` | V, I | V testado |
| `battery`, `ebox` | `spice_elem` | V; qualquer de dois pinos | |
| `diode` (comum, LED, Schottky, zener, varicap: pelo modelo) | `spice_elem` | D | testado |
| `consource` | `spice_ctl` (E, G), `spice_elem` (F, H) | E, G, F, H | E testado |
| `switch`, `bswitch`, `lswitch`, `dswitch`, `reed` | `spice_ctl` (S), `spice_elem` (W) | S, W | |
| `transformer` | `spice_xfmr` | L, L, K | testado |
| `bi_tr`, `bi_trans` (com base) | `spice_bjt` | Q | testado |
| `e_fet`, `d_fet`, `c_fet`, `mosfet` | `spice_mos`, `spice_mos4` | M | `e_fet` testado |
| `j_fet` | `spice_jfet` | J (Z para MESFET) | |
| `opamp` | `spice_opamp` | X | testado |
| `thyristor` | `spice_sub` + `sp_scr` | X | testado |
| `Darlington` | `spice_sub` + `sp_darlington` | X | testado |
| `igbt` | `spice_sub` + `sp_igbt` | X | testado |
| `potentiometer` | `spice_sub` + `sp_pot` | X | testado |
| `relay` (um contato normalmente aberto) | `spice_sub` + `sp_relay` | X | testado |
| `relay` (um contato reversível) | `spice_sub` + `sp_relay2` | X | testado |
| `relay` (dois contatos normalmente abertos) | `spice_sub` + `sp_relay_2no` | X | testado |
| `tgate` | `spice_sub` + `sp_tgate` | X | testado |
| `gyrator` | `spice_sub` + `sp_gyrator` | X | testado |
| `ujt` | `spice_sub` + `sp_ujt` | X | testado |
| `dac` (4 bits) | `spice_sub` + `sp_dac4` | X | testado |
| `adc` (4 bits) | `spice_sub` + `sp_adc4` | X | testado |
| `xtal` | `spice_sub2` + `sp_xtal` | X | testado |
| `pvcell` | `spice_sub2` + `sp_pv` | X | testado |
| `diode` bidirecional (`B`), `arrester` | `spice_sub2` + `sp_tvs` | X | diodo testado |
| `ttmotor` | `spice_sub2` + `sp_motor` | X | testado |
| `memristor` | `spice_sub2` + `sp_memristor` | X | testado |
| `sus`, diodo Shockley (`Sh`) | `spice_sub2` + `sp_sus` | X | `sus` testado |
| `sbs`, DIAC (`D`) | `spice_sub2` + `sp_diac` | X | `sbs` testado |
| `diode(,T)`, diodo túnel | `spice_sub2` + `sp_tunnel` | X | testado |
| `amp` | `spice_sub2` + `sp_amp` | X | testado |
| `integrator` | `spice_sub2` + `sp_integrator` | X | testado |
| `relaycoil` | `spice_map` (`P=V1, N=V2`) | L, R | testado |
| `ptrans` | `spice_map` (`D=A, G=G, S=B, B=B`) | M | testado |
| `shielded`, `winding`, `speaker`, `earphone`, `bell`, `buzzer`, `microphone` | `spice_map`, com os dois terminais do elemento | R, L, V | |
| `tline`, `delay` | `spice_tline` | T, O | `tline` testado |
| `ground` | `spice_ground` | nó 0 | testado |

Com um substituto simples, pela mesma `spice_elem`: `fuse`, `jumper`,
`heater`, `heatere`, `heatert`, `lamp` e os disjuntores (`cbreaker`,
`tbreaker`, `mbreaker`) como R; `thermocouple` como V; `g_fet` e
`Fe_fet` com um modelo MOS.

## Falta a macro (o dune tem o dispositivo)

| Elemento | O que falta |
|---|---|
| `tapped`, `KelvinR` | vários R entre as derivações |
| `FTcap` | C do condutor ao terminal `T` |

## Falta o subcircuito

Com `spice_sub`/`spice_sub2` e um `.subckt` do usuário já rodam; falta
um modelo no `libspice.sub`.

`thyristor_t`, `scr`, `scs` (o gate fica dentro do elemento; o
`thyristor` de três terminais usa o `sp_scr`), `NPDT`, `contacts`,
`contact`, `relay` de dois polos reversíveis (8 pinos), `nport`,
`nullator`, `norator`, `nterm`; `dac` e `adc` com outro número de
bits. Um `tapped` com uma derivação num resistor tem a topologia do
`sp_pot`.

Limites: um `X` de figura tem até 7 pinos; fonte comportamental (B) só
dentro de um `.subckt`, não como elemento da figura.

## Só desenho

`geiger`, `Proxim`, `Magn`, `gap`, `arrowline`, `crossover`, `antenna`,
`heatsink`, `adjust`, `ccoax`, `tconn`, `tbox`, `pconnex`, `Header`,
`HeaderPin`, `proximity`, `ACsymbol`, `DCsymbol`, `Deltasymbol`,
`Ysymbol`, `Wyesymbol`, `sfgline`, `sfgnode`, `sfgarc`, `sfgself`,
`winding`, `tstrip`, `jack`, `plug`, `SQUID`.

Solto na figura, um desenho desses conta como fio: as linhas dele
fecham curto entre os pontos que tocam. `spice_none` o põe num bloco de
que o extrator não tira fio nem nó (testado com `antenna`).
