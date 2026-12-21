# Como cortar release dos pacotes Python (`spice3`) e R (`spice`)

Os dois pacotes versionam junto com o repo (0.1.0 = tag `v0.1.0`), mas
cada um tem a sua fonte de versão. Publicar é sempre um passo manual
do mantenedor; nada aqui sobe sozinho a partir de um push.

## Versões — onde mexer

| Pacote | Fonte única | Também |
|---|---|---|
| Python `spice3` | `python/Cargo.toml` `version` (o `pyproject.toml` tem `dynamic = ["version"]`; `spice.__version__` vem do `CARGO_PKG_VERSION`) | `cd python && cargo update -p spice-py --offline` (Cargo.lock); `python/CHANGELOG.md` |
| R `spice` | `r/DESCRIPTION` `Version` | `r/src/rust/Cargo.toml` `version` (mesmo número, por higiene) + `cd r/src/rust && cargo update -p spice --offline`; `r/NEWS.md` |

O `test_version` do pytest compara `spice.__version__` com o
`python/Cargo.toml`, então esquecer o lock/rebuild aparece no teste.

## Python

O sdist compila sozinho: o maturin copia para dentro do tarball as
dependências por caminho (`crates/dune-{core,netlist,raw,pic}`) e o
manifesto do workspace de que elas herdam (`version.workspace` etc.),
mantendo o layout `python/` + `crates/`, e leva o `python/Cargo.lock`.
Crates do crates.io são baixados pelo cargo do consumidor (precisa de
Rust ≥ 1.89). Regra que isso impõe: **nenhum crate do motor pode ler
arquivo fora do próprio diretório** em código de biblioteca
(`include_str!("../../../corpus/...")` quebra o sdist — foi o caso do
prelude `spice.pic`, hoje em `crates/dune-pic/src/`). Em teste
(`#[cfg(test)]`) pode.

Verificação local antes de publicar:

```sh
cd python
maturin sdist -o /tmp/spice3-dist
maturin build --release -o /tmp/spice3-dist
# venv limpa, longe do repo: sdist (compila) e wheel
uv venv /tmp/v-sdist && uv pip install -p /tmp/v-sdist/bin/python /tmp/spice3-dist/spice3-*.tar.gz pytest pandas
uv venv /tmp/v-wheel && uv pip install -p /tmp/v-wheel/bin/python /tmp/spice3-dist/spice3-*.whl pytest pandas
# pytest do repo contra o pacote instalado (rodar de fora de python/,
# senão o `spice/` do fonte, sem o módulo nativo, sombreia o instalado)
PY=$PWD
cd /tmp && /tmp/v-sdist/bin/python -I -m pytest -q -p no:cacheprovider -c /dev/null \
  --rootdir="$PY/tests" "$PY/tests"
cd /tmp && /tmp/v-sdist/bin/python -I -m pytest -q -p no:cacheprovider -c /dev/null \
  --rootdir=/tmp --doctest-modules --pyargs spice
```

Publicação (trusted publishing/OIDC, sem token): publicar a GitHub
release `vX.Y.Z` dispara `.github/workflows/publish-pypi.yml` (ou
`workflow_dispatch` na aba Actions). O workflow builda as wheels abi3
nas 4 plataformas e o sdist (que é instalado numa venv fora do
checkout antes do upload) e sobe tudo com `skip-existing: true` —
redisparar depois de uma falha parcial só completa o que faltou.

## R

Tarball CRAN = fonte do pacote + `src/rust/vendor.tar.xz` com tudo o
que o cargo precisa, no padrão do pacote `rpic` (CRAN): o build roda
**offline**, com no máximo 2 jobs, `CARGO_HOME` e target dentro do
pacote, apagados ao fim. Diferente do rpic (cujo motor está no
crates.io), os crates do Dune não estão publicados; por isso o
arquivo leva duas árvores:

- `vendor/` — `cargo vendor --locked` do `r/src/rust` (os crates do
  crates.io, com checksums);
- `dune/` — `crates/dune-{core,netlist,raw,pic}` (manifesto + `src/`;
  do `dune-core` também os fontes de `examples/` e `benches/*.rs`,
  porque o manifesto declara esses alvos e o cargo recusa um
  manifesto cujo alvo não existe — um `[[bench]]`/`[[example]]` novo
  num crate do motor precisa entrar no script)
  e uma cópia enxuta do `Cargo.toml` do workspace (só
  `[workspace.package]`/`[workspace.dependencies]` e esses 4 membros).

O `Makevars` desempacota as duas em `src/`; o `configure`, ao não
achar `../../../crates` (tarball fora do repo), reescreve os caminhos
do `src/rust/Cargo.toml` para `../dune/crates/`. Sem o arquivo e fora
do repo, o configure falha (ou usa `DUNE_ROOT`, que é o que o CI faz)
— nunca baixa nada às escondidas.

Passo a passo (da raiz do repo):

```sh
tools/r-vendor.sh                 # vendor.tar.xz + tests/testthat/corpus + inst/AUTHORS
git diff r/inst/AUTHORS           # mudou? commitar (lista de crates/autores exigida pelo CRAN)
R CMD build r                     # -> spice_X.Y.Z.tar.gz (~11 MB)
env -u DUNE_ROOT R CMD check --as-cran spice_X.Y.Z.tar.gz
```

O `tools/r-vendor.sh` também copia para `r/tests/testthat/corpus/`
(git-ignorado, vai no tarball) os arquivos do corpus que os testes
leem via `corpus_path()`: fora do repo a suíte roda inteira contra
essa cópia, exceto `test-corpus.R` (o corpus todo, ~110 decks), que
pula sem o repo/`DUNE_ROOT`. Ao acrescentar um `corpus_path(...)` novo
num teste, acrescente o arquivo à lista do script.

Resultado esperado do `--as-cran` (0.1.0, macOS, R 4.6): 0 ERROR,
0 WARNING, NOTEs:

- *CRAN incoming feasibility* — tamanho do tarball (~11 MB, do
  `vendor.tar.xz`, exigido pela política de Rust do CRAN para build
  offline); na submissão real soma-se "New submission".
- *HTML version of manual* — só quando o `tidy` local é o antigo do
  macOS; ambiente, não pacote.

**No CI, a cada push** (`.github/workflows/ci.yml`): o job
`r-tarball` roda `tools/r-vendor.sh` (e falha se o `inst/AUTHORS`
commitado não bate com o lockfile) + `R CMD build`; o `r-vendored`
baixa esse tarball e roda `R CMD check --as-cran` nele fora do
checkout, sem `DUNE_ROOT`, em `ubuntu-latest` e `windows-latest`, e
confere no log que o build foi o offline. É o caminho do CRAN; o job
`r` (contra o checkout) não enxerga o que falta no tarball.

Windows (Rtools, alvo `x86_64-pc-windows-gnu`): o `exp`/`pow` da CRT
do mingw arredondam conforme o modo x87 da thread, e a thread do R
difere das threads novas. Por isso o binding roda toda computação do
motor numa thread de trabalho nesse alvo (`engine::compute`, D-0043)
— sem isso o sweep com threads não é bit-idêntico ao sequencial.

Depois: `cran-comments.md` (em `r/`, fora do tarball) atualizado,
win-builder (`devtools::check_win_devel("r")` — sobe o tarball, ou
seja, é publicação de fato: decisão do mantenedor) e
`devtools::submit_cran("r")`. Não comitar `vendor.tar.xz` nem o
tarball (estão no `.gitignore`).

## crates.io (D-0045)

Só os quatro crates de biblioteca; os demais são `publish = false`.
A versão é a do workspace (`[workspace.package]`), repetida nas
quatro dependências internas de `[workspace.dependencies]`; depois de
mudá-la, rode `cargo metadata` na raiz, em `python/` e em `r/src/rust/`
para atualizar os três lockfiles.

```sh
cargo publish --dry-run -p dune-netlist -p dune-raw -p dune-core -p dune-pic -p dune-draw
cargo publish           -p dune-netlist -p dune-raw -p dune-core -p dune-pic -p dune-draw
```

O `--dry-run` empacota e compila cada crate fora do workspace (os
internos vêm de um registro temporário). Publicado não se apaga.

## CLI (binários, .deb, Homebrew)

O `dune` de linha de comando sai da tag: `git tag -a vX.Y.Z` + push
dispara `.github/workflows/release-cli.yml`, que compila para Linux
(x86_64, musl estático), macOS (arm64 e x86_64) e Windows (x86_64, com
a runtime C ligada estaticamente), testa cada binário com um deck e
anexa à release do GitHub:

- `dune-<alvo>.tar.gz` e `dune-x86_64-pc-windows-msvc.zip` — o binário
  com `LICENSE`, `NOTICE` e as licenças das fontes KaTeX (`licenses/`);
- `dune-spice_X.Y.Z-1_amd64.deb` — o binário estático como pacote
  Debian (`cargo deb`, metadados em `crates/dune-cli/Cargo.toml`). O
  nome é `dune-spice` e o pacote conflita com `ocaml-dune`: o `dune` do
  Debian é o sistema de build do OCaml, com o mesmo `/usr/bin/dune`. O
  job instala o pacote e roda um deck antes de anexar.

`workflow_dispatch` compila tudo sem tag e não anexa nada.

A fórmula do Homebrew fica em `milkway/homebrew-tap`
(`Formula/dune.rb`). O job `homebrew` do mesmo workflow a aponta para a
release — versão, URLs e o sha256 de cada arquivo, por
`.github/scripts/bump-formula.py` — e faz o push, desde que o
repositório tenha o secret `HOMEBREW_TAP_TOKEN` (token com escrita no
tap). Sem o secret o job só avisa; à mão é

```sh
python3 .github/scripts/bump-formula.py <tap>/Formula/dune.rb X.Y.Z
```

O evento de release criado pelo workflow não dispara o PyPI nem o npm:
esses dois saem por `gh workflow run publish-pypi.yml` e
`gh workflow run publish-npm.yml`.
