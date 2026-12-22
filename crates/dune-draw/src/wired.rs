//! The wired layout: every node a horizontal wire, at a height that
//! tells its place in the circuit; every element in a column of its
//! own, between the wires of its nodes.
//!
//! * **Levels.** Ground is level 0. A node's level is its distance from
//!   ground, counted in elements (through a transistor, collector to
//!   emitter or drain to source). A *supply* — a node a voltage source
//!   holds against ground and that feeds at least two other pins — is
//!   set apart and goes on top of everything; one below ground (`vee 2
//!   0 -10`) is a rail at the bottom, and what hangs from it is counted
//!   up from it. The node at a transistor's upper pin is at least a
//!   level over the one at its lower pin, so no wire comes to a pin
//!   from behind.
//! * **Rows.** An element stands in the row of its lower node: upright
//!   between two levels, lying when both its nodes are of one level.
//! * **Columns.** From the first source on, each element is followed by
//!   those it shares a node with, so the wires are short. Then one
//!   element at a time is moved to the place where the figure costs
//!   less — the wire drawn, and two inches more for every wire crossed
//!   — until no move helps. Two elements joined pin to pin, one above
//!   the node and one below, share a column: the lead between them is
//!   one straight line.
//!   What hangs from the common node of a matched pair of transistors
//!   (a differential pair) is drawn midway between the two, and the one
//!   at the right is drawn mirrored, its base outwards. Transistors
//!   that share their base node, one of them wired as a diode (a
//!   current mirror), face each other:
//!   the one at the left is the mirrored one.
//! * **Wires.** A node of level `L` runs below row `L`; the nodes of a
//!   level share a height when their wires do not meet. A pin reaches it straight when it points that way, and
//!   around the element, along a track beside it, when it does not.
//!   Ground is not a wire: each grounded pin has its own symbol, as a
//!   node met only once has its name.
//!
//! Where the pins of a symbol are is the prelude's business, so the
//! elements are first drawn alone and measured (`dune_pic::extract`),
//! and the finished figure is read back before it is returned: a wire
//! that touched what it should not means no wired layout, and the
//! caller draws the grid.

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::grid::lead;
use crate::{Dir, Elem, Nets, Pose, Shape, is_ground, rename_v_refs};

/// More elements than this and the wires are no help: the grid is drawn.
const MAX_ELEMENTS: usize = 60;
/// Height between two node wires of one level.
const WIRE_GAP: f64 = 0.3;
/// Height of a row of elements.
const ROW: f64 = 1.5;
/// Clearance between a row and the wires below and above it.
const CLEAR: f64 = 0.3;
/// Width between two tracks beside an element.
const TRACK: f64 = 0.2;
/// What a wire crossed costs, in inches of wire: a crossing is worth
/// avoiding, not at the price of a wire taken across the figure.
const CROSSING: f64 = 2.0;
/// What an inch off the middle of a matched pair costs, in inches of
/// wire.
const SYMMETRY: f64 = 6.0;
/// Orders of the columns tried, at most.
const SEARCH: usize = 4000;
/// Width of a character of the text at an element, more or less.
const CHAR: f64 = 0.075;

fn f(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn key(node: &str) -> String {
    node.to_ascii_lowercase()
}

/// The pairs of pins an element joins, for the count of levels.
fn links(e: &Elem) -> Vec<(usize, usize)> {
    match e.shape {
        Shape::TwoTerm | Shape::Dep4 | Shape::Switch => vec![(0, 1)],
        Shape::Centered => vec![(0, 2)],
        Shape::Sub => (1..e.pins.len()).map(|k| (0, k)).collect(),
        Shape::Line if e.pins.len() == 4 => vec![(0, 2), (0, 1), (2, 3)],
        Shape::Line => (1..e.pins.len()).map(|k| (0, k)).collect(),
    }
}

/// The pins that decide the row of an element.
fn row_pins(e: &Elem) -> Vec<usize> {
    match e.shape {
        Shape::TwoTerm | Shape::Dep4 | Shape::Switch => vec![0, 1],
        Shape::Centered => vec![0, 2],
        Shape::Sub | Shape::Line => (0..e.pins.len()).collect(),
    }
}

/// The side a pin goes around the element when its wire is behind it.
fn around(shape: Shape, pose: Pose) -> Dir {
    if pose == Pose::Mirror {
        return Dir::Right;
    }
    match shape {
        Shape::TwoTerm | Shape::Switch | Shape::Sub => Dir::Right,
        Shape::Centered | Shape::Dep4 | Shape::Line => Dir::Left,
    }
}

/// How a hint makes a two-terminal element stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stand {
    /// Upright, first node on top.
    Up,
    /// Upright, first node below.
    Down,
    /// Lying.
    Flat,
}

/// What the deck's `*pic:` comments fix of the layout.
#[derive(Debug, Default)]
pub(crate) struct Hints {
    /// Elements (indices) of the first columns, left to right.
    pub order: Vec<usize>,
    /// Node (lower case) -> its level.
    pub level: HashMap<String, usize>,
    /// Nodes (lower case) that go on top, as supplies.
    pub supply: Vec<String>,
    /// Element (index) -> how it stands.
    pub pose: HashMap<usize, Stand>,
}

impl Hints {
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
            && self.level.is_empty()
            && self.supply.is_empty()
            && self.pose.is_empty()
    }
}

/// Level of every node (lower-case name), ground included, and the
/// supplies among them.
fn levels(elems: &[Elem], hints: &Hints) -> (HashMap<String, usize>, Vec<String>) {
    let mut count: HashMap<String, usize> = HashMap::new();
    for e in elems {
        for p in &e.pins {
            *count.entry(key(&p.node)).or_default() += 1;
        }
    }
    // Supplies: held against ground by a voltage source, feeding two
    // pins or more.
    // A node that drives a gate, a base or a controlling pair is a
    // signal, whatever holds it.
    let mut signal: Vec<String> = Vec::new();
    for e in elems {
        for p in &e.pins {
            let control = match e.shape {
                Shape::Centered if e.label.starts_with('Q') => p.name == "B",
                Shape::Centered => p.name == "G",
                Shape::Dep4 | Shape::Switch => p.name.starts_with('C'),
                _ => false,
            };
            if control {
                signal.push(key(&p.node));
            }
        }
    }
    let mut supply: Vec<String> = Vec::new();
    // A supply below ground (`vee 2 0 -10`) is a rail at the bottom:
    // what hangs from it is counted up from it, as from ground.
    let mut below: Vec<String> = Vec::new();
    for e in elems {
        if e.shape == Shape::TwoTerm && e.label.starts_with('V') {
            let (a, b) = (&e.pins[0].node, &e.pins[1].node);
            let (other, first) = match (is_ground(a), is_ground(b)) {
                (true, false) => (b, false),
                (false, true) => (a, true),
                _ => continue,
            };
            let k = key(other);
            if count[&k] >= 3 && !supply.contains(&k) && !below.contains(&k) && !signal.contains(&k)
            {
                // negative when the source's own value is, seen from
                // the node it holds
                if negative(&e.value) == first && !hints.supply.contains(&k) {
                    below.push(k);
                } else {
                    supply.push(k);
                }
            }
        }
    }
    for k in &hints.supply {
        if !supply.contains(k) {
            supply.push(k.clone());
        }
    }
    let mut next: HashMap<String, Vec<String>> = HashMap::new();
    for e in elems {
        for (a, b) in links(e) {
            let (a, b) = (key(&e.pins[a].node), key(&e.pins[b].node));
            next.entry(a.clone()).or_default().push(b.clone());
            next.entry(b).or_default().push(a);
        }
    }
    let mut level: HashMap<String, usize> = HashMap::new();
    level.insert("0".into(), 0);
    let mut queue = VecDeque::from(["0".to_string()]);
    for k in &below {
        level.insert(k.clone(), 1);
        queue.push_back(k.clone());
    }
    while let Some(n) = queue.pop_front() {
        let l = level[&n];
        for m in next.get(&n).into_iter().flatten() {
            if !level.contains_key(m) && !supply.contains(m) {
                level.insert(m.clone(), l + 1);
                queue.push_back(m.clone());
            }
        }
    }
    for k in count.keys() {
        if !supply.contains(k) {
            level.entry(k.clone()).or_insert(1);
        }
    }
    for (k, l) in &hints.level {
        if !supply.contains(k) {
            level.insert(k.clone(), *l);
        }
    }
    // A node between two two-terminal elements, and nothing else, is
    // the middle of a series: it is no higher than its two ends, so the
    // series lies in a line and does not arch.
    let mut far: HashMap<String, Vec<String>> = HashMap::new();
    for e in elems {
        if e.shape == Shape::TwoTerm {
            let (a, b) = (key(&e.pins[0].node), key(&e.pins[1].node));
            far.entry(a.clone()).or_default().push(b.clone());
            far.entry(b).or_default().push(a);
        }
    }
    loop {
        let mut changed = false;
        for (n, ends) in &far {
            if count[n] != 2
                || ends.len() != 2
                || supply.contains(n)
                || n == "0"
                || hints.level.contains_key(n)
            {
                continue;
            }
            let low = ends
                .iter()
                .map(|m| level.get(m).copied().unwrap_or(1))
                .min()
                .unwrap_or(1)
                .max(1);
            if low < level[n] {
                level.insert(n.clone(), low);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // A transistor's pins say which of its nodes is above: the one its
    // upper pin holds goes at least a level over the one of its lower
    // pin, or the wire would come to the pin from behind and go around
    // the symbol. (A ring of transistors has no such order: the count
    // of passes ends it.)
    for _ in 0..elems.len() {
        let mut changed = false;
        for e in elems {
            if e.shape != Shape::Centered {
                continue;
            }
            let node = |d: Dir| e.pins.iter().find(|p| p.dir == d).map(|p| key(&p.node));
            let (Some(up), Some(down)) = (node(Dir::Up), node(Dir::Down)) else {
                continue;
            };
            if up == down
                || up == "0"
                || [&up, &down].iter().any(|n| {
                    supply.contains(n) || below.contains(n) || hints.level.contains_key(*n)
                })
            {
                continue;
            }
            if level[&up] <= level[&down] {
                level.insert(up, level[&down] + 1);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let top = level.values().copied().max().unwrap_or(0) + 1;
    for k in &supply {
        level.insert(k.clone(), top);
    }
    supply.extend(below);
    (level, supply)
}

/// Whether the DC value of a source is below zero: `-10v`, `dc -5`.
fn negative(value: &str) -> bool {
    value
        .split_whitespace()
        .find(|t| !t.eq_ignore_ascii_case("dc"))
        .is_some_and(|t| {
            t.starts_with('-') && t[1..].starts_with(|c: char| c.is_ascii_digit() || c == '.')
        })
}

/// The columns, left to right: from the first source, each element
/// followed by those it shares a node with (ground and the supplies
/// apart: they reach everywhere). Elements that share a node end up
/// near each other, and the wires are short.
fn columns(elems: &[Elem], supply: &[String]) -> Vec<usize> {
    let mut on: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, e) in elems.iter().enumerate() {
        for p in &e.pins {
            let k = key(&p.node);
            if !is_ground(&p.node) && !supply.contains(&k) {
                on.entry(k).or_default().push(i);
            }
        }
    }
    let first = elems
        .iter()
        .position(|e| e.shape == Shape::TwoTerm && e.label.starts_with(['V', 'I']))
        .unwrap_or(0);
    let mut seen = vec![false; elems.len()];
    let mut order = Vec::with_capacity(elems.len());
    let starts = std::iter::once(first).chain(0..elems.len());
    for start in starts {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut queue = VecDeque::from([start]);
        while let Some(i) = queue.pop_front() {
            order.push(i);
            for p in &elems[i].pins {
                for &j in on.get(&key(&p.node)).into_iter().flatten() {
                    if !seen[j] {
                        seen[j] = true;
                        queue.push_back(j);
                    }
                }
            }
        }
    }
    order
}

/// How a pin reaches the wire of its node.
enum Route {
    /// By itself: a ground symbol, or the name of a node met once.
    Local,
    /// Straight up or down.
    Straight,
    /// No lead at all: the element lies on the wire, which ends at
    /// the pin.
    Inline,
    /// Out of the pin, sideways to track `k` of a side, then up or down.
    Track { side: Dir, k: usize, jog: f64 },
}

struct Placed {
    pose: Pose,
    row: usize,
    /// Pin offsets from the center, as the prelude draws them.
    pins: Vec<(f64, f64)>,
    routes: Vec<Route>,
    left: f64,
    right: f64,
    /// Where the tracks start, from the center.
    track_left: f64,
    track_right: f64,
    cx: f64,
    cy: f64,
}

pub(crate) fn body(elems: &[Elem], nets: &Nets, hints: &Hints) -> Result<String, String> {
    if elems.is_empty() {
        return Ok(String::new());
    }
    if elems.len() > MAX_ELEMENTS {
        return Err(format!("more than {MAX_ELEMENTS} elements"));
    }
    let (level, supply) = levels(elems, hints);
    let lv = |node: &str| level[&key(node)];
    let mut count: HashMap<String, usize> = HashMap::new();
    for e in elems {
        for p in &e.pins {
            *count.entry(key(&p.node)).or_default() += 1;
        }
    }
    // A node has a wire when it is not ground and is met twice at least.
    let wired = |node: &str| !is_ground(node) && count[&key(node)] >= 2;

    let measured = measure(elems, nets)?;

    // Matched pairs: two transistors of one kind and one model with
    // their emitters (or sources) on one node that goes on to something
    // else, as in a differential pair. What hangs from that node is
    // drawn midway between the two.
    struct Matched {
        /// The two transistors, and the pin of each on the node.
        pair: [(usize, usize); 2],
        node: String,
        /// The other pins on the node.
        tail: Vec<(usize, usize)>,
    }
    let mut matched: Vec<Matched> = Vec::new();
    let model = |e: &Elem| {
        e.value
            .split_whitespace()
            .next()
            .map(str::to_ascii_lowercase)
    };
    for (a, ea) in elems.iter().enumerate() {
        for (b, eb) in elems.iter().enumerate().skip(a + 1) {
            let alike = ea.shape == Shape::Centered
                && eb.shape == Shape::Centered
                && ea.label.chars().next() == eb.label.chars().next()
                && model(ea) == model(eb)
                && ea.pins.len() == eb.pins.len()
                && ea.pins.iter().zip(&eb.pins).all(|(p, q)| p.dir == q.dir);
            let Some(k) = ea.pins.iter().position(|p| p.name == "E" || p.name == "S") else {
                continue;
            };
            if !alike {
                continue;
            }
            let node = key(&ea.pins[k].node);
            if node != key(&eb.pins[k].node)
                || !wired(&node)
                || supply.contains(&node)
                || matched.iter().any(|m| m.node == node)
            {
                continue;
            }
            let tail: Vec<(usize, usize)> = elems
                .iter()
                .enumerate()
                .flat_map(|(i, e)| {
                    let node = node.clone();
                    e.pins
                        .iter()
                        .enumerate()
                        .filter(move |(_, p)| key(&p.node) == node)
                        .map(move |(n, _)| (i, n))
                })
                .filter(|(i, _)| *i != a && *i != b)
                .collect();
            if !tail.is_empty() {
                matched.push(Matched {
                    pair: [(a, k), (b, k)],
                    node,
                    tail,
                });
            }
        }
    }

    // Current mirrors: transistors of one kind and one model with their
    // bases (or gates) on one node. The one at the left of the others
    // is drawn mirrored, so the bases face each other and the wire
    // between them is short. `facing[i]` is who `i` shares its base
    // node with.
    let mut facing: Vec<Vec<usize>> = vec![Vec::new(); elems.len()];
    for (a, ea) in elems.iter().enumerate() {
        for (b, eb) in elems.iter().enumerate().skip(a + 1) {
            let Some(k) = ea.pins.iter().position(|p| p.name == "B" || p.name == "G") else {
                continue;
            };
            if ea.mirror
                && eb.mirror
                && ea.label.chars().next() == eb.label.chars().next()
                && model(ea) == model(eb)
                && ea.pins.len() == eb.pins.len()
                && ea.pins.iter().zip(&eb.pins).all(|(p, q)| p.dir == q.dir)
                && key(&ea.pins[k].node) == key(&eb.pins[k].node)
                && wired(&ea.pins[k].node)
                // Two in parallel are not a mirror.
                && key(&ea.pins[0].node) != key(&eb.pins[0].node)
                // A mirror has a transistor wired as a diode on that
                // node; without one the shared node is only an input
                // (devices of a test bench under one gate voltage).
                && elems.iter().any(|d| {
                    d.mirror
                        && d.pins.get(k).is_some_and(|p| {
                            (p.name == "B" || p.name == "G")
                                && key(&p.node) == key(&ea.pins[k].node)
                                && key(&d.pins[0].node) == key(&p.node)
                        })
                })
            {
                facing[a].push(b);
                facing[b].push(a);
            }
        }
    }

    // The pins of every node that has a wire, the nodes of fewer pins
    // first and then by name: the same deck gives the same figure.
    let mut joined: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
    for (i, e) in elems.iter().enumerate() {
        for (k, p) in e.pins.iter().enumerate() {
            if wired(&p.node) {
                joined.entry(key(&p.node)).or_default().push((i, k));
            }
        }
    }
    let mut joined: Vec<Vec<(usize, usize)>> = joined.into_values().collect();
    joined.sort_by_key(Vec::len);
    let mut pairs: Vec<Vec<[(usize, usize); 2]>> = Vec::new();
    for pins in &joined {
        let mut of_node = Vec::new();
        for (n, a) in pins.iter().enumerate() {
            for b in &pins[n + 1..] {
                of_node.push([*a, *b]);
            }
        }
        pairs.push(of_node);
    }

    // The figure for one order of the columns: poses, routes and
    // heights, and how good it is.
    let plan = |order: &[usize]| -> Plan {
        // A lying element has its first node at the side most of that
        // node's other pins are, so the wires do not cross over it.
        let mut col = vec![0usize; elems.len()];
        for (x, &i) in order.iter().enumerate() {
            col[i] = x;
        }
        let side = |i: usize, node: &str| -> Option<f64> {
            let k = key(node);
            let at: Vec<f64> = elems
                .iter()
                .enumerate()
                .filter(|(j, o)| *j != i && o.pins.iter().any(|p| key(&p.node) == k))
                .map(|(j, _)| col[j] as f64)
                .collect();
            (!at.is_empty()).then(|| at.iter().sum::<f64>() / at.len() as f64)
        };

        // Poses and rows.
        let mut placed: Vec<Placed> = elems
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let row = row_pins(e)
                    .into_iter()
                    .map(|k| lv(&e.pins[k].node))
                    .min()
                    .unwrap_or(0);
                let lying = || match (side(i, &e.pins[0].node), side(i, &e.pins[1].node)) {
                    (Some(a), Some(b)) if a > b => Pose::FlatRev,
                    _ => Pose::Flat,
                };
                let pose = if let Some(stand) = hints.pose.get(&i) {
                    match stand {
                        Stand::Up => Pose::Up,
                        Stand::Down => Pose::Down,
                        Stand::Flat => lying(),
                    }
                } else if e.shape == Shape::TwoTerm {
                    let (a, b) = (lv(&e.pins[0].node), lv(&e.pins[1].node));
                    match a.cmp(&b) {
                        std::cmp::Ordering::Greater => Pose::Up,
                        std::cmp::Ordering::Less => Pose::Down,
                        std::cmp::Ordering::Equal if a == 0 => Pose::Up,
                        std::cmp::Ordering::Equal => lying(),
                    }
                } else if e.shape == Shape::Dep4 && lv(&e.pins[0].node) < lv(&e.pins[1].node) {
                    // A controlled source with its first node below.
                    Pose::Down
                } else if !facing[i].is_empty() {
                    if facing[i].iter().all(|&j| col[j] > col[i]) {
                        Pose::Mirror
                    } else {
                        Pose::Up
                    }
                } else if matched.iter().any(|m| {
                    // The one at the right of a matched pair is mirrored.
                    let [(a, _), (b, _)] = m.pair;
                    elems[a].mirror
                        && elems[b].mirror
                        && ((i == a && col[a] > col[b]) || (i == b && col[b] > col[a]))
                }) {
                    Pose::Mirror
                } else {
                    Pose::Up
                };
                Placed {
                    pose,
                    row,
                    pins: measured[i][pose as usize].clone().unwrap_or_default(),
                    routes: Vec::new(),
                    left: 0.0,
                    right: 0.0,
                    track_left: 0.0,
                    track_right: 0.0,
                    cx: 0.0,
                    cy: 0.0,
                }
            })
            .collect();

        // A lying element starts on the wire itself; it goes up into its row
        // if the wires do not come out that way (below).
        let mut inline: Vec<bool> = elems
            .iter()
            .zip(&placed)
            .map(|(e, p)| {
                matches!(p.pose, Pose::Flat | Pose::FlatRev)
                    && wired(&e.pins[0].node)
                    && wired(&e.pins[1].node)
                    && key(&e.pins[0].node) != key(&e.pins[1].node)
            })
            .collect();
        let (wire_y, score) = loop {
            // Routes, tracks and widths.
            for (i, (e, p)) in elems.iter().zip(&mut placed).enumerate() {
                p.routes.clear();
                if inline[i] {
                    p.routes.extend([Route::Inline, Route::Inline]);
                }
                let (mut nl, mut nr) = (0usize, 0usize);
                for (k, pin) in e.pins.iter().enumerate() {
                    let dir = e.dir(k, p.pose);
                    if inline[i] {
                        break;
                    }
                    if !wired(&pin.node) {
                        p.routes.push(Route::Local);
                        continue;
                    }
                    // The wire of a node of level `L` runs below row `L`.
                    let above = lv(&pin.node) > p.row;
                    let (side, jog) = match dir {
                        Dir::Up if above => {
                            p.routes.push(Route::Straight);
                            continue;
                        }
                        Dir::Down if !above => {
                            p.routes.push(Route::Straight);
                            continue;
                        }
                        Dir::Up => (around(e.shape, p.pose), 0.15),
                        Dir::Down => (around(e.shape, p.pose), -0.15),
                        side => (side, 0.0),
                    };
                    let n = if side == Dir::Left { &mut nl } else { &mut nr };
                    p.routes.push(Route::Track { side, k: *n, jog });
                    *n += 1;
                }
                let min = p.pins.iter().map(|q| q.0).fold(0.0, f64::min);
                let max = p.pins.iter().map(|q| q.0).fold(0.0, f64::max);
                let (mut bl, mut br) = ((-min).max(0.25), max.max(0.25));
                let text = e.text_len as f64 * CHAR + 0.1;
                match (e.shape, p.pose) {
                    (Shape::TwoTerm, Pose::Flat | Pose::FlatRev) | (Shape::Line, _) => {
                        bl = bl.max(text / 2.0);
                        br = br.max(text / 2.0);
                    }
                    (Shape::TwoTerm, _) | (Shape::Switch, _) => bl += text,
                    (Shape::Centered, Pose::Mirror) => bl = bl.max(0.36) + text,
                    (Shape::Centered, _) => br = br.max(0.36) + text,
                    (Shape::Dep4, _) => br = br.max(0.62) + text,
                    (Shape::Sub, _) => {}
                }
                p.track_left = bl;
                p.track_right = br;
                p.left = bl + nl as f64 * TRACK + 0.2;
                p.right = br + nr as f64 * TRACK + 0.2;
            }
            // Stacks. A pin that comes down to a node and one that goes
            // up to it need no wire across: the two elements share a
            // column, pin over pin, and the two leads are one straight
            // line (one such pair to a node; its other pins reach the
            // wire as before). `stack[i]` is the first element of the
            // column of `i`, `off[i]` how far `i` stands from it.
            let mut stack: Vec<usize> = (0..elems.len()).collect();
            let mut off = vec![0.0; elems.len()];
            let mut stacked: Vec<String> = Vec::new();
            for [(i, a), (j, b)] in pairs.iter().flatten() {
                let (i, a, j, b) = (*i, *a, *j, *b);
                let node = key(&elems[i].pins[a].node);
                // The node under a matched pair stays a wire: stacked on
                // one of the two, the tail would not be between them.
                if i == j
                    || inline[i]
                    || inline[j]
                    || stacked.contains(&node)
                    || matched.iter().any(|m| m.node == node)
                {
                    continue;
                }
                let straight = |i: usize, k: usize| matches!(placed[i].routes[k], Route::Straight);
                if !straight(i, a) || !straight(j, b) {
                    continue;
                }
                // `u` is the element above the node, `d` the one below.
                let (u, ku, d, kd) = match (
                    elems[i].dir(a, placed[i].pose),
                    elems[j].dir(b, placed[j].pose),
                ) {
                    (Dir::Down, Dir::Up) => (i, a, j, b),
                    (Dir::Up, Dir::Down) => (j, b, i, a),
                    _ => continue,
                };
                // Nothing of the upper element may come down past the
                // node, nor of the lower one go up past it: it would run
                // through the other.
                let l = lv(&elems[u].pins[ku].node);
                let clear = |i: usize, ok: &dyn Fn(usize) -> bool| {
                    elems[i]
                        .pins
                        .iter()
                        .all(|p| !wired(&p.node) || ok(lv(&p.node)))
                };
                if placed[u].row < l
                    || placed[d].row >= l
                    || !clear(u, &|m| m >= l)
                    || !clear(d, &|m| m <= l)
                {
                    continue;
                }
                // Two tracks to wires of this very level, one coming down
                // beside the upper element and one going up beside the
                // lower, would run into each other.
                let track = |i: usize| {
                    elems[i].pins.iter().zip(&placed[i].routes).any(|(p, r)| {
                        matches!(r, Route::Track { .. }) && wired(&p.node) && lv(&p.node) == l
                    })
                };
                if track(u) && track(d) {
                    continue;
                }
                let (gu, gd) = (stack[u], stack[d]);
                if gu == gd {
                    continue;
                }
                // One element to a row of a column.
                let rows = |g: usize| -> Vec<usize> {
                    (0..elems.len())
                        .filter(|m| stack[*m] == g)
                        .map(|m| placed[m].row)
                        .collect()
                };
                let upper = rows(gu);
                if rows(gd).iter().any(|r| upper.contains(r)) {
                    continue;
                }
                let shift = off[u] + placed[u].pins[ku].0 - off[d] - placed[d].pins[kd].0;
                for m in 0..elems.len() {
                    if stack[m] == gd {
                        stack[m] = gu;
                        off[m] += shift;
                    }
                }
                stacked.push(node);
            }
            let mut x = 0.0;
            let mut set = vec![false; elems.len()];
            for &i in order {
                if set[i] {
                    continue;
                }
                let members: Vec<usize> =
                    (0..elems.len()).filter(|m| stack[*m] == stack[i]).collect();
                let left = members
                    .iter()
                    .map(|m| placed[*m].left - off[*m])
                    .fold(f64::MIN, f64::max);
                let right = members
                    .iter()
                    .map(|m| placed[*m].right + off[*m])
                    .fold(f64::MIN, f64::max);
                x += left;
                for m in members {
                    placed[m].cx = x + off[m];
                    set[m] = true;
                }
                x += right;
            }

            // Heights. The nodes of one level share a height when their wires
            // do not meet: each takes the lowest height free over its span.
            let tap_x = |p: &Placed, k: usize| -> Option<f64> {
                match p.routes[k] {
                    Route::Local => None,
                    Route::Straight | Route::Inline => Some(p.cx + p.pins[k].0),
                    Route::Track {
                        side: Dir::Left,
                        k: t,
                        ..
                    } => Some(p.cx - p.track_left - (t + 1) as f64 * TRACK),
                    Route::Track { k: t, .. } => {
                        Some(p.cx + p.track_right + (t + 1) as f64 * TRACK)
                    }
                }
            };
            let mut span: HashMap<String, (f64, f64)> = HashMap::new();
            for (e, p) in elems.iter().zip(&placed) {
                for (k, pin) in e.pins.iter().enumerate() {
                    if let Some(x) = tap_x(p, k) {
                        let s = span.entry(key(&pin.node)).or_insert((x, x));
                        s.0 = s.0.min(x);
                        s.1 = s.1.max(x);
                    }
                }
            }
            let top = level.values().copied().max().unwrap_or(0);
            let mut by_level: Vec<Vec<(&String, (f64, f64))>> = vec![Vec::new(); top + 1];
            for (k, s) in &span {
                by_level[level[k]].push((k, *s));
            }
            let mut wire_y: HashMap<String, f64> = HashMap::new();
            let mut center = vec![0.0; top + 1];
            let mut y = 0.0;
            for l in 0..=top {
                if l > 0 {
                    let nodes = &mut by_level[l];
                    nodes.sort_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.0.cmp(b.0)));
                    // Right end of what each height holds so far.
                    let mut heights: Vec<f64> = Vec::new();
                    y += CLEAR;
                    for (k, (from, to)) in nodes.iter() {
                        // Room for the name of the node at its left end.
                        let j = match heights.iter().position(|end| *end + 0.6 < *from) {
                            Some(j) => j,
                            None => {
                                heights.push(f64::MIN);
                                heights.len() - 1
                            }
                        };
                        heights[j] = *to;
                        wire_y.insert((*k).clone(), y + j as f64 * WIRE_GAP);
                    }
                    y += heights.len().saturating_sub(1) as f64 * WIRE_GAP + CLEAR;
                }
                center[l] = y + ROW / 2.0;
                y += ROW;
            }
            for p in &mut placed {
                p.cy = center[p.row];
            }

            // An element on its wire stays there when the wire of its first
            // node comes from the left and ends at it, that of its second
            // leaves to the right, both at one height, and no other wire of
            // the level passes above it over its column.
            let mut dropped = false;
            for (i, e) in elems.iter().enumerate() {
                if !inline[i] {
                    continue;
                }
                let p = &placed[i];
                // `a` at the left, `b` at the right.
                let (ia, ib) = if p.pose == Pose::FlatRev {
                    (1, 0)
                } else {
                    (0, 1)
                };
                let (a, b) = (key(&e.pins[ia].node), key(&e.pins[ib].node));
                let (xa, xb) = (p.cx + p.pins[ia].0, p.cx + p.pins[ib].0);
                let fits = (wire_y[&a] - wire_y[&b]).abs() < 1e-9
                    && span[&a].1 <= xa + 1e-9
                    && span[&b].0 >= xb - 1e-9
                    && !by_level[level[&a]].iter().any(|(k, (from, to))| {
                        // A wire below the element passes clear of it; one
                        // above would run through its text.
                        **k != a
                            && **k != b
                            && wire_y[*k] > wire_y[&a]
                            && *from < p.cx + p.right
                            && *to > p.cx - p.left
                    });
                if fits {
                    placed[i].cy = wire_y[&a];
                } else {
                    inline[i] = false;
                    dropped = true;
                }
            }
            if !dropped {
                // How good it is: wires crossed, and how much wire.
                let mut cross = 0usize;
                // Summed in one order, whatever the map's: the same deck
                // gives the same figure.
                let mut spans: Vec<f64> = span.values().map(|s| s.1 - s.0).collect();
                spans.sort_by(f64::total_cmp);
                let mut length: f64 = spans.iter().sum();
                for (e, p) in elems.iter().zip(&placed) {
                    for (k, pin) in e.pins.iter().enumerate() {
                        let from = match p.routes[k] {
                            Route::Straight => p.cy + p.pins[k].1,
                            Route::Track { jog, .. } => p.cy + p.pins[k].1 + jog,
                            _ => continue,
                        };
                        let Some(x) = tap_x(p, k) else { continue };
                        let node = key(&pin.node);
                        let to = wire_y[&node];
                        let (lo, hi) = (from.min(to), from.max(to));
                        length += hi - lo;
                        cross += span
                            .iter()
                            .filter(|(m, s)| {
                                **m != node
                                    && s.0 < x - 1e-9
                                    && s.1 > x + 1e-9
                                    && wire_y[*m] > lo + 1e-9
                                    && wire_y[*m] < hi - 1e-9
                            })
                            .count();
                    }
                }
                // What hangs from a matched pair, away from its middle.
                for m in &matched {
                    let x = |(i, k): (usize, usize)| tap_x(&placed[i], k);
                    let (Some(a), Some(b)) = (x(m.pair[0]), x(m.pair[1])) else {
                        continue;
                    };
                    for t in &m.tail {
                        if let Some(t) = x(*t) {
                            length += SYMMETRY * (t - (a + b) / 2.0).abs();
                        }
                    }
                }
                break (wire_y, (cross, length));
            }
        };

        Plan {
            placed,
            wire_y,
            score,
        }
    };

    // The columns as the circuit is walked, then one element at a time
    // moved wherever the figure costs less: its wire, and what its
    // crossings are worth.
    // The columns a hint names come first, as written, and stay.
    let mut base = hints.order.clone();
    base.extend(
        columns(elems, &supply)
            .into_iter()
            .filter(|i| !hints.order.contains(i)),
    );
    let fixed = hints.order.len();
    let first = plan(&base);
    // A wire crossed is as bad as this much wire.
    let cost = |p: &Plan| p.score.0 as f64 * CROSSING + p.score.1;
    let (mut order, mut best) = (base.clone(), plan(&base));
    let mut budget = SEARCH;
    'search: loop {
        let mut improved = false;
        for i in fixed..order.len() {
            for j in fixed..order.len() {
                if i == j {
                    continue;
                }
                if budget == 0 {
                    break 'search;
                }
                budget -= 1;
                let mut o = order.clone();
                let e = o.remove(i);
                o.insert(j, e);
                let p = plan(&o);
                if cost(&p) < cost(&best) - 1e-6 {
                    (order, best) = (o, p);
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }

    let emit = |plan: &Plan| -> String {
        let (placed, wire_y) = (&plan.placed, &plan.wire_y);
        // The figure.
        let mut pic = String::new();
        let mut n = 0usize;
        // Where the pins of each node meet its wire: (x as number, x as
        // written).
        let mut taps: BTreeMap<String, Vec<(f64, String)>> = BTreeMap::new();
        for (e, p) in elems.iter().zip(placed) {
            pic.push('\n');
            pic.push_str(&(e.call)(
                p.cx,
                p.cy,
                &rename_v_refs(&e.value, nets.renames),
                p.pose,
            ));
            pic.push('\n');
            for (k, pin) in e.pins.iter().enumerate() {
                let from = format!("{}.{}", e.label, pin.name);
                let dir = e.dir(k, p.pose);
                let wy = wire_y.get(&key(&pin.node)).copied().unwrap_or(0.0);
                match p.routes[k] {
                    Route::Local => {
                        n += 1;
                        pic.push_str(&lead(&format!("Pw{n}"), &from, dir, &pin.node, nets));
                    }
                    Route::Inline => {
                        taps.entry(key(&pin.node))
                            .or_default()
                            .push((p.cx + p.pins[k].0, format!("{from}.x")));
                    }
                    Route::Straight => {
                        pic.push_str(&format!("line from {from} to ({from}.x,{})\n", f(wy)));
                        taps.entry(key(&pin.node))
                            .or_default()
                            .push((p.cx + p.pins[k].0, format!("{from}.x")));
                    }
                    Route::Track { side, k: t, jog } => {
                        let tx = if side == Dir::Left {
                            p.cx - p.track_left - (t + 1) as f64 * TRACK
                        } else {
                            p.cx + p.track_right + (t + 1) as f64 * TRACK
                        };
                        let turn = if jog == 0.0 {
                            format!("({},{from}.y)", f(tx))
                        } else {
                            let jy = p.cy + p.pins[k].1 + jog;
                            format!("({from}.x,{}) then to ({},{})", f(jy), f(tx), f(jy))
                        };
                        pic.push_str(&format!(
                            "line from {from} to {turn} then to ({},{})\n",
                            f(tx),
                            f(wy)
                        ));
                        taps.entry(key(&pin.node)).or_default().push((tx, f(tx)));
                    }
                }
            }
        }
        pic.push('\n');
        let mut names: HashMap<String, &str> = HashMap::new();
        for e in elems {
            for p in &e.pins {
                names.entry(key(&p.node)).or_insert(&p.node);
            }
        }
        for (node, mut at) in taps {
            at.sort_by(|a, b| a.0.total_cmp(&b.0));
            let wy = f(wire_y[&node]);
            let label = nets.label(&node);
            let (first, last) = (&at[0], &at[at.len() - 1]);
            pic.push_str(&format!("{label}: ({},{wy})", first.1));
            if last.0 - first.0 > 1e-6 {
                pic.push_str(&format!("; line from {label} to ({},{wy})", last.1));
            }
            // A dot where three ways meet: at a tap between the ends, and
            // at an end two leads come to, one from above and one from
            // below, when the wire goes on from there.
            let long = last.0 - first.0 > 1e-6;
            let mut dotted: Vec<f64> = Vec::new();
            for tap in &at {
                let here = at.iter().filter(|t| (t.0 - tap.0).abs() < 1e-6).count();
                let inside = tap.0 - first.0 > 1e-6 && last.0 - tap.0 > 1e-6;
                if (inside || (long && here >= 2))
                    && !dotted.iter().any(|x| (x - tap.0).abs() < 1e-6)
                {
                    pic.push_str(&format!("; dot at ({},{wy})", tap.1));
                    dotted.push(tap.0);
                }
            }
            pic.push_str(&format!(
                "; \"{}\" ljust above at {label}\n",
                names[&node].replace('\\', "/")
            ));
        }

        pic
    };
    let pic = emit(&best);
    if check(elems, &pic).is_ok() {
        return Ok(pic);
    }
    let pic = emit(&first);
    check(elems, &pic)?;
    Ok(pic)
}

/// A figure for one order of the columns.
struct Plan {
    placed: Vec<Placed>,
    wire_y: HashMap<String, f64>,
    /// Wires crossed, and the length of wire.
    score: (usize, f64),
}

/// Pin offsets of an element, by pose (`Pose as usize`).
type Measured = [Option<Vec<(f64, f64)>>; 5];

/// Where the pins of each element are, in every pose it can take: the
/// elements are drawn alone, four inches apart, and extracted.
fn measure(elems: &[Elem], nets: &Nets) -> Result<Vec<Measured>, String> {
    let mut out: Vec<Measured> = vec![[None, None, None, None, None]; elems.len()];
    for pose in [
        Pose::Up,
        Pose::Down,
        Pose::Flat,
        Pose::FlatRev,
        Pose::Mirror,
    ] {
        let stands = |e: &Elem| match pose {
            Pose::Up => true,
            Pose::Down => matches!(e.shape, Shape::TwoTerm | Shape::Dep4),
            Pose::Flat | Pose::FlatRev => e.shape == Shape::TwoTerm,
            Pose::Mirror => e.mirror,
        };
        if !elems.iter().any(stands) {
            continue;
        }
        let mut probe = String::from(".PS\nspice = 1\n");
        for (i, e) in elems.iter().enumerate().filter(|(_, e)| stands(e)) {
            probe.push_str(&(e.call)(
                i as f64 * 4.0,
                0.0,
                &rename_v_refs(&e.value, nets.renames),
                pose,
            ));
            probe.push('\n');
        }
        probe.push_str(".PE\n");
        let measured = dune_pic::extract(&probe, &dune_pic::ExtractOptions::default())
            .map_err(|e| format!("the elements alone do not compile: {e}"))?;
        // A drawing wider than the page comes back scaled down to it.
        let scale = measured.map.canvas.rescale;
        if !(scale.is_finite() && scale > 0.0) {
            return Err("the elements alone have no scale".into());
        }
        for (i, e) in elems.iter().enumerate().filter(|(_, e)| stands(e)) {
            let Some(m) = measured
                .map
                .elements
                .iter()
                .find(|m| m.refdes.eq_ignore_ascii_case(&e.label))
            else {
                return Err(format!("{} was not measured", e.label));
            };
            let mut pins = Vec::with_capacity(e.pins.len());
            for pin in &e.pins {
                let Some(at) = m.pins.iter().find(|q| q.name == pin.name) else {
                    return Err(format!("{}.{} was not measured", e.label, pin.name));
                };
                pins.push((at.x / scale - i as f64 * 4.0, at.y / scale));
            }
            out[i][pose as usize] = Some(pins);
        }
    }
    Ok(out)
}

/// Read the figure back: every pin on the node it was drawn for.
fn check(elems: &[Elem], body: &str) -> Result<(), String> {
    let figure = format!(".PS\nspice = 1\n{body}.PE\n");
    let ex = dune_pic::extract(&figure, &dune_pic::ExtractOptions::default())
        .map_err(|e| format!("the figure does not compile: {e}"))?;
    let mut forth: HashMap<String, String> = HashMap::new();
    let mut back: HashMap<String, String> = HashMap::new();
    for e in elems {
        let Some(m) = ex
            .map
            .elements
            .iter()
            .find(|m| m.refdes.eq_ignore_ascii_case(&e.label))
        else {
            return Err(format!("{} is not read back", e.label));
        };
        for pin in &e.pins {
            let Some(got) = m.pins.iter().find(|q| q.name == pin.name) else {
                return Err(format!("{}.{} is not read back", e.label, pin.name));
            };
            let (want, got) = (key(&pin.node), key(&got.net));
            let a = forth.entry(want.clone()).or_insert_with(|| got.clone());
            let b = back.entry(got.clone()).or_insert_with(|| want.clone());
            if *a != got || *b != want || is_ground(&want) != is_ground(&got) {
                return Err(format!(
                    "{}.{} is read back on another node",
                    e.label, pin.name
                ));
            }
        }
    }
    Ok(())
}
