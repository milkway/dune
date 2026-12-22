//! Draw a SPICE netlist as an rpic (pic) schematic figure.
//!
//! The opposite way of [`dune_pic`]: that crate reads a figure and
//! writes its netlist; this one reads a netlist and writes a figure —
//! pic source over the `spice.pic` prelude, marked `spice = 1`, that
//! `dune pic` extracts back to the same circuit. [`verify`] makes that
//! round trip and compares the two netlists, so a drawing is never
//! wrong about what it connects; how good it looks is the open part.
//!
//! ```text
//! divider                         .PS
//! V1 in 0 DC 5                    spice = 1
//! R1 in out 1k           ->       V1: vsource((0,0.5), (0,-0.5), DC 5, "V1 DC 5")
//! R2 out 0 2k                     ...
//! .op                             .op
//! .end                            .PE
//! ```
//!
//! Two layouts ([`Layout`]). *Wired*: every node a horizontal wire at a
//! height that tells its place in the circuit — ground below, supplies
//! on top — and every element in a column of its own between the wires
//! of its nodes. *Grid*: every element in its own cell, every pin with
//! a short lead that ends in the name of its node (or in a ground
//! symbol); leads that carry one name are one node, the prelude's rule
//! for places that share a label. The grid can always be drawn, and is
//! what [`Layout::Auto`] falls back on.
//!
//! A `*pic: …` comment in the deck fixes part of the layout: `layout
//! wired|grid`, `order V1 R1 …` (the first columns), `level NODE N`,
//! `supply NODE`, `pose R1 up|down|flat`. A hint moves things; what is
//! connected to what stays the deck's, and [`verify`] holds as ever.
//!
//! What a figure can hold is what the extractor reads: the elements
//! `R C L V I D Q M J Z S W X T O Y E F G H B K`. A deck with another
//! element (`U`, `P`, …), or a form the prelude has no macro for, is
//! refused with the list of what stands in the way ([`DrawError`]).

#![forbid(unsafe_code)]

mod cards;
mod grid;
mod verify;
mod wired;

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::cards::{Card, Tok, is_dot, tokens};

pub use crate::verify::{VerifyError, verify, verify_with};

/// How the elements are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// [`Layout::Wired`] when it can be made, else [`Layout::Grid`].
    #[default]
    Auto,
    /// One element per cell of a grid; every pin ends in the name of
    /// its node. Always possible.
    Grid,
    /// Nodes as horizontal wires at the height of their place in the
    /// circuit (ground below, supplies on top), elements between them.
    Wired,
}

/// Options for [`draw`].
#[derive(Debug, Clone)]
pub struct Options {
    pub layout: Layout,
    /// Elements per row of the grid; `None` picks a near-square grid.
    pub columns: Option<usize>,
    /// Not used: the figure carries the deck's subcircuit definitions
    /// itself since 0.12, and names no file for them.
    pub subckt_file: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            layout: Layout::Auto,
            columns: None,
            subckt_file: "subckts.sub".into(),
        }
    }
}

/// Something about one card of the deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// 1-based line of the card in the deck.
    pub line: usize,
    pub text: String,
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.text)
    }
}

/// The deck cannot be drawn: every card that stands in the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawError {
    pub messages: Vec<Message>,
}

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the deck cannot be drawn")?;
        for m in &self.messages {
            write!(f, "\n  {m}")?;
        }
        Ok(())
    }
}

impl std::error::Error for DrawError {}

/// The result of [`draw`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// The figure: pic source, `.PS` … `.PE`.
    pub pic: String,
    /// The layout the figure has: [`Layout::Wired`] or
    /// [`Layout::Grid`].
    pub layout: Layout,
    /// Always `None` since 0.12: the deck's `.subckt` definitions are
    /// in the figure, each card of a body as a line `. card` between
    /// `.subckt` and `.ends`.
    pub subckts: Option<String>,
    /// What the drawing leaves out or assumes.
    pub warnings: Vec<Message>,
}

/// Where a pin's lead goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

struct Pin {
    name: &'static str,
    dir: Dir,
    node: String,
}

/// How a two-terminal element stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pose {
    /// Upright, first node on top.
    Up,
    /// Upright, first node below.
    Down,
    /// Lying, first node at the left.
    Flat,
    /// Lying, first node at the right.
    FlatRev,
    /// A transistor mirrored, its base (or gate) at the right.
    Mirror,
}

/// The family of symbol an element is drawn with: what a layout needs
/// to know of its outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// Two pins on an axis one inch long; the text beside it.
    TwoTerm,
    /// A transistor about its center; the text at its right.
    Centered,
    /// A four-point controlled source: body at the right, controlling
    /// pair at the left.
    Dep4,
    /// A switch: upright, its controlling pair at the right.
    Switch,
    /// A subcircuit box, pins on its left and right sides.
    Sub,
    /// A transmission line, lying.
    Line,
}

/// Writes an element's macro call: the cell's center, the value and
/// how the element stands.
type Call = Box<dyn Fn(f64, f64, &str, Pose) -> String>;

/// One element, ready to place: `call(x, y, value)` writes the macro
/// call for a cell centered there.
struct Elem {
    label: String,
    shape: Shape,
    /// Characters of the text drawn at the element.
    text_len: usize,
    /// The pins, with the way each points when the element stands
    /// [`Pose::Up`].
    pins: Vec<Pin>,
    /// The value of the card, as a macro argument.
    value: String,
    /// The prelude has the symbol mirrored too ([`Pose::Mirror`]).
    mirror: bool,
    call: Call,
}

impl Elem {
    /// The way pin `i` points when the element stands `pose`.
    fn dir(&self, i: usize, pose: Pose) -> Dir {
        let native = self.pins[i].dir;
        match (self.shape, pose, i) {
            (Shape::TwoTerm, Pose::Down, 0) | (Shape::Dep4, Pose::Down, 0) => Dir::Down,
            (Shape::TwoTerm, Pose::Down, _) | (Shape::Dep4, Pose::Down, 1) => Dir::Up,
            (Shape::TwoTerm, Pose::Flat, 0) | (Shape::TwoTerm, Pose::FlatRev, 1) => Dir::Left,
            (Shape::TwoTerm, Pose::Flat, _) | (Shape::TwoTerm, Pose::FlatRev, _) => Dir::Right,
            (Shape::Centered, Pose::Mirror, _) if native == Dir::Left => Dir::Right,
            (Shape::Centered, Pose::Mirror, _) if native == Dir::Right => Dir::Left,
            _ => native,
        }
    }

    /// Upright, with a grounded first node below.
    fn default_pose(&self) -> Pose {
        if self.shape == Shape::TwoTerm
            && is_ground(&self.pins[0].node)
            && !is_ground(&self.pins[1].node)
        {
            Pose::Down
        } else {
            Pose::Up
        }
    }
}

fn is_ground(node: &str) -> bool {
    node == "0"
}

/// `[A-Za-z][A-Za-z0-9_]*`: what pic takes as a label once its first
/// letter is upper case.
fn is_ident(s: &str) -> bool {
    let mut cs = s.chars();
    cs.next().is_some_and(|c| c.is_ascii_alphabetic())
        && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn capitalize(s: &str) -> String {
    let mut cs = s.chars();
    match cs.next() {
        Some(c) => c.to_ascii_uppercase().to_string() + cs.as_str(),
        None => String::new(),
    }
}

fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn pt(x: f64, y: f64) -> String {
    format!("({},{})", num(x), num(y))
}

/// The value of a card as a pic macro argument: top-level commas (which
/// SPICE reads as blanks, and pic as the end of the argument) become
/// blanks. `Err` says why the text cannot be an argument at all.
fn macro_arg(value: &str) -> Result<String, String> {
    let mut out = String::with_capacity(value.len());
    let mut depth = 0i32;
    for c in value.chars() {
        match c {
            '"' => return Err("a quote in the value".into()),
            '#' => return Err("a `#` in the value (pic reads a comment)".into()),
            '$' => return Err("a `$` in the value (pic reads a macro argument)".into()),
            '?' | '@' | '|' | '~' => {
                return Err(format!("a `{c}` in the value (pic does not read it)"));
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return Err("unbalanced parentheses in the value".into());
                }
            }
            _ => {}
        }
        out.push(if c == ',' && depth == 0 { ' ' } else { c });
    }
    if depth != 0 {
        return Err("unbalanced parentheses in the value".into());
    }
    Ok(out.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The text drawn at an element: its name and, when short, its value.
fn display(name: &str, value: &str) -> String {
    if !value.is_empty() && name.len() + value.len() <= 15 {
        format!(", \"{name} {value}\"")
    } else {
        format!(", \"{name}\"")
    }
}

/// Characters of the text an element shows: its display (`, "text"`)
/// or, without one, its value.
fn text_len(disp: &str, value: &str) -> usize {
    if disp.is_empty() {
        value.chars().count()
    } else {
        disp.chars().count().saturating_sub(4)
    }
}

/// The value part of a card: its text from token `from` on.
fn rest<'a>(card: &'a str, toks: &[Tok<'a>], from: usize) -> &'a str {
    toks.get(from).map_or("", |t| card[t.start..].trim())
}

struct Builder {
    /// lower-case model name -> lower-case type (`npn`, `pmos`, …).
    models: HashMap<String, String>,
    errors: Vec<Message>,
    warnings: Vec<Message>,
}

impl Builder {
    fn err(&mut self, line: usize, text: impl Into<String>) {
        self.errors.push(Message {
            line,
            text: text.into(),
        });
    }

    fn warn(&mut self, line: usize, text: impl Into<String>) {
        self.warnings.push(Message {
            line,
            text: text.into(),
        });
    }

    /// The type of the model a device names, or `default` (with a
    /// warning) when the deck does not define it.
    fn model_type(&mut self, line: usize, name: &str, model: &str, default: &str) -> String {
        match self.models.get(&model.to_ascii_lowercase()) {
            Some(t) => t.clone(),
            None => {
                self.warn(
                    line,
                    format!(
                        "{name}: model `{model}` is not defined in the deck itself; drawn as {default}"
                    ),
                );
                default.to_string()
            }
        }
    }

    fn element(&mut self, card: &Card) -> Option<Elem> {
        let text = card.text.as_str();
        let toks = tokens(text);
        let line = card.line;
        let Some(name) = toks.first().map(|t| t.text) else {
            self.err(line, "a card with no name");
            return None;
        };
        if !is_ident(name) {
            self.err(
                line,
                format!("{name}: the name is not a pic label (letters, digits, `_`)"),
            );
            return None;
        }
        let label = capitalize(name);
        let letter = label.chars().next().unwrap_or(' ');
        let node = |i: usize| toks.get(i).map(|t| t.text.to_string());
        // The nodes of a card with `n` of them, or an error.
        let nodes = |b: &mut Builder, n: usize| -> Option<Vec<String>> {
            let v: Vec<String> = (1..=n).filter_map(node).collect();
            if v.len() < n {
                b.err(line, format!("{name}: {n} nodes expected"));
                return None;
            }
            if let Some(bad) = v.iter().find(|s| s.contains(['(', '=', '{'])) {
                b.err(
                    line,
                    format!("{name}: `{bad}` where a node is expected (a form the figure has no element for)"),
                );
                return None;
            }
            Some(v)
        };
        let value_of = |b: &mut Builder, from: usize| -> Option<String> {
            match macro_arg(rest(text, &toks, from)) {
                Ok(v) => Some(v),
                Err(why) => {
                    b.err(line, format!("{name}: {why}"));
                    None
                }
            }
        };

        match letter {
            'R' | 'C' | 'L' | 'D' | 'V' | 'I' | 'F' | 'H' | 'W' | 'B' => {
                let n = nodes(self, 2)?;
                let value = value_of(self, 3)?;
                let lower = value.to_ascii_lowercase();
                let mac = match letter {
                    'R' => "resistor",
                    'C' => "capacitor",
                    'L' => "inductor",
                    'D' => "diode",
                    'V' if lower.contains("sin(")
                        || lower.split_whitespace().any(|w| w == "ac") =>
                    {
                        "acsource"
                    }
                    'V' => "vsource",
                    'I' => "isource",
                    'F' => "cccs",
                    'H' => "ccvs",
                    'B' if lower.trim_start().starts_with('i') => "bisource",
                    'B' => "bvsource",
                    _ => "cswitch",
                };
                let disp = if letter == 'W' {
                    String::new()
                } else {
                    display(name, &value)
                };
                let lab = label.clone();
                Some(Elem {
                    label,
                    shape: Shape::TwoTerm,
                    text_len: text_len(&disp, &value),
                    pins: vec![
                        Pin {
                            name: "P",
                            dir: Dir::Up,
                            node: n[0].clone(),
                        },
                        Pin {
                            name: "N",
                            dir: Dir::Down,
                            node: n[1].clone(),
                        },
                    ],
                    mirror: false,
                    call: Box::new(move |x, y, value, pose| {
                        let (p, n) = match pose {
                            Pose::Up | Pose::Mirror => (pt(x, y + 0.5), pt(x, y - 0.5)),
                            Pose::Down => (pt(x, y - 0.5), pt(x, y + 0.5)),
                            Pose::Flat => (pt(x - 0.5, y), pt(x + 0.5, y)),
                            Pose::FlatRev => (pt(x + 0.5, y), pt(x - 0.5, y)),
                        };
                        format!("{lab}: {mac}({p}, {n}, {value}{disp})")
                    }),
                    value,
                })
            }
            'E' | 'G' => {
                let n = nodes(self, 4)?;
                let value = value_of(self, 5)?;
                let mac = if letter == 'E' { "vcvs" } else { "vccs" };
                let disp = display(name, &value);
                let lab = label.clone();
                Some(Elem {
                    label,
                    shape: Shape::Dep4,
                    text_len: text_len(&disp, &value),
                    pins: vec![
                        Pin {
                            name: "P",
                            dir: Dir::Up,
                            node: n[0].clone(),
                        },
                        Pin {
                            name: "N",
                            dir: Dir::Down,
                            node: n[1].clone(),
                        },
                        Pin {
                            name: "Cp",
                            dir: Dir::Left,
                            node: n[2].clone(),
                        },
                        Pin {
                            name: "Cn",
                            dir: Dir::Left,
                            node: n[3].clone(),
                        },
                    ],
                    mirror: false,
                    call: Box::new(move |x, y, value, pose| {
                        let up = if pose == Pose::Down { -0.5 } else { 0.5 };
                        format!(
                            "{lab}: {mac}({}, {}, {}, {}, {value}{disp})",
                            pt(x + 0.3, y + up),
                            pt(x + 0.3, y - up),
                            pt(x - 0.4, y + 0.25),
                            pt(x - 0.4, y - 0.25)
                        )
                    }),
                    value,
                })
            }
            'S' => {
                let n = nodes(self, 4)?;
                let value = value_of(self, 5)?;
                let lab = label.clone();
                Some(Elem {
                    label,
                    shape: Shape::Switch,
                    text_len: value.len(),
                    pins: vec![
                        Pin {
                            name: "P",
                            dir: Dir::Up,
                            node: n[0].clone(),
                        },
                        Pin {
                            name: "N",
                            dir: Dir::Down,
                            node: n[1].clone(),
                        },
                        Pin {
                            name: "Cp",
                            dir: Dir::Right,
                            node: n[2].clone(),
                        },
                        Pin {
                            name: "Cn",
                            dir: Dir::Right,
                            node: n[3].clone(),
                        },
                    ],
                    mirror: false,
                    call: Box::new(move |x, y, value, _pose| {
                        format!(
                            "{lab}: switch({}, {}, {value})",
                            pt(x, y + 0.5),
                            pt(x, y - 0.5)
                        )
                    }),
                    value,
                })
            }
            'T' | 'O' | 'Y' => {
                let n = nodes(self, 4)?;
                let value = value_of(self, 5)?;
                let mac = if letter == 'T' { "tline" } else { "ltraline" };
                let lab = label.clone();
                Some(Elem {
                    label,
                    shape: Shape::Line,
                    text_len: value.len(),
                    pins: vec![
                        Pin {
                            name: "P1",
                            dir: Dir::Left,
                            node: n[0].clone(),
                        },
                        Pin {
                            name: "N1",
                            dir: Dir::Down,
                            node: n[1].clone(),
                        },
                        Pin {
                            name: "P2",
                            dir: Dir::Right,
                            node: n[2].clone(),
                        },
                        Pin {
                            name: "N2",
                            dir: Dir::Down,
                            node: n[3].clone(),
                        },
                    ],
                    mirror: false,
                    call: Box::new(move |x, y, value, _pose| {
                        format!(
                            "{lab}: {mac}({}, {}, {value})",
                            pt(x - 0.7, y),
                            pt(x + 0.7, y)
                        )
                    }),
                    value,
                })
            }
            'U' => {
                // `U n1 n2 n3 model l=…`: the two ends and the node of
                // the capacitance.
                let n = nodes(self, 3)?;
                let value = value_of(self, 4)?;
                let lab = label.clone();
                Some(Elem {
                    label,
                    shape: Shape::Line,
                    text_len: value.len(),
                    pins: vec![
                        Pin {
                            name: "P1",
                            dir: Dir::Left,
                            node: n[0].clone(),
                        },
                        Pin {
                            name: "P2",
                            dir: Dir::Right,
                            node: n[1].clone(),
                        },
                        Pin {
                            name: "N1",
                            dir: Dir::Down,
                            node: n[2].clone(),
                        },
                    ],
                    mirror: false,
                    call: Box::new(move |x, y, value, _pose| {
                        format!(
                            "{lab}: urc({}, {}, {value})",
                            pt(x - 0.7, y),
                            pt(x + 0.7, y)
                        )
                    }),
                    value,
                })
            }
            'P' => {
                // `P i1 … iN ri o1 … oN ro model …`: the model is the
                // first word the deck defines as one.
                let at = (1..toks.len())
                    .find(|&i| self.models.contains_key(&toks[i].text.to_ascii_lowercase()));
                let Some(at) = at else {
                    self.err(line, format!("{name}: no model"));
                    return None;
                };
                let count = at - 1;
                if count % 2 != 0 || !(4..=10).contains(&count) {
                    self.err(
                        line,
                        format!("{name}: coupled lines of {count} nodes (the figure draws 1 to 4 conductors and their reference at each end)"),
                    );
                    return None;
                }
                let lines = count / 2 - 1;
                let n = nodes(self, count)?;
                let value = value_of(self, at)?;
                let lab = label.clone();
                const NAMES: [&str; 10] =
                    ["I1", "I2", "I3", "I4", "Ri", "O1", "O2", "O3", "O4", "Ro"];
                let pins = n
                    .iter()
                    .enumerate()
                    .map(|(i, node)| {
                        let (far, k) = (i > lines, i % (lines + 1));
                        Pin {
                            name: NAMES[if k == lines { 4 } else { k } + if far { 5 } else { 0 }],
                            dir: if far { Dir::Right } else { Dir::Left },
                            node: node.clone(),
                        }
                    })
                    .collect();
                Some(Elem {
                    label,
                    shape: Shape::Sub,
                    text_len: 0,
                    pins,
                    mirror: false,
                    call: Box::new(move |x, y, value, _pose| {
                        let top = y + lines as f64 * 0.15;
                        format!(
                            "{lab}: cpline({}, {}, {value}, {lines})",
                            pt(x - 0.6, top),
                            pt(x + 0.6, top)
                        )
                    }),
                    value,
                })
            }
            'Q' => {
                // `Q c b e [s] model …`: the model is the first of the
                // 4th and 5th words that the deck defines as one.
                let known = |b: &Builder, i: usize| {
                    toks.get(i)
                        .is_some_and(|t| b.models.contains_key(&t.text.to_ascii_lowercase()))
                };
                let four = !known(self, 4) && known(self, 5);
                let n = nodes(self, if four { 4 } else { 3 })?;
                let at = n.len() + 1;
                let Some(model) = toks.get(at).map(|t| t.text) else {
                    self.err(line, format!("{name}: no model"));
                    return None;
                };
                let pnp = self.model_type(line, name, model, "npn") == "pnp";
                let value = value_of(self, at)?;
                let mac = match (pnp, four) {
                    (false, false) => "npn",
                    (true, false) => "pnp",
                    (false, true) => "npn4",
                    (true, true) => "pnp4",
                };
                let mut pins = vec![
                    Pin {
                        name: "C",
                        dir: Dir::Up,
                        node: n[0].clone(),
                    },
                    Pin {
                        name: "B",
                        dir: Dir::Left,
                        node: n[1].clone(),
                    },
                    Pin {
                        name: "E",
                        dir: Dir::Down,
                        node: n[2].clone(),
                    },
                ];
                if four {
                    pins.push(Pin {
                        name: "S",
                        dir: Dir::Right,
                        node: n[3].clone(),
                    });
                }
                Some(centered(label, mac, name, value, pins))
            }
            'M' => {
                // `M d g s model`: three nodes are another device (a
                // vertical power MOSFET), with no body pin.
                if toks
                    .get(4)
                    .is_some_and(|t| self.models.contains_key(&t.text.to_ascii_lowercase()))
                {
                    let n = nodes(self, 3)?;
                    let model = toks[4].text;
                    let p = self.model_type(line, name, model, "nmos") == "pmos";
                    let value = value_of(self, 4)?;
                    let (mac, d, s) = if p {
                        ("pmos3", Dir::Down, Dir::Up)
                    } else {
                        ("nmos3", Dir::Up, Dir::Down)
                    };
                    let pins = vec![
                        Pin {
                            name: "D",
                            dir: d,
                            node: n[0].clone(),
                        },
                        Pin {
                            name: "G",
                            dir: Dir::Left,
                            node: n[1].clone(),
                        },
                        Pin {
                            name: "S",
                            dir: s,
                            node: n[2].clone(),
                        },
                    ];
                    return Some(centered(label, mac, name, value, pins));
                }
                let n = nodes(self, 4)?;
                let Some(model) = toks.get(5).map(|t| t.text) else {
                    self.err(line, format!("{name}: no model"));
                    return None;
                };
                let p = self.model_type(line, name, model, "nmos") == "pmos";
                let value = value_of(self, 5)?;
                // The plain symbol ties the body to the source.
                let tied = n[3].eq_ignore_ascii_case(&n[2]);
                let mac = match (p, tied) {
                    (false, true) => "nmos",
                    (true, true) => "pmos",
                    (false, false) => "nmos4",
                    (true, false) => "pmos4",
                };
                // The p-channel symbol has its source on top.
                let (d, s) = if p {
                    (Dir::Down, Dir::Up)
                } else {
                    (Dir::Up, Dir::Down)
                };
                let mut pins = vec![
                    Pin {
                        name: "D",
                        dir: d,
                        node: n[0].clone(),
                    },
                    Pin {
                        name: "G",
                        dir: Dir::Left,
                        node: n[1].clone(),
                    },
                    Pin {
                        name: "S",
                        dir: s,
                        node: n[2].clone(),
                    },
                ];
                if !tied {
                    pins.push(Pin {
                        name: "B",
                        dir: Dir::Right,
                        node: n[3].clone(),
                    });
                }
                Some(centered(label, mac, name, value, pins))
            }
            'J' | 'Z' => {
                let n = nodes(self, 3)?;
                let Some(model) = toks.get(4).map(|t| t.text) else {
                    self.err(line, format!("{name}: no model"));
                    return None;
                };
                let (ntype, ptype, nmac, pmac) = if letter == 'J' {
                    ("njf", "pjf", "njfet", "pjfet")
                } else {
                    ("nmf", "pmf", "nmes", "pmes")
                };
                let p = self.model_type(line, name, model, ntype) == ptype;
                let value = value_of(self, 4)?;
                let pins = vec![
                    Pin {
                        name: "D",
                        dir: Dir::Up,
                        node: n[0].clone(),
                    },
                    Pin {
                        name: "G",
                        dir: Dir::Left,
                        node: n[1].clone(),
                    },
                    Pin {
                        name: "S",
                        dir: Dir::Down,
                        node: n[2].clone(),
                    },
                ];
                Some(centered(
                    label,
                    if p { pmac } else { nmac },
                    name,
                    value,
                    pins,
                ))
            }
            'X' => {
                // `X n1 … nN name [p=v …]`: the name is the last word
                // before the parameters.
                let mut end = toks.len();
                while end > 1 && toks[end - 1].text.contains('=') {
                    end -= 1;
                }
                if end > 1 && toks[end - 1].text.eq_ignore_ascii_case("params:") {
                    end -= 1;
                }
                let n_pins = end.saturating_sub(2);
                if !(1..=7).contains(&n_pins) {
                    self.err(
                        line,
                        format!("{name}: a subcircuit of {n_pins} pins (the figure draws 1 to 7)"),
                    );
                    return None;
                }
                let n = nodes(self, n_pins)?;
                let sub = toks[end - 1].text;
                let value = value_of(self, end - 1)?;
                let disp = display(name, sub);
                let lab = label.clone();
                let left = n_pins.div_ceil(2);
                // Pins down the left side, then down the right one.
                let place = move |i: usize| -> (f64, f64) {
                    let (side, k, of) = if i < left {
                        (-0.4, i, left)
                    } else {
                        (0.4, i - left, n_pins - left)
                    };
                    (side, ((of - 1) as f64 / 2.0 - k as f64) * 0.3)
                };
                const NAMES: [&str; 7] = ["P1", "P2", "P3", "P4", "P5", "P6", "P7"];
                let pins = n
                    .iter()
                    .enumerate()
                    .map(|(i, node)| Pin {
                        name: NAMES[i],
                        dir: if i < left { Dir::Left } else { Dir::Right },
                        node: node.clone(),
                    })
                    .collect();
                Some(Elem {
                    label,
                    shape: Shape::Sub,
                    text_len: text_len(&disp, &value),
                    pins,
                    mirror: false,
                    call: Box::new(move |x, y, value, _pose| {
                        let points: Vec<String> = (0..n_pins)
                            .map(|i| {
                                let (dx, dy) = place(i);
                                pt(x + dx, y + dy)
                            })
                            .collect();
                        format!(
                            "{lab}: subckt{n_pins}({}, {value}{disp})",
                            points.join(", ")
                        )
                    }),
                    value,
                })
            }
            _ => {
                self.err(
                    line,
                    format!(
                        "{name}: a figure has no element for the letter {letter} \
                         (it draws R C L V I D Q M J Z S W X T O Y U P E F G H B K)"
                    ),
                );
                None
            }
        }
    }
}

/// The names of the nodes, as the figure writes them.
struct Nets<'a> {
    /// lower-case node -> its pic label.
    labels: &'a HashMap<String, String>,
    /// lower-case node -> label, for the nodes whose name changed.
    renames: &'a HashMap<String, String>,
}

impl Nets<'_> {
    fn label(&self, node: &str) -> &str {
        &self.labels[&node.to_ascii_lowercase()]
    }
}

/// A device drawn about its center (`npn(At, value, display)`).
fn centered(label: String, mac: &'static str, name: &str, value: String, pins: Vec<Pin>) -> Elem {
    // The model, not its parameters, beside the name.
    let model = value.split_whitespace().next().unwrap_or("");
    let disp = display(name, model);
    let lab = label.clone();
    Elem {
        label,
        shape: Shape::Centered,
        text_len: text_len(&disp, model),
        pins,
        mirror: matches!(
            mac,
            "npn"
                | "pnp"
                | "npn4"
                | "pnp4"
                | "nmos"
                | "pmos"
                | "nmos3"
                | "pmos3"
                | "nmos4"
                | "pmos4"
                | "njfet"
                | "pjfet"
        ),
        call: Box::new(move |x, y, value, pose| {
            let m = if pose == Pose::Mirror { "_m" } else { "" };
            format!("{lab}: {mac}{m}({}, {value}{disp})", pt(x, y))
        }),
        value,
    }
}

/// The label of each node: its own name when pic takes it as a label,
/// a name made from it otherwise. Keys are lower case.
fn node_labels(nodes: &[String], taken: &HashSet<String>) -> HashMap<String, String> {
    let mut used: HashSet<String> = taken.clone();
    let mut out = HashMap::new();
    for n in nodes {
        let key = n.to_ascii_lowercase();
        if is_ground(n) || out.contains_key(&key) {
            continue;
        }
        let mut label = if is_ident(n) {
            capitalize(n)
        } else {
            let clean: String = n
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            format!("N{clean}")
        };
        while !used.insert(label.to_ascii_lowercase()) {
            label.push('_');
        }
        out.insert(key, label);
    }
    out
}

/// `text` with the nodes inside `v(a)`, `v(a,b)`, `vdb(a)`, … written
/// as the figure names them.
fn rename_v_refs(card: &str, renames: &HashMap<String, String>) -> String {
    if renames.is_empty() {
        return card.to_string();
    }
    let swap = |n: &str| -> String {
        renames
            .get(&n.trim().to_ascii_lowercase())
            .cloned()
            .unwrap_or_else(|| n.trim().to_string())
    };
    let bytes = card.as_bytes();
    let mut out = String::with_capacity(card.len());
    let mut i = 0;
    while i < card.len() {
        if bytes[i] == b'(' {
            let word_start = card[..i]
                .rfind(|c: char| !c.is_ascii_alphanumeric())
                .map_or(0, |p| p + 1);
            let word = card[word_start..i].to_ascii_lowercase();
            let is_v = matches!(word.as_str(), "v" | "vm" | "vdb" | "vp" | "vr" | "vi");
            if is_v && let Some(close) = card[i..].find(')') {
                let inner = &card[i + 1..i + close];
                let args: Vec<String> = inner.split(',').map(swap).collect();
                out.push('(');
                out.push_str(&args.join(","));
                out.push(')');
                i += close + 1;
                continue;
            }
        }
        let c = card[i..].chars().next().unwrap_or(' ');
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// A dot card with the nodes it names written as the figure names them
/// (`v(1)` -> `v(N1)`), for the nodes whose name had to change.
fn rename_in_directive(card: &str, renames: &HashMap<String, String>) -> String {
    let swap = |n: &str| -> String {
        renames
            .get(&n.trim().to_ascii_lowercase())
            .cloned()
            .unwrap_or_else(|| n.trim().to_string())
    };
    let head = card
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(
        head.as_str(),
        ".model"
            | ".subckt"
            | ".ends"
            | ".include"
            | ".lib"
            | ".param"
            | ".options"
            | ".option"
            | ".temp"
            | ".func"
            | ".title"
    ) {
        return card.to_string();
    }
    if head == ".global" {
        let mut words = card.split_whitespace();
        let mut out = vec![words.next().unwrap_or("").to_string()];
        out.extend(words.map(swap));
        return out.join(" ");
    }
    let out = rename_v_refs(card, renames);
    if head == ".pz" {
        // `.pz in+ in- out+ out- cur|vol pol|zer|pz`
        let words: Vec<String> = out
            .split_whitespace()
            .enumerate()
            .map(|(k, w)| {
                if (1..=4).contains(&k) {
                    swap(w)
                } else {
                    w.to_string()
                }
            })
            .collect();
        return words.join(" ");
    }
    out
}

/// Draw `deck` (the text of a SPICE netlist, title line first).
pub fn draw(deck: &str, opts: &Options) -> Result<Drawn, DrawError> {
    let read = cards::read(deck);
    let mut b = Builder {
        models: HashMap::new(),
        errors: Vec::new(),
        warnings: Vec::new(),
    };
    for line in &read.control_blocks {
        b.warn(
            *line,
            "a `.control` block is not part of a figure; left out",
        );
    }

    // Sort the cards: subcircuit definitions, dot cards, elements.
    let mut subckt_lines: Vec<&str> = Vec::new();
    let mut directives: Vec<&Card> = Vec::new();
    let mut element_cards: Vec<&Card> = Vec::new();
    let mut couplings: Vec<&Card> = Vec::new();
    let mut depth = 0usize;
    let mut conditional = 0usize;
    for card in &read.cards {
        let text = card.text.as_str();
        if is_dot(text, ".subckt") {
            depth += 1;
        }
        if depth > 0 {
            subckt_lines.push(text);
            if is_dot(text, ".ends") {
                depth -= 1;
            }
            continue;
        }
        if text.starts_with('.') {
            if is_dot(text, ".model") {
                let t = tokens(text);
                if let (Some(name), Some(ty)) = (t.get(1), t.get(2)) {
                    let ty = ty.text.split('(').next().unwrap_or("");
                    // A power MOSFET says its channel in a flag.
                    let pchan = ty.eq_ignore_ascii_case("vdmos")
                        && text
                            .split(|c: char| !c.is_ascii_alphanumeric())
                            .any(|w| w.eq_ignore_ascii_case("pchan"));
                    let ty = if pchan { "pmos" } else { ty };
                    b.models
                        .insert(name.text.to_ascii_lowercase(), ty.to_ascii_lowercase());
                }
            }
            if is_dot(text, ".if") {
                conditional += 1;
            } else if is_dot(text, ".endif") {
                conditional = conditional.saturating_sub(1);
            }
            directives.push(card);
        } else if conditional > 0 {
            // A figure draws every element it has: none depends on a
            // condition.
            let name = text.split_whitespace().next().unwrap_or("");
            b.err(
                card.line,
                format!("{name}: inside an `.if` block (a figure draws all its elements)"),
            );
        } else if text.starts_with(['K', 'k']) {
            couplings.push(card);
        } else {
            element_cards.push(card);
        }
    }

    let elems: Vec<Elem> = element_cards.iter().filter_map(|c| b.element(c)).collect();

    // `K1 L1 L2 k`: no pins; it names two inductors of the figure.
    let mut coupling_calls: Vec<String> = Vec::new();
    for card in couplings {
        let toks = tokens(&card.text);
        let Some(name) = toks.first().map(|t| t.text) else {
            continue;
        };
        if !is_ident(name) {
            b.err(card.line, format!("{name}: the name is not a pic label"));
            continue;
        }
        let (Some(l1), Some(l2), Some(k)) = (toks.get(1), toks.get(2), toks.get(3)) else {
            b.err(card.line, format!("{name}: `K L1 L2 k` expected"));
            continue;
        };
        let has = |l: &str| elems.iter().any(|e| e.label.eq_ignore_ascii_case(l));
        if !has(l1.text) || !has(l2.text) {
            b.err(
                card.line,
                format!("{name}: couples an inductor the figure does not draw"),
            );
            continue;
        }
        coupling_calls.push(format!(
            "{}: coupling({}, {}, {})",
            capitalize(name),
            capitalize(l1.text),
            capitalize(l2.text),
            k.text
        ));
    }

    if !b.errors.is_empty() {
        return Err(DrawError { messages: b.errors });
    }

    // Names of the nodes, in the order the deck first uses them.
    let all_nodes: Vec<String> = elems
        .iter()
        .flat_map(|e| e.pins.iter().map(|p| p.node.clone()))
        .collect();
    let mut taken: HashSet<String> = elems.iter().map(|e| e.label.to_ascii_lowercase()).collect();
    taken.extend(
        coupling_calls
            .iter()
            .filter_map(|c| c.split(':').next().map(|l| l.to_ascii_lowercase())),
    );
    taken.insert("here".into());
    let labels = node_labels(&all_nodes, &taken);
    let renames: HashMap<String, String> = labels
        .iter()
        .filter(|(node, label)| !label.eq_ignore_ascii_case(node))
        .map(|(n, l)| (n.clone(), l.clone()))
        .collect();

    let net = Nets {
        labels: &labels,
        renames: &renames,
    };
    // The deck's own word on the layout: `*pic: …` comments.
    let mut hints = wired::Hints::default();
    let mut hinted = None;
    for h in &read.hints {
        let words: Vec<&str> = h.text.split_whitespace().collect();
        let head = words.first().map(|w| w.to_ascii_lowercase());
        let elem = |w: &str| elems.iter().position(|e| e.label.eq_ignore_ascii_case(w));
        let node = |w: &str| {
            (!is_ground(w) && all_nodes.iter().any(|n| n.eq_ignore_ascii_case(w)))
                .then(|| w.to_ascii_lowercase())
        };
        match (head.as_deref(), &words[words.len().min(1)..]) {
            (Some("layout"), [l]) => match l.to_ascii_lowercase().as_str() {
                "wired" => hinted = Some(Layout::Wired),
                "grid" => hinted = Some(Layout::Grid),
                _ => b.warn(h.line, format!("`*pic: layout {l}`: wired or grid")),
            },
            (Some("order"), names) if !names.is_empty() => {
                for name in names {
                    match elem(name) {
                        Some(i) if !hints.order.contains(&i) => hints.order.push(i),
                        Some(_) => {}
                        None => b.warn(h.line, format!("`*pic: order`: no element {name}")),
                    }
                }
            }
            (Some("level"), [n, l]) => match (node(n), l.parse::<usize>()) {
                (Some(k), Ok(l)) if (1..=99).contains(&l) => {
                    hints.level.insert(k, l);
                }
                (None, _) => b.warn(h.line, format!("`*pic: level`: no node {n}")),
                _ => b.warn(h.line, format!("`*pic: level {n} {l}`: a level from 1 up")),
            },
            (Some("supply"), [n]) => match node(n) {
                Some(k) => hints.supply.push(k),
                None => b.warn(h.line, format!("`*pic: supply`: no node {n}")),
            },
            (Some("pose"), [name, p]) => {
                let stand = match p.to_ascii_lowercase().as_str() {
                    "up" => Some(wired::Stand::Up),
                    "down" => Some(wired::Stand::Down),
                    "flat" => Some(wired::Stand::Flat),
                    _ => None,
                };
                match (elem(name), stand) {
                    (Some(i), Some(stand)) if elems[i].shape == Shape::TwoTerm => {
                        hints.pose.insert(i, stand);
                    }
                    (Some(_), Some(_)) => b.warn(
                        h.line,
                        format!("`*pic: pose`: {name} is not a two-terminal element"),
                    ),
                    (None, _) => b.warn(h.line, format!("`*pic: pose`: no element {name}")),
                    (_, None) => {
                        b.warn(h.line, format!("`*pic: pose {name} {p}`: up, down or flat"))
                    }
                }
            }
            _ => b.warn(
                h.line,
                format!(
                    "`*pic: {}` is not a hint (layout, order, level, supply, pose)",
                    h.text
                ),
            ),
        }
    }
    // What the caller asks for comes before what the deck says.
    let want = match opts.layout {
        Layout::Auto => hinted.unwrap_or(Layout::Auto),
        asked => asked,
    };
    let (body, layout) = match want {
        Layout::Grid => (grid::body(&elems, &net, opts.columns), Layout::Grid),
        Layout::Wired | Layout::Auto => match wired::body(&elems, &net, &hints) {
            Ok(body) => (body, Layout::Wired),
            Err(why) if want == Layout::Wired || !hints.is_empty() => {
                b.warn(0, format!("no wired layout ({why}); drawn on the grid"));
                (grid::body(&elems, &net, opts.columns), Layout::Grid)
            }
            Err(_) => (grid::body(&elems, &net, opts.columns), Layout::Grid),
        },
    };

    let mut pic = String::new();
    pic.push_str(".PS\n");
    if !read.title.is_empty() {
        pic.push_str(&format!("# {}\n", read.title.replace('\\', "/")));
    }
    pic.push_str("# Drawn by dune-draw from the netlist: `dune pic` extracts it back.\n");
    if layout == Layout::Grid {
        pic.push_str("# Leads that end in the same name are one node.\n");
    }
    pic.push_str("spice = 1\n");
    pic.push_str(&body);
    if !coupling_calls.is_empty() {
        pic.push('\n');
        for c in &coupling_calls {
            pic.push_str(c);
            pic.push('\n');
        }
    }

    pic.push('\n');
    // A figure passes on only the lines that begin with a dot: a card
    // of a subcircuit's body is written `. card`, which `dune pic`
    // reads back as the card.
    for line in &subckt_lines {
        if !line.starts_with('.') {
            pic.push_str(". ");
        }
        pic.push_str(line);
        pic.push('\n');
    }
    if !subckt_lines.is_empty() {
        pic.push('\n');
    }
    for card in directives {
        pic.push_str(&rename_in_directive(&card.text, &renames));
        pic.push('\n');
    }
    pic.push_str(".PE\n");

    Ok(Drawn {
        pic,
        layout,
        subckts: None,
        warnings: b.warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> Options {
        Options {
            layout: Layout::Grid,
            ..Options::default()
        }
    }

    /// The two end points of the call labelled `label`.
    fn ends(pic: &str, label: &str) -> [(f64, f64); 2] {
        let line = pic
            .lines()
            .find(|l| l.starts_with(&format!("{label}: ")))
            .unwrap_or_else(|| panic!("no {label} in\n{pic}"));
        let mut pts = line.split('(').skip(2).map(|t| {
            let t = t.split(')').next().unwrap();
            let (x, y) = t.split_once(',').unwrap();
            (x.trim().parse().unwrap(), y.trim().parse().unwrap())
        });
        [pts.next().unwrap(), pts.next().unwrap()]
    }

    #[test]
    fn a_lying_element_faces_the_side_its_wires_come_from() {
        // D4 goes from led_b to col_b, and led_b's other pin (R2) is in
        // a column at its right: the diode lies with led_b at the right,
        // on the wire, with no lead around it.
        let deck = include_str!("../../../corpus/regress/astable_nocap.cir");
        let d = draw(deck, &Options::default()).unwrap();
        assert_eq!(d.layout, Layout::Wired);
        let [a, k] = ends(&d.pic, "D4");
        assert!(a.0 > k.0 && a.1 == k.1, "{a:?} {k:?}");
        assert!(!d.pic.contains("line from D4."), "{}", d.pic);
        let [a, k] = ends(&d.pic, "D3");
        assert!(a.0 < k.0, "{a:?} {k:?}");
    }

    #[test]
    fn the_columns_are_put_where_fewer_wires_cross() {
        // A diode bridge: walked from the source, the load comes between
        // the two diodes of one side and its wires cross the others'.
        // Moved between the two halves it lies on its wire, and no wire
        // crosses another.
        let deck = include_str!("../../../corpus/basic/bridge.cir");
        let d = draw(deck, &Options::default()).unwrap();
        assert_eq!(d.layout, Layout::Wired);
        let [p, n] = ends(&d.pic, "Rload");
        assert_eq!(p.1, n.1, "{}", d.pic);
        assert!(!d.pic.contains("line from Rload."), "{}", d.pic);
        // The same deck, the same figure.
        assert_eq!(d.pic, draw(deck, &Options::default()).unwrap().pic);
    }

    #[test]
    fn a_collector_goes_up_to_its_wire() {
        // Collector and emitter are both one element from ground: counted
        // by distance alone their wires share a level, below the
        // transistor, and the collector's goes around the symbol.
        let deck = include_str!("../../../corpus/regress/offbjt.cir");
        let d = draw(deck, &Options::default()).unwrap();
        assert_eq!(d.layout, Layout::Wired);
        let lead = d
            .pic
            .lines()
            .find(|l| l.starts_with("line from Q1.C "))
            .unwrap_or_else(|| panic!("{}", d.pic));
        assert!(lead.starts_with("line from Q1.C to (Q1.C.x,"), "{lead}");
        assert!(!lead.contains("then"), "{lead}");
    }

    #[test]
    fn a_supply_below_ground_is_a_rail_at_the_bottom() {
        // A differential pair on +10 V and -10 V: the loads on top, the
        // pair under them, the tail and its resistor down to the
        // negative rail.
        let deck = include_str!("../../../corpus/regress/mixdisto_hd.cir");
        let d = draw(deck, &Options::default()).unwrap();
        assert_eq!(d.layout, Layout::Wired);
        let low = |label: &str| {
            ends(&d.pic, label)
                .iter()
                .map(|p| p.1)
                .fold(f64::MAX, f64::min)
        };
        let high = |label: &str| {
            ends(&d.pic, label)
                .iter()
                .map(|p| p.1)
                .fold(f64::MIN, f64::max)
        };
        assert!(low("Rc1") > high("Re"), "{}", d.pic);
        assert!(low("Rc2") > high("Re"), "{}", d.pic);
        // A source the other way round holds the same rail.
        let turned = deck.replace("vee 2 0 -10v", "vee 0 2 10v");
        assert_ne!(turned, deck);
        let t = draw(&turned, &Options::default()).unwrap();
        let (low, high) = (
            |label: &str| {
                ends(&t.pic, label)
                    .iter()
                    .map(|p| p.1)
                    .fold(f64::MAX, f64::min)
            },
            |label: &str| {
                ends(&t.pic, label)
                    .iter()
                    .map(|p| p.1)
                    .fold(f64::MIN, f64::max)
            },
        );
        assert!(low("Rc1") > high("Re"), "{}", t.pic);
    }

    /// Where a transistor is.
    fn at(pic: &str, label: &str) -> (f64, f64) {
        let line = pic
            .lines()
            .find(|l| l.starts_with(&format!("{label}: ")))
            .unwrap_or_else(|| panic!("no {label} in\n{pic}"));
        let t = line.split("((").nth(1).unwrap().split(')').next().unwrap();
        let (x, y) = t.split_once(',').unwrap();
        (x.trim().parse().unwrap(), y.trim().parse().unwrap())
    }

    #[test]
    fn a_load_stands_over_the_collector_it_feeds() {
        // rc1 joins the supply and the collector of q1, and nothing else
        // is on that node: the two share a column and the lead between
        // them is one straight line, with no wire across.
        let deck = include_str!("../../../corpus/regress/mixdisto_hd.cir");
        let d = draw(deck, &Options::default()).unwrap();
        assert_eq!(d.layout, Layout::Wired);
        for (r, q) in [("Rc1", "Q1"), ("Rc2", "Q2")] {
            assert!(
                (ends(&d.pic, r)[0].0 - at(&d.pic, q).0).abs() < 0.2,
                "{r} over {q}:\n{}",
                d.pic
            );
        }
        // Node 3, between rc1 and q1, is a point with its name.
        let node = d
            .pic
            .lines()
            .find(|l| l.contains("\"3\" ljust above"))
            .unwrap_or_else(|| panic!("{}", d.pic));
        assert!(!node.contains("line from"), "{node}");
    }

    #[test]
    fn what_hangs_from_a_matched_pair_is_between_the_two() {
        let deck = include_str!("../../../corpus/regress/mixdisto_hd.cir");
        let d = draw(deck, &Options::default()).unwrap();
        let (a, b, tail) = (at(&d.pic, "Q1").0, at(&d.pic, "Q2").0, at(&d.pic, "Qee").0);
        assert!(a.min(b) < tail && tail < a.max(b), "{}", d.pic);
        // Near the middle: the columns at each side are not of one
        // width (the mirrored one has its text at the other side).
        assert!((tail - (a + b) / 2.0).abs() < 0.7, "{}", d.pic);
    }

    #[test]
    fn the_second_of_a_matched_pair_is_mirrored() {
        let deck = include_str!("../../../corpus/pic/golden/diffpair.cir");
        let d = draw(deck, &Options::default()).unwrap();
        // The one at the right has its base at the right: `npn_m`.
        let (left, right) = if at(&d.pic, "Q1").0 < at(&d.pic, "Q2").0 {
            ("Q1: npn(", "Q2: npn_m(")
        } else {
            ("Q2: npn(", "Q1: npn_m(")
        };
        assert!(d.pic.contains(left) && d.pic.contains(right), "{}", d.pic);
    }

    #[test]
    fn a_pair_of_four_pin_transistors_or_jfets_is_mirrored_too() {
        let deck = "t\nVCC vcc 0 10\nVEE vee 0 -10\nQ1 c1 in1 e sub QN\nQ2 c2 in2 e sub QN\n\
                    R1 vcc c1 1k\nR2 vcc c2 1k\nI1 e vee 1m\nV1 in1 0 0\nV2 in2 0 0\nV3 sub 0 -10\n\
                    J1 d1 g1 s JN\nJ2 d2 g2 s JN\nR3 vcc d1 1k\nR4 vcc d2 1k\nI2 s vee 1m\n\
                    V4 g1 0 0\nV5 g2 0 0\n.model QN npn\n.model JN njf\n.op\n.end\n";
        let d = draw(deck, &Options::default()).unwrap();
        assert_eq!(d.pic.matches(": npn4_m(").count(), 1, "{}", d.pic);
        assert_eq!(d.pic.matches(": njfet_m(").count(), 1, "{}", d.pic);
    }

    #[test]
    fn transistors_under_one_gate_voltage_are_not_a_mirror() {
        // No transistor is wired as a diode: nothing to face.
        let deck = "t\nVG g 0 1\nV1 a 0 1\nV2 b 0 2\nM1 a g 0 0 NM\nM2 b g 0 0 NM\n\
                    .model NM nmos\n.op\n.end\n";
        let d = draw(deck, &Options::default()).unwrap();
        assert!(!d.pic.contains("_m("), "{}", d.pic);
    }

    #[test]
    fn distributed_lines_are_drawn() {
        let deck = include_str!("../../../corpus/regress/urc_line.cir");
        assert!(
            draw(deck, &Options::default())
                .unwrap()
                .pic
                .contains(": urc(")
        );
        let deck = include_str!("../../../corpus/regress/cpl_3line.cir");
        let d = draw(deck, &Options::default()).unwrap();
        assert!(
            d.pic.contains(": cpline(") && d.pic.contains(", 3)"),
            "{}",
            d.pic
        );
    }

    #[test]
    fn the_bases_of_a_current_mirror_face_each_other() {
        let deck = include_str!("../../../corpus/pic/golden/diffpair.cir");
        let d = draw(deck, &Options::default()).unwrap();
        // Q3 and Q4 share their base node: the one at the left is
        // mirrored, and the two stand side by side.
        let (a, b) = (at(&d.pic, "Q3").0, at(&d.pic, "Q4").0);
        let (left, right) = if a < b { ("Q3", "Q4") } else { ("Q4", "Q3") };
        assert!(d.pic.contains(&format!("{left}: npn_m(")), "{}", d.pic);
        assert!(d.pic.contains(&format!("{right}: npn(")), "{}", d.pic);
        assert!((a - b).abs() < 2.5, "{}", d.pic);
    }

    const DIVIDER: &str =
        "divider\nV1 in 0 DC 5\nR1 in out 1k\nR2 out 0 2k\nC1 out 0 1n\n.op\n.end\n";

    #[test]
    fn a_pic_comment_in_the_deck_fixes_the_layout() {
        let plain = draw(DIVIDER, &Options::default()).unwrap();
        assert_eq!(plain.layout, Layout::Wired);
        // R1 lies between `in` and `out`, and R2 comes before C1.
        let [a, b] = ends(&plain.pic, "R1");
        assert_eq!(a.1, b.1);
        assert!(ends(&plain.pic, "R2")[0].0 < ends(&plain.pic, "C1")[0].0);

        let with = |hint: &str| {
            let deck = DIVIDER.replacen('\n', &format!("\n*pic: {hint}\n"), 1);
            let d = draw(&deck, &Options::default()).unwrap();
            crate::verify(
                &deck,
                std::path::Path::new("d.cir"),
                &d,
                &Options::default(),
            )
            .unwrap();
            d
        };
        let d = with("order V1 C1");
        assert!(d.warnings.is_empty(), "{:?}", d.warnings);
        assert!(ends(&d.pic, "C1")[0].0 < ends(&d.pic, "R2")[0].0);

        let d = with("pose R1 up");
        let [a, b] = ends(&d.pic, "R1");
        assert!(a.0 == b.0 && a.1 > b.1, "{}", d.pic);

        let d = with("level out 2");
        assert_eq!(d.layout, Layout::Wired);
        assert_ne!(d.pic, plain.pic);
        let [a, b] = ends(&d.pic, "R1");
        assert_eq!(a.0, b.0, "{}", d.pic);

        assert_eq!(with("layout grid").layout, Layout::Grid);
        // What the caller asks for wins.
        let deck = DIVIDER.replacen('\n', "\n*pic: layout grid\n", 1);
        let wired = Options {
            layout: Layout::Wired,
            ..Options::default()
        };
        assert_eq!(draw(&deck, &wired).unwrap().layout, Layout::Wired);

        // A hint that names nothing is told, and changes nothing.
        let d = with("order R9");
        assert_eq!(d.warnings.len(), 1);
        assert_eq!(d.pic, plain.pic);
        assert_eq!(with("sideways").warnings.len(), 1);
    }

    #[test]
    fn a_controlled_source_stands_with_its_grounded_first_node_below() {
        let d = draw(
            "g\nV1 1 0 DC 2\nR1 1 0 1k\nG1 0 3 1 0 1m\nRg 3 0 2k\nRx 3 0 2k\n.op\n.end\n",
            &Options::default(),
        )
        .unwrap();
        assert_eq!(d.layout, Layout::Wired);
        let [p, n] = ends(&d.pic, "G1");
        assert!(p.1 < n.1, "{p:?} {n:?}");
        // The upper pin reaches its wire straight: nothing goes around.
        assert!(!d.pic.contains("line from G1.N to (G1.N.x,0"), "{}", d.pic);
    }

    #[test]
    fn a_divider_is_three_calls_and_its_cards() {
        let d = draw(
            "divider\nV1 in 0 DC 5\nR1 in out 1k\nR2 out 0 2k\n.op\n.end\n",
            &grid(),
        )
        .unwrap();
        assert!(d.pic.starts_with(".PS\n# divider\n"));
        assert!(
            d.pic
                .contains("V1: vsource((0,0.5), (0,-0.5), DC 5, \"V1 DC 5\")")
        );
        assert!(d.pic.contains("R2: resistor("));
        assert!(d.pic.contains("\n.op\n.PE\n"));
        assert!(d.subckts.is_none());
    }

    #[test]
    fn numbered_nodes_get_a_label_and_the_cards_follow() {
        let d = draw(
            "t\nV1 1 0 1\nR1 1 2 1k\nR2 2 0 1k\n.print dc v(2) v(1,2)\n.end\n",
            &grid(),
        )
        .unwrap();
        assert!(d.pic.contains("N1: Pw1.end"));
        assert!(d.pic.contains(".print dc v(N2) v(N1,N2)"));
    }

    #[test]
    fn an_element_under_a_condition_is_refused() {
        let deck = "t\n.param top=1\nV1 a 0 1\n.if (top == 1)\nR6 a 0 1k\n.else\nR6 a 0 1\n.endif\n.op\n.end\n";
        let e = draw(deck, &Options::default()).unwrap_err();
        assert_eq!(e.messages.len(), 2);
        assert_eq!(e.messages[0].line, 5);
        assert!(e.messages[0].text.contains("`.if`"), "{e}");
    }

    #[test]
    fn behavioural_sources_and_a_lossy_line_are_drawn() {
        let deck = "t\nV1 1 0 1\nB1 2 0 V=2*v(1)\nY1 2 0 3 0 ymod len=1\nB2 0 3 I=1m*v(2)\nR1 3 0 1k\n\
                    .model ymod txl r=1 l=1u g=0 c=1n length=1\n.op\n.end\n";
        let d = draw(deck, &Options::default()).unwrap();
        // The node an expression names follows the figure's label.
        assert!(
            d.pic.contains("B1: bvsource(") && d.pic.contains("V=2*v(N1)"),
            "{}",
            d.pic
        );
        assert!(d.pic.contains("B2: bisource("), "{}", d.pic);
        assert!(d.pic.contains("Y1: ltraline("), "{}", d.pic);
        crate::verify(deck, std::path::Path::new("d.cir"), &d, &Options::default()).unwrap();
    }

    #[test]
    fn a_subcircuit_of_one_pin_is_a_box() {
        let deck = "t\n.subckt load a\nR1 a 0 1k\n.ends\nV1 in 0 1\nR2 in out 1k\nX1 out load\n.op\n.end\n";
        let d = draw(deck, &Options::default()).unwrap();
        assert!(d.pic.contains("X1: subckt1("), "{}", d.pic);
        // The definition is in the figure, its body as `. card` lines.
        assert!(
            d.pic.contains(".subckt load a\n. R1 a 0 1k\n.ends\n"),
            "{}",
            d.pic
        );
        assert!(d.subckts.is_none());
    }

    #[test]
    fn what_cannot_be_drawn_is_listed() {
        let e = draw("t\nA1 a 0 V=v(b)\nR.x a 0 1\n.end\n", &grid()).unwrap_err();
        assert_eq!(e.messages.len(), 2);
        assert_eq!(e.messages[0].line, 2);
    }

    #[test]
    fn any_text_is_answered_without_a_panic() {
        for deck in [
            "",
            "t",
            "t\n,\n",
            "t\n+ 1\n(\n)\n",
            "t\nX\nX1\nX1 a\nQ1\nM1 a b\nK1\nK1 L1\nE1 a b POLY(2) c d\n",
            "t\nR1 a b 1k \u{e9}\u{4e2d}(\nV1 a 0 \"x\"\n.print v(\u{e9}\n.pz\n.global\n",
            "t\n.subckt s a b\n.subckt t c\n.ends\nR1 a b 1\n",
            "t\n.control\nrun\n",
        ] {
            let _ = draw(deck, &grid());
            let _ = draw(deck, &Options::default());
        }
    }

    #[test]
    fn a_node_named_as_an_element_takes_another_label() {
        let d = draw("t\nR1 r1 0 1k\nV1 r1 0 1\n.end\n", &grid()).unwrap();
        assert!(d.pic.contains("R1_: Pw1.end"));
    }
}
