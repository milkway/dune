//! `dune pic --m4` and `dune pic --synclines` (issue #25, level A): a
//! figure written in m4, expanded here or by another m4, with messages
//! that name the lines of what was written.

use std::io::Write;
use std::process::{Command, Stdio};

const FIGURE: &str = "\
.PS
include(`parts.m4')dnl
spice = 1
V1: vsource((0,1), (0,0), DC VCC)
pair(1, `(0,1)', `(1,1)', 1k)
pair(2, `(1,1)', `(1,0)', 1k)
line from (0,0) to (1,0)
ground((0.5,0))
.op
.PE
";

const DECK: &str = "\
* netlist extracted by dune-pic
V1 n1 0 DC 10
R1 n1 n2 1k
R2 n2 0 1k
.op
.end
";

fn dune() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dune"))
}

fn workdir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("lib")).unwrap();
    std::fs::write(
        dir.path().join("lib/parts.m4"),
        "define(`pair', `R$1: resistor($2, $3, $4)')dnl\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("fig.m4"), FIGURE).unwrap();
    dir
}

#[test]
fn m4_expands_the_figure_with_its_includes_and_defines() {
    let dir = workdir();
    let out = dune()
        .current_dir(dir.path())
        .args(["pic", "--m4", "-I", "lib", "-DVCC=10", "fig.m4"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), DECK);
    assert!(out.stderr.is_empty());
}

#[test]
fn a_figure_expanded_by_another_m4_comes_in_on_standard_input() {
    // what `m4 -s -I lib -DVCC=10 fig.m4` writes (GNU m4 1.4.21)
    let marked = "\
#line 1 \"fig.m4\"
.PS
#line 3 \"fig.m4\"
spice = 1
V1: vsource((0,1), (0,0), DC 10)
R1: resistor((0,1), (1,1), 1k)
R2: resistor((1,1), (1,0), 1k)
line from (0,0) to (1,0)
ground((0.5,0))
.op
.PE
";
    let mut child = dune()
        .args(["pic", "--synclines", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(marked.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), DECK);
}

#[test]
fn messages_name_the_line_of_the_figure_not_of_the_expansion() {
    let dir = workdir();
    // line 8 of the figure is line 7 of the expansion (`include … dnl`
    // leaves no line)
    let bad = FIGURE.replace("ground((0.5,0))", "line from (0,0) to");
    std::fs::write(dir.path().join("bad.m4"), bad).unwrap();
    let out = dune()
        .current_dir(dir.path())
        .args(["pic", "--m4", "-I", "lib", "-D", "VCC=10", "bad.m4"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("bad.m4:8:"), "{err}");
}

#[test]
fn what_m4_cannot_read_is_an_error_with_its_place() {
    let dir = workdir();
    let out = dune()
        .current_dir(dir.path())
        .args(["pic", "--m4", "fig.m4"]) // no -I: parts.m4 is not found
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("fig.m4:2:") && err.contains("parts.m4"),
        "{err}"
    );
}

#[test]
fn the_m4_flags_ask_for_m4() {
    for args in [
        vec!["pic", "-I", "lib", "fig.m4"],
        vec!["pic", "-DX=1", "fig.m4"],
        vec!["pic", "--m4", "--synclines", "fig.m4"],
    ] {
        let out = dune().args(&args).output().unwrap();
        assert!(!out.status.success(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("usage:"),
            "{args:?}"
        );
    }
}
