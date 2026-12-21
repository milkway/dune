//! The plain layout: one element per cell of a grid, every pin with a
//! short lead that ends in the name of its node or in a ground symbol.

use crate::{Dir, Elem, Nets, is_ground, rename_v_refs};

/// Cell of the grid, pic inches.
const CELL_W: f64 = 2.4;
const CELL_H: f64 = 2.4;

/// The lead of a pin that is drawn by itself: its path from the pin,
/// and what ends it — a ground symbol, or the node's place and name.
pub(crate) fn lead(wire: &str, from: &str, dir: Dir, node: &str, nets: &Nets) -> String {
    if is_ground(node) {
        let path = match dir {
            Dir::Down => "down 0.2",
            Dir::Up => "up 0.2 then right 0.3",
            Dir::Left => "left 0.3",
            Dir::Right => "right 0.3",
        };
        return format!("{wire}: line from {from} {path}; ground({wire}.end)\n");
    }
    let (path, just) = match dir {
        Dir::Up => ("up 0.2", "above"),
        Dir::Down => ("down 0.2", "below"),
        Dir::Left => ("left 0.25", "rjust"),
        Dir::Right => ("right 0.25", "ljust"),
    };
    let label = nets.label(node);
    format!(
        "{wire}: line from {from} {path}; {label}: {wire}.end; \"{}\" {just} at {label}\n",
        node.replace('\\', "/")
    )
}

pub(crate) fn body(elems: &[Elem], nets: &Nets, columns: Option<usize>) -> String {
    let columns = columns
        .filter(|c| *c > 0)
        .unwrap_or_else(|| ((elems.len() as f64).sqrt().ceil() as usize).max(1));
    let mut pic = String::new();
    let mut n = 0usize;
    for (i, e) in elems.iter().enumerate() {
        let x = (i % columns) as f64 * CELL_W;
        let y = -((i / columns) as f64) * CELL_H;
        let pose = e.default_pose();
        pic.push('\n');
        pic.push_str(&(e.call)(
            x,
            y,
            &rename_v_refs(&e.value, nets.renames),
            pose,
        ));
        pic.push('\n');
        for (k, p) in e.pins.iter().enumerate() {
            n += 1;
            let from = format!("{}.{}", e.label, p.name);
            pic.push_str(&lead(
                &format!("Pw{n}"),
                &from,
                e.dir(k, pose),
                &p.node,
                nets,
            ));
        }
    }
    pic
}
