//! Every deck of the corpus that a figure can hold is drawn, read back
//! by `dune-pic` and compared with itself.

use std::path::{Path, PathBuf};

use dune_draw::{Layout, Options, draw, verify};

fn decks(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            decks(&p, out);
        } else if p.extension().is_some_and(|x| x == "cir") {
            out.push(p);
        }
    }
}

#[test]
fn the_corpus_round_trips() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut all = Vec::new();
    decks(&root, &mut all);
    all.sort();
    assert!(all.len() > 100, "corpus not found at {}", root.display());

    let opts = Options::default();
    let (mut drawn, mut refused, mut skipped, mut wired) = (0, 0, 0, 0);
    let mut failures = Vec::new();
    let mut reasons: std::collections::BTreeMap<String, usize> = Default::default();
    for path in &all {
        let Ok(text) = std::fs::read_to_string(path) else {
            skipped += 1;
            continue;
        };
        // A deck dune itself refuses is not this test's business.
        if !dune_netlist::parse_str(&path.to_string_lossy(), &text).is_clean() {
            skipped += 1;
            continue;
        }
        match draw(&text, &opts) {
            Err(e) => {
                refused += 1;
                for m in &e.messages {
                    let why = m.text.split_once(": ").map_or(m.text.as_str(), |x| x.1);
                    let why: String = why.chars().take(48).collect();
                    *reasons.entry(why).or_default() += 1;
                }
            }
            Ok(d) => match verify(&text, path, &d, &opts) {
                Ok(()) => {
                    drawn += 1;
                    if d.layout == Layout::Wired {
                        wired += 1;
                    } else {
                        eprintln!("GRID {}", path.display());
                    }
                }
                Err(e) => failures.push(format!(
                    "{}: {e}",
                    path.strip_prefix(&root).unwrap().display()
                )),
            },
        }
    }
    eprintln!(
        "{} decks: {drawn} drawn and verified ({wired} with wires), {refused} refused, {skipped} skipped, {} wrong",
        all.len(),
        failures.len()
    );
    for (why, n) in &reasons {
        eprintln!("  refused {n:4}  {why}");
    }
    for f in failures.iter().take(40) {
        eprintln!("WRONG {f}");
    }
    assert!(
        failures.is_empty(),
        "{} figures are not their deck",
        failures.len()
    );
    // 290 when this was written: a deck that stops being drawn is a
    // regression too.
    assert!(drawn >= 290, "only {drawn} decks drawn");
    assert!(wired >= 290, "only {wired} decks drawn with wires");
}
