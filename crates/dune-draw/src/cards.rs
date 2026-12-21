//! The deck as the drawing needs it: logical cards, as written.
//!
//! `dune-netlist` reads a deck for the simulator — includes spliced,
//! subcircuits expanded, values evaluated. A drawing wants the cards
//! themselves: the value a figure shows is the text the user wrote
//! (`1e-9` stays `1e-9`), an `.include` stays an `.include`, and a
//! subcircuit instance is one box. So this module only joins the
//! continuation lines and sets the comments aside.

/// One logical card: a line and its `+` continuations, joined by one
/// space.
#[derive(Debug, Clone)]
pub(crate) struct Card {
    pub text: String,
    /// 1-based line of the card's first physical line.
    pub line: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Deck {
    pub title: String,
    pub cards: Vec<Card>,
    /// Lines of `.control` … `.endc` blocks, which a figure cannot
    /// carry: the 1-based line of each `.control`.
    pub control_blocks: Vec<usize>,
    /// The `*pic: …` comments: what follows the colon, and its line.
    pub hints: Vec<Card>,
}

/// What a `*pic: …` comment says, when `line` is one.
fn hint(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('*')?.trim_start();
    let head = rest.get(..4)?;
    head.eq_ignore_ascii_case("pic:").then(|| rest[4..].trim())
}

/// True when `card` starts with the dot keyword `kw` (lower case, with
/// its dot), as a whole word.
pub(crate) fn is_dot(card: &str, kw: &str) -> bool {
    let head = card.split_whitespace().next().unwrap_or("");
    head.eq_ignore_ascii_case(kw)
}

pub(crate) fn read(text: &str) -> Deck {
    let mut deck = Deck::default();
    let mut lines = text.lines().enumerate();
    if let Some((_, title)) = lines.next() {
        deck.title = title.trim().to_string();
    }
    let mut in_control = false;
    for (i, raw) in lines {
        let line = raw.trim();
        if let Some(text) = hint(line) {
            deck.hints.push(Card {
                text: text.to_string(),
                line: i + 1,
            });
            continue;
        }
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        if in_control {
            if is_dot(line, ".endc") {
                in_control = false;
            }
            continue;
        }
        if is_dot(line, ".control") {
            in_control = true;
            deck.control_blocks.push(i + 1);
            continue;
        }
        if let Some(rest) = line.strip_prefix('+') {
            if let Some(last) = deck.cards.last_mut() {
                last.text.push(' ');
                last.text.push_str(rest.trim());
            }
            continue;
        }
        if is_dot(line, ".end") {
            break;
        }
        deck.cards.push(Card {
            text: line.to_string(),
            line: i + 1,
        });
    }
    deck
}

/// A token of a card and where it starts in the card's text.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tok<'a> {
    pub text: &'a str,
    pub start: usize,
}

/// Split a card as SPICE does for names and nodes: blanks and commas
/// separate, a parenthesis or a brace opens a group that holds its
/// blanks and commas (`PULSE(0 5 1u)`, `{a, b}`).
pub(crate) fn tokens(card: &str) -> Vec<Tok<'_>> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start: Option<usize> = None;
    for (i, c) in card.char_indices() {
        let sep = depth == 0 && (c.is_whitespace() || c == ',');
        if sep {
            if let Some(s) = start.take() {
                out.push(Tok {
                    text: &card[s..i],
                    start: s,
                });
            }
            continue;
        }
        if start.is_none() {
            start = Some(i);
        }
        match c {
            '(' | '{' => depth += 1,
            ')' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(Tok {
            text: &card[s..],
            start: s,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuations_join_and_comments_go() {
        let d = read("title\n* note\nR1 a b\n+ 1k\n\n.tran 1u 1m\n.end\nR2 x y 1\n");
        assert_eq!(d.title, "title");
        let cards: Vec<&str> = d.cards.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(cards, ["R1 a b 1k", ".tran 1u 1m"]);
        assert_eq!(d.cards[0].line, 3);
    }

    #[test]
    fn a_pic_comment_is_a_hint() {
        let d = read("t\n*pic: order R1 C1\n* PIC:  level out 2 \n* pic is a language\nR1 a b 1\n");
        let hints: Vec<&str> = d.hints.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(hints, ["order R1 C1", "level out 2"]);
        assert_eq!(d.hints[1].line, 3);
        assert_eq!(d.cards.len(), 1);
    }

    #[test]
    fn groups_hold_their_blanks() {
        let t: Vec<&str> = tokens("V1 in, 0 PULSE(0 5 1u) ac 1")
            .iter()
            .map(|t| t.text)
            .collect();
        assert_eq!(t, ["V1", "in", "0", "PULSE(0 5 1u)", "ac", "1"]);
    }
}
