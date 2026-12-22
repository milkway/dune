# dune-pic — extrator de netlist de figuras rpic

Fase 5 (PLAN §2.5; D-0003/D-0004/D-0019/D-0020/D-0021). Depende de
`rpic-core = "=0.22.0"` (crates.io, zero deps, wasm-friendly; a feature
`m4` acrescenta o `rm4`) — só
API pública, como o D-0003 manda. Os três interinos do D-0020
foram aposentados na 0.13.0 (PRs #414/#415/#416), e os shims de
compat na 0.16.0 (rpic-lang #425 E1/E2): continuações `+` vêm
dobradas no `Drawing.passthrough` e argumentos crus em
`MacroCall.raw_args`.

## Pipeline

1. **Diretivas**: vêm de `Drawing.passthrough` (linhas `.` de
   **coluna 1**, regra do dpic real — indentado é erro de compile,
   testado). As continuações `+` de coluna 1 já vêm dentro da
   entrada do passthrough (cada linha aparada; `end_line` fecha o
   span).
2. Compila prelude (`crates/dune-pic/src/spice.pic`, embutido) + figura com o
   rpic (std `circuits: true`; `copy` negado). Exige `spice = 1` nos
   `vars`.
3. Colhe blocos rotulados (label = refdes; 1ª letra = cartão, só
   R C L V I D Q M J Z S W X T O Y E F G H B K — o K não tem pinos, só o
   marcador `Mutual`), marcadores de pino invisíveis, blocos
   `ground()` (nó 0), **places nomeados** (`Vout: (2.5,1.5)` —
   D-0004 §3 como desenhado; `Drawing.places`, só os da fonte do
   usuário), fios (todo vértice de polilinha é terminal) e `dot`s.
   Um place vira terminal (snap/junção em T valem); place no vazio
   → warning; label de place colidindo com refdes →
   NodeNameConflict; place no terra → warning (places são nomes).
4. **Conectividade**: union-find com `snap` (default 1e-3"), junção
   em T (terminal no interior de segmento conecta — regra nossa;
   cruzamento puro NÃO conecta, `dot` resolve), `node()` iguais
   unificam como net labels.
5. **Nomes**: `0` do ground, depois os places, depois `n1, n2…`
   por menor índice de shape (determinístico).
6. **Emissão**: netlist SPICE3 textual. **Valor/modelo** = o
   argumento do call-site lido CRU de `MacroCall.raw_args` (por
   argumento; chamada quebrada em linhas também — `2.5e3` fica
   `2.5e3`), com fallback no normalizado só para argumento ele
   mesmo quebrado por `\`, e para o
   texto desenhado quando não há call de uma linha só ou um macro
   embrulhador intercepta (guardado por comparação pós-normalização,
   testado). O prelude segue desenhando o valor (apresentação).
   Diretivas na ordem da fonte
   (+ continuações `+`; `.end` do usuário é deduplicado) — passa
   pelo `dune-netlist` normal. `OverlayMap` dá refdes→`sN..sM` +
   `pins` (nome, rede, ponto do terminal em polegadas pic, no
   referencial da scene) e net→shapes — nets ligadas pino a pino
   têm `shapes` vazio e os pins são o alvo de probe (issue #4).
7. **Diagnósticos** com o span do call-site do usuário
   (`BlockInfo.span` — duplicata aponta a linha do usuário,
   testado): pino solto, net flutuante,
   valor faltando (warning em V/I — SPICE trata como 0 — e erro no
   resto), refdes duplicado, letra desconhecida, sem `spice = 1`,
   conflito de nome de nó. Referências são checadas depois da
   coleta: F/H sem um V de controle existente e K sem dois L
   existentes são **erro** (MissingValue, com span; o cartão ainda
   sai); substrato de Q com o nome do modelo é warning (regra do
   INP2Q, ver ressalvas).

## Convenções pic (D-0020)

- Pinos: 2-terminais `P`/`N` (P = 1º ponto e 1º nó: + de fonte,
  anodo, cauda da seta); Q `C/B/E`; J `D/G/S`; M `D/G/S/B` (B
  desenhado amarrado ao S); Z `D/G/S` (como J); X `Inp/Inm/Out` (opamp)
  ou `P1…PN` (subcircuito genérico, ordem do `.subckt`); S `P/N/Cp/Cn`; W
  `P/N` com valor `Vctl modelo`; T/O `P1/N1/P2/N2` (porta 1 +/−,
  porta 2 +/−, a ordem do cartão `T1 p1 n1 p2 n2 Z0=50 TD=1n`);
  E/G `P/N/Cp/Cn` (4 pontos, ganho no 5º argumento — o par de
  controle é desenhado nos pontos do usuário, terminal aberto +
  stub, como a chave); F/H `P/N` com valor `Vname ganho`; Q ganha o
  substrato opcional `S` (`npn4/pnp4`, C/B/E/S, stub no lado do
  coletor); `nmos4/pmos4` têm o bulk `B` como stub próprio
  (D-0026); `nmos3/pmos3` não têm pino de corpo: o cartão sai com três
  nós, `M d g s modelo`, o do MOSFET de potência (`vdmos`). É a
  ausência do lugar `B` no bloco que diz isso ao extrator, como o `S`
  diz o substrato de um `Q`.
- `coupling(L1, L2, k)` (K) não tem pinos: desenha um arco `<->`
  entre os meios das duas bobinas (rótulo `k=…`; empilhadas, o
  rótulo justifica para fora) e emite `K1 L1 L2 k`. Os dois L
  precisam estar **desenhados antes** — rótulo inexistente é erro
  de compilação do pic com span na linha do usuário.
- `tline(P1, P2, params)` / `ltraline(P1, P2, model)` são macros de
  **2 pontos**: o estádio coaxial de P1 a P2 é o condutor de sinal;
  os retornos N1/N2 saem da blindagem perto de cada extremidade e
  terminam 0.4" à direita do sentido P1→P2 (abaixo, numa linha
  esquerda→direita) — o usuário liga fios a `T1.N1`/`T1.N2`.
- `urc(P1, P2, model)` é a linha RC distribuída (`U1 P1 P2 N1 UMOD
  L=1m`): a tira resistiva vai de P1 a P2 e o terminal da placa, N1,
  fica 0.4" à direita do sentido P1→P2. `cpline(P1, P2, model, n)` são
  n linhas acopladas (cartão `P`, modelo `cpl`; n de 1 a 4, 2 se
  omitido): o primeiro condutor vai de P1 a P2, os outros ao lado, a
  0.3" um do outro, e a última linha, tracejada, é a referência. Pinos
  na ordem do cartão: I1…In, Ri, O1…On, Ro.
- Labels pic exigem maiúscula (por isso não há `R1.a`);
  `Gnd`/`At` são reservados pelo prelude.
- Macros do prelude: resistor, capacitor, inductor, diode, vsource,
  acsource, battery, isource, vcvs, vccs, cccs, ccvs, bvsource,
  bisource, coupling,
  switch, cswitch, npn, pnp, npn4, pnp4, nmos, pmos, nmos4, pmos4,
  nmos3, pmos3, e o espelhado de cada um desses doze transistores,
  com o sufixo `_m` — npn_m, pnp4_m, nmos_m, pmos3_m, nmos4_m, njfet_m…
  (base ou porta à direita, texto à esquerda; mesmos pinos e mesmo cartão),
  njfet, pjfet, nmes, pmes, opamp, subckt1…subckt7, tline, ltraline, urc, cpline,
  ground. (O `node()`
  interino saiu — nomes de nó são places.)
- Valor desenhado na figura (acima do elemento horizontal, à
  esquerda do vertical) — é o que o extrator lê.

## Subcircuito genérico (X) e MESFET (Z) — 5ª onda

- **`subckt1(P1, nome)`**: subcircuito de um pino (uma carga, uma
  terminação): a caixa fica à direita do ponto, o pino na borda
  esquerda, sem número.
- **`subckt2(P1, P2, nome)` … `subckt7(P1, …, P7, nome)`**: instância
  `X` de um `.subckt` com N pinos nos N pontos do usuário, na ordem do
  cartão (`X1 P1 … PN nome`); pinos `P1…PN`. A aridade vai no nome da
  macro — é o mecanismo do pic de Kernighan (D-0004: argumentos de
  macro, sem dialeto): o nome do subcircuito continua sendo "o
  argumento depois dos pontos", como em todo elemento, e 7 pinos +
  nome + display enchem exatamente os `$1..$9` do pic clássico. A
  alternativa variádica (`$+` do dpic, que o rpic tem) obrigaria o
  nome a vir **antes** dos pontos — quebraria a regra do valor e
  tornaria o display opcional ambíguo. Display (D-0026) vale.
- Desenho: o retângulo gerado pelos pontos (mínimo 0,6 × 0,4", crescido
  em torno do centro) — pontos no contorno são pinos na borda, como
  numa folha hierárquica; ponha-os lá. Nome (ou display) no centro; o
  número de cada pino em `fontsize 7`, por dentro, recuado da(s)
  borda(s) em que está (canto: das duas).
- Extrator: `X` com marcadores `P1…PN` consecutivos é o genérico
  (valor = argumento N); sem eles, segue o opamp (`Inp/Inm/Out`,
  valor = 2º). As duas formas convivem na mesma figura (testado);
  as 27 figuras anteriores dão SVG, netlist, OverlayMap e
  diagnósticos idênticos byte a byte antes/depois da mudança no
  prelude. `principal` = `None`; o span de write-back é o nome.
- **`nmes(At, modelo)` / `pmes(At, modelo)`** → cartão `Z D G S
  modelo [area]`, pinos `D/G/S` como o JFET. Glifo: o corpo do JFET do
  std (`__njfet/__pjfet`, barra de canal e seta de polaridade no
  gate) com a **marca Schottky da IEEE 315** na barra de canal — os
  dois ganchos que distinguem o diodo Schottky do de junção, aqui
  distinguindo gate metal-semicondutor de gate p-n. A seta fica: é a
  polaridade NMF/PMF que o modelo exige. Os ganchos saem para fora
  (simetria de ponto, como no diodo): para dentro encostariam nos
  terminais de dreno e fonte. Não há símbolo de MESFET normatizado
  (IEEE 315 não tem; livros de GaAs usam o do JFET), então a escolha é
  a menor marca legível que separa Z de J. Write-back: `principal` =
  `area`, parâmetro `area` (posicional ou `AREA=`; o MES não tem
  `temp`).

## Write-back de valores e frame do SVG (issues #17, #19)

Para editores (o Studio) que escrevem o valor de um slider de volta na
fonte pic, cada `ElementOverlay` traz:

- `value: Option<ValueSpanOverlay>` — `{span: PicRange, text}` do
  argumento de valor/modelo **na fonte do usuário**. `PicRange` =
  `line, col, end_line, end_col`, 1-based como os diagnósticos, fim
  exclusivo, **coluna em chars** (code points; o JS indexa com
  `Array.from(linha)`, não por unidade UTF-16). Argumento quebrado por
  `\` dá span multi-linha com o texto verbatim; argumento entre aspas
  (`"DX"`) dá o miolo. Só sai `Some` quando a chamada mais externa é
  um macro de elemento do próprio prelude (os `define` do prelude que
  não começam com `__`) e o argumento cru está na fonte do usuário —
  wrapper do usuário (mesmo um que repassa o valor), bloco inline,
  `K` (três argumentos) e fallback do desenho dão `None`: não há span
  confiável. O display (argumento depois do valor) não mexe no span.
  Defesa extra: a caminhada de chars tem que cair exatamente no
  `end_line/end_col` que o rpic reporta, senão `None`.
- `params: Vec<ParamSpanOverlay>` — `{name, span, text}` dos
  parâmetros alteráveis grafados dentro do valor, com os nomes do
  `alter` (`dune_core::Circuit::alter`): V/I `dc`, `acmag`, `acphase`
  (só o número: `AC 1 90` → `1` e `90`) e `pulse`/`sin`/`exp`/`pwl`/
  `sffm`/`trnoise`/`trrandom` (a grafia inteira, palavra e parênteses);
  R/C/L/E/G o principal (número inicial) e `ic` (`IC=`, C/L); F/H
  `gain`; D/Q/J `area` (número após o modelo ou `AREA=`) e `temp`; Z `area`;
  M `w`, `l`, `temp`. Só o que está grafado; repetido → a última
  grafia. Parse sobre o texto cru (`spans.rs`), offsets em chars →
  posições absolutas pelo início do argumento.
- `principal: Option<String>` — o que `alter(refdes, value)` muda, por
  letra (`resistance`, `capacitance`, `inductance`, `dc`, `gain`,
  `area`, também Z; `None` em M S W X T O K).

`OverlayMap.canvas: CanvasOverlay {w, h, origin, rescale}` é o frame
do SVG do `render_svg`/`renderPic`, com a fórmula exata

```text
sx = (x + origin[0]) · 96        sy = (h − (y + origin[1])) · 96
```

(`CanvasOverlay::to_svg`). Derivada do `svg.rs` do rpic-core 0.16.1:
`Svg::p` mapeia `(x − west + 2·pad + m.left, north − y + pad + m.top)
· 96`, e a scene publica `origin = (2·pad + m.left − west, h − north −
pad − m.top)`. O `rescale` **não entra** (as coordenadas, pins
incluídos, já são pós-rescale) e o sinal é `+origin` — a fórmula
chutada na issue estava errada nos dois pontos. A scene arredonda a 6
casas; aqui a translação vem de `svg::place_points` com um place-sonda
na origem (a mesma função com que o SVG desenha) e `w/h` repetem o
`canvas_frame` (união dos bboxes de `object_geometries`, ou o
`canvas` fixo, + padding + margens). Testes: todo pin cai num endpoint
de stroke do SVG a 1e-6 (rc, margens + `linethick`, `.PS 1.3`,
`canvas from … to …`), viewBox = `w·96 × h·96` nas 14 figuras do
corpus, e o header da scene bate a 5e-7.

## Display (rótulo curto no desenho)

- Argumento opcional **depois** do valor/modelo: quando não vazio, o
  prelude desenha o display no lugar do valor —
  `vsource(In, (0,0), PULSE(0 5 0 1u 1u 10m 20m), "G₁")` desenha só
  "G₁"; o cartão continua com o PULSE completo. Aceitam display: os
  2-terminais com valor (R C L D, v/ac/i-source, battery, cccs,
  ccvs), vcvs/vccs (6º argumento) e os centrados em `At`
  (npn/pnp/npn4/pnp4 e os `_m`, nmos/pmos/nmos4/pmos4/nmos3/pmos3, njfet/pjfet,
  nmes/pmes,
  opamp) e as caixas `subckt1…7` (argumento depois do nome).
  coupling, chaves e linhas ficam de fora.
- Todo bloco que desenha display carrega o marcador reservado
  `Disp`. O extrator só reconhece display quando a chamada mais
  externa é a **própria macro do prelude** com exatamente um
  argumento a mais; aí o guard compara o desenho com o display e o
  valor segue vindo cru do argumento posicional.
- Armadilhas fechadas (testadas): wrapper com um argumento a mais
  cai no fluxo antigo (guard contra o valor → fallback no desenho);
  wrapper que **repassa** um display não tem valor confiável — o
  `Disp` sem chamada verificável vira erro `MissingValue` com span
  ("draws a display text… but its call is not the element's own
  macro").
- Subscritos: use Unicode ("T₁", "G₁") — o `$T_1$` do texlabels não
  renderiza no caminho rpic-core/wasm do dune (issue #7 cobre
  registrar o renderer de math no caminho nativo).
- Convenção do corpus: **G₁** geradores/sinais, **T₁…** transistores,
  **VCC/VEE/VDD** alimentações.
- Pega: nome curto de macro do usuário pode colidir com variável de
  rascunho do std (ex.: `tr`, usada pelo `__bjt` — "macro expansion
  too deep"); prefixe os seus.

## Compat

Nenhum shim desde o rpic-core 0.16.1. O prelude desenha os símbolos
que sombreia pelos gêmeos de geometria do std 0.16
(`__switch/__nmos/__pmos/__njfet/__pjfet`, como já fazia com
`__resistor`, `__bjt`, `__opamp` & cia.) em vez de cópias próprias
(dune#18; as 14 figuras do corpus deram SVG, netlist e OverlayMap
idênticos byte a byte antes/depois). Só o `battery` segue copiado
(`__dn_battery`, BSD-2): o std não tem `__battery`. Labels em macro
flat (E3) não são usadas — os elementos continuam blocos rotulados.

## Ressalvas conhecidas

- Regra de junção em T é interpretação nossa (ferramentas de
  esquemático fazem assim; endpoint-only tornaria `dot` no meio de
  fio inútil).
- `battery` é a única geometria do std copiada no prelude
  (`__dn_battery`, sem gêmeo `__battery` no 0.16): mudança no
  `battery` do std não chega ao Dune até a cópia ser refeita.
- `pmos`: o std chama `gDrain` o terminal de cima; o prelude mapeia
  S e B em cima e D embaixo (convenção de símbolo PMOS).
- `vsource` chama `voltage_source($2,$1)` invertido para o `+`
  encarar o P.
- `PRELUDE` é `include_str!("spice.pic")`, dentro do crate
  (`crates/dune-pic/src/spice.pic`; morava em `corpus/pic/` até a
  0.1.0). Fora do crate, `cargo package` — e com ele o sdist do
  Python e o tarball vendorizado do R — não levava o arquivo.
- `X` (opamp ou `subcktN`) emite o cartão. O corpo do `.subckt` vai
  na figura com um ponto e um espaço na frente de cada cartão
  (`. R1 a b 1k`, só entre `.subckt` e `.ends`; fora dali a linha passa
  como está), ou num arquivo lido com `.include`,
  resolvido relativo à figura. Testado em `opamp.pic` +
  `opamp_ideal.sub` (ganho fechado com A finito a 1e-5).
- O `define tline` do prelude **sombreia** o `tline` do std
  `circuits` do rpic (assinatura diferente) — deliberado: dentro de
  uma figura `spice = 1` a versão SPICE é a que vale.
- Place redefinido num laço funde as nets pelo nome (semântica de
  net label); um "cursor" rotulado móvel curto-circuitaria em
  silêncio.
- Cartão Q de 4 nós: o INP2Q do 3f5 só trata o 4º token como
  substrato se ele **não** for nome de `.model` — uma net com o
  nome do modelo seria lida como modelo. O extrator avisa
  (NodeNameConflict, warning).
- No losango horizontal do vcvs/ccvs o "−" sai como barra
  perpendicular ("+ |") — comportamento do `vsource_ctrl`/
  `voltage_source` do std, mantido.
- O `snap` se aplica depois do auto-scale do rpic (`maxpswid`);
  prelude põe `margin = 0.1`.

## Corpus e validação

`corpus/pic/{rc,rlc,rect,bjtamp,opamp,tline,bandpass,cmosinv}.pic`
+ goldens revisados à mão em `corpus/pic/golden/*.cir`; testes
comparam o texto extraído, provam que parseia no `dune-netlist` e
simulam no motor contra forma fechada (RC a 5 mV de 5(1−e^(−t/τ));
RLC a 1e-6 de 1/(1−ω²LC+jωRC); retificador e amplificador por
faixas; op-amp inversor no ganho de A finito a 1e-5; tline com
Γ=0.5 em 6 instantes; bandpass vs R/(R+j(ωL−1/ωC)) a 1e-6; CMOS
rail-to-rail). O `ltraline` tem testes inline no `extract.rs`
(cartão O + `.model` LTRA) e preview visual, sem figura de corpus
própria. 3ª leva (D-0026): `vcamp` (vcvs+vccs, ganhos vin/2, 5·vin
e −10·vin a 1e-9), `ccprobe` (cccs/ccvs exatos), `tuned` (dois
tanques LC com `coupling`, kQ=3.2 sobreacoplado — picos 481/529 kHz
com |H|≈0.5, forma fechada nodal 2×2 a 1e-6), `mos4bias` (nmos4 com
VBS=−2: Id=0.38814 mA pela fórmula de mão a 1e-6) e **diffpair/
rtlinv** — as figuras dos decks de Berkeley, cuja simulação bate
**bit a bit** (diferença 0) com os decks originais; candidatas
óbvias a entrar no `--ci` quando ganharem goldens ngspice próprios.
Previews visuais revisados (regra do
CLAUDE.md). 4ª onda (issue #5): 13 figuras novas — divider,
depsrc (E/G/F/H), dc2src, acrlc, lck, truic, trrlc, trpwl,
acdiode, dfwd, jfet_amp, mos3_inv, rca3040 (11 BJTs) — TODAS
simulando bit a bit como o deck original (helper
`same_as_deck(nome, deck, mapa)` compara toda coluna de todo
plot, complexas em re/im, exigindo worst==0; mapeamentos nos
cabeçalhos dos .pic). Pega de desenho: figuras grandes precisam
de `maxpswid = 12` — o auto-encolhimento do rpic reduz a
geometria mas não o texto, e os rótulos colidem. Descartados com
razão: bridge (o deck não é ponte), mosamp2/schmitt (grandes
demais). Fora do `--ci` do oráculo nesta leva (75 inalterado) —
entrará quando as figuras ganharem goldens ngspice próprios.
5ª onda (final da issue #5): **mos6inv** (as 4 células NDINV como
`subckt6`; o corpo `.SUBCKT` e os seis `.MODEL` do deck, verbatim, em
`corpus/pic/mos6inv_sub.sub` via `.include` — como o opamp) e
**mes_amp** (`nmes`), ambas bit a bit (worst == 0) contra
`spice3f5/examples/mos6inv.cir` e `regress/mes_amp.cir`. O mos6inv
tem 13 redes de um pino só, de propósito: as saídas internas de cada
estágio (nós 11…43 do deck, impressos pelo `.PRINT`) e a saída final
não carregam nada fora do subcircuito — viram pontos de teste e o
`DanglingPin` (warning) é esperado; o teste exige exatamente essas
13 e nada mais (`check_dangling`). Mapeamento: 1 `In`, 2…5 `N2…N5`,
11…43 `N11…N43`, 100 `Vp`.

## Figuras em m4 (issue #25, nível A)

Uma figura pode ser escrita em m4: `define`, `ifelse`, laços e
`include` do usuário **sobre os elementos do prelúdio**. O m4 é outro
programa (o [rm4](https://crates.io/crates/rm4), ou o GNU m4): ele
expande a fonte e escreve pic, e a extração não muda. O que o `dune-pic`
faz é guardar as posições: com `-s`, o m4 marca a saída com linhas
`#line N "arquivo"`, e o `dune-pic` as lê e as retira, de modo que um
diagnóstico, um erro e o intervalo de um valor nomeiam a linha do que o
usuário escreveu, não a do texto expandido.

Duas entradas, o mesmo código depois delas:

| Entrada | Quem roda o m4 | Onde |
|---|---|---|
| `ExtractOptions::line_markers` (+ `origin`) | outro programa: `m4 -s fig.m4 \| dune pic --synclines -` | sempre disponível, sem dependência |
| `ExtractOptions::m4` (`M4Options`) | o `dune-pic`, com o crate rm4 | feature `m4` (ligada no `dune-cli`: `dune pic --m4 -I DIR -D NOME=VALOR fig.m4`) |

O pacote npm (`dune-sim`) fica na primeira entrada: `{ synclines: true,
origin }` em `extractPic`/`simulatePic`/`renderPic`/sessão, e quem
expande é o `@strategicprojects/rm4` do chamador (`expand(src, {
synclines: true })`). Medido: ler as marcas custa 14 KB no wasm
(3 682 965 → 3 697 304 B); embutir o rm4 custaria 164 KB. Python e R
expõem `m4`: `spice.pic.extract(fig, m4=True)` e
`spice_pic(fig, m4 = TRUE)`, ou um mapa/lista com `include_dirs`,
`inputs` e `defines`; o resultado guarda o argumento e
`render`/`spice_pic_svg()` o reusam. Como na linha de comando, o m4
lê do disco os arquivos que a figura inclui, `include(libspice.m4)`
acha a cópia do dune e nenhum comando roda. Um erro fatal do m4 é um
erro de compilação com o texto do próprio m4.

Regras:

- **Linha** sempre mapeada. Linha de arquivo incluído sai com o nome
  dele em `PicSpan::file`; a da figura, com `file = None`.
- **Coluna** só vale em linha que o m4 copiou sem tocar (comparada,
  caractere a caractere, com a fonte original: por isso `origin`). Em
  qualquer outra, o span é a linha (`col = end_col = 1`).
- **Write-back** (`ElementOverlay::value`/`params`): mantido só quando
  todas as linhas do intervalo estão intactas; um elemento que sai de
  uma macro do usuário não tem onde uma edição pousar e fica `None`.
- O que o m4 diz sem falhar vira diagnóstico `m4` (aviso); falha do m4
  é `PicError::Compile` com a linha que ele nomeou.
- O m4 embutido não roda comando (`syscmd`/`esyscmd`), não cria
  arquivo, e só lê disco com `M4Options::read_disk` (a linha de comando
  liga; fora dela os arquivos vêm em `files`).
  `call_limit` limita macros que não terminam.

Um cartão em coluna 1 (`.tran …`) atravessa o m4 intacto, desde que a
palavra não seja nome de macro. Isto **não** simula uma figura
Circuit_macros existente: os elementos ali viram segmentos anônimos
(nível B da issue).

## Figuras Circuit_macros: `libspice.m4` (issue #25, nível B)

O Circuit_macros entra só pelo m4 (rm4 ou GNU m4); nada dele é
reescrito em pic. Depois do m4 um elemento do Circuit_macros são
segmentos anônimos, então quem diz o que ele é para o SPICE é um
arquivo m4 nosso, `libspice.m4` (embutido no `dune-pic`,
`dune_pic::m4::LIBSPICE_M4`; `dune pic --m4` o serve ao `include`):

```
.PS
include(libspice.m4)
cct_init
spice = 1
spice_rev(V1, DC 0 AC 1, `source(up_ elen_); llabel(-,v_s,+)')
spice_elem(R1, 1k, `resistor(right_ elen_); llabel(,R,)')
Out: Here
spice_elem(C1, 1u, `capacitor(down_ elen_); rlabel(,C,)')
line to V1.N
spice_ground
.ac dec 10 1 100k
.PE
```

```sh
dune pic --m4 -I "$CM" svg.m4 fig.m4
```

Como funciona: todo elemento de dois terminais do Circuit_macros termina
numa linha invisível do primeiro terminal ao segundo. `spice_elem`
desenha o elemento (com os rótulos) **dentro de um bloco rotulado**,
põe ali os marcadores de pino do dune (`P` em `last line.start`, `N` em
`last line.end`) e o valor como primeiro texto, não desenhado
(`colored "none"`); o desenho segue do terminal distante. `spice_rev`
troca os pinos (`P` no fim do traço): uma fonte não tem + próprio no
Circuit_macros, são os rótulos que dizem onde ele está, e o SPICE
nomeia o + primeiro. A geometria é a do Circuit_macros, sem alteração.

Elementos de três ou mais terminais já são blocos no Circuit_macros,
com os terminais como rótulos. A macro guarda esse bloco como `T`
dentro do seu, com os marcadores de pino na ordem do cartão, e termina
no bloco, então se posiciona como o próprio elemento:

| Macro | Elemento | Pinos (ordem do cartão) |
|---|---|---|
| `spice_elem(nome, valor, elem)` | qualquer um de dois terminais | `P` (início) `N` |
| `spice_rev(nome, valor, elem)` | idem | `P` (fim) `N` |
| `spice_ctl(E1, ganho, elem, Cp, Cn)` | fonte ou chave controlada por tensão (E, G, S) | `P N Cp Cn` |
| `spice_xfmr(L1, v1, L2, v2, K1, k, elem)` | `transformer` | dois L e o K |
| `spice_bjt(Q1, modelo, elem)` | `bi_tr` | `C B E` |
| `spice_mos(M1, modelo…, elem)` | `e_fet`, `d_fet`, `mosfet` | `D G S`, corpo no `S` |
| `spice_mos4(M1, modelo…, elem)` | idem, com terminal `B` | `D G S B` |
| `spice_jfet(J1, modelo, elem)` | `j_fet` | `D G S` |
| `spice_opamp(X1, subckt, elem[, R])` | `opamp` | `Inp Inm Out` |
| `spice_sub(X1, subckt, elem, t1, …, tN)` | qualquer bloco (`thyristor`, `Darlington`, `igbt`, `potentiometer`, `relay`) | `P1 … PN`: os terminais que o elemento nomeia, na ordem do `.subckt` (até 7) |
| `spice_sub2(X1, subckt, elem)` | qualquer um de dois terminais (`xtal`) | `P1` (início) `P2` |
| `spice_tline(T1, valor, elem, ref1, ref2)` | `tline`, `delay` | `P1 N1 P2 N2`: o traço é o condutor, `ref1`/`ref2` os retornos |
| `spice_map(nome, valor, elem, pino=terminal, …)` | qualquer bloco (`relaycoil`, `ptrans`, `speaker`) | os pinos do cartão, cada um no terminal que o elemento nomeia |
| `spice_none(elem)` | o que é só desenho (`antenna`, `heatsink`) | nenhum: não é fio nem nó |
| `spice_ground` | `ground` | nó 0 |

```
spice_bjt(Q1, qn, `bi_tr(up_)') with .B at Rb.N
line from Q1.E down_ elen_/2
```

Cuidado: dentro de `spice_elem` o `Here` é a origem do próprio
elemento. Um comprimento que depende da posição corrente se calcula
antes (`drop = Here.y - Q1.E.y`, depois `source(down_ drop)`).

O que se aprendeu:

- Uma macro serve **todos** os elementos de dois terminais (testado: R,
  C, L, diodo, fonte); a lista não cresce elemento a elemento.
- O elemento precisa estar **dentro** do bloco: solto, as linhas do
  próprio desenho (terminais, zigue-zague) contam como fios e fecham o
  elemento em curto, e os rótulos internos do Circuit_macros (`M4S`,
  `M4E`) viram nomes de nó.
- O nome não pode ser `spice`: a figura diz `spice = 1`.

**Controlados.** `spice_ctl` é o `spice_elem` com o par de controle:
`Cp` e `Cn` são posições da figura (o + e o − da tensão que controla).
O que é controlado por corrente (F, H, W) usa `spice_elem`: o valor
nomeia a fonte V de controle (`spice_elem(F1, Vsense 50, ...)`).

**Subcircuitos.** `spice_sub` e `spice_sub2` servem o elemento que o
SPICE não tem como dispositivo: o cartão é um `X` e o corpo vem de um
arquivo. O dune leva `libspice.sub` (`dune_pic::LIBSPICE_SUB`,
`dune pic --libspice-sub`), com `sp_scr`, `sp_darlington`, `sp_igbt`,
`sp_xtal`, `sp_pot` e `sp_relay`; a figura diz `.include libspice.sub`
(dentro de `spice_cards`) e o `dune pic --run` acha a cópia do dune
quando não há arquivo com esse nome ao lado da figura. Do segundo
lote: `sp_relay2` (contato reversível), `sp_pv`, `sp_tvs`, `sp_motor`
(a velocidade é a tensão do nó interno `w`), `sp_amp`,
`sp_integrator`. Do terceiro: `sp_relay_2no` (dois contatos), `sp_sus`
e `sp_diac` (ruptura), `sp_tgate`, `sp_gyrator` e `sp_memristor` (o
estado, de 0 a 1, é a tensão do nó interno `x`). Do quarto: `sp_ujt`,
`sp_tunnel`, `sp_dac4` e `sp_adc4` (4 bits, do mais significativo; o
fundo de escala é a referência). Do quinto: `sp_relay_2co` (dois
contatos reversíveis, 8 pinos), `sp_dac8` e `sp_adc8` (10 pinos),
`sp_contact` (contato manual, `pos=0` em repouso e `pos=1` acionado),
`sp_kelvin` e `sp_ftcap`. Um `tapped` com uma derivação usa o `sp_pot`.
Do sexto: `sp_scs`, `sp_contact2` (dois polos: `contacts(2)`,
`NPDT(2)`) e `sp_tap2` (duas derivações).

`spice_subt(X1, subckt, elem, t1, t2, t3…)` é para o elemento de dois
terminais que são vários comandos e rotulam o próprio bloco, com mais
terminais dentro dele: `scr`, `scs`, `thyristor_t`. O rótulo dado ao
elemento tem de ser `T` (`scr(down_ elen,,T)`); o elemento é posto do
primeiro terminal ao segundo, e os outros são `P3` em diante.

Um `X` de figura (`spice_sub`, `spice_map`) leva até 16 pinos, `P1` a
`P16`; as caixas `subckt2…7` do prelúdio continuam até 7.

Um `nullator` e um `norator` juntos são um amplificador ideal: o
`norator` entra como fonte E de ganho grande controlada pelos dois nós
do `nullator` (`spice_ctl`), e o `nullator`, que não leva corrente, como
`spice_none`.

Uma fonte B não aceita `{parâmetro}` na expressão. Num subcircuito
comportamental o parâmetro entra como a tensão de uma fonte V interna
(`V1 on 0 {ron}`, e a expressão usa `v(on)`), como no `sp_memristor`. Parâmetros vão
depois do nome (`sp_pot k=0.3`). São modelos de livro-texto, com
números redondos, para a figura rodar; uma peça real usa o modelo do
fabricante, num arquivo do usuário.

O nome de um subcircuito não pode ser o de uma macro do Circuit_macros
(`scr`, `igbt`, `xtal`, `relay`): o m4 o expandiria no argumento. Daí
o prefixo `sp_`.

**Só desenho.** As linhas de um elemento solto na figura são fios, e
fecham curto no que tocam. `spice_none` o põe num bloco com o marcador
`Drawing`: o extrator não tira dali fio, nó nem nome
(`BlockKind::Drawing`).

O que cada elemento do Circuit_macros é para o dune está em
[`circuit-macros-elementos.md`](circuit-macros-elementos.md)
(em inglês: [`circuit-macros-elements.md`](circuit-macros-elements.md)).

**Transformador.** `spice_xfmr` gera três cartões: o primário (de `P1`
a `P2` do elemento: `L1.P`, `L1.N`), o secundário (`S1` a `S2`: `L2.P`,
`L2.N`) e o acoplamento. O desenho fica dentro do bloco do primário
(`L1.T`), pelo mesmo motivo dos elementos de dois terminais. O bloco
do K leva o valor inteiro (`L1 L2 k`) como texto; o extrator aceita
isso de um bloco que não é a chamada de `coupling()`.

**Valor editável.** O valor está num argumento de macro m4, numa linha
que o m4 reescreve, então o intervalo não vem do rpic. O dune-pic o
procura na figura como foi escrita: o único lugar em que o nome do
elemento é um argumento seguido de outro, na mesma linha, cujo texto é
aquilo com que o cartão termina (`Marked::macro_value`). Vale para as
macros `spice_*` e para a macro do usuário que siga a convenção
`macro(NOME, VALOR, ...)`. Nome duas vezes na figura, argumento em
mais de uma linha ou valor que a macro transforma: sem intervalo, como
antes. Os parâmetros (`dc`, `acmag`…) saem do mesmo texto.

**A mesma figura em LaTeX.** Com `spice_neutral` definido as macros
desenham os elementos e mantêm os nomes (`R1.N`, `Q1.E`), sem o texto
de valor; `spice_cards(...)` (os cartões `.model`, `.tran`…) some. Um
cartão escrito como linha solta da figura o dpic copiaria para o
LaTeX, por isso a macro.

```
dune pic --libspice > libspice.m4
m4 -I "$CM" -Dspice_neutral pgf.m4 fig.m4 | dpic -g > fig.tex
```

Conferido com GNU m4 1.4.21, dpic e pdflatex nas figuras `ce.m4` e
`xfmr.m4`. O pacote npm exporta o arquivo como `libspiceM4()`.

Testes: `crates/dune-pic/tests/m4.rs` testa a biblioteca com elementos
de mentira, sem Circuit_macros; `crates/dune-cli/tests/libspice.rs`
usa o Circuit_macros de verdade (`$CIRCUIT_MACROS` ou TeX Live). O CI
baixa o Circuit_macros do CTAN e define `CIRCUIT_MACROS`; com a
variável definida os testes falham se ele não estiver lá. Sem ela e
sem TeX Live passam sem testar nada. Passam com as versões 10.8 e
11.1.

## Rótulos `$...$` (texlabels, issue #7)

O rpic tipografa um rótulo **inteiro** entre `$...$` (`"$T_1$"`,
`"$V_{CC}$"`) quando duas coisas valem: a figura liga a extensão
(`texlabels = 1` na fonte — o dune-pic não liga por default) e o
processo registrou um renderer em
`rpic_core::set_math_renderer` (gancho global, primeira chamada
vence). Sem renderer, sem `texlabels = 1`, com `$` no meio do texto
ou com TeX inválido, o rótulo sai **literal** (`$T_1$` no desenho) —
a figura nunca falha por causa disso. Só apresentação: o netlist é o
mesmo nos dois casos (o valor vem cru do call-site; o guard do
display compara o texto, que não muda).

| superfície | `$...$` | por quê |
|---|---|---|
| `dune pic --svg OUT.svg` (dune-cli) | **tipografado** | feature `texlabels` (default) registra o `rpic_render::math::render_math` (RaTeX, glifos KaTeX embutidos como `<path>` num `<svg>` aninhado) no topo do `main` |
| dune-cli com `--no-default-features` | literal | sem `rpic-render` no grafo |
| `dune_pic::render_svg` como biblioteca | literal, a menos que o chamador registre | o dune-pic não depende de `rpic-render` (wasm-friendly, zero deps) |
| `dune-sim` (wasm: `renderPic`, galeria, painel do Studio) | literal | nada registrado; custo medido abaixo |
| pacotes Python/R (`spice.pic.render`, `spice_pic_svg`) | **tipografado** | feature `texlabels` de cada pacote: uma linha de registro + a mesma feature |

`dune-cli` fixa `rpic-core = "=0.22.0"` igual ao do dune-pic: o
gancho é um `static` do crate, e um segundo `rpic-core` no grafo
teria o seu próprio, que ninguém leria. Testes em
`crates/dune-cli/tests/texlabels.rs`: o SVG da CLI tem um `<svg x=`
por rótulo de math e nenhum literal; o caminho puro (o processo de
teste, que não registra nada — o mesmo código do wasm) mantém o
literal; netlist idêntico; e o SVG de toda figura do corpus sem
`texlabels` é byte a byte o do caminho puro.

**wasm32 (medido 2026-11-07, rpic-render 0.16.1 só com `math`):**
compila para `wasm32-unknown-unknown` sem ajuste e tipografa no Node
(3 fragmentos aninhados na figura do teste). Custo no `.wasm` do
pacote (`build.sh`, `wasm-opt -Oz`): 2 408 952 → 5 553 173 B
(+3,14 MB, 2,3×); gzip -9 856 KB → 2 013 KB (+1,16 MB); brotli 11
620 KB → 1 460 KB. Antes do `wasm-opt`, o acréscimo é ~1,45 MB de
dados (fontes KaTeX, tabelas Unicode/métricas) e ~2,06 MB de código,
dos quais ~0,74 MB é a família `regex` (regex-automata, regex-syntax,
aho-corasick, fancy-regex, regex-lite, puxadas pelo `ratex-parser`),
0,42 MB `ratex-parser`, 0,17 MB `ratex-layout`, 0,12 MB `ttf-parser`.
Não ligado no `dune-sim` nesta leva (decisão pendente; rpic-lang#449).
