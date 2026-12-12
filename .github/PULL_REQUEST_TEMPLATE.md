<!-- Thanks for the pull request. CONTRIBUTING.md has the rules; this is the short list. -->

## What and why

<!-- What changes, and the issue it closes, if any ("Closes #123"). -->

## Checks

- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --workspace` pass
- [ ] `cargo run -p dune-oracle -- --ci` passes (needed for any numerical change)
- [ ] A fixed bug has a regression deck in `corpus/regress/`
- [ ] A deliberate deviation from SPICE3f5 or ngspice is recorded in `corpus/KNOWN_DIFFS.md`
- [ ] A change to public API, a flag, a netlist extension or a default was discussed in an issue first: #

## Origin of the code

<!-- Dune is a translation of other people's code, so say where yours comes from. -->

- [ ] Written by me, without reading GPL, LGPL or AGPL sources (in ngspice: not `frontend/numparam` nor the other exceptions in its `COPYING`)
- [ ] Ported from an upstream file — named here with its release, and added to `NOTICE`:
