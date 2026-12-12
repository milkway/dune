# Contributing to Dune

Contributions are welcome: bug reports, circuits that Dune gets wrong,
fixes, device models, documentation.

The project is run in the spirit Brian Kernighan describes in *UNIX: A
History and a Memoir*: small pieces that do one thing, work done in the
open, and frank criticism of the code among people who respect each
other. The [code of conduct](CODE_OF_CONDUCT.md) says what that means
here. A suspected vulnerability is reported privately, as
[SECURITY.md](SECURITY.md) describes, not in a public issue.

## Before you write code

- **A bug or a wrong result**: open an issue with the smallest deck that
  shows it and, if you can, what ngspice prints for the same deck.
- **A fix**: a pull request is enough.
- **Anything that adds or changes public API** (the Rust crates, the C
  ABI, the wasm, Python or R packages), a command-line flag, a netlist
  extension or a default: open an issue first. These are discussed
  before they are written, because the three language packages mirror
  each other and a change in one has to land in all of them.

## Sending a pull request

1. Fork the repository and branch off `main`.
2. Make the change in small commits, one subject each. A fix comes
   with its regression deck; a numerical change comes with the oracle
   green.
3. Run the checks below and open the pull request against `main`. The
   template asks what changed, which checks ran and where the code
   came from.
4. CI runs the same checks on Linux, plus the licence check of the
   dependencies, the build at the minimum supported Rust version and
   the tests of the Python and R packages (R on Linux and Windows).
   Review usually asks for the measurement behind a numerical claim:
   the deck, and what Dune and ngspice print for it.

You need a Rust toolchain and, for the oracle, nothing else: the
ngspice-47 results it compares against are stored in the corpus
(the `golden` directories). An ngspice of your own is only needed to add a
deck or to investigate a difference.

## What a pull request has to pass

CI runs these; run them locally before you push.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo run -p dune-oracle -- --ci        # the corpus against the ngspice-47 goldens
cargo build -p dune-wasm --target wasm32-unknown-unknown --release
```

`tools/preflight.sh` runs the whole set on a clean export of `HEAD`.

## Rules of the project

- **SPICE3f5 is the contract.** Netlist syntax, `.options` defaults,
  analysis semantics and the rawfile format follow it. A deliberate
  deviation is recorded in [`corpus/KNOWN_DIFFS.md`](corpus/KNOWN_DIFFS.md).
- **ngspice is the oracle.** A numerical change is done when
  `dune-oracle` is green with the SPICE tolerances (`reltol=1e-3`,
  `abstol=1e-12`, `vntol=1e-6`), not with tolerances chosen to pass.
- **Every fixed bug gets a regression deck**: a minimal `.cir` in
  `corpus/regress/`.
- **Hostile input never hangs or panics.** A malformed netlist yields a
  diagnostic with a source span.
- No `unsafe` outside `dune-ffi` and `dune-wasm`; `f64` everywhere;
  model parameter names as in SPICE3f5 (`IS`, `BF`, `VTO`…); rustdoc on
  every public item, with the equation or the reference it came from.
- Small commits, one subject each, message in the imperative
  (`netlist: parse .subckt with hierarchical node names`).

## Licences and the origin of code

Your contribution is licensed under the terms of the file it lands in:
BSD-3-Clause for the workspace (see [LICENSE](LICENSE)), ECL-2.0 for
the BSIM4 module.

Dune is a translation of other people's code, so the origin of every
piece matters:

- If you port from an upstream source, say which file and which release
  in the pull request, and add it to [NOTICE](NOTICE). The upstream
  licence has to be compatible with BSD-3-Clause.
- **Do not port, or write while reading, GPL, LGPL or AGPL code.** In
  ngspice, stay within the files under its Modified BSD licence:
  `frontend/numparam` (LGPL) and the other exceptions listed in its
  `COPYING` are off limits. The parameter language of Dune was written
  from the manual and from the observed behaviour of ngspice for this
  reason.
- A new dependency has to pass `cargo deny check licenses`
  ([`deny.toml`](deny.toml): permissive licences only) and must not
  break the `wasm32` build of `dune-core`, `dune-netlist`, `dune-raw`
  or `dune-pic`.
