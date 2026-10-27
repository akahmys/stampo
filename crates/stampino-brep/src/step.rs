//! STEP text: written by truck-stepio, then given its header's `FILE_NAME` and its faces'
//! names, which truck writes wrong or empty (ADR-0030).

use truck_modeling::Solid;
use truck_stepio::out::{CompleteStepDisplay, StepHeaderDescriptor, StepModels};

use crate::error::BrepError;

/// The header's time stamp, fixed, so that the same B-rep gives the same bytes (ADR-0014).
pub(crate) const TIME_STAMP: &str = "1970-01-01T00:00:00";

/// How truck begins the header's `FILE_NAME`, on a line of its own.
const FILE_NAME: &str = "\nFILE_NAME(";

/// How truck begins a face, its name empty.
const FACE: &str = "FACE_SURFACE(''";

/// A string as STEP writes one: in quotes, a quote doubled.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The STEP text of `solids`, apart, its `FILE_NAME` naming the file `name`, and the faces
/// named `names` in the order truck writes them, each solid's faces in its shell's order.
pub(crate) fn text(solids: &[Solid], name: &str, names: &[String]) -> Result<String, BrepError> {
    let compressed: Vec<_> = solids.iter().map(Solid::compress).collect();
    let mut models = StepModels::default();
    compressed.iter().for_each(|solid| models.push_solid(solid));
    let header = StepHeaderDescriptor { time_stamp: TIME_STAMP.to_owned(), ..Default::default() };
    let written = CompleteStepDisplay::new(models, header).to_string();
    let named = file_name(&written, name)?;
    face_names(&named, names)
}

/// `text` with its `FILE_NAME` line replaced: the file's name, the fixed time stamp, no
/// author or organization, stampino as the preprocessor and truck as the originating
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
        "{FILE_NAME}{}, {}, (''), (''), {}, 'truck', '');\n",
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
        out.push_str("FACE_SURFACE(");
        out.push_str(&quoted(name));
        out.push_str(part);
    }
    Ok(out)
}
