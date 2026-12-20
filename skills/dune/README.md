# dune — circuit simulation, for Claude

A skill that teaches Claude to answer circuit questions by simulation with
[dune](https://milkway.github.io/dune/), a SPICE3-compatible circuit simulator written in
Rust. Ask for a cut-off frequency, a rise time, an operating point, the harmonics of a
rectifier or the spread of a divider with 5 % resistors; Claude makes a hand estimate first,
writes the deck (or a schematic that both draws and simulates), runs it, compares the two
numbers and tells you the command that reproduces the result.

## What it contains

- `SKILL.md` — the method: which number, which analysis, estimate, deck or figure, run, check.
- `references/decks.md` — elements, sources, models, analyses, `.measure`, parameters,
  tolerances and the seed, and a table of failures with their causes.
- `references/figures.md` — a pic figure marked `spice = 1`: one text that is the schematic
  and the netlist; Circuit_macros figures through `libspice.m4`. Labels are LaTeX.
- `references/run.md` — the command line, Python (`spice3`), R (`spice`), JavaScript
  (`@strategicprojects/dune-sim`), rawfiles, and comparing with ngspice.
- Every example in these pages is run by the project's CI.
- `evals/` — three tasks with graders, for `claude plugin eval`.

## What it needs and what it does on your machine

The skill has no hooks, no MCP server and no network access of its own. It asks Claude to
run the `dune` command line program, or one of its language bindings, which you install
yourself (the Homebrew formula of the tap `milkway/tap`, a `.deb`, the crate `dune-cli`, the PyPI package `spice3`, the R package
`spice`, or the npm package — see the site). dune reads the deck you give it and prints
numbers or writes a rawfile or an SVG; it sends nothing anywhere and runs no other program.

## Install

In Claude Code: `/plugin marketplace add milkway/rpic-lang`, then `/plugin install dune-spice@milkway`.

## Credits and licence

SPICE is Berkeley's; Circuit_macros and dpic are Dwight Aplevich's. dune and this skill are
by André Leite, under the BSD 3-Clause licence.
