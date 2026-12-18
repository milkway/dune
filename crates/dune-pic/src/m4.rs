//! m4 in front of a figure (issue #25, level A).
//!
//! A figure may be written in m4: the user's own `define`s, loops and
//! includes over the prelude's elements. m4 is a program of its own
//! ([rm4](https://crates.io/crates/rm4), or GNU m4): it expands the
//! source and writes pic. What this module does is keep the positions:
//! with `-s`, m4 marks its output with `#line N "file"` lines, and
//! [`Marked`] reads them back, so that a diagnostic, an error and the
//! range of a value all name a line of what the user wrote and not of
//! the expanded text.
//!
//! Two ways in, the same code after them:
//!
//! - [`ExtractOptions::line_markers`](crate::ExtractOptions::line_markers):
//!   the source *is* m4's output (`m4 -s fig.m4 | dune pic --synclines -`).
//!   No m4 runs here.
//! - [`ExtractOptions::m4`](crate::ExtractOptions::m4): the source is m4
//!   text and this crate runs rm4 over it (cargo feature `m4`).

use crate::{
    Extraction, ParamSpanOverlay, PicDiagKind, PicDiagnostic, PicError, PicRange, PicSeverity,
    PicSpan, ValueSpanOverlay, spans,
};

/// `libspice.m4`: macros that make an element drawn by Circuit_macros
/// an element of the deck (issue #25, level B: two-terminal elements,
/// controlled ones, coupled windings, transistors, the operational
/// amplifier, subcircuits, transmission lines and ground; `spice_neutral` for the same figure in LaTeX). An embedder serves it to m4 by
/// that name ([`M4Options::files`]); `dune pic --m4` does.
pub const LIBSPICE_M4: &str = include_str!("libspice.m4");

/// How m4 expands a figure before pic sees it
/// ([`ExtractOptions::m4`](crate::ExtractOptions::m4)).
///
/// What m4 may touch is decided here, not by the source: `syscmd` and
/// `esyscmd` run nothing, `mkstemp` creates nothing, and a file is read
/// from [`files`](Self::files) or, only when
/// [`read_disk`](Self::read_disk) says so, from the file system.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct M4Options {
    /// m4's `-I`: directories searched by `include` and by
    /// [`inputs`](Self::inputs).
    pub include_dirs: Vec<String>,
    /// Files given as text, by the name `include` asks for. Looked at
    /// before the file system.
    pub files: Vec<(String, Vec<u8>)>,
    /// Files processed before the figure, in order.
    pub inputs: Vec<String>,
    /// m4's `-D`: macros defined before anything is read.
    pub defines: Vec<(String, String)>,
    /// What m4's messages call the figure. Default `stdin`.
    pub source_name: Option<String>,
    /// How many macro calls the expansion may make; 0 for no limit. m4
    /// can loop for ever: set this for a source that is not trusted.
    pub call_limit: u64,
    /// Let `include` read the file system. Off by default: a figure
    /// then sees [`files`](Self::files) and nothing else.
    pub read_disk: bool,
}

/// m4 output with its `#line` markers read and taken out.
pub(crate) struct Marked {
    /// The pic text, without the marker lines.
    pub clean: String,
    /// For each line of `clean`: the file it came from (an index into
    /// `files`; `None` before any marker) and its line there.
    lines: Vec<(Option<usize>, u32)>,
    files: Vec<String>,
    /// The index in `files` of the figure itself.
    main: Option<usize>,
    /// The figure as the user wrote it, when known: it tells which
    /// lines m4 left untouched, whose columns therefore still hold.
    origin: Option<Vec<String>>,
    /// What m4 said without failing.
    pub warnings: Vec<PicDiagnostic>,
}

/// `#line N` or `#line N "file"`, as m4 `-s` writes them.
fn marker(line: &str) -> Option<(u32, Option<&str>)> {
    let rest = line.strip_prefix("#line ")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let n = rest[..digits].parse().ok()?;
    match &rest[digits..] {
        "" => Some((n, None)),
        tail => {
            let name = tail.strip_prefix(" \"")?.strip_suffix('"')?;
            Some((n, Some(name)))
        }
    }
}

impl Marked {
    /// Read the markers of `marked`. `source_name` is the name m4 gave
    /// the figure; without it, the file of the last marker that names
    /// one (m4 comes back to the figure after every include).
    pub fn new(marked: &str, source_name: Option<&str>, origin: Option<&str>) -> Self {
        let mut clean = String::with_capacity(marked.len());
        let mut lines = Vec::new();
        let mut files: Vec<String> = Vec::new();
        let mut cur: Option<(Option<usize>, u32)> = None;
        let mut last_named = None;
        for raw in marked.split_inclusive('\n') {
            let text = raw.strip_suffix('\n').unwrap_or(raw);
            let text = text.strip_suffix('\r').unwrap_or(text);
            if let Some((n, name)) = marker(text) {
                let file = match name {
                    Some(name) => {
                        let i = files.iter().position(|f| f == name).unwrap_or_else(|| {
                            files.push(name.to_string());
                            files.len() - 1
                        });
                        last_named = Some(i);
                        Some(i)
                    }
                    None => cur.and_then(|(f, _)| f),
                };
                cur = Some((file, n));
                continue;
            }
            clean.push_str(raw);
            let here = cur.unwrap_or((None, lines.len() as u32 + 1));
            lines.push(here);
            cur = cur.map(|(f, n)| (f, n + 1));
        }
        let main = match source_name {
            Some(name) => files.iter().position(|f| f == name),
            None => last_named,
        };
        Marked {
            clean,
            lines,
            files,
            main,
            origin: origin.map(|o| o.split('\n').map(str::to_string).collect()),
            warnings: Vec::new(),
        }
    }

    /// Where line `line` (1-based) of the clean text came from: the
    /// file (`None` = the figure) and the line there.
    fn origin_of(&self, line: u32) -> (Option<&str>, u32) {
        match self.lines.get(line.saturating_sub(1) as usize) {
            Some(&(Some(f), n)) if Some(f) != self.main => (Some(&self.files[f]), n),
            Some(&(_, n)) => (None, n),
            None => (None, line),
        }
    }

    /// True when clean line `line` is, character for character, the
    /// line of the figure it came from: its columns mean the same.
    fn verbatim(&self, line: u32) -> bool {
        let (file, n) = self.origin_of(line);
        let (Some(origin), None) = (&self.origin, file) else {
            return false;
        };
        let clean = self.clean.split('\n').nth(line.saturating_sub(1) as usize);
        let clean = clean.map(|l| l.strip_suffix('\r').unwrap_or(l));
        let orig = origin.get(n.saturating_sub(1) as usize);
        let orig = orig.map(|l| l.strip_suffix('\r').unwrap_or(l));
        clean.is_some() && clean == orig
    }

    /// A position of the clean text, as a position of what the user
    /// wrote. Columns survive on a line m4 left untouched; on any other
    /// the span is the line.
    pub fn span(&self, s: PicSpan) -> PicSpan {
        if s.file.is_some() {
            return s; // the prelude, the circuit library
        }
        let (file, line) = self.origin_of(s.line);
        if self.verbatim(s.line) {
            return PicSpan { line, ..s };
        }
        PicSpan {
            file: file.map(str::to_string),
            line,
            col: 1,
            end_col: 1,
        }
    }

    /// A range of the clean text as a range of the figure, when every
    /// line of it is untouched and the lines follow each other there.
    fn range(&self, r: &PicRange) -> Option<PicRange> {
        let first = self.origin_of(r.line).1;
        for l in r.line..=r.end_line {
            if !self.verbatim(l) || self.origin_of(l).1 != first + (l - r.line) {
                return None;
            }
        }
        Some(PicRange {
            line: first,
            col: r.col,
            end_line: first + (r.end_line - r.line),
            end_col: r.end_col,
        })
    }

    /// Bring an error of the clean text back to the figure.
    pub fn error(&self, e: PicError) -> PicError {
        match e {
            PicError::Compile { message, span } => PicError::Compile {
                message,
                span: span.map(|s| self.span(s)),
            },
            other => other,
        }
    }

    /// The value of element `refdes` where the figure gives it as the
    /// argument after the name in an m4 macro call (`spice_elem(R1,
    /// 1k, ...)`, or the user's own macro with that convention): the
    /// one place of the figure where `refdes` is an argument followed
    /// by another, on one line, whose text is what the card ends with.
    /// Anything less certain gives nothing: an edit must land.
    fn macro_value(
        &self,
        refdes: &str,
        netlist: &str,
    ) -> Option<(ValueSpanOverlay, Vec<ParamSpanOverlay>)> {
        let origin = self.origin.as_ref()?;
        let card = netlist.lines().find(|l| {
            l.split_whitespace()
                .next()
                .is_some_and(|w| w.eq_ignore_ascii_case(refdes))
        })?;
        let name: Vec<char> = refdes.chars().collect();
        let mut found = None;
        for (n, line) in origin.iter().enumerate() {
            let chars: Vec<char> = line.chars().collect();
            let mut at = 0;
            while at + name.len() <= chars.len() {
                let Some(arg) = argument_after(&chars, at, &name) else {
                    at += 1;
                    continue;
                };
                if found.is_some() {
                    return None; // twice: which one is not known
                }
                found = Some((n as u32 + 1, chars.clone(), arg));
                at = arg.1;
            }
        }
        let (line, chars, (a, z)) = found?;
        let arg = &chars[a..z];
        let pos = spans::positions(arg, line, a as u32 + 1);
        let (va, vz) = spans::value_range(arg);
        let text: String = arg[va..vz].iter().collect();
        let words = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let (text_w, card_w) = (words(&text), words(card));
        let tail = card_w.strip_suffix(&text_w)?;
        if text_w.is_empty() || !tail.ends_with(' ') {
            return None;
        }
        let letter = refdes.chars().next()?.to_ascii_uppercase();
        let value = ValueSpanOverlay {
            span: spans::range(&pos, va, vz),
            text,
        };
        Some((value, spans::param_overlays(letter, arg, va, vz, &pos)))
    }

    /// Bring an extraction of the clean text back to the figure. The
    /// range of a value is kept only when an edit there can be trusted
    /// to land: on lines m4 copied unchanged.
    pub fn extraction(&self, mut ex: Extraction) -> Extraction {
        for d in &mut ex.diagnostics {
            d.span = d.span.take().map(|s| self.span(s));
        }
        for el in &mut ex.map.elements {
            let value = el.value.take().and_then(|mut v| {
                v.span = self.range(&v.span)?;
                Some(v)
            });
            let params = match &value {
                Some(_) => std::mem::take(&mut el.params)
                    .into_iter()
                    .map(|mut p| {
                        p.span = self.range(&p.span)?;
                        Some(p)
                    })
                    .collect::<Option<Vec<_>>>(),
                None => None,
            };
            el.params = params.unwrap_or_default();
            el.value = value;
            if el.value.is_none()
                && let Some((value, params)) = self.macro_value(&el.refdes, &ex.netlist)
            {
                el.value = Some(value);
                el.params = params;
            }
        }
        ex.diagnostics.splice(0..0, self.warnings.iter().cloned());
        ex
    }
}

/// When `name` is a whole macro argument at `chars[at..]` (after `(`
/// or `,`, quoted or not) and another argument follows it on the line:
/// the char range of that argument, without the m4 quotes around it.
fn argument_after(chars: &[char], at: usize, name: &[char]) -> Option<(usize, usize)> {
    let blank = |c: &char| *c == ' ' || *c == '\t';
    let before: Vec<&char> = chars[..at].iter().rev().skip_while(|c| blank(c)).collect();
    let quoted = before.first() == Some(&&'`');
    let opener = before.get(usize::from(quoted)).copied();
    if !matches!(opener, Some('(') | Some(',')) {
        return None;
    }
    if !chars[at..].starts_with(name) {
        return None;
    }
    let mut i = at + name.len();
    if quoted {
        if chars.get(i) != Some(&'\'') {
            return None;
        }
        i += 1;
    }
    while chars.get(i).is_some_and(blank) {
        i += 1;
    }
    if chars.get(i) != Some(&',') {
        return None;
    }
    i += 1;
    while chars.get(i).is_some_and(blank) {
        i += 1;
    }
    // the argument: to the `,` or `)` at depth 0, outside m4 quotes
    let start = i;
    let (mut depth, mut quote) = (0usize, 0usize);
    while let Some(&c) = chars.get(i) {
        match c {
            '`' => quote += 1,
            '\'' if quote > 0 => quote -= 1,
            '(' if quote == 0 => depth += 1,
            ')' if quote == 0 && depth > 0 => depth -= 1,
            ',' | ')' if quote == 0 && depth == 0 => {
                let mut end = i;
                while end > start && blank(&chars[end - 1]) {
                    end -= 1;
                }
                // one pair of quotes around the whole argument
                if end - start >= 2 && chars[start] == '`' && chars[end - 1] == '\'' {
                    return Some((start + 1, end - 1));
                }
                return (end > start).then_some((start, end));
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// One line of what m4 reports (`m4:NAME:LINE: text`) as a diagnostic.
#[cfg_attr(not(feature = "m4"), allow(dead_code))]
fn report(line: &str, source: &str, severity: PicSeverity) -> PicDiagnostic {
    let place = line.strip_prefix("m4:").and_then(|rest| {
        // the name may hold colons (a Windows path): the line number is
        // the last all-digit field before the text
        let mut at = 0;
        while let Some(i) = rest[at..].find(':') {
            let after = &rest[at + i + 1..];
            let digits = after.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 0 && after[digits..].starts_with(':') {
                let n: u32 = after[..digits].parse().ok()?;
                return Some((&rest[..at + i], n));
            }
            at += i + 1;
        }
        None
    });
    PicDiagnostic {
        severity,
        kind: PicDiagKind::M4,
        message: line.to_string(),
        span: place.map(|(name, line)| PicSpan {
            file: (name != source).then(|| name.to_string()),
            line,
            col: 1,
            end_col: 1,
        }),
    }
}

/// Expand `src` with m4, markers on.
#[cfg(not(feature = "m4"))]
pub(crate) fn expand(
    _src: &str,
    _m4: &M4Options,
) -> Result<(String, Vec<PicDiagnostic>), PicError> {
    Err(PicError::Compile {
        message: "m4 was asked for, but this build of dune-pic has no m4 (cargo feature `m4`)"
            .into(),
        span: None,
    })
}

/// Expand `src` with m4, markers on.
#[cfg(feature = "m4")]
pub(crate) fn expand(src: &str, m4: &M4Options) -> Result<(String, Vec<PicDiagnostic>), PicError> {
    struct Host<'a> {
        m4: &'a M4Options,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
    }
    impl rm4::Host for Host<'_> {
        fn read_file(&mut self, name: &str) -> Result<Vec<u8>, String> {
            if let Some((_, data)) = self.m4.files.iter().find(|(n, _)| n == name) {
                return Ok(data.clone());
            }
            if !self.m4.read_disk {
                return Err("file includes are disabled".into());
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                std::fs::read(name).map_err(|e| {
                    let s = e.to_string();
                    match s.find(" (os error") {
                        Some(i) => s[..i].to_string(),
                        None => s,
                    }
                })
            }
            #[cfg(target_arch = "wasm32")]
            {
                Err("No such file or directory".into())
            }
        }
        fn run_command(&mut self, _command: &[u8], _capture: bool) -> Option<(Vec<u8>, i32)> {
            None
        }
        fn make_temp(&mut self, _template: &[u8]) -> Result<Vec<u8>, String> {
            Err("Operation not permitted".into())
        }
        fn stderr(&mut self, text: &[u8]) {
            self.stderr.extend_from_slice(text);
        }
        fn stdout(&mut self, text: &[u8]) {
            self.stdout.extend_from_slice(text);
        }
    }

    let name = m4.source_name.as_deref().unwrap_or("stdin");
    let mut host = Host {
        m4,
        stdout: Vec::new(),
        stderr: Vec::new(),
    };
    let options = rm4::Options {
        sync_lines: true,
        include_dirs: m4.include_dirs.clone(),
        call_limit: m4.call_limit,
        program: "m4".into(),
        ..rm4::Options::default()
    };
    let status = {
        let mut p = rm4::Processor::new(&mut host, &options);
        for (name, value) in &m4.defines {
            p.define(name, value);
        }
        for input in &m4.inputs {
            // a missing input is reported by m4 and fails the run
            let _ = p.process_file(input);
        }
        p.process(name, src.as_bytes());
        p.finish()
    };
    let reports = String::from_utf8_lossy(&host.stderr).into_owned();
    let reports = reports.lines().filter(|l| !l.trim().is_empty());
    if status != 0 {
        let all: Vec<_> = reports
            .map(|l| report(l, name, PicSeverity::Error))
            .collect();
        let message = match all.is_empty() {
            true => format!("m4 failed with status {status}"),
            false => all
                .iter()
                .map(|d| d.message.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        };
        // the first report that names a place gives the error its place
        let span = all.into_iter().find_map(|d| d.span);
        return Err(PicError::Compile { message, span });
    }
    let warnings = reports
        .map(|l| report(l, name, PicSeverity::Warning))
        .collect();
    Ok((String::from_utf8_lossy(&host.stdout).into_owned(), warnings))
}
