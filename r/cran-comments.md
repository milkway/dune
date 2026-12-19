# CRAN comments — spice 0.2.0 (update of 0.1.0)

## What changed

An update with new features and fixes (see `NEWS.md`): circuit figures
written in m4 and subcircuits for their elements, a figure in a
`{spice}` knitr chunk, and three fixes to the transient analysis and
the operating point. The minimum Rust version goes from 1.88 to 1.89
(`SystemRequirements`): the vendored 'rpic' crates declare it.

## R CMD check results

0 errors | 0 warnings | 1 note (Linux, Windows);
2 notes on the local macOS machine (see the test environments below)

* Size of tarball (~12 MB), from the vendored Rust sources (see
  below).

## Rust code (CRAN policy compliance)

The package statically links compiled Rust code (via 'savvy'):

* `SystemRequirements: Cargo (Rust's package manager), rustc (>= 1.89.0)`;
  `configure` reports the `cargo`/`rustc` versions.
* All Rust sources are vendored in `src/rust/vendor.tar.xz`: the
  crates.io dependencies (`cargo vendor`, pinned by `Cargo.lock`) and
  the simulation engine crates (part of this package, not on
  crates.io). The build runs offline (`--offline -j 2`, at most two
  jobs), with `CARGO_HOME` and the target directory inside the package
  directory; both are removed after the build.
* Authorship of the vendored crates is acknowledged in `Authors@R`
  (`cph`) and itemized in `inst/AUTHORS`; full license texts ship
  inside the vendored sources.

## Test environments

All with `R CMD check --as-cran` on the source tarball, unpacked away
from the development repository (offline Rust build from the vendored
sources):

* GitHub Actions: windows-latest (x86_64-w64-mingw32), R 4.6.2 ucrt,
  rustc 1.100.1 — 0 errors, 0 warnings, 1 note (incoming
  feasibility).
* GitHub Actions: ubuntu-latest (x86_64-pc-linux-gnu), R 4.6.2,
  rustc 1.100.1 — 0 errors, 0 warnings, 1 note (incoming
  feasibility).
* local: macOS 26 (aarch64-apple-darwin), R 4.6.0, rustc 1.100.1 —
  0 errors, 0 warnings, 2 notes (the incoming-feasibility note above;
  "HTML version of manual" from the old `tidy` shipped with macOS, not
  a package issue).

On Windows the package links `-lsynchronization`: from Rust 1.100 the
standard library's locks on the `x86_64-pc-windows-gnu` target call
`WaitOnAddress`/`WakeByAddress*`. The library is part of Rtools and
linking it is harmless with older toolchains (win-builder's rustc
1.92.0 above).

One test file (`test-corpus.R`, the engine's whole circuit corpus) is
skipped outside the development repository: the tarball carries only
the corpus files the other tests read.

## Reverse dependencies

None.
