# Security policy

## Reporting a vulnerability

Use GitHub's private reporting: on the repository's **Security** tab,
choose **Report a vulnerability**
(<https://github.com/milkway/dune/security/advisories/new>). The report
is visible only to you and to the maintainer. If you prefer e-mail,
write to <leite@castlab.org>. **Do not open a public issue** for
something you believe is a vulnerability.

Include the smallest input that shows the problem (a deck, a pic
source, a rawfile, a call sequence), the package and version, and what
happens. A crash or a hang needs nothing more than the input that
causes it.

You will get an acknowledgement within a week. Dune is maintained by
one person, so a fix can take longer than that; you will be told what
the plan is, and you will be credited in the release notes unless you
prefer not to be. Please give the fix a chance to be released before
you publish the details.

## Supported versions

Only the latest release of each package receives fixes:

| Package | Where |
|---|---|
| `dune-netlist`, `dune-raw`, `dune-core`, `dune-pic` | crates.io |
| `spice3` | PyPI |
| `@strategicprojects/dune-sim` | npm |
| `spice` (R) | this repository |
| `dune` (command line) | GitHub releases, Homebrew tap |

A fix is released as a new version; old versions are not patched.

## What counts

Dune reads text written by other people: netlists, model libraries from
a PDK, pic sources, rawfiles. The project's rule is that **hostile
input never hangs and never panics**: it yields a diagnostic with a
source span, within fixed budgets of bytes read, nesting depth and
expansion work. The netlist reader is fuzzed, and inputs that broke the
rule are kept as tests.

A report is a security matter when an input, or a sequence of calls
through a public API, makes Dune:

- panic, abort, overflow the stack or loop without bound;
- use memory or time out of proportion to the input, past the
  documented budgets;
- read or write memory it should not: this can only come from the
  `unsafe` code, which is confined to the C ABI (`dune-ffi`) and to the
  WebAssembly binding (`dune-wasm`);
- read a file the deck did not name, or write one the caller did not
  ask for.

Problems in the release process count too: the build and publishing
workflows, the pinned actions, the published artefacts.

## What does not

- **A wrong numerical result, or a circuit that fails to converge.**
  That is a bug, and often an interesting one: open a normal issue with
  the deck.
- **A deck that includes a file.** `.include` and `.lib` read the files
  they name, with the permissions of the process; that is what they are
  for. A `.control` block is kept as text and never executed, and Dune
  runs no external command on behalf of a deck. If you run decks from
  people you do not trust, on a server for instance, do not use the
  file-system loader: give the reader your own `IncludeLoader`
  (`dune-netlist`), as the WebAssembly package does, and limit the
  time and memory of the process.
- **A simulation that is slow because the circuit is large.** The
  budgets bound the reading of the input, not the cost of an analysis
  the deck legitimately asks for. The caller sets the limits of a run.
- Vulnerabilities in ngspice or SPICE3f5 themselves. Dune is a
  translation and shares no code at run time with either.

## Dependencies

The packages link only crates under permissive licences, checked on
every push ([`deny.toml`](deny.toml)). In the workflows that publish
or deploy, third-party GitHub Actions are pinned by commit. The npm and
PyPI packages are published from CI by trusted publishing, without
long-lived tokens, and the npm package carries a provenance
attestation.
