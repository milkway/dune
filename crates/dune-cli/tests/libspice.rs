//! `libspice.m4` (issue #25, level B, a prototype): a figure drawn with
//! Circuit_macros, unchanged, gives a deck.
//!
//! These tests need Circuit_macros itself, which dune does not ship:
//! they look in `$CIRCUIT_MACROS` and in TeX Live, and pass without
//! testing anything when it is not there (as on CI).

use std::path::PathBuf;
use std::process::Command;

fn circuit_macros() -> Option<PathBuf> {
    let from_env = std::env::var_os("CIRCUIT_MACROS").map(PathBuf::from);
    let texlive = (2020..=2030)
        .rev()
        .map(|y| format!("/usr/local/texlive/{y}/texmf-dist/doc/latex/circuit-macros"))
        .map(PathBuf::from);
    from_env
        .into_iter()
        .chain(texlive)
        .find(|d| d.join("libcct.m4").is_file())
}

fn deck(figure: &str) -> Option<String> {
    let Some(cm) = circuit_macros() else {
        eprintln!("Circuit_macros not found: {figure} not tested");
        return None;
    };
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/cm");
    let out = Command::new(env!("CARGO_BIN_EXE_dune"))
        .current_dir(&dir)
        .args(["pic", "--m4", "-I"])
        .arg(&cm)
        .args(["svg.m4", figure])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{figure}: {err}");
    assert!(err.is_empty(), "{figure}: {err}");
    Some(String::from_utf8(out.stdout).unwrap())
}

#[test]
fn an_rc_circuit_drawn_by_circuit_macros() {
    let Some(deck) = deck("rc.m4") else { return };
    assert_eq!(
        deck,
        "\
* netlist extracted by dune-pic
V1 n1 0 DC 0 AC 1
R1 n1 Out 1k
C1 Out 0 1u
.ac dec 10 1 100k
.print ac vm(Out)
.end
"
    );
}

#[test]
fn an_rlc_circuit_with_a_branch_and_a_diode() {
    let Some(deck) = deck("rlc.m4") else { return };
    assert_eq!(
        deck,
        "\
* netlist extracted by dune-pic
V1 n1 0 PULSE(0 5 0 1n 1n 1m 2m)
L1 n1 n2 1m
R1 n2 Out 10
C1 Out 0 1u
D1 Out 0 dmod
.model dmod d
.tran 10u 4m
.end
"
    );
}

/// The circuit simulates: at the corner frequency of R = 1k, C = 1u
/// (159 Hz) the output is 1/sqrt(2) of the input.
#[test]
fn the_rc_circuit_runs() {
    let Some(cm) = circuit_macros() else { return };
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/cm");
    let out = Command::new(env!("CARGO_BIN_EXE_dune"))
        .current_dir(&dir)
        .args(["pic", "--run", "--m4", "-I"])
        .arg(&cm)
        .args(["svg.m4", "rc.m4"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let row = text
        .lines()
        .find(|l| l.contains("1.584893e+02"))
        .unwrap_or_else(|| panic!("{text}"));
    let vm: f64 = row.split_whitespace().nth(2).unwrap().parse().unwrap();
    assert!((vm - 0.7086).abs() < 1e-3, "{row}");
}
