//! `dune draw`: a deck written as a figure, and the figure read back.

use std::process::Command;

const DECK: &str = "\
divider with a subcircuit
V1 in 0 DC 5
R1 in 2 1k
X1 2 0 load
.subckt load a b
R1 a b 2k
.ends
.op
.print dc v(2)
.end
";

fn dune() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dune"))
}

#[test]
fn a_deck_becomes_a_figure_that_extracts_and_runs() {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("div.cir");
    let fig = dir.path().join("div.pic");
    std::fs::write(&deck, DECK).unwrap();

    let out = dune()
        .args(["draw"])
        .arg(&deck)
        .arg("-o")
        .arg(&fig)
        .arg("--svg")
        .arg(dir.path().join("div.svg"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let pic = std::fs::read_to_string(&fig).unwrap();
    assert!(pic.contains("X1: subckt2("));
    // The subcircuit is in the figure, its body as `. card` lines.
    assert!(pic.contains(".subckt load a b\n. R1 a b 2k\n.ends\n"));
    assert!(pic.contains(".print dc v(N2)"));
    assert!(!dir.path().join("div.sub").exists());
    assert!(
        std::fs::read_to_string(dir.path().join("div.svg"))
            .unwrap()
            .starts_with("<svg")
    );

    // The figure runs: 5 V over 1k + 2k leaves 10/3 V on the node.
    let run = dune().args(["pic", "--run"]).arg(&fig).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let text = String::from_utf8_lossy(&run.stdout);
    assert!(text.contains("3.33333"), "{text}");
}

#[test]
fn a_deck_with_subcircuits_goes_to_standard_output() {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("div.cir");
    std::fs::write(&deck, DECK).unwrap();
    let out = dune().args(["draw"]).arg(&deck).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains(". R1 a b 2k"));
}

#[test]
fn what_cannot_be_drawn_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("b.cir");
    std::fs::write(&deck, "t\nA1 a 0 V=1\nR1 a 0 1k\n.op\n.end\n").unwrap();
    let out = dune().args(["draw"]).arg(&deck).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("line 2") && err.contains("letter A"), "{err}");
}
