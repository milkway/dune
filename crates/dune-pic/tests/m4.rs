//! A figure written in m4 (issue #25, level A): the user's macros over
//! the prelude's elements, with positions that name what was written.

use dune_pic::{ExtractOptions, PicError, extract, render_svg};

/// A divider whose resistors come from a user macro, and whose source
/// has lines m4 swallows (`dnl`, a diverted comment).
const FIGURE: &str = "\
.PS
define(`pair', `R$1: resistor($2, $3, $4)')dnl
spice = 1
divert(-1)
  a note m4 throws away
divert(0)dnl
V1: vsource((0,1), (0,0), DC 10)
pair(1, `(0,1)', `(1,1)', 1k)
pair(2, `(1,1)', `(1,0)', 1k)
line from (0,0) to (1,0)
ground((0.5,0))
Mid: (1,1)
.tran 1u 1m
.PE
";

/// What `m4 -s` writes for [`FIGURE`] (GNU m4 1.4.21, read from stdin).
const MARKED: &str = "\
#line 1 \"stdin\"
.PS
#line 3
spice = 1
#line 7 \"stdin\"
V1: vsource((0,1), (0,0), DC 10)
R1: resistor((0,1), (1,1), 1k)
R2: resistor((1,1), (1,0), 1k)
line from (0,0) to (1,0)
ground((0.5,0))
Mid: (1,1)
.tran 1u 1m
.PE
";

fn cards(netlist: &str) -> Vec<&str> {
    netlist.lines().skip(1).collect()
}

const DECK: [&str; 5] = [
    "V1 n1 0 DC 10",
    "R1 n1 Mid 1k",
    "R2 Mid 0 1k",
    ".tran 1u 1m",
    ".end",
];

#[test]
fn markers_written_by_another_m4_are_read_and_taken_out() {
    let opts = ExtractOptions {
        line_markers: true,
        origin: Some(FIGURE),
        ..Default::default()
    };
    let e = extract(MARKED, &opts).unwrap();
    assert!(e.diagnostics.is_empty(), "{:?}", e.diagnostics);
    assert_eq!(cards(&e.netlist), DECK);
    // V1's line is untouched by m4: its value is where the user wrote it
    let v1 = &e.map.elements[0];
    let v = v1.value.as_ref().expect("V1 value span");
    assert_eq!((v.span.line, v.text.as_str()), (7, "DC 10"));
    assert_eq!(
        &FIGURE.lines().nth(6).unwrap()[v.span.col as usize - 1..][..5],
        "DC 10"
    );
    // R1 comes out of a macro: there is no place an edit could land
    let r1 = &e.map.elements[1];
    assert_eq!(r1.refdes, "R1");
    assert!(r1.value.is_none() && r1.params.is_empty());
}

#[test]
fn without_the_origin_no_column_is_trusted() {
    let opts = ExtractOptions {
        line_markers: true,
        ..Default::default()
    };
    let e = extract(MARKED, &opts).unwrap();
    assert_eq!(cards(&e.netlist), DECK);
    assert!(e.map.elements.iter().all(|el| el.value.is_none()));
}

#[test]
fn a_source_without_markers_is_read_as_it_is() {
    let plain: String =
        MARKED
            .lines()
            .filter(|l| !l.starts_with("#line"))
            .fold(String::new(), |mut s, l| {
                s.push_str(l);
                s.push('\n');
                s
            });
    let with = ExtractOptions {
        line_markers: true,
        origin: Some(&plain),
        ..Default::default()
    };
    assert_eq!(
        extract(&plain, &with).unwrap(),
        extract(&plain, &ExtractOptions::default()).unwrap()
    );
}

#[test]
fn a_diagnostic_names_the_line_of_the_figure() {
    // R9 dangles: its line in the expansion is 7, in the figure 9
    let figure = FIGURE.replace(
        "pair(2, `(1,1)', `(1,0)', 1k)",
        "pair(2, `(1,1)', `(1,0)', 1k)\nR9: resistor((3,3), (4,3), 1k)",
    );
    let marked = MARKED.replace(
        "R2: resistor((1,1), (1,0), 1k)\n",
        "R2: resistor((1,1), (1,0), 1k)\nR9: resistor((3,3), (4,3), 1k)\n",
    );
    let opts = ExtractOptions {
        line_markers: true,
        origin: Some(&figure),
        ..Default::default()
    };
    let e = extract(&marked, &opts).unwrap();
    let lines: Vec<_> = e
        .diagnostics
        .iter()
        .filter_map(|d| d.span.as_ref())
        .map(|s| (s.file.clone(), s.line))
        .collect();
    assert!(!lines.is_empty(), "{:?}", e.diagnostics);
    assert!(lines.iter().all(|l| *l == (None, 10)), "{lines:?}");
}

#[test]
fn a_pic_error_names_the_line_of_the_figure() {
    let marked = MARKED.replace("Mid: (1,1)", "line from (0,0) to");
    let opts = ExtractOptions {
        line_markers: true,
        ..Default::default()
    };
    for r in [
        extract(&marked, &opts).map(|_| ()),
        render_svg(&marked, &opts).map(|_| ()),
    ] {
        let Err(PicError::Compile { span: Some(s), .. }) = r else {
            panic!("{r:?}")
        };
        // line 9 of the expansion is line 12 of the figure
        assert_eq!((s.file, s.line), (None, 12));
    }
}

#[test]
fn lines_of_an_included_file_carry_its_name() {
    let marked = "\
#line 1 \"fig.m4\"
.PS
spice = 1
#line 1 \"lib/parts.m4\"
R1: resistor((0,0), (1,0), 1k)
#line 4 \"fig.m4\"
R2: resistor((0,2), (1,2), 1k)
.PE
";
    let opts = ExtractOptions {
        line_markers: true,
        ..Default::default()
    };
    let e = extract(marked, &opts).unwrap();
    let mut places: Vec<_> = e
        .diagnostics
        .iter()
        .filter_map(|d| d.span.as_ref())
        .map(|s| (s.file.clone(), s.line))
        .collect();
    places.sort();
    places.dedup();
    assert_eq!(
        places,
        [(None, 4), (Some("lib/parts.m4".to_string()), 1)],
        "{:?}",
        e.diagnostics
    );
}

#[cfg(not(feature = "m4"))]
#[test]
fn asking_for_m4_without_the_feature_is_an_error() {
    let m4 = dune_pic::M4Options::default();
    let opts = ExtractOptions {
        m4: Some(&m4),
        ..Default::default()
    };
    let err = extract(FIGURE, &opts).unwrap_err();
    assert!(err.to_string().contains("no m4"), "{err}");
}

#[cfg(feature = "m4")]
mod with_m4 {
    use super::*;
    use dune_pic::{M4Options, PicDiagKind, PicSeverity};

    fn opts(m4: &M4Options) -> ExtractOptions<'_> {
        ExtractOptions {
            m4: Some(m4),
            ..Default::default()
        }
    }

    #[test]
    fn rm4_writes_the_markers_gnu_m4_writes() {
        let m4 = M4Options::default();
        let by_rm4 = extract(FIGURE, &opts(&m4)).unwrap();
        let by_gnu = extract(
            MARKED,
            &ExtractOptions {
                line_markers: true,
                origin: Some(FIGURE),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(by_rm4, by_gnu);
        assert_eq!(cards(&by_rm4.netlist), DECK);
    }

    #[test]
    fn the_drawing_is_the_one_of_the_expanded_text() {
        let m4 = M4Options::default();
        let plain: String = MARKED
            .lines()
            .filter(|l| !l.starts_with("#line"))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(
            render_svg(FIGURE, &opts(&m4)).unwrap(),
            render_svg(&plain, &ExtractOptions::default()).unwrap()
        );
    }

    #[test]
    fn files_are_the_ones_given_and_nothing_else() {
        let m4 = M4Options {
            files: vec![(
                "lib/parts.m4".into(),
                b"define(`pair', `R$1: resistor($2, $3, $4)')dnl\n".to_vec(),
            )],
            include_dirs: vec!["lib".into()],
            inputs: vec!["parts.m4".into()],
            defines: vec![("VALUE".into(), "2k".into())],
            ..Default::default()
        };
        let src = ".PS\nspice = 1\npair(1, `(0,0)', `(1,0)', VALUE)\nline from (1,0) to (1,1) then to (0,1) then to (0,0)\n.PE\n";
        let e = extract(src, &opts(&m4)).unwrap();
        assert_eq!(cards(&e.netlist)[0], "R1 n1 n1 2k", "{}", e.netlist);

        let err = extract(".PS\ninclude(`/etc/hosts')\n.PE\n", &opts(&m4)).unwrap_err();
        let PicError::Compile { message, span } = err else {
            panic!()
        };
        assert!(message.contains("file includes are disabled"), "{message}");
        assert_eq!(span.map(|s| (s.file, s.line)), Some((None, 2)));
    }

    #[test]
    fn what_m4_reports_without_failing_is_a_warning() {
        let m4 = M4Options::default();
        let src = FIGURE.replace(
            "spice = 1\n",
            "spice = 1\nundefine(`nothing')dnl\nerrprint(`careful\n')dnl\n",
        );
        let e = extract(&src, &opts(&m4)).unwrap();
        let w: Vec<_> = e
            .diagnostics
            .iter()
            .filter(|d| d.kind == PicDiagKind::M4)
            .collect();
        assert!(!w.is_empty(), "{:?}", e.diagnostics);
        assert!(w.iter().all(|d| d.severity == PicSeverity::Warning));
        assert_eq!(cards(&e.netlist), DECK);
    }

    #[test]
    fn a_runaway_macro_stops_at_the_call_limit() {
        let m4 = M4Options {
            call_limit: 10_000,
            ..Default::default()
        };
        let err = extract("define(`f', `f')f\n", &opts(&m4)).unwrap_err();
        assert!(matches!(err, PicError::Compile { .. }), "{err:?}");
    }
}

/// The value an m4 macro call gives after the name is still a place an
/// edit lands: the argument itself, in the figure as written.
#[cfg(feature = "m4")]
#[test]
fn a_value_given_to_an_m4_macro_keeps_its_place() {
    let src = "\
.PS
define(`part', `$1: $3($4, $5, $2)')dnl
spice = 1
part(V1, `DC 10 AC 1', vsource, `(0,1)', `(0,0)')
part(R1, 1k, resistor, `(0,1)', `(1,1)'); part( R2 ,  2.2k , resistor, `(1,1)', `(1,0)')
# R3 is not drawn: part(R3, 5k, resistor)
line from (0,0) to (1,0)
ground((0.5,0))
.PE
";
    let m4 = dune_pic::M4Options::default();
    let opts = ExtractOptions {
        m4: Some(&m4),
        ..Default::default()
    };
    let ex = extract(src, &opts).unwrap();
    assert!(ex.is_clean(), "{:?}", ex.diagnostics);
    let at = |refdes: &str| {
        let el = ex.map.elements.iter().find(|e| e.refdes == refdes).unwrap();
        let v = el.value.as_ref().unwrap();
        let line: Vec<char> = src
            .lines()
            .nth(v.span.line as usize - 1)
            .unwrap()
            .chars()
            .collect();
        let there: String = line[v.span.col as usize - 1..v.span.end_col as usize - 1]
            .iter()
            .collect();
        assert_eq!(there, v.text, "{refdes}");
        (
            v.span.line,
            v.text.clone(),
            el.params
                .iter()
                .map(|p| (p.name.clone(), p.text.clone()))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(at("R1").0, 5);
    assert_eq!(at("R1").1, "1k");
    assert_eq!(at("R2").1, "2.2k");
    let (line, text, params) = at("V1");
    assert_eq!((line, text.as_str()), (4, "DC 10 AC 1"));
    assert_eq!(
        params,
        vec![
            ("dc".to_string(), "10".to_string()),
            ("acmag".to_string(), "1".to_string())
        ]
    );
}

/// No place is given when it is not certain: the name twice, or a
/// value the card does not end with.
#[cfg(feature = "m4")]
#[test]
fn an_uncertain_macro_value_has_no_place() {
    let src = "\
.PS
define(`part', `$1: resistor($3, $4, $2)')dnl
define(`kilo', `$1: resistor($3, $4, $2k)')dnl
spice = 1
V1: vsource((0,1), (0,0), DC 1)
part(R1, 1k, `(0,1)', `(1,1)')  # part(R1, 1k, ...) again in a comment
kilo(R2, 2, `(1,1)', `(1,0)')
line from (0,0) to (1,0)
ground((0.5,0))
.PE
";
    let m4 = dune_pic::M4Options::default();
    let opts = ExtractOptions {
        m4: Some(&m4),
        ..Default::default()
    };
    let ex = extract(src, &opts).unwrap();
    assert!(ex.netlist.contains("R2 n2 0 2k"), "{}", ex.netlist);
    for refdes in ["R1", "R2"] {
        let el = ex.map.elements.iter().find(|e| e.refdes == refdes).unwrap();
        assert!(el.value.is_none() && el.params.is_empty(), "{refdes}");
    }
    // V1's line is untouched by m4: it keeps its range as before
    assert!(ex.map.elements[0].value.is_some());
}

/// `libspice.m4` with stand-ins for the Circuit_macros elements (each
/// ends with an invisible line between its terminals, as theirs do):
/// what the library itself does is tested without Circuit_macros.
#[cfg(feature = "m4")]
const WITH_LIBSPICE: &str = "\
.PS
define(`resistor', `line $1; line invis from last line.start to last line.end')dnl
define(`source', `line $1; line invis from last line.start to last line.end')dnl
define(`ground', `line down 0.1')dnl
include(libspice.m4)dnl
spice = 1
spice_elem(V1, DC 10, `source(up 1)')
spice_elem(R1, 1k, `resistor(right 1)')
Out: Here
spice_elem(R2, `3k', `resistor(down 1)')
line to V1.P
spice_ground
spice_cards(`.op')
.PE
";

#[cfg(feature = "m4")]
fn with_libspice(defines: &[(&str, &str)]) -> Result<dune_pic::Extraction, PicError> {
    let m4 = dune_pic::M4Options {
        files: vec![("libspice.m4".into(), dune_pic::m4::LIBSPICE_M4.into())],
        defines: defines
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        ..Default::default()
    };
    let opts = ExtractOptions {
        m4: Some(&m4),
        ..Default::default()
    };
    extract(WITH_LIBSPICE, &opts)
}

#[cfg(feature = "m4")]
#[test]
fn libspice_makes_elements_and_keeps_their_values_in_place() {
    let ex = with_libspice(&[]).unwrap();
    assert!(ex.is_clean(), "{:?}", ex.diagnostics);
    assert_eq!(
        ex.netlist,
        "\
* netlist extracted by dune-pic
V1 0 n1 DC 10
R1 n1 Out 1k
R2 Out 0 3k
.op
.end
"
    );
    // each value is the macro argument, where an edit lands
    let place = |refdes: &str| {
        let el = ex.map.elements.iter().find(|e| e.refdes == refdes).unwrap();
        let v = el.value.as_ref().unwrap();
        (v.span.line, v.span.col, v.span.end_col, v.text.clone())
    };
    assert_eq!(place("V1"), (7, 16, 21, "DC 10".to_string()));
    assert_eq!(place("R1"), (8, 16, 18, "1k".to_string()));
    assert_eq!(place("R2"), (10, 17, 19, "3k".to_string()));
    let v1 = ex.map.elements.iter().find(|e| e.refdes == "V1").unwrap();
    assert_eq!(v1.params[0].name, "dc");
    assert_eq!(
        (v1.params[0].span.col, v1.params[0].text.as_str()),
        (19, "10")
    );
}

/// With `spice_neutral` the figure is a drawing only: the names stay
/// (`V1.P` still resolves), the values and the cards are gone.
#[cfg(feature = "m4")]
#[test]
fn libspice_neutral_leaves_out_what_is_only_for_spice() {
    let ex = with_libspice(&[("spice_neutral", "")]).unwrap();
    assert!(!ex.netlist.contains(".op"), "{}", ex.netlist);
    assert!(!ex.netlist.contains("1k"), "{}", ex.netlist);
    let m4 = dune_pic::M4Options {
        files: vec![("libspice.m4".into(), dune_pic::m4::LIBSPICE_M4.into())],
        defines: vec![("spice_neutral".into(), String::new())],
        ..Default::default()
    };
    let opts = ExtractOptions {
        m4: Some(&m4),
        ..Default::default()
    };
    let svg = render_svg(WITH_LIBSPICE, &opts).unwrap();
    assert!(!svg.contains("DC 10") && !svg.contains(">1k<"), "{svg}");
}
