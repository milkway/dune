# dune-draw: a netlist desenhada como figura

O `dune-pic` lê uma figura pic e escreve a netlist dela. O `dune-draw`
faz o caminho inverso: lê uma netlist SPICE e escreve uma figura — fonte
pic sobre o mesmo prelúdio `spice.pic`, marcada com `spice = 1` — que o
`dune pic` extrai de volta para o mesmo circuito (D-0081).

```sh
dune draw deck.cir -o figura.pic --svg figura.svg
dune pic figura.pic            # a netlist de novo
dune pic --run figura.pic      # e a simulação dela
```

## A conferência

Antes de gravar qualquer coisa, a figura é extraída com o `dune-pic` e o
resultado é comparado com a netlist de entrada (`dune_draw::verify`): os
mesmos elementos, com os mesmos valores, nos mesmos nós (um nó pode ter
outro nome, ver abaixo), os mesmos modelos, análises, cartões de saída,
condições iniciais, medidas e opções. Os dois lados passam pelo
`dune-netlist`, então o que se compara é o que o simulador leria. Uma
figura que não passa é defeito do `dune draw`; `--no-verify` grava assim
mesmo, para olhar.

O teste `crates/dune-draw/tests/corpus.rs` faz isso com todas as
netlists de `corpus/`: das 294, 290 são desenhadas e conferidas, 2 são
recusadas (próxima seção) e 2 o próprio dune não lê.

## O que é desenhado

Os elementos que o extrator lê: `R C L V I D Q M J Z S W X T O Y E F G
H B K`. Cada um é uma chamada de macro do prelúdio, rotulada com o nome do
elemento; o valor é o texto do cartão, como foi escrito.

| Cartão | Macro |
|---|---|
| `R` `C` `L` `D` | `resistor` `capacitor` `inductor` `diode` |
| `V` | `vsource`, ou `acsource` quando o valor tem `AC` ou `SIN(` |
| `I` | `isource` |
| `B` | `bvsource` (`V=expressão`) ou `bisource` (`I=expressão`); os nós citados na expressão acompanham os nomes da figura |
| `E` `G` | `vcvs` `vccs` (quatro nós) |
| `F` `H` | `cccs` `ccvs` |
| `S` `W` | `switch` `cswitch` |
| `Q` | `npn` `pnp`; `npn4` `pnp4` com nó de substrato; o tipo vem do cartão `.model` |
| `M` | `nmos` `pmos` quando o corpo está no nó da fonte; `nmos4` `pmos4` nos outros casos; `nmos3` `pmos3` no cartão de três nós (`vdmos`; canal p pelo `pchan` do modelo) |
| `J` `Z` | `njfet` `pjfet`, `nmes` `pmes` |
| `X` | `subckt1` … `subckt7` |
| `T` `O` `Y` | `tline` `ltraline` `ltraline` (a linha `Y`, TXL, tem os mesmos quatro nós) |
| `U` | `urc`: a linha RC distribuída, com o terceiro nó (o da capacitância) para baixo |
| `P` | `cpline`: de 1 a 4 linhas acopladas (modelo `cpl`) e a referência de cada lado |
| `K` | `coupling` |

Uma netlist é recusada, com a lista dos cartões que impedem, quando tem:

- elemento de outra letra (`A`, `N`, …);
- instância de subcircuito de mais de sete pinos;
- elemento dentro de um bloco `.if` (a figura desenha todos os
  elementos que tem);
- fonte controlada em forma que não seja quatro nós e um ganho (`POLY`,
  `VALUE=`);
- nome que não é rótulo pic (letras, dígitos, `_`);
- valor com caractere que o pic não lê dentro de argumento de macro
  (`"`, `#`, `$`, `?`, `@`, `|`, `~`).

Fica de fora, com aviso: bloco `.control`. Um transistor cujo modelo a
própria netlist não define (vem de um `.include`) é desenhado como o de
canal/tipo n, com aviso.

## Nomes

Um nó vira um lugar pic, então o nome dele precisa ser um rótulo pic.
`out` é `Out` (o SPICE não distingue os dois); `1` vira `N1`; um nó com
nome de elemento (`r1` ao lado de `R1`) ganha um `_`. Onde o nome teve de
mudar, os cartões e as expressões que citam o nó acompanham: `.print
v(1)` é escrito `.print v(N1)`, e o mesmo vale para `v(1)` dentro de um
valor. A figura continua mostrando o nó pelo nome que a netlist deu.

## Subcircuitos

As definições `.subckt` da netlist vão na própria figura. Uma figura só
passa adiante as linhas que começam com ponto, então cada cartão do
corpo é escrito com um ponto e um espaço na frente, entre `.subckt` e
`.ends`, e o `dune pic` devolve o cartão:

```
.subckt load a b
. R1 a b 2k
.ends
```

Até a 0.11 as definições iam para um arquivo ao lado (`figura.sub`) que
a figura lia com `.include`; `Drawn::subckts` e `Options::subckt_file`
continuam na biblioteca, sem uso (`subckts` é sempre vazio).

## Os layouts

`--layout wired` (o `auto` tenta este primeiro): cada nó é um fio
horizontal, numa altura que diz o lugar dele no circuito, e cada
elemento fica numa coluna só dele, entre os fios dos seus nós.

- **Níveis.** O terra é o nível 0. O nível de um nó é a distância dele
  ao terra, contada em elementos (num transistor, de coletor a emissor
  ou de dreno a fonte). Uma *alimentação* — nó que uma fonte de tensão
  segura contra o terra e que alimenta pelo menos dois outros pinos —
  fica à parte, acima de tudo; se a alimentação é negativa (`vee 2 0
  -10`), é um trilho embaixo, e o que pende dela conta-se a partir
  dela. O nó do pino de cima de um transistor (coletor do NPN, fonte do
  PMOS) fica pelo menos um nível acima do nó do pino de baixo: assim o
  fio não chega ao pino por trás, dando a volta no símbolo. Nó que comanda uma porta, uma base ou um
  par de controle é sinal, não alimentação, seja qual for a fonte nele.
  O nó do meio de uma série (dois elementos de dois terminais e mais
  nada) não fica acima das pontas dela: a série sai em linha, não em
  arco.
- **Linhas.** O elemento fica na linha do seu nó mais baixo: em pé entre
  dois níveis, deitado quando os dois nós são do mesmo nível. Deitado,
  o primeiro nó fica do lado em que estão os outros pinos dele (à
  direita, se for o caso: o diodo aponta para onde a netlist manda), e
  o elemento fica no próprio fio quando o fio de um nó chega por um lado
  e termina nele e o do outro sai pelo outro lado, na mesma altura, sem
  outro fio do nível passando acima dele; senão sobe para a linha e
  desce aos fios por dois degraus. Uma fonte controlada de quatro nós
  fica de cabeça para baixo quando o primeiro nó dela é o mais baixo.
- **Colunas.** A partir da primeira fonte, cada elemento é seguido
  pelos que dividem um nó com ele (terra e alimentações à parte, que
  chegam a todo lugar): quem divide nó fica perto, e os fios saem
  curtos. Depois um elemento de cada vez é mudado para a coluna em que
  a figura custa menos — o fio desenhado, mais duas polegadas por fio
  cruzado — até nenhuma mudança ajudar (no máximo 4000 ordens são
  tentadas). Um cruzamento vale ser evitado, mas não ao preço de levar
  um fio para o outro lado da figura. A ponte de diodos sai como ponte,
  com a carga no próprio fio entre as duas metades.
- **Pilhas.** Um pino que desce a um nó e um que sobe a ele não pedem
  fio atravessado: os dois elementos dividem a coluna, pino sobre pino,
  e a ligação é um traço reto (a carga sobre o coletor, o resistor sob
  o emissor). Vale um par por nó, e só quando nada do elemento de cima
  desce além do nó, nem do de baixo sobe além dele.
- **Pares casados.** Dois transistores do mesmo tipo e do mesmo modelo
  com os emissores (ou as fontes) num mesmo nó que segue adiante — um
  par diferencial — ficam com o que pende desse nó no meio dos dois: a
  fonte de cauda entre eles, as cargas uma sobre cada um. O da direita
  é desenhado espelhado (a macro de sufixo `_m`: `npn_m`, `nmos4_m`,
  `njfet_m`…; todo transistor tem a sua, menos o MESFET), com a
  base (ou a porta) para fora, e o par fica simétrico.
- **Espelhos de corrente.** Transistores do mesmo tipo e do mesmo modelo
  com as bases (ou as portas) num mesmo nó, um deles ligado como diodo
  (coletor na base), e os coletores em nós diferentes ficam de frente
  um para o outro: o da esquerda é o
  espelhado, e o fio entre as bases é curto.
- **Fios.** O nó de nível `L` corre abaixo da linha `L`. Nós de um mesmo
  nível dividem a altura quando os fios não se encontram: uma série com
  derivações para o terra fica numa linha só. O pino chega a ele em linha reta quando aponta para aquele lado, e
  contornando o elemento, por uma trilha ao lado, quando não aponta. O
  terra não é fio: cada pino aterrado tem o seu símbolo; um nó que só
  aparece uma vez tem o seu nome.

A posição dos pinos de um símbolo é assunto do prelúdio, então os
elementos são primeiro desenhados sozinhos e medidos
(`dune_pic::extract`), e a figura pronta é lida de volta antes de ser
devolvida: se um fio encostou onde não devia, ou se há mais de 60
elementos, não há layout com fios e sai a grade. No corpus, as 290
figuras saem com fios.

`--layout grid`: cada elemento na sua célula de uma grade, na ordem da
netlist; cada pino tem um fio curto que termina no nome do nó, ou num
símbolo de terra. Fios que terminam no mesmo nome são um nó só (a regra
do prelúdio para lugares com o mesmo rótulo), então nenhum fio cruza a
página. Sempre possível.

O que vem depois, nesta ordem: menos voltas em torno dos transistores,
células conhecidas (par diferencial, espelho, ponte), dicas na
netlist para fixar o que o layout escolheu, e as interfaces (WebAssembly
para o Studio, Python, R).

## Dicas na netlist

O layout é escolhido sozinho; quando a escolha não serve, um comentário
`*pic: …` na netlist fixa uma parte dela. Para o SPICE é um comentário
qualquer: o deck continua o mesmo em todo simulador.

| Dica | O que fixa |
| --- | --- |
| `*pic: layout wired` ou `grid` | o layout (o que quem chama pede, `--layout`, vem antes) |
| `*pic: order V1 R1 Q1` | as primeiras colunas, da esquerda para a direita; os outros elementos vêm depois, onde a busca os puser |
| `*pic: level out 2` | o nível do nó (1 é a primeira linha acima do terra) |
| `*pic: supply vcc` | o nó vai acima de tudo, como alimentação |
| `*pic: pose R1 up`, `down` ou `flat` | como fica um elemento de dois terminais: em pé com o primeiro nó em cima, em pé com ele embaixo, ou deitado |

```spice
astable
*pic: order v1 r1 d3 q3 c1 r4 r3 c2 q4 d4 r2
v1 rail 0 dc 5
…
```

Maiúsculas e minúsculas não contam. Uma dica que não se entende, ou que
nomeia um elemento ou nó que o deck não tem, vira aviso e não muda nada.
A conferência vale do mesmo jeito: uma dica muda onde as coisas ficam,
nunca o que está ligado a quê; se com as dicas a figura com fios não
sai, o aviso diz por quê e sai a grade.

## Biblioteca

```rust
let opts = dune_draw::Options::default();
let drawn = dune_draw::draw(deck_text, &opts)?;      // Drawn { pic, layout, subckts, warnings }
dune_draw::verify(deck_text, deck_path, &drawn, &opts)?;
```

`verify_with` é o `verify` para onde não há arquivos: quem chama
responde pelos `.include` da netlist.

## No navegador

O pacote `@strategicprojects/dune-sim` tem `drawDeck(deck, opts?)`, que
devolve `{ pic, layout, subckts, subcktFile, warnings }` já conferido
(`verify: false` desliga). As opções são `layout` (`auto`, `wired`,
`grid`), `columns`, `subcktFile` e `includes` (os arquivos que a netlist
inclui, pelo nome). Netlist que não dá para desenhar lança erro de tipo
`draw`, com um diagnóstico por cartão. A figura vai direto para
`renderPic`, `extractPic` e `simulatePic`, subcircuitos incluídos
(`subckts` é sempre `null` e `subcktFile` não é usado desde a 0.23).

## Python e R

`spice.pic.draw(deck, layout=, columns=, subckt_file=, includes=,
verify=)` devolve um `Drawn` (`pic`, `layout`, `subckts`, `subckt_file`,
`warnings`; `includes` e `extract()` para rodar a figura) e lança
`DrawError`, com `cards`, para o que a figura não leva. No R,
`spice_draw()` tem os mesmos argumentos e devolve um `spice_drawn`
(lista com os mesmos campos e `includes`, para o `spice_pic()`); o erro
é a condição `spice_error_draw`, com `cards`. Nos dois a netlist é
texto ou arquivo, como no `simulate`/`spice_run()`, e a conferência é
feita antes de devolver.

## Entrada hostil

`draw` não entra em pânico com texto qualquer: um cartão que ele não
entende vira mensagem com a linha. Ele não lê arquivo; `verify` lê os
`.include` da netlist, ao lado dela, pelo `dune-netlist`.
