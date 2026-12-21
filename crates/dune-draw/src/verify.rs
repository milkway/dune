//! The round trip: the figure, extracted, is the deck it was drawn
//! from.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use dune_netlist::deck::{FsLoader, IncludeLoader};
use dune_netlist::ir::Netlist;

use crate::{Drawn, Options};

/// Why a figure is not its deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    /// The original deck does not parse.
    Deck(String),
    /// `dune-pic` refuses the figure, or reads it with errors.
    Extract(String),
    /// The extracted netlist does not parse.
    Extracted(String),
    /// The two circuits differ.
    Differ(String),
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VerifyError::Deck(m) => write!(f, "the deck does not parse: {m}"),
            VerifyError::Extract(m) => write!(f, "the figure does not extract: {m}"),
            VerifyError::Extracted(m) => write!(f, "the extracted netlist does not parse: {m}"),
            VerifyError::Differ(m) => write!(f, "the figure is not the deck: {m}"),
        }
    }
}

impl std::error::Error for VerifyError {}

/// The files a deck includes, with the figure's own file of
/// subcircuits served from memory.
struct Loader<'a> {
    name: &'a str,
    subckts: Option<&'a str>,
    files: &'a mut dyn IncludeLoader,
}

impl IncludeLoader for Loader<'_> {
    fn load(&mut self, path: &Path, limit: u64) -> Result<String, String> {
        if let Some(text) = self.subckts
            && path.file_name().is_some_and(|n| n == self.name)
        {
            return Ok(text.to_string());
        }
        match self.files.load(path, limit) {
            Err(_)
                if path.file_name().is_some_and(|n| n == "libspice.sub")
                    && dune_pic::LIBSPICE_SUB.len() as u64 <= limit =>
            {
                Ok(dune_pic::LIBSPICE_SUB.into())
            }
            other => other,
        }
    }
}

/// `Debug` text without the spans: where a card was read is not what
/// it says.
fn scrub(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find("Span {") {
        out.push_str(&rest[..at]);
        out.push_str("Span");
        match rest[at..].find('}') {
            Some(close) => rest = &rest[at + close + 1..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// `s` with every quoted name of the figure written as the deck's.
fn rename_quoted(s: &str, back: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut parts = s.split('"');
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    let mut inside = true;
    for part in parts {
        out.push('"');
        if inside {
            out.push_str(back.get(part).map_or(part, String::as_str));
        } else {
            out.push_str(part);
        }
        inside = !inside;
    }
    out
}

/// `s` with the names inside `v("…")` — a node in an expression —
/// written as the deck's.
fn rename_in_v(s: &str, back: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find("v(\"") {
        let start = at + 3;
        out.push_str(&rest[..start]);
        let Some(len) = rest[start..].find('"') else {
            rest = &rest[start..];
            break;
        };
        let name = &rest[start..start + len];
        out.push_str(back.get(name).map_or(name, String::as_str));
        rest = &rest[start + len..];
    }
    out.push_str(rest);
    out
}

fn parse(name: &Path, text: &str, loader: &mut dyn IncludeLoader) -> Result<Netlist, String> {
    let out = dune_netlist::parse_with_loader(name, text.to_string(), loader);
    if out.is_clean() {
        Ok(out.netlist)
    } else {
        let errors: Vec<String> = out
            .diags
            .iter()
            .filter(|d| d.severity == dune_netlist::Severity::Error)
            .map(|d| d.message.clone())
            .collect();
        Err(errors.join("; "))
    }
}

/// Check that `drawn`, read back by `dune-pic`, is the circuit of
/// `deck`: the same elements with the same values on the same nodes (a
/// node may carry another name), the same models and the same cards.
///
/// `deck_path` is where the deck is, or would be: the files it
/// includes are looked for beside it.
pub fn verify(
    deck: &str,
    deck_path: &Path,
    drawn: &Drawn,
    opts: &Options,
) -> Result<(), VerifyError> {
    verify_with(deck, deck_path, drawn, opts, &mut FsLoader)
}

/// [`verify`] where there are no files: `files` answers for what the
/// deck includes.
pub fn verify_with(
    deck: &str,
    deck_path: &Path,
    drawn: &Drawn,
    opts: &Options,
    files: &mut dyn IncludeLoader,
) -> Result<(), VerifyError> {
    let a = parse(deck_path, deck, files).map_err(VerifyError::Deck)?;

    let ex = dune_pic::extract(&drawn.pic, &dune_pic::ExtractOptions::default())
        .map_err(|e| VerifyError::Extract(e.to_string()))?;
    if !ex.is_clean() {
        let errors: Vec<String> = ex
            .diagnostics
            .iter()
            .filter(|d| d.severity == dune_pic::PicSeverity::Error)
            .map(|d| d.message.clone())
            .collect();
        return Err(VerifyError::Extract(errors.join("; ")));
    }
    let mut loader = Loader {
        name: &opts.subckt_file,
        subckts: drawn.subckts.as_deref(),
        files,
    };
    let b = parse(deck_path, &ex.netlist, &mut loader).map_err(VerifyError::Extracted)?;

    compare(&a, &b).map_err(VerifyError::Differ)
}

fn compare(a: &Netlist, b: &Netlist) -> Result<(), String> {
    if a.elements.len() != b.elements.len() {
        return Err(format!(
            "{} elements in the deck, {} in the figure",
            a.elements.len(),
            b.elements.len()
        ));
    }
    let by_name: HashMap<String, &dune_netlist::ir::Element> = b
        .elements
        .iter()
        .map(|e| (e.name.to_ascii_lowercase(), e))
        .collect();
    // Node of the figure -> node of the deck, and back.
    let mut back: HashMap<String, String> = HashMap::new();
    let mut forth: HashMap<String, String> = HashMap::new();
    for ea in &a.elements {
        let Some(eb) = by_name.get(&ea.name.to_ascii_lowercase()) else {
            return Err(format!("{} is not in the figure", ea.name));
        };
        if ea.nodes.len() != eb.nodes.len() {
            return Err(format!("{}: another number of nodes", ea.name));
        }
        for (na, nb) in ea.nodes.iter().zip(&eb.nodes) {
            let (na, nb) = (na.to_ascii_lowercase(), nb.to_ascii_lowercase());
            let seen_b = back.entry(nb.clone()).or_insert_with(|| na.clone());
            let seen_a = forth.entry(na.clone()).or_insert_with(|| nb.clone());
            if *seen_b != na || *seen_a != nb || (na == "0") != (nb == "0") {
                return Err(format!(
                    "{}: node `{na}` of the deck is `{nb}` in the figure, which does not agree with the other elements",
                    ea.name
                ));
            }
        }
    }
    // `nodes`: the text names nodes, so the figure's names go back to
    // the deck's before the two are compared. A device does not (its
    // nodes were compared above; what it names are models and other
    // elements).
    let same = |what: &str, nodes: bool, x: String, y: String| -> Result<(), String> {
        let x = scrub(&x).to_ascii_lowercase();
        let y = scrub(&y).to_ascii_lowercase();
        let y = if nodes {
            rename_quoted(&y, &back)
        } else {
            rename_in_v(&y, &back)
        };
        if x == y {
            Ok(())
        } else {
            Err(format!("{what} differ:\n  deck:   {x}\n  figure: {y}"))
        }
    };
    for ea in &a.elements {
        let eb = by_name[&ea.name.to_ascii_lowercase()];
        same(
            &format!("the values of {}", ea.name),
            false,
            format!("{:?}", ea.device),
            format!("{:?}", eb.device),
        )?;
    }
    let sorted = |n: &Netlist| {
        let mut m: Vec<String> = n.models.iter().map(|m| format!("{m:?}")).collect();
        m.sort();
        m.join("\n")
    };
    same("the models", false, sorted(a), sorted(b))?;
    same(
        "the analyses",
        true,
        format!("{:?}", a.analyses),
        format!("{:?}", b.analyses),
    )?;
    same(
        "the output cards",
        true,
        format!("{:?}", a.outputs),
        format!("{:?}", b.outputs),
    )?;
    same(
        "the initial conditions",
        true,
        format!("{:?}", a.node_inits),
        format!("{:?}", b.node_inits),
    )?;
    // A measure keeps the text of its card, where a node may be
    // written by another name: compare what the card was read as.
    let measures = |n: &Netlist| {
        let v: Vec<String> = n
            .measures
            .iter()
            .map(|m| format!("{:?} {:?} {:?}", m.analysis, m.name, m.func))
            .collect();
        v.join("\n")
    };
    same("the measures", true, measures(a), measures(b))?;
    same(
        "the options",
        true,
        format!("{:?}", a.options),
        format!("{:?}", b.options),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_are_set_aside() {
        assert_eq!(
            scrub("A { span: Span { file: FileId(0), start: 1, end: 2 }, x: 1 }"),
            "A { span: Span, x: 1 }"
        );
    }

    #[test]
    fn quoted_names_go_back() {
        let back = HashMap::from([("n1".to_string(), "1".to_string())]);
        assert_eq!(rename_quoted("V(\"n1\") \"x\"", &back), "V(\"1\") \"x\"");
    }
}
