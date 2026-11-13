//! STEP text: written by arris, then given its header's `FILE_NAME` and its faces' names,
//! which arris writes empty (ADR-0030).

use arris::topo::{Body, Model};

use crate::error::BrepError;

/// The header's time stamp, fixed, so that the same B-rep gives the same bytes (ADR-0014).
pub(crate) const TIME_STAMP: &str = "1970-01-01T00:00:00";

/// How arris begins the header's `FILE_NAME`, on a line of its own.
const FILE_NAME: &str = "\nFILE_NAME(";

/// How arris begins a face, its name empty.
const FACE: &str = "ADVANCED_FACE(''";

/// How arris begins its data section, on a line of its own, after the header.
const DATA: &str = "\nDATA;\n";

/// A string as STEP writes one (ISO 10303-21, N304, 6.4.3): in quotes, a quote and a reverse
/// solidus doubled, a control character as `\X\` and two hex digits, and a character past
/// ASCII as an `\X4\` run, as arris writes its own strings, so that the text stays ASCII.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('\'');
    for c in text.chars() {
        match c {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            ' '..='~' => out.push(c),
            '\0'..='\u{1f}' | '\u{7f}' => out.push_str(&format!("\\X\\{:02X}", u32::from(c))),
            _ => out.push_str(&format!("\\X4\\{:08X}\\X0\\", u32::from(c))),
        }
    }
    out.push('\'');
    out
}

/// The STEP text of `bodies` of `m`, apart, its `FILE_NAME` naming the file `name`, and the
/// faces named `names` in the order arris writes them, each body's faces in its order. The
/// header and the data section are taken apart before either is named, so that neither
/// name is searched for in the other.
pub(crate) fn text(
    m: &Model,
    bodies: &[Body],
    name: &str,
    names: &[String],
) -> Result<String, BrepError> {
    let written = arris::io::step::write(m, bodies)
        .map_err(|e| BrepError::Write { message: e.to_string() })?;
    let found = written.matches(DATA).count();
    let (header, data) = written
        .split_once(DATA)
        .filter(|_| found == 1)
        .ok_or(BrepError::Text { what: "data sections", found, expected: 1 })?;
    Ok(format!("{}{DATA}{}", file_name(header, name)?, face_names(data, names)?))
}

/// `text` with its `FILE_NAME` line replaced: the file's name, the fixed time stamp, no
/// author or organization, stampino as the preprocessor and arris as the originating
/// system.
fn file_name(text: &str, name: &str) -> Result<String, BrepError> {
    let found = text.matches(FILE_NAME).count();
    let wrong = BrepError::Text { what: "FILE_NAME lines", found, expected: 1 };
    let (before, rest) = text.split_once(FILE_NAME).filter(|_| found == 1).ok_or(wrong)?;
    let (_, after) = rest.split_once('\n').ok_or(BrepError::Text {
        what: "FILE_NAME lines ended",
        found: 0,
        expected: 1,
    })?;
    let line = format!(
        "{FILE_NAME}{}, {}, (''), (''), {}, 'arris', '');\n",
        quoted(name),
        quoted(TIME_STAMP),
        quoted(concat!("stampino ", env!("CARGO_PKG_VERSION"))),
    );
    Ok(format!("{before}{line}{after}"))
}

/// `text` with its faces' empty names replaced by `names`, in order.
fn face_names(text: &str, names: &[String]) -> Result<String, BrepError> {
    let found = text.matches(FACE).count();
    if found != names.len() {
        return Err(BrepError::Text { what: "unnamed faces", found, expected: names.len() });
    }
    let mut out = String::with_capacity(text.len() + names.iter().map(String::len).sum::<usize>());
    let mut parts = text.split(FACE);
    out.push_str(parts.next().unwrap_or_default());
    for (part, name) in parts.zip(names) {
        out.push_str("ADVANCED_FACE(");
        out.push_str(&quoted(name));
        out.push_str(part);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use arris::io::step::part21::{self, Param};
    use stampino::Unit;
    use stampino_param::{Cylinder, Graph, Node, Representation};

    use super::text;
    use crate::{Brep, brep};

    /// A cylinder's B-rep, of three faces.
    fn cylinder() -> Brep {
        let mut graph = Graph::new();
        let root = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap();
        let Ok(Representation::Brep(shape)) = graph.representation(root) else { panic!() };
        brep(&shape, Unit::Millimetre).unwrap()
    }

    /// `name` written as the file's name and every face's, read back by arris's Part 21
    /// parser: the file's name and each face's, the faces counted, and the text.
    fn read_back(name: &str) -> (String, Vec<String>, usize, String) {
        let b = cylinder();
        let names = vec![name.to_owned(); b.faces.len()];
        let t = text(&b.model, &b.bodies, name, &names).unwrap();
        let e = part21::parse(&t).unwrap_or_else(|e| panic!("{name:?}: {e}"));
        let first = |params: &[Param]| match params.first() {
            Some(Param::String(s)) => s.clone(),
            other => panic!("{name:?}: {other:?}"),
        };
        let file = first(&e.header.record("FILE_NAME").unwrap().params);
        let faces: Vec<String> = e
            .instances
            .values()
            .filter_map(|i| i.record("ADVANCED_FACE"))
            .map(|r| first(&r.params))
            .collect();
        (file, faces, b.faces.len(), t)
    }

    /// A name holding what ISO 10303-21 encodes in a string (N304, 6.4.3: a quote, a reverse
    /// solidus, a control character, a line break among them, which a reader ignores, 5.2,
    /// and characters past ASCII, one past the BMP) is read back as written, and the text is
    /// ASCII. arris's parser refuses a lone reverse solidus and drops a line break.
    #[test]
    fn names_are_read_back_as_written() {
        for name in ["it's", "a\\b", "a\nb", "a\rb", "a\u{7f}b", "é", "''\\\\", "😀"] {
            let (file, faces, count, t) = read_back(name);
            assert!(t.is_ascii(), "{name:?}");
            assert_eq!(file, name);
            assert_eq!(faces, vec![name; count], "{name:?}");
        }
    }

    /// A name holding what is searched for in arris's text, an unnamed face, a data
    /// section's start or a `FILE_NAME` line, leaves the file and each face named.
    #[test]
    fn names_holding_what_is_searched_for_are_written() {
        for name in ["x ADVANCED_FACE('' y", "ADVANCED_FACE('", "\nDATA;\n", "\nFILE_NAME("] {
            let (file, faces, count, _) = read_back(name);
            assert_eq!(file, name);
            assert_eq!(faces, vec![name; count], "{name:?}");
        }
    }
}
